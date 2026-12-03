//! Report by handle in the desktop host (plan PR-4), against today's render.
//!
//! The decisive comparison: for each committed witness, today's render (the
//! input with its members, the result, intake and manifest texts resubmitted,
//! through `crate::render_calculation_report_args`) and the render by handle
//! (the same input less the members the host places, the result held natively
//! under a job of the same intake, mode and bytes) give the same SHA-256, the
//! same HTML bytes, the same print view, the same blocking reasons and the
//! same diagnostics and findings; the reply by handle carries no document.
//! Refusals on the same faults are the same. The witnesses:
//!
//! - the two standing witnesses, `fixtures/reports/invented/report_standing_witnesses/`
//!   `pressure_3_gap_unresolved.render.json` and `pressure_3_coupled_friction_sensitive.render.json`;
//! - the six exact report package requests, `fixtures/reports/invented/exact_report_package_requests/`
//!   (`pressure_2_straight`, `pressure_2_load_reference_states`, `pressure_2_connector`,
//!   `pressure_2_connector_combinations`, `pressure_2_realized_bend`, `pressure_source_1`), whose
//!   raw results include the three of `exact_report_witness_inputs/`;
//! - the desktop App's pressure-free Timoshenko render request,
//!   `fixtures/reports/invented/pf_timoshenko_not_eligible/sensitive_torsion.app_render_request.json`,
//!   through the binding that exists today; and the crossed pair of `report_render_pf_timoshenko_tests`
//!   (a Timoshenko result from a model selecting Euler-Bernoulli), which both refuse alike (its
//!   runner-built stand-in is not a desktop-built input, so it is not a parity witness);
//! - one Euler-Bernoulli input (`report_package_save::test_support::desktop_request`'s report),
//!   which today's render renders and the render by handle refuses by name: no pressure-free
//!   binding is built.
//!
//! Every id is invented.

use super::*;
use crate::command_ingress::test_support::admit_json;
use crate::exact_source_binding::{CUSTODY_RELEASED, SECTIONS_MISMATCH, SOURCE_NOT_DELIVERED};
use crate::memory_pool::test_host::ScriptedHost;
use crate::report_render_exact::{RENDER_EXACT_CONTEXT_NOT_LOCAL_PRIVATE, RENDER_ROUTE_NOT_ADMITTED};
use crate::rendered_report_routes::{HeldRoute, HeldRouteRequest, CONTEXT_MISMATCH, EVIDENCE_REFUSED, INTENT_REQUIRED, LOCAL_PRIVATE, PUBLIC_REPORT, UNBOUND};
use crate::solve_jobs::test_support::{delivered_in_custody, held_natively};
use open_pipe_stress_operation_applier::canonical_json;
use open_pipe_stress_report_package::bindings::expected_report_diagnostics;
use open_pipe_stress_result_export::semantic_contract::PHYSICS_RETAINED_ID;

const PLACEHOLDER: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const STANDING: [&str; 2] = ["pressure_3_gap_unresolved", "pressure_3_coupled_friction_sensitive"];
const PACKAGE_REQUESTS: [&str; 6] = [
    "pressure_2_straight",
    "pressure_2_load_reference_states",
    "pressure_2_connector",
    "pressure_2_connector_combinations",
    "pressure_2_realized_bend",
    "pressure_source_1",
];

fn project(path: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(path)
}

fn read_json(path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(project(path)).unwrap_or_else(|error| panic!("{path}: {error}"))).unwrap()
}

/// A witness: its render input with its members, the section that names its
/// admission, and the texts the job was sent and delivered.
struct Witness {
    name: String,
    input: Value,
    section: &'static str,
    intake: String,
    manifest: String,
    result: String,
    mode: String,
}

fn exact_witnesses() -> Vec<Witness> {
    let mut witnesses = Vec::new();
    for name in STANDING {
        let file = read_json(&format!("fixtures/reports/invented/report_standing_witnesses/{name}.render.json"));
        witnesses.push(Witness {
            name: name.to_string(),
            input: file["input"].clone(),
            section: "exact_route",
            intake: file["exact_intake_text"].as_str().unwrap().to_string(),
            manifest: file["input_manifest_text"].as_str().unwrap().to_string(),
            result: std::fs::read_to_string(project(file["raw_path"].as_str().unwrap())).unwrap(),
            mode: file["solver_mode"].as_str().unwrap().to_string(),
        });
    }
    for name in PACKAGE_REQUESTS {
        let file = read_json(&format!("fixtures/reports/invented/exact_report_package_requests/{name}.json"));
        witnesses.push(Witness {
            name: name.to_string(),
            input: file["request"]["report"].clone(),
            section: "exact_route",
            intake: file["exact_intake_text"].as_str().unwrap().to_string(),
            manifest: canonical_json(&file["input_manifest"]),
            result: std::fs::read_to_string(project(file["raw_path"].as_str().unwrap())).unwrap(),
            mode: file["solver_mode"].as_str().unwrap().to_string(),
        });
    }
    witnesses
}

/// The desktop App's own pressure-free Timoshenko render request (committed by the App's
/// test, `timoshenkoReportAnyStanding.app.test.tsx`).
fn timoshenko_witness() -> Witness {
    let path = "fixtures/reports/invented/pf_timoshenko_not_eligible/sensitive_torsion.app_render_request.json";
    let file = read_json(path);
    Witness {
        name: "pf_timoshenko sensitive_torsion".into(),
        input: file["input"].clone(),
        section: PF_TIMOSHENKO_SECTION,
        intake: file["exact_intake_text"].as_str().unwrap().to_string(),
        manifest: file["input_manifest_text"].as_str().unwrap().to_string(),
        result: std::fs::read_to_string(project(file["raw_path"].as_str().unwrap())).unwrap(),
        mode: file["solver_mode"].as_str().unwrap().to_string(),
    }
}

/// `input` bound to `job`.
fn bound(input: &Value, section: &str, job: &str) -> Value {
    let mut input = input.clone();
    input[section]["admission"]["native_job_id"] = json!(job);
    input
}

/// The skeleton the web view builds by handle: `input` without its result
/// rows, its row references and the result's Diagnostics entries, its
/// sections' checksum a placeholder.
fn skeleton_of(input: &Value, source: &Value) -> Value {
    let mut skeleton = input.clone();
    skeleton.as_object_mut().unwrap().remove("result_rows");
    skeleton["calculation_report"].as_object_mut().unwrap().remove("result_export_refs");
    let of_the_result = expected_report_diagnostics(source).unwrap().len();
    let diagnostics = skeleton["report_sections"]["diagnostics"].as_array_mut().unwrap();
    diagnostics.drain(..of_the_result);
    skeleton["calculation_report"]["report_section_refs"][0]["checksum"]["value"] = json!(PLACEHOLDER);
    skeleton
}

/// The skeleton's control as the web view computes it, here by the control
/// crate (held equal to the TypeScript's on whole inputs by its parity vectors).
fn web_view_control(skeleton: &Value, context: &str, intent: bool) -> SkeletonControl {
    let export_context = if context == LOCAL_PRIVATE { ExportContext::LocalPrivate } else { ExportContext::PublicReport };
    let request = RouteRequest { route_id: "DREP-IPC-003", export_context, explicit_local_private_intent: intent, require_lossless_materialization: true };
    let controlled = control_route(Content::Value(skeleton), &request, Records::All, false).unwrap();
    SkeletonControl {
        route_id: "DREP-IPC-003".into(),
        export_context: context.into(),
        explicit_local_private_intent: intent,
        blocked: controlled.blocked,
        decision_count: controlled.summary.decision_count,
        finding_count: controlled.summary.finding_count,
        redacted_count: controlled.summary.redacted_count,
        omitted_count: controlled.summary.omitted_count,
        warning_count: controlled.summary.warning_count,
        blocking_count: controlled.summary.blocking_count,
        rule_revision: RULE_REVISION.into(),
        decisions_sha256: controlled.decisions_sha256().unwrap(),
    }
}

/// Today's render of `w` over a delivered job.
fn today(w: &Witness, input: Option<&Value>) -> (Result<Value, CommandError>, String) {
    let (registry, _gate, job) = delivered_in_custody(ScriptedHost::normal(), w.intake.as_bytes(), Some(&w.mode), &w.result);
    let input = bound(input.unwrap_or(&w.input), w.section, &job);
    let args = json!({"input": input, "exactResultText": w.result, "exactIntakeText": w.intake, "inputManifestText": w.manifest});
    let (mut decoded, mut lease) = admit_json(&registry, "render_calculation_report", ArgsDecoding::Moved, &args).unwrap();
    (crate::render_calculation_report_args(&mut decoded, &registry, &mut lease), job)
}

/// A job holding `w`'s bytes natively, and a render custody of its own with a
/// registered source; each request it sends takes the next ordinal.
struct ByHandle {
    registry: SolveJobRegistry,
    _gate: Arc<crate::solve_worker::test_support::Gate>,
    job: String,
    custody: RenderCustody,
    mark: SourceMark,
    ordinal: std::cell::Cell<u64>,
}

fn held(w: &Witness) -> ByHandle {
    let (registry, gate, job) = held_natively(ScriptedHost::normal(), w.intake.as_bytes(), Some(&w.mode), &w.result);
    let custody = RenderCustody::new();
    let mark = custody.activate();
    ByHandle { registry, _gate: gate, job, custody, mark, ordinal: std::cell::Cell::new(0) }
}

fn control_json(control: &SkeletonControl) -> Value {
    json!({
        "route_id": control.route_id, "export_context": control.export_context,
        "explicit_local_private_intent": control.explicit_local_private_intent, "blocked": control.blocked,
        "decision_count": control.decision_count, "finding_count": control.finding_count, "redacted_count": control.redacted_count,
        "omitted_count": control.omitted_count, "warning_count": control.warning_count, "blocking_count": control.blocking_count,
        "rule_revision": control.rule_revision, "decisions_sha256": control.decisions_sha256
    })
}

fn by_handle_args(w: &Witness, live: &ByHandle, skeleton: &Value, control: &SkeletonControl) -> Value {
    live.ordinal.set(live.ordinal.get() + 1);
    json!({
        "jobId": live.job,
        "input": skeleton,
        "exactIntakeText": w.intake,
        "inputManifestText": w.manifest,
        "skeletonControl": control_json(control),
        "source": {"incarnation": live.mark.incarnation, "sequence": live.mark.sequence},
        "request": live.ordinal.get()
    })
}

fn command_text(error: CommandError) -> String {
    match error {
        CommandError::Command(message) => message,
        other => format!("{other:?}"),
    }
}

/// The render by handle through its entry, on the job's own custody.
fn render_by_handle(live: &ByHandle, args: &Value) -> Result<Value, String> {
    let (mut decoded, mut lease) = admit_json(&live.registry, "render_calculation_report_by_handle", ArgsDecoding::Moved, args).unwrap();
    render_calculation_report_by_handle_in(&mut decoded, &live.registry, &mut lease, &live.custody).map_err(command_text)
}

/// The member counts by handle through its entry.
fn counts_by_handle(live: &ByHandle, args: &Value) -> Result<Value, String> {
    let (mut decoded, mut lease) = admit_json(&live.registry, "report_member_counts_by_handle", ArgsDecoding::Moved, args).unwrap();
    report_member_counts_by_handle_in(&mut decoded, &live.registry, &mut lease, &live.custody).map_err(command_text)
}

fn genuine_skeleton(w: &Witness, live: &ByHandle) -> Value {
    let source: Value = serde_json::from_str(&w.result).unwrap();
    skeleton_of(&bound(&w.input, w.section, &live.job), &source)
}

fn held_request(live: &ByHandle, sha256_hex: &str, context: &str, intent: bool) -> HeldRouteRequest {
    HeldRouteRequest { sha256_hex: sha256_hex.into(), export_context: context.into(), explicit_local_private_intent: intent, source: live.mark }
}

/// The held render's print view, through the held Print entry.
fn held_print(live: &ByHandle, sha256_hex: &str, context: &str, intent: bool) -> Result<Vec<u8>, String> {
    let pool = crate::rendered_report_routes::test_pool();
    let mut lease = pool.acquire_interactive(1).unwrap();
    crate::rendered_report_print::print_held_document_in(&live.custody, &held_request(live, sha256_hex, context, intent), &mut lease)
        .map(|document| document.print_html.clone())
        .map_err(|error| error.code)
}

/// The decisive comparison on one witness: the render by handle's held
/// document (what Save writes) and the print view the held Print entry
/// derives, against today's reply.
fn compare(w: &Witness) -> String {
    let (today, _) = today(w, None);
    let today = today.unwrap_or_else(|error| panic!("{}: today's render refuses: {error:?}", w.name));
    let live = held(w);
    let skeleton = genuine_skeleton(w, &live);
    let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    let reply = render_by_handle(&live, &by_handle_args(w, &live, &skeleton, &control)).unwrap_or_else(|error| panic!("{}: by handle refuses: {error}", w.name));
    let name = &w.name;
    let sha = reply["sha256_hex"].as_str().unwrap().to_string();
    let document = live.custody.held_document().expect("the render by handle holds its document");
    let print = held_print(&live, &sha, LOCAL_PRIVATE, true).unwrap_or_else(|code| panic!("{name}: the held print refuses {code}"));
    assert_eq!(sha, today["sha256_hex"].as_str().unwrap(), "{name}: sha256_hex");
    assert_eq!(document.html(), today["html"].as_str().unwrap(), "{name}: HTML bytes");
    assert_eq!(print, today["derived_print_html"].as_str().unwrap().as_bytes(), "{name}: print HTML");
    // Every member of today's reply but the two documents is the reply by handle's.
    for (key, value) in today.as_object().unwrap() {
        if key == "html" || key == "derived_print_html" {
            continue;
        }
        assert_eq!(&reply[key.as_str()], value, "{name}: {key}");
    }
    // The reply by handle carries no document.
    let text = serde_json::to_string(&reply).unwrap();
    assert!(reply.get("html").is_none() && reply.get("derived_print_html").is_none(), "{name}");
    assert!(!text.contains("<!DOCTYPE") && !text.contains("<html"), "{name}: the reply carries no document");
    assert_eq!(reply["byte_count"], json!(document.html().len()), "{name}");
    assert_eq!(reply["print_byte_count"], json!(print.len()), "{name}");
    assert_eq!(reply["routes"], json!({"save": true, "print": true, "view": true}), "{name}: a local-private render's routes are open");
    assert_eq!(reply["member_control"]["blocked"], json!(false), "{name}");
    format!(
        "{name}: sha256 {sha} equal; HTML {} bytes equal; print {} bytes equal; export_blocked {} and {} blocking reasons equal; {} rows placed",
        document.html().len(),
        print.len(),
        reply["export_blocked"],
        reply["blocking_reasons"].as_array().map_or(0, Vec::len),
        reply["holds"]["result_rows"]
    )
}

#[test]
fn every_exact_witness_renders_by_handle_as_today() {
    let lines: Vec<String> = exact_witnesses().iter().map(compare).collect();
    assert_eq!(lines.len(), 8);
    println!("{}", lines.join("\n"));
}

#[test]
fn the_pressure_free_timoshenko_case_renders_by_handle_as_today() {
    println!("{}", compare(&timoshenko_witness()));
}

#[test]
fn the_timoshenko_crossed_pair_is_refused_alike() {
    let case = crate::report_render_pf_timoshenko_tests::case("euler_bernoulli");
    let w = Witness {
        name: "pf_timoshenko crossed".into(),
        input: case.input.clone(),
        section: PF_TIMOSHENKO_SECTION,
        intake: case.intake.clone(),
        manifest: case.manifest.clone(),
        result: case.result.clone(),
        mode: "sparse_interactive".into(),
    };
    let today = today_refusal(&w, &w.input);
    let live = held(&w);
    let skeleton = genuine_skeleton(&w, &live);
    let refusal = by_handle_refusal(&live, &by_handle_args(&w, &live, &skeleton, &web_view_control(&skeleton, LOCAL_PRIVATE, true)));
    assert_eq!(refusal, today);
    assert!(refusal.contains(crate::exact_source_binding::RESULT_NOT_READABLE), "{refusal}");
}

#[test]
fn an_euler_bernoulli_input_is_refused_by_handle_by_name() {
    let model = crate::report_package_save::test_support::model();
    let input = crate::report_package_save::test_support::desktop_request(&model)["report"].clone();
    // Today's render renders it (no texts, no native binding).
    let registry = crate::command_ingress::test_support::registry(ScriptedHost::normal());
    let (mut decoded, mut lease) = admit_json(&registry, "render_calculation_report", ArgsDecoding::Moved, &json!({"input": input})).unwrap();
    let today = crate::render_calculation_report_args(&mut decoded, &registry, &mut lease).expect("today's render renders it");
    assert_eq!(today["export_blocked"], json!(false));
    // By handle it is refused before any custody query, naming the route.
    assert!(check_skeleton(&input).unwrap_err().starts_with(BY_HANDLE_ROUTE_NOT_ADMITTED));
}

/// The refusal message of a render by handle, or a panic.
fn by_handle_refusal(live: &ByHandle, args: &Value) -> String {
    match render_by_handle(live, args) {
        Ok(reply) => panic!("rendered (blocked {})", reply["export_blocked"]),
        Err(message) => message,
    }
}

fn today_refusal(w: &Witness, input: &Value) -> String {
    match today(w, Some(input)).0 {
        Ok(rendered) => panic!("today's render rendered (blocked {})", rendered["export_blocked"]),
        Err(error) => command_text(error),
    }
}

#[test]
fn the_same_faults_are_refused_alike() {
    let w = &exact_witnesses()[0];
    let source: Value = serde_json::from_str(&w.result).unwrap();
    let cases: Vec<(&str, Box<dyn Fn(&mut Value)>)> = vec![
        ("a retained identity at step 0", Box::new(|input: &mut Value| input["exact_route"]["semantic_contract_id"] = json!(PHYSICS_RETAINED_ID))),
        ("the public context on the exact route", Box::new(|input: &mut Value| input["report_context"]["export_context"] = json!(PUBLIC_REPORT))),
        ("an altered standing record", Box::new(|input: &mut Value| input["numerical_standing"]["standing_findings"] = json!([]))),
        ("an altered headline", Box::new(|input: &mut Value| input["exact_route"]["headlines"] = json!([]))),
        ("an altered limitation", Box::new(|input: &mut Value| input["report_sections"]["limitations"].as_array_mut().unwrap().pop().map(drop).unwrap_or(()))),
    ];
    for (what, change) in cases {
        let mut input = w.input.clone();
        change(&mut input);
        let today = today_refusal(w, &input);
        let live = held(w);
        let skeleton = skeleton_of(&bound(&input, w.section, &live.job), &source);
        let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
        let refusal = by_handle_refusal(&live, &by_handle_args(w, &live, &skeleton, &control));
        assert_eq!(refusal, today, "{what}");
        for code in [RENDER_ROUTE_NOT_ADMITTED, RENDER_EXACT_CONTEXT_NOT_LOCAL_PRIVATE, SECTIONS_MISMATCH] {
            if refusal.contains(code) {
                println!("{what}: both refuse {code}");
            }
        }
    }
}

#[test]
fn custody_released_and_another_model_are_refused_alike() {
    let w = &exact_witnesses()[0];
    // Custody released: the job's result disposed.
    let live = held(w);
    let skeleton = genuine_skeleton(w, &live);
    let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    live.registry.dispose_result(&live.job).unwrap();
    let refusal = by_handle_refusal(&live, &by_handle_args(w, &live, &skeleton, &control));
    assert!(refusal.contains(CUSTODY_RELEASED), "{refusal}");
    let (registry, _gate, job) = delivered_in_custody(ScriptedHost::normal(), w.intake.as_bytes(), Some(&w.mode), &w.result);
    registry.dispose_result(&job).unwrap();
    let args = json!({"input": bound(&w.input, w.section, &job), "exactResultText": w.result, "exactIntakeText": w.intake, "inputManifestText": w.manifest});
    let (mut decoded, mut lease) = admit_json(&registry, "render_calculation_report", ArgsDecoding::Moved, &args).unwrap();
    let today = command_text(crate::render_calculation_report_args(&mut decoded, &registry, &mut lease).unwrap_err());
    assert_eq!(refusal, today);
    // Another intake text than the job was sent.
    let live = held(w);
    let skeleton = genuine_skeleton(w, &live);
    let mut args = by_handle_args(w, &live, &skeleton, &control);
    args["exactIntakeText"] = json!(format!("{} ", w.intake));
    let refusal = by_handle_refusal(&live, &args);
    assert!(refusal.contains(SOURCE_NOT_DELIVERED) && refusal.contains("model"), "{refusal}");
}

#[test]
fn the_handle_must_be_a_held_result_named_by_the_admission() {
    let w = &exact_witnesses()[0];
    let live = held(w);
    let skeleton = genuine_skeleton(w, &live);
    let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    // Another handle than the admission's job.
    let mut args = by_handle_args(w, &live, &skeleton, &control);
    args["jobId"] = json!("solve-job-invented");
    assert!(by_handle_refusal(&live, &args).contains(BY_HANDLE_HANDLE_MISMATCH));
    // A result in the web view's custody (delivered and taken) is not held.
    let (registry, gate, job) = delivered_in_custody(ScriptedHost::normal(), w.intake.as_bytes(), Some(&w.mode), &w.result);
    let custody = RenderCustody::new();
    let mark = custody.activate();
    let delivered = ByHandle { registry, _gate: gate, job, custody, mark, ordinal: std::cell::Cell::new(0) };
    let skeleton = genuine_skeleton(w, &delivered);
    let refusal = by_handle_refusal(&delivered, &by_handle_args(w, &delivered, &skeleton, &control));
    assert!(refusal.contains(BY_HANDLE_RESULT_NOT_HELD), "{refusal}");
}

#[test]
fn a_skeleton_carrying_a_placed_member_is_refused() {
    let w = &exact_witnesses()[0];
    let live = held(w);
    let full = bound(&w.input, w.section, &live.job);
    let skeleton = genuine_skeleton(w, &live);
    let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    // The rows, or the references, sent by the web view: the host places them itself.
    for (pointer, value) in [("/result_rows", full["result_rows"].clone()), ("/calculation_report/result_export_refs", full["calculation_report"]["result_export_refs"].clone())] {
        let mut carrying = skeleton.clone();
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        carrying.pointer_mut(if parent.is_empty() { "" } else { parent }).unwrap()[key] = value;
        let refusal = by_handle_refusal(&live, &by_handle_args(w, &live, &carrying, &control));
        assert!(refusal.contains(open_pipe_stress_report_package::report_members::MEMBERS_NOT_PLACED), "{pointer}: {refusal}");
    }
}

#[test]
fn the_web_views_control_must_be_the_skeletons_here() {
    let w = &exact_witnesses()[0];
    let live = held(w);
    let skeleton = genuine_skeleton(w, &live);
    let genuine = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    let mut changed = genuine.clone();
    changed.decision_count += 1;
    let mut blocked = genuine.clone();
    blocked.blocked = true;
    let mut route = genuine.clone();
    route.route_id = "DREP-JSON-002".into();
    let public = web_view_control(&skeleton, PUBLIC_REPORT, false);
    let mut no_intent = genuine.clone();
    no_intent.explicit_local_private_intent = false;
    for (what, control) in [("a count", changed), ("a block", blocked), ("the route", route), ("the context", public), ("the intent", no_intent)] {
        let refusal = by_handle_refusal(&live, &by_handle_args(w, &live, &skeleton, &control));
        assert!(refusal.contains(BY_HANDLE_CONTROL_MISMATCH), "{what}: {refusal}");
    }
}

#[test]
fn a_placed_member_the_control_does_not_admit_withholds_the_render_naming_paths_only() {
    // An invented input whose placed rows hold a statement that blocks: the control of the
    // placed input refuses it, naming the path and the reason, never the value.
    let mut input = json!({
        "report_context": {"export_context": "local_private"},
        "result_rows": [{"row_id": "invented", "value_text": "1"}, {"row_id": "invented", "value_text": "invented-private-text", "secret_material_present": true}],
        "calculation_report": {"result_export_refs": []},
        "report_sections": {"diagnostics": []}
    });
    let request = RouteRequest { route_id: "DREP-IPC-003", export_context: ExportContext::LocalPrivate, explicit_local_private_intent: true, require_lossless_materialization: true };
    let (merged, _) = control_placed(&mut input, &request).unwrap();
    let refusal = check_admitted(&merged).unwrap_err();
    assert!(refusal.starts_with(BY_HANDLE_WITHHELD), "{refusal}");
    assert!(refusal.contains("result_rows[1]") && !refusal.contains("invented-private-text"), "{refusal}");
    // The members are back in place.
    assert_eq!(input["result_rows"].as_array().unwrap().len(), 2);
    // The walker over the whole input agrees that it is not admitted.
    let walked = control_route(Content::Value(&input), &request, Records::All, true).unwrap();
    assert!(!walked.admits_content_unchanged());
}

#[test]
fn the_facts_by_handle_are_the_members_of_todays_input() {
    for name in STANDING {
        let render = read_json(&format!("fixtures/reports/invented/report_standing_witnesses/{name}.render.json"));
        let package = read_json(&format!("fixtures/reports/invented/report_standing_witnesses/{name}.package.json"));
        let intake = render["exact_intake_text"].as_str().unwrap();
        let result = std::fs::read_to_string(project(render["raw_path"].as_str().unwrap())).unwrap();
        let (registry, _gate, job) = held_natively(ScriptedHost::normal(), intake.as_bytes(), Some("sparse_interactive"), &result);
        let args = json!({"jobId": job, "exactIntakeText": intake, "inputManifest": package["input_manifest"], "ruleCheckAggregate": null, "rulePackExclusions": []});
        let (mut decoded, mut lease) = admit_json(&registry, "report_facts_by_handle", ArgsDecoding::Moved, &args).unwrap();
        let facts = report_facts_by_handle_in(&mut decoded, &registry, &mut lease).unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let input = &render["input"];
        assert_eq!(facts["route"], json!("exact"), "{name}");
        assert_eq!(facts["unit_display_summary"], input["calculation_report"]["model_input_summary"]["unit_display_summary"], "{name}");
        assert_eq!(facts["result_coordinate_systems"], input["report_context"]["result_coordinate_systems"], "{name}");
        assert_eq!(facts["numerical_standing"], input["numerical_standing"], "{name}");
        // The admission is the input's, but for the custody's two facts: the live job and the
        // hash of the bytes it holds (the committed input names an invented job).
        let mut expected = input["exact_route"].clone();
        expected["admission"]["native_job_id"] = json!(job);
        expected["admission"]["received_bytes_sha256"] = json!(crate::rendered_report_routes::sha256_hex(result.as_bytes()));
        assert_eq!(facts["exact_route"], expected, "{name}");
        let exact_entries: Vec<&Value> = input["report_sections"]["limitations"].as_array().unwrap().iter().filter(|entry| entry["limitation_id"].as_str().unwrap().contains(":exact:")).collect();
        assert_eq!(facts["exact_limitations"].as_array().unwrap().iter().collect::<Vec<_>>(), exact_entries, "{name}");
    }
}

// --- Save HTML and Print of a held render (DEL-12-02; Agent 0's decision 2) ---

const HTML: &str = "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>Invented</title>\n</head>\n<body>\n<p>Invented report</p>\n</body>\n</html>\n";

/// A custody of its own holding one render, by handle (`Some(intent)`) or not.
fn custody_with(context: &str, held_intent: Option<bool>) -> (RenderCustody, crate::rendered_report_routes::SourceMark, String) {
    let custody = RenderCustody::new();
    let mark = custody.activate();
    let ticket = custody.begin_next(mark).unwrap();
    let sha = crate::rendered_report_routes::sha256_hex(HTML.as_bytes());
    let pool = crate::rendered_report_routes::test_pool();
    match held_intent {
        Some(intent) => {
            let held = HeldRender { export_context: Some(context), explicit_local_private_intent: intent, html: HTML, sha256_hex: &sha, export_blocked: false, content_withheld: false };
            crate::rendered_report_routes::complete_held_render(&custody, &pool, ticket, &held).unwrap();
            0
        }
        None => custody.complete_in(&pool, ticket, Some(context), HTML, &sha, false, false).unwrap(),
    };
    (custody, mark, sha)
}

fn code(result: Result<crate::rendered_report_routes::Admitted, crate::rendered_report_routes::RouteError>) -> String {
    match result {
        Ok(_) => "admitted".into(),
        Err(error) => error.code,
    }
}

#[test]
fn a_held_renders_routes_are_decided_on_the_held_bytes_under_its_own_context_and_intent() {
    // Local private with the selection: Save and Print are admitted.
    let (custody, mark, sha) = custody_with(LOCAL_PRIVATE, Some(true));
    assert_eq!(code(custody.admit_held(HeldRoute::Save, &sha, LOCAL_PRIVATE, true, mark)), "admitted");
    assert_eq!(code(custody.admit_held(HeldRoute::Print, &sha, LOCAL_PRIVATE, true, mark)), "admitted");
    // A request naming another context, or no intent, or another render.
    assert_eq!(code(custody.admit_held(HeldRoute::Save, &sha, PUBLIC_REPORT, false, mark)), CONTEXT_MISMATCH);
    assert_eq!(code(custody.admit_held(HeldRoute::Save, &sha, LOCAL_PRIVATE, false, mark)), EVIDENCE_REFUSED);
    assert_eq!(code(custody.admit_held(HeldRoute::Save, PLACEHOLDER, LOCAL_PRIVATE, true, mark)), UNBOUND);
    // Local private rendered without the selection: nothing leaves.
    let (custody, mark, sha) = custody_with(LOCAL_PRIVATE, Some(false));
    assert_eq!(code(custody.admit_held(HeldRoute::Save, &sha, LOCAL_PRIVATE, false, mark)), INTENT_REQUIRED);
    // Public: the HTML's control blocks the save, as the panel's does (one leaf, public
    // context); the print is gated by the render's own public gate, as before.
    let (custody, mark, sha) = custody_with(PUBLIC_REPORT, Some(false));
    assert_eq!(code(custody.admit_held(HeldRoute::Save, &sha, PUBLIC_REPORT, false, mark)), EVIDENCE_REFUSED);
    assert_eq!(code(custody.admit_held(HeldRoute::Print, &sha, PUBLIC_REPORT, false, mark)), "admitted");
    // A render whose document the web view holds takes the web view's evidence, not this.
    let (custody, mark, sha) = custody_with(LOCAL_PRIVATE, None);
    assert_eq!(code(custody.admit_held(HeldRoute::Save, &sha, LOCAL_PRIVATE, true, mark)), EVIDENCE_REFUSED);
    // A retired render is not current.
    let (custody, mark, sha) = custody_with(LOCAL_PRIVATE, Some(true));
    custody.retire_for_shutdown();
    assert_ne!(code(custody.admit_held(HeldRoute::Save, &sha, LOCAL_PRIVATE, true, mark)), "admitted");
}

#[test]
fn the_held_decision_is_the_panels_on_the_same_bytes() {
    // The panel's rule on the HTML it holds (`renderedReportRouteOpen` on
    // `controlRenderedReportHtml`): the control crate's held-document vectors hold the
    // one-leaf rule equal to the TypeScript's; here the choice of when it applies.
    for (context, intent, save, print) in [(LOCAL_PRIVATE, true, true, true), (LOCAL_PRIVATE, false, false, false), (PUBLIC_REPORT, false, false, true)] {
        assert_eq!(crate::rendered_report_routes::held_route_decision(HeldRoute::Save, context, intent, HTML.as_bytes()), save, "{context} {intent}");
        assert_eq!(crate::rendered_report_routes::held_route_decision(HeldRoute::Print, context, intent, HTML.as_bytes()), print, "{context} {intent}");
    }
    assert!(!crate::rendered_report_routes::held_route_decision(HeldRoute::Save, "shared_model", false, HTML.as_bytes()));
}

// --- Round one of PR 695: the readers' attacks as regressions ---

const PROVENANCE_MEMBERS: [&str; 8] = [
    "source_name", "source_location", "source_license", "contributor", "contributor_certification", "redistribution_status",
    "review_status", "privacy_classification",
];
const DISPOSITIONS: [(&str, &str); 3] = [("review_status", "quarantined"), ("review_status", "rejected"), ("redistribution_status", "protected_suspected")];

/// The provenance records a by-handle skeleton carries (as `object_form_tests` lists them for
/// the whole input, less those inside the members the host places).
const SKELETON_PATHS: [&str; 7] = [
    "/calculation_report/provenance",
    "/calculation_report/model_input_summary/provenance",
    "/calculation_report/load_case_summary/0/provenance",
    "/calculation_report/audit_manifest_refs/0/provenance",
    "/calculation_report/report_section_refs/0/provenance",
    "/report_sections/provenance_notes/0",
    "/report_sections/limitations/0/provenance",
];

fn positional_record(report: &mut Value, pointer: &str, member: &str, value: &str) -> bool {
    let Some(record) = report.pointer_mut(pointer) else { return false };
    record[member] = json!(value);
    *record = Value::Array(PROVENANCE_MEMBERS.iter().map(|name| record.get(*name).cloned().unwrap_or(Value::Null)).collect());
    true
}

/// B1 (both readers; Gemini's 1A and 1B): a provenance record in positional form, with each
/// disposition the save's screen blocks, at every depth a skeleton holds, is refused by the
/// render by handle as today's render refuses it, by the same message, before anything is
/// rendered; and so is a positional composition (Gemini's 1C).
#[test]
fn b1_a_positional_struct_in_the_skeleton_is_refused_as_today() {
    let w = &exact_witnesses()[0];
    let source: Value = serde_json::from_str(&w.result).unwrap();
    let mut compared = 0;
    for (member, value) in DISPOSITIONS {
        for pointer in SKELETON_PATHS {
            let mut input = w.input.clone();
            if !positional_record(&mut input, pointer, member, value) {
                continue;
            }
            let label = format!("{pointer} {member}={value}");
            let today = today_refusal(w, &input);
            assert!(today.starts_with(&format!("{RENDER_INPUT_POSITIONAL}: ")), "{label}: {today}");
            let live = held(w);
            let skeleton = skeleton_of(&bound(&input, w.section, &live.job), &source);
            let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
            let args = by_handle_args(w, &live, &skeleton, &control);
            assert_eq!(by_handle_refusal(&live, &args), today, "{label}");
            let args = by_handle_args(w, &live, &skeleton, &control);
            assert_eq!(counts_by_handle(&live, &args).unwrap_err(), today, "{label}: the counts too");
            assert!(!today.contains(value), "{label}");
            compared += 1;
        }
    }
    assert!(compared >= 3 * 5, "{compared}");
    // 1C: a composition in positional form.
    let mut input = w.input.clone();
    input["report_composition"] = json!(["1.0.0", [{"section_id": "input_geometry", "cases": "all", "view": {"kind": "all"}}]]);
    let today = today_refusal(w, &input);
    assert!(today.starts_with(&format!("{RENDER_INPUT_POSITIONAL}: ")), "{today}");
    let live = held(w);
    let skeleton = skeleton_of(&bound(&input, w.section, &live.job), &source);
    let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    assert_eq!(by_handle_refusal(&live, &by_handle_args(w, &live, &skeleton, &control)), today);
}

/// B1: placement writes only objects, and the per-entry check states it. A placed entry with a
/// struct in positional form, or one that is not an entry of its list, is found at its path;
/// every witness's completed input passes both the per-entry check and the whole-input check.
#[test]
fn b1_placement_writes_only_objects_and_the_check_finds_any_other() {
    let w = &exact_witnesses()[0];
    let live = held(w);
    let skeleton = genuine_skeleton(w, &live);
    let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    let args = by_handle_args(w, &live, &skeleton, &control);
    let (mut decoded, mut lease) = admit_json(&live.registry, "render_calculation_report_by_handle", ArgsDecoding::Moved, &args).unwrap();
    let placed = place_args(&mut decoded, &live.registry, &mut lease).unwrap();
    assert_eq!(check_placed_object_form(&placed.input), Ok(()));
    assert_eq!(open_pipe_stress_report_renderer::object_form::report_positional_struct_path(&placed.input), None, "the completed input, whole");
    let mut refs = placed.input["calculation_report"]["result_export_refs"].as_array().unwrap().clone();
    positional_record(&mut refs[1], "/provenance", "review_status", "quarantined");
    assert_eq!(
        open_pipe_stress_report_renderer::object_form::placed_entries_positional_path(open_pipe_stress_report_renderer::object_form::PlacedMember::ResultExportRefs, &refs).as_deref(),
        Some("calculation_report.result_export_refs[1].provenance")
    );
    let rows = vec![placed.input["result_rows"][0].clone(), json!(["not", "a", "row"])];
    assert_eq!(open_pipe_stress_report_renderer::object_form::placed_entries_positional_path(open_pipe_stress_report_renderer::object_form::PlacedMember::ResultRows, &rows).as_deref(), Some("result_rows[1]"));
    let mut input = placed.input.clone();
    input["report_sections"]["diagnostics"][0] = json!([1, 2, 3]);
    assert!(check_placed_object_form(&input).unwrap_err().starts_with(RENDER_INPUT_POSITIONAL));
}

/// B2 (both readers): a render by handle leaves only on the native evidence of its held
/// document, and a render whose document the web view holds only on the web view's evidence,
/// in both directions, through the Save and the Print entries themselves.
#[test]
fn b2_each_render_leaves_only_by_its_own_admission_through_the_save_and_print_entries() {
    use crate::rendered_report_routes::{save_held_in, save_in, RouteEvidence, RouteRequest as WebViewRequest, ROUTE_ID};
    let evidence = |context: &str, intent: bool| RouteEvidence { route_id: ROUTE_ID.into(), export_context: context.into(), explicit_local_private_intent: intent, blocked: false, blocking_count: 0 };
    let web_view = |sha: &str, mark: SourceMark| WebViewRequest {
        sha256_hex: sha.into(),
        export_context: LOCAL_PRIVATE.into(),
        explicit_local_private_intent: true,
        evidence: evidence(LOCAL_PRIVATE, true),
        source: mark,
    };
    let held_request = |sha: &str, mark: SourceMark| HeldRouteRequest { sha256_hex: sha.into(), export_context: LOCAL_PRIVATE.into(), explicit_local_private_intent: true, source: mark };
    let print = |custody: &RenderCustody, request: Result<WebViewRequest, HeldRouteRequest>| {
        let pool = crate::rendered_report_routes::test_pool();
        let mut lease = pool.acquire_interactive(1).unwrap();
        let printed = match request {
            Ok(request) => crate::rendered_report_print::print_document_in(custody, &request, &mut lease).map(drop),
            Err(request) => crate::rendered_report_print::print_held_document_in(custody, &request, &mut lease).map(drop),
        };
        printed.map_err(|error| error.code)
    };
    let cancelled = |_: &str| None;
    let no_write = |_: &std::path::Path, _: &[u8], _: crate::rendered_report_routes::PublicationGate<'_>| -> Result<_, _> { panic!("nothing is written here") };
    // A render by handle: the web view's evidence is refused at both entries, honest or not.
    let (custody, mark, sha) = custody_with(LOCAL_PRIVATE, Some(true));
    assert_eq!(save_in(&custody, web_view(&sha, mark), cancelled, no_write).unwrap_err().code, EVIDENCE_REFUSED);
    assert_eq!(print(&custody, Ok(web_view(&sha, mark))).unwrap_err(), EVIDENCE_REFUSED);
    assert_eq!(save_held_in(&custody, held_request(&sha, mark), cancelled, no_write).unwrap().outcome, "cancelled", "admitted, then cancelled at the chooser");
    assert_eq!(print(&custody, Err(held_request(&sha, mark))), Ok(()));
    // Gemini's 3A and 3B: a public held render's Save, and a local-private one without the
    // selection, are refused whatever evidence a request carries.
    let (custody, mark, sha) = custody_with(PUBLIC_REPORT, Some(false));
    let forged = WebViewRequest { export_context: PUBLIC_REPORT.into(), explicit_local_private_intent: false, evidence: evidence(PUBLIC_REPORT, false), ..web_view(&sha, mark) };
    assert_eq!(save_in(&custody, forged, cancelled, no_write).unwrap_err().code, EVIDENCE_REFUSED);
    let (custody, mark, sha) = custody_with(LOCAL_PRIVATE, Some(false));
    assert_eq!(save_in(&custody, web_view(&sha, mark), cancelled, no_write).unwrap_err().code, EVIDENCE_REFUSED);
    // A render whose document the web view holds: the held entries refuse it.
    let (custody, mark, sha) = custody_with(LOCAL_PRIVATE, None);
    assert_eq!(save_held_in(&custody, held_request(&sha, mark), cancelled, no_write).unwrap_err().code, EVIDENCE_REFUSED);
    assert_eq!(print(&custody, Err(held_request(&sha, mark))).unwrap_err(), EVIDENCE_REFUSED);
    assert_eq!(save_in(&custody, web_view(&sha, mark), cancelled, no_write).unwrap().outcome, "cancelled");
    assert_eq!(print(&custody, Ok(web_view(&sha, mark))), Ok(()));
}

/// B3 (Gemini's 2A): the render of a placed input refuses a user-released input itself, and an
/// input whose recorded context is not its control's, whatever reached it.
#[test]
fn b3_the_render_of_a_placed_input_refuses_a_user_release_and_another_context_itself() {
    let vectors = read_json("fixtures/reports/invented/user_release_derivation_vectors.json");
    let released = vectors["vectors"][0]["expected"]["report"].clone();
    assert_eq!(released["report_context"]["export_context"], json!("user_released_report"));
    let request = RouteRequest { route_id: "DREP-IPC-003", export_context: ExportContext::LocalPrivate, explicit_local_private_intent: true, require_lossless_materialization: true };
    let custody = RenderCustody::new();
    let mark = custody.activate();
    let pool = crate::rendered_report_routes::test_pool();
    let placed = Placed { input: released.clone(), skeleton: released.clone(), request, control: web_view_control(&released, LOCAL_PRIVATE, true) };
    let ticket = custody.begin_render(RenderRequest { source: mark, ordinal: 1 }).unwrap();
    let refused = render_placed(placed, &custody, &pool, ticket).unwrap_err();
    assert!(refused.starts_with(crate::RENDER_USER_RELEASE_PACKAGE_ONLY), "{refused}");
    assert!(!custody.has_record());
    // Another context than the control's.
    let w = &exact_witnesses()[0];
    let mut public = w.input.clone();
    public["report_context"]["export_context"] = json!(PUBLIC_REPORT);
    let placed = Placed { input: public.clone(), skeleton: public, request, control: web_view_control(&w.input, LOCAL_PRIVATE, true) };
    let ticket = custody.begin_render(RenderRequest { source: mark, ordinal: 2 }).unwrap();
    assert!(render_placed(placed, &custody, &pool, ticket).unwrap_err().starts_with(BY_HANDLE_CONTROL_MISMATCH));
    assert!(!custody.has_record());
}

/// B4 (Astra): two skeletons with the same totals and the classifications swapped between two
/// paths are told apart by the decisions digest; a control from one does not admit the other.
/// A digest or a rule revision that is not this host's is refused by name.
#[test]
fn b4_a_skeleton_decided_otherwise_at_any_path_is_refused_by_its_decisions_digest() {
    let public = json!({"value": 1, "privacy_classification": "public_metadata", "redistribution_status": "public_permissive"});
    let local = json!({"value": 2, "privacy_classification": "private_project_data", "redistribution_status": "private_only"});
    let (first, second) = (json!({"first": public, "second": local}), json!({"first": local, "second": public}));
    let request = RouteRequest { route_id: "DREP-IPC-003", export_context: ExportContext::LocalPrivate, explicit_local_private_intent: true, require_lossless_materialization: true };
    let theirs = web_view_control(&second, LOCAL_PRIVATE, true);
    let mut same_totals = web_view_control(&first, LOCAL_PRIVATE, true);
    same_totals.decisions_sha256 = theirs.decisions_sha256.clone();
    assert_eq!(same_totals, theirs, "the totals alone are the same");
    let placed = Placed { input: first.clone(), skeleton: first, request, control: theirs };
    assert!(check_skeleton_control(&placed).unwrap_err().starts_with(BY_HANDLE_DECISIONS_MISMATCH));
    // Through the entry: a digest or a revision the host does not reproduce.
    let w = &exact_witnesses()[0];
    let live = held(w);
    let skeleton = genuine_skeleton(w, &live);
    let genuine = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    let mut digest = genuine.clone();
    digest.decisions_sha256 = PLACEHOLDER.into();
    let mut revision = genuine.clone();
    revision.rule_revision = "swbpipe-export-control/route-rule/0".into();
    for (what, control) in [("digest", digest), ("revision", revision)] {
        let refusal = by_handle_refusal(&live, &by_handle_args(w, &live, &skeleton, &control));
        assert!(refusal.starts_with(BY_HANDLE_DECISIONS_MISMATCH), "{what}: {refusal}");
    }
}

/// Should fix (Gemini's 2C): a member that is not a list is refused and nothing is written back;
/// a member that is absent is not created.
#[test]
fn a_member_that_is_not_a_list_is_refused_not_written_back() {
    let request = RouteRequest { route_id: "DREP-IPC-003", export_context: ExportContext::LocalPrivate, explicit_local_private_intent: true, require_lossless_materialization: true };
    let mut input = json!({
        "report_context": {"export_context": "local_private"},
        "result_rows": {"secret_material_present": true, "value_text": "invented-sample"},
        "calculation_report": {"result_export_refs": []},
        "report_sections": {"diagnostics": []}
    });
    let before = input.clone();
    let refusal = control_placed(&mut input, &request).unwrap_err();
    assert!(refusal.starts_with(BY_HANDLE_WITHHELD) && refusal.contains("result_rows") && !refusal.contains("invented-sample"), "{refusal}");
    assert_eq!(input, before);
    let mut absent = json!({"report_context": {}, "calculation_report": {"result_export_refs": []}, "report_sections": {"diagnostics": []}});
    let before = absent.clone();
    assert!(control_placed(&mut absent, &request).is_err());
    assert_eq!(absent, before, "no member is created");
}

/// The member counts by handle through their entry: the genuine skeleton's counts, unblocked.
#[test]
fn the_member_counts_entry_counts_the_placed_members() {
    let w = &exact_witnesses()[0];
    let live = held(w);
    let skeleton = genuine_skeleton(w, &live);
    let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    let counts = counts_by_handle(&live, &by_handle_args(w, &live, &skeleton, &control)).unwrap();
    assert_eq!(counts["blocked"], json!(false));
    let members: Vec<&str> = counts["members"].as_array().unwrap().iter().map(|member| member["member"].as_str().unwrap()).collect();
    assert_eq!(members, MEMBERS);
    let rows = w.input["result_rows"].as_array().unwrap().len() as u64;
    assert_eq!(counts["members"][0]["entries"], json!(rows));
    assert!(!counts.to_string().contains("<html"));
}

/// The source ticket (DEL-08-01 REQ-022): both by-handle commands take the source and the
/// request and check them natively as the render command does. A registered source change
/// retires a render by handle with its Save and its Print; a render or a count prepared for an
/// older source is refused, and so is a render whose ordinal a later one has passed.
#[test]
fn a_registered_source_change_retires_a_render_by_handle_and_its_routes() {
    use crate::rendered_report_routes::{save_held_in, SOURCE_RETIRED};
    let w = &exact_witnesses()[0];
    let live = held(w);
    let skeleton = genuine_skeleton(w, &live);
    let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    let reply = render_by_handle(&live, &by_handle_args(w, &live, &skeleton, &control)).unwrap();
    let sha = reply["sha256_hex"].as_str().unwrap().to_string();
    assert!(live.custody.admit_held(HeldRoute::Save, &sha, LOCAL_PRIVATE, true, live.mark).is_ok());
    // The workspace registers a change: the render, its Save and its Print are retired.
    let next = SourceMark { incarnation: live.mark.incarnation, sequence: live.mark.sequence + 1 };
    let (_, retired) = live.custody.advance(next).unwrap();
    assert!(retired, "the render by handle is retired");
    assert!(!live.custody.has_record());
    let cancelled = |_: &str| None;
    let no_write = |_: &std::path::Path, _: &[u8], _: crate::rendered_report_routes::PublicationGate<'_>| -> Result<_, _> { panic!("nothing is written") };
    assert_eq!(save_held_in(&live.custody, held_request(&live, &sha, LOCAL_PRIVATE, true), cancelled, no_write).unwrap_err().code, SOURCE_RETIRED);
    assert_eq!(held_print(&live, &sha, LOCAL_PRIVATE, true).unwrap_err(), SOURCE_RETIRED);
    // A render or a count prepared for the old source is refused at entry.
    let stale = by_handle_args(w, &live, &skeleton, &control);
    assert!(by_handle_refusal(&live, &stale).starts_with(SOURCE_RETIRED));
    assert!(counts_by_handle(&live, &stale).unwrap_err().starts_with(SOURCE_RETIRED));
    // An ordinal at or below one already entered is refused as superseded.
    let mut current = by_handle_args(w, &live, &skeleton, &control);
    current["source"] = json!({"incarnation": next.incarnation, "sequence": next.sequence});
    current["request"] = json!(1);
    assert!(by_handle_refusal(&live, &current).starts_with(crate::rendered_report_routes::RENDER_SUPERSEDED));
    // A count on the registered source is answered (it checks its source at entry and again
    // before it answers).
    let mut later = by_handle_args(w, &live, &skeleton, &control);
    later["source"] = json!({"incarnation": next.incarnation, "sequence": next.sequence});
    assert!(counts_by_handle(&live, &later).is_ok());
    // And the render on the current source renders again.
    let reply = render_by_handle(&live, &later).unwrap();
    assert_eq!(reply["sha256_hex"], json!(sha));
}

/// A stated difference (round one of PR 695): a skeleton that does not decode as a renderer input
/// once its rows and references are present is refused by its decode error before the binding,
/// where today's render, holding the whole input, runs the binding first and decodes last. Both
/// refuse; the render by handle refuses earlier, with the renderer's value-free decode message.
#[test]
fn an_undecodable_skeleton_is_refused_before_the_binding() {
    let w = &exact_witnesses()[0];
    let mut input = w.input.clone();
    input["numerical_standing"]["invented_member"] = json!("invented");
    let today = today_refusal(w, &input);
    assert!(today.starts_with(crate::exact_source_binding::SECTIONS_MISMATCH), "{today}");
    let source: Value = serde_json::from_str(&w.result).unwrap();
    let live = held(w);
    let skeleton = skeleton_of(&bound(&input, w.section, &live.job), &source);
    let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    let refusal = by_handle_refusal(&live, &by_handle_args(w, &live, &skeleton, &control));
    assert!(refusal.starts_with("RENDER-INPUT-INVALID") && refusal.contains("numerical_standing") && !refusal.contains("invented"), "{refusal}");
}

/// Agent 0's ruling 4 on PR 695: the peak of the render of a placed input on the larger standing
/// witness (4,453 rows), by the test allocator's per-thread accounting
/// (`ingress::counting::measure`: the peak of the live requested bytes of the allocations made
/// inside the render, deterministic, from zero at its start; the placed input, made before, is
/// not counted). Printed for the description; the reply holds no document.
#[test]
fn the_render_of_a_placed_input_peak_on_the_larger_standing_witness() {
    let w = exact_witnesses().into_iter().find(|w| w.name == "pressure_3_coupled_friction_sensitive").unwrap();
    let live = held(&w);
    let skeleton = genuine_skeleton(&w, &live);
    let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    let args = by_handle_args(&w, &live, &skeleton, &control);
    let (mut decoded, mut lease) = admit_json(&live.registry, "render_calculation_report_by_handle", ArgsDecoding::Moved, &args).unwrap();
    let ticket = live.custody.begin_render(RenderRequest { source: live.mark, ordinal: args["request"].as_u64().unwrap() }).unwrap();
    let placed = place_args(&mut decoded, &live.registry, &mut lease).unwrap();
    let pool = crate::rendered_report_routes::test_pool();
    let (reply, measured) = crate::ingress::counting::measure(|| render_placed(placed, &live.custody, &pool, ticket));
    let reply = reply.unwrap();
    let html = reply["byte_count"].as_u64().unwrap();
    println!("render_placed peak on {}: peak_requested {} bytes, peak_priced {} bytes; HTML {html} bytes, print {} bytes", w.name, measured.peak_requested, measured.peak_priced, reply["print_byte_count"]);
    assert!(reply.get("html").is_none());
    // The reply's own step, in its round-one form (the whole outcome serialized, its HTML copied,
    // then removed) and in its round-two form (the HTML taken out first), on this witness's
    // outcome. A test in this crate does not name the renderer (the reach scan's
    // `SHELL_TEST_CALLERS`): the outcome is today's reply, which the decisive comparison holds
    // equal to the render by handle's, read back member by member.
    let (today, _) = today(&w, None);
    let mut outcome = outcome_of(&today.unwrap());
    assert_eq!(outcome.html.len() as u64, html);
    let (_, round_one) = crate::ingress::counting::measure(|| {
        let mut reply = serde_json::to_value(&outcome).unwrap();
        reply.as_object_mut().unwrap().remove("html");
        reply
    });
    // Round two takes the HTML out before it serializes, and frees it; what the serialization
    // then allocates is measured from zero after that, so the figure does not depend on how much
    // the freed buffer happened to hold beyond the HTML (its capacity).
    let taken = std::mem::take(&mut outcome.html);
    drop(taken);
    let (_, round_two) = crate::ingress::counting::measure(|| serde_json::to_value(&outcome).unwrap());
    println!("reply step peak: round one {} bytes, round two {} bytes", round_one.peak_requested, round_two.peak_requested);
    // The HTML is the difference: copied into the reply and then removed in round one, never
    // copied in round two.
    assert!(round_two.peak_requested + html <= round_one.peak_requested);
}

/// The render outcome today's reply serializes (today's reply is the outcome's members and the
/// derived print view), read back member by member.
fn outcome_of(today: &Value) -> open_pipe_stress_report_renderer::RenderOutcome {
    let text = |value: &Value| value.as_str().unwrap().to_string();
    let texts = |value: &Value| value.as_array().unwrap().iter().map(text).collect::<Vec<_>>();
    let diagnostics = |value: &Value| {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|d| open_pipe_stress_report_renderer::OutcomeDiagnostic { code: text(&d["code"]), severity: text(&d["severity"]), message: text(&d["message"]) })
            .collect::<Vec<_>>()
    };
    let findings = |value: &Value| {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|f| open_pipe_stress_report_renderer::OutcomeFinding {
                finding_id: text(&f["finding_id"]),
                code: text(&f["code"]),
                severity: text(&f["severity"]),
                path: text(&f["path"]),
                line: f["line"].as_u64().unwrap() as usize,
                column: f["column"].as_u64().unwrap() as usize,
                excerpt: text(&f["excerpt"]),
                message: text(&f["message"]),
                blocking: f["blocking"].as_bool().unwrap(),
            })
            .collect::<Vec<_>>()
    };
    let outcome = open_pipe_stress_report_renderer::RenderOutcome {
        html: text(&today["html"]),
        sha256_hex: text(&today["sha256_hex"]),
        export_blocked: today["export_blocked"].as_bool().unwrap(),
        blocking_reasons: texts(&today["blocking_reasons"]),
        report_validation_diagnostics: diagnostics(&today["report_validation_diagnostics"]),
        section_validation_diagnostics: diagnostics(&today["section_validation_diagnostics"]),
        pre_render_findings: findings(&today["pre_render_findings"]),
        post_render_findings: findings(&today["post_render_findings"]),
        content_withheld: today.get("content_withheld").and_then(Value::as_bool).unwrap_or(false),
    };
    // Read back whole: the outcome serializes to today's reply without its print view.
    let mut members = today.clone();
    members.as_object_mut().unwrap().remove("derived_print_html");
    assert_eq!(serde_json::to_value(&outcome).unwrap(), members);
    outcome
}

/// Round two of PR 695 (both readers): the per-entry check names an entry in positional form,
/// and a struct in positional form inside an entry, by the path the whole-input check gives.
#[test]
fn the_placed_entry_check_names_the_path_the_whole_input_check_names() {
    use open_pipe_stress_report_renderer::object_form::{placed_entries_positional_path, report_positional_struct_path, PlacedMember};
    let w = timoshenko_witness();
    let live = held(&w);
    let skeleton = genuine_skeleton(&w, &live);
    let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    let args = by_handle_args(&w, &live, &skeleton, &control);
    let (mut decoded, mut lease) = admit_json(&live.registry, "render_calculation_report_by_handle", ArgsDecoding::Moved, &args).unwrap();
    let placed = place_args(&mut decoded, &live.registry, &mut lease).unwrap();
    // A whole row in positional form: the row's fields in order, as an array.
    let mut whole = placed.input.clone();
    let row = whole["result_rows"][0].as_object().unwrap().values().cloned().collect::<Vec<_>>();
    whole["result_rows"][0] = Value::Array(row);
    let by_entry = placed_entries_positional_path(PlacedMember::ResultRows, whole["result_rows"].as_array().unwrap());
    assert_eq!(by_entry.as_deref(), Some("result_rows[0]"));
    if let Some(by_whole) = report_positional_struct_path(&whole) {
        assert_eq!(by_entry, Some(by_whole), "the whole-input check, where the row decodes positionally");
    }
    // A provenance record in positional form inside a placed reference.
    let mut nested = placed.input.clone();
    positional_record(&mut nested, "/calculation_report/result_export_refs/1/provenance", "review_status", "quarantined");
    let by_entry = placed_entries_positional_path(PlacedMember::ResultExportRefs, nested["calculation_report"]["result_export_refs"].as_array().unwrap());
    assert_eq!(by_entry.as_deref(), Some("calculation_report.result_export_refs[1].provenance"));
    assert_eq!(by_entry, report_positional_struct_path(&nested));
}

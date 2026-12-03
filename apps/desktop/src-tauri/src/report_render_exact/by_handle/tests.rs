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
use crate::rendered_report_routes::{HeldRoute, RenderCustody, CONTEXT_MISMATCH, EVIDENCE_REFUSED, INTENT_REQUIRED, LOCAL_PRIVATE, PUBLIC_REPORT, UNBOUND};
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
    let controlled = control_route(Content::Value(skeleton), &request, Records::Blocking(0), false).unwrap();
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

/// The render by handle of `w` over a job holding the same bytes natively:
/// `adjust` changes the skeleton (bound to the job) before it is sent.
struct ByHandle {
    registry: SolveJobRegistry,
    _gate: Arc<crate::solve_worker::test_support::Gate>,
    job: String,
}

fn held(w: &Witness) -> ByHandle {
    let (registry, gate, job) = held_natively(ScriptedHost::normal(), w.intake.as_bytes(), Some(&w.mode), &w.result);
    ByHandle { registry, _gate: gate, job }
}

fn by_handle_args(w: &Witness, live: &ByHandle, skeleton: &Value, control: &SkeletonControl) -> Value {
    json!({
        "jobId": live.job,
        "input": skeleton,
        "exactIntakeText": w.intake,
        "inputManifestText": w.manifest,
        "skeletonControl": {
            "route_id": control.route_id, "export_context": control.export_context,
            "explicit_local_private_intent": control.explicit_local_private_intent, "blocked": control.blocked,
            "decision_count": control.decision_count, "finding_count": control.finding_count, "redacted_count": control.redacted_count,
            "omitted_count": control.omitted_count, "warning_count": control.warning_count, "blocking_count": control.blocking_count
        }
    })
}

fn render_by_handle(live: &ByHandle, args: &Value) -> Result<Rendered, String> {
    let (mut decoded, mut lease) = admit_json(&live.registry, "render_calculation_report_by_handle", ArgsDecoding::Moved, args).unwrap();
    let placed = place_args(&mut decoded, &live.registry, &mut lease).map_err(|error| format!("{error:?}"))?;
    render_placed(placed)
}

fn genuine_skeleton(w: &Witness, live: &ByHandle) -> Value {
    let source: Value = serde_json::from_str(&w.result).unwrap();
    skeleton_of(&bound(&w.input, w.section, &live.job), &source)
}

/// The decisive comparison on one witness.
fn compare(w: &Witness) -> String {
    let (today, _) = today(w, None);
    let today = today.unwrap_or_else(|error| panic!("{}: today's render refuses: {error:?}", w.name));
    let live = held(w);
    let skeleton = genuine_skeleton(w, &live);
    let control = web_view_control(&skeleton, LOCAL_PRIVATE, true);
    let rendered = render_by_handle(&live, &by_handle_args(w, &live, &skeleton, &control)).unwrap_or_else(|error| panic!("{}: by handle refuses: {error}", w.name));
    let name = &w.name;
    assert_eq!(rendered.outcome.sha256_hex, today["sha256_hex"].as_str().unwrap(), "{name}: sha256_hex");
    assert_eq!(rendered.outcome.html, today["html"].as_str().unwrap(), "{name}: HTML bytes");
    assert_eq!(rendered.derived_print_html, today["derived_print_html"].as_str().unwrap(), "{name}: print HTML");
    assert_eq!(rendered.reply["sha256_hex"], today["sha256_hex"], "{name}");
    // Every member of today's reply but the two documents is the reply by handle's.
    for (key, value) in today.as_object().unwrap() {
        if key == "html" || key == "derived_print_html" {
            continue;
        }
        assert_eq!(&rendered.reply[key.as_str()], value, "{name}: {key}");
    }
    // The reply by handle carries no document.
    let reply = serde_json::to_string(&rendered.reply).unwrap();
    assert!(rendered.reply.get("html").is_none() && rendered.reply.get("derived_print_html").is_none(), "{name}");
    assert!(!reply.contains("<!DOCTYPE") && !reply.contains("<html"), "{name}: the reply carries no document");
    assert_eq!(rendered.reply["byte_count"], json!(rendered.outcome.html.len()), "{name}");
    assert_eq!(rendered.reply["routes"], json!({"save": true, "print": true, "view": true}), "{name}: a local-private render's routes are open");
    assert_eq!(rendered.reply["member_control"]["blocked"], json!(false), "{name}");
    format!(
        "{name}: sha256 {} equal; HTML {} bytes equal; print {} bytes equal; export_blocked {} and {} blocking reasons equal; {} rows placed",
        rendered.outcome.sha256_hex,
        rendered.outcome.html.len(),
        rendered.derived_print_html.len(),
        rendered.outcome.export_blocked,
        rendered.outcome.blocking_reasons.len(),
        rendered.reply["holds"]["result_rows"]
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
        Ok(rendered) => panic!("rendered (blocked {})", rendered.outcome.export_blocked),
        Err(message) => message,
    }
}

fn today_refusal(w: &Witness, input: &Value) -> String {
    match today(w, Some(input)).0 {
        Ok(rendered) => panic!("today's render rendered (blocked {})", rendered["export_blocked"]),
        Err(error) => format!("{error:?}"),
    }
}

#[test]
fn the_same_faults_are_refused_alike() {
    let w = &exact_witnesses()[0];
    let source: Value = serde_json::from_str(&w.result).unwrap();
    let cases: Vec<(&str, Box<dyn Fn(&mut Value)>)> = vec![
        ("a retained identity at step 0", Box::new(|input: &mut Value| input["exact_route"]["semantic_contract_id"] = json!(PHYSICS_RETAINED_ID))),
        ("the public context on the exact route", Box::new(|input: &mut Value| input["report_context"]["export_context"] = json!(PUBLIC_REPORT))),
        ("an altered standing record", Box::new(|input: &mut Value| input["numerical_standing"]["state"] = json!("invented"))),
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
    let today = format!("{:?}", crate::render_calculation_report_args(&mut decoded, &registry, &mut lease).unwrap_err());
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
    let delivered = ByHandle { registry, _gate: gate, job };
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
        Some(intent) => custody.complete_held_in(&pool, ticket, Some(context), intent, HTML, &sha, false, false).unwrap(),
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

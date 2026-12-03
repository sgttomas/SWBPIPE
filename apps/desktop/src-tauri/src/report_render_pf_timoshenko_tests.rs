//! The native render's binding of the pressure-free Timoshenko report
//! projection (DEL-05-03 Design `pf-timoshenko.md` §4, "Source binding on PF"):
//! an input with the top-level `pf_timoshenko` section takes the exact route's
//! custody steps on its admission, then the re-derivation of its Diagnostics and
//! its limitation 0 entry from the delivered result. Removing or altering the
//! limitation, or the arc diagnostic's text or references, while keeping the
//! result (its texts resubmitted), is refused; Euler–Bernoulli inputs render as
//! before.
//!
//! Most cases use a TRANSFORMED STAND-IN: the committed DEL-10-05 witness source
//! with the identity, the profile and limitation 0 swapped, plus a hand-built arc
//! diagnostic; its model selects `timoshenko_annulus_energy_v1`. The last renders
//! the product's own result with a realized arc. Every id is invented.

use crate::command_ingress::test_support::admit_json;
use crate::command_ingress::{ArgsDecoding, CommandError};
use crate::exact_source_binding::{RESULT_NOT_READABLE, SECTIONS_MISMATCH};
use crate::memory_pool::test_host::ScriptedHost;
use crate::report_package_save::test_support::{desktop_request_from, input_manifest, model, witness_source};
use crate::report_render_exact::PF_TIMOSHENKO_SECTION;
use crate::solve_jobs::test_support::delivered_in_custody;
use crate::solve_jobs::SolveJobRegistry;
use open_pipe_stress_operation_applier::{canonical_json, sha256_hex};
use open_pipe_stress_report_package::bindings::expected_report_diagnostics;
use open_pipe_stress_report_package::pf_timoshenko::REALIZED_ARCS_DIAGNOSTIC;
use open_pipe_stress_result_export::derivative::digest;
use open_pipe_stress_result_export::semantic_contract::{
    preview_physics_timoshenko_contract, PREVIEW_PHYSICS_TIMOSHENKO_ID, PREVIEW_PHYSICS_TIMOSHENKO_PROFILE,
};
use serde_json::{json, Value};
use std::sync::Arc;

const ARC_MESSAGE: &str = "1 straight member with shear deformation, 1 realized arc without: pipe:fixture-span";
const MODE: &str = "sparse_interactive";

pub(crate) struct Case {
    pub(crate) registry: SolveJobRegistry,
    _gate: Arc<crate::solve_worker::test_support::Gate>,
    pub(crate) input: Value,
    pub(crate) result: String,
    pub(crate) intake: String,
    pub(crate) manifest: String,
}

fn timoshenko_source() -> Value {
    let mut source = witness_source();
    source["producer"]["semantic_contract_id"] = json!(PREVIEW_PHYSICS_TIMOSHENKO_ID);
    source["formulation_basis"]["profile_id"] = json!(PREVIEW_PHYSICS_TIMOSHENKO_PROFILE);
    source["formulation_basis"]["limitations"] = preview_physics_timoshenko_contract()["supported_profile_limitations"].clone();
    // The producer's own diagnostic source, from the witness's product diagnostics (a path
    // literal here would read as a desktop reference to the whole product crate).
    let producer = source["diagnostics"][0]["source"].clone();
    source["diagnostics"].as_array_mut().unwrap().push(json!({
        "id": "diagnostic:preview-physics:pf-timoshenko:realized-arcs", "code": REALIZED_ARCS_DIAGNOSTIC,
        "severity": "info", "message": ARC_MESSAGE, "source": producer, "affected_refs": ["pipe:fixture-span"]}));
    source
}

/// A coherent Timoshenko render input over a live custody job: the desktop
/// request's report with the technical-preview and limitation 0 entries, the
/// source's diagnostics and the `pf_timoshenko` section.
pub(crate) fn case(shear_model: &str) -> Case {
    let mut model = model();
    model["model_settings"] = json!({"shear_model": shear_model});
    case_of(model, timoshenko_source())
}

/// The coherent render input over `source`, delivered from `model`.
fn case_of(model: Value, source: Value) -> Case {
    let manifest = input_manifest(&model, json!([]));
    let request = desktop_request_from(&model, &manifest, &source);
    let result = serde_json::to_string(&source).unwrap();
    let intake = canonical_json(&model);
    let (registry, gate, job) = delivered_in_custody(ScriptedHost::normal(), intake.as_bytes(), Some(MODE), &result);
    let run = source["run_id"].as_str().unwrap().to_string();
    let document = &request["result_documents"][0]["result_envelope"];
    let mut input = request["report"].clone();
    let sections = &mut input["report_sections"];
    let provenance = sections["provenance_notes"][0].clone();
    let mut technical = sections["limitations"][0].clone();
    technical["limitation_id"] = json!(format!("limitation:{run}:technical-preview"));
    sections["limitations"] = json!([technical.clone(), {
        "limitation_id": format!("limitation:{run}:pf-timoshenko:1"),
        "source": {"ref_type": "semantic_contract", "ref_id": PREVIEW_PHYSICS_TIMOSHENKO_ID},
        "affected_scope": {"ref_type": "analysis_run", "ref_id": run},
        "statement": source["formulation_basis"]["limitations"][0],
        "effect": technical["effect"], "provenance": technical["provenance"]}]);
    sections["diagnostics"] = Value::Array(
        expected_report_diagnostics(&source).unwrap().into_iter().map(|mut entry| { entry["provenance"] = provenance.clone(); entry }).collect());
    let manifest_text = canonical_json(&manifest);
    input[PF_TIMOSHENKO_SECTION] = json!({
        "semantic_contract_id": PREVIEW_PHYSICS_TIMOSHENKO_ID,
        "admission": {
            "semantic_contract_id": PREVIEW_PHYSICS_TIMOSHENKO_ID,
            "run_ref": run,
            "result_envelope_id": document["envelope_id"],
            "received_result_sha256": digest(&source).unwrap(),
            "model_sha256": digest(&model).unwrap(),
            "input_manifest_ref": document["reproducibility"]["audit_manifest_ref"]["ref_id"],
            "input_manifest_sha256": sha256_hex(&manifest_text),
            "derivative_sha256": document["reproducibility"]["derivative_hash"]["value"],
            "native_job_id": job,
            "received_bytes_sha256": sha256_hex(&result),
        }});
    // DEL-08-01 REQ-024: the standing record the desktop's builder carries, as the reader
    // derives it from this source and model (the native host re-derives it).
    let invocation = json!({"request": {"model": model.clone(), "materials": []}, "solver_mode": MODE});
    let standing = open_pipe_stress_result_export::reader_verdict::standing(&source, Some(&model), Some(&invocation));
    if let Ok(record) = open_pipe_stress_report_standing::report_standing::historical_standing_record(&source, &model, &standing) {
        input["numerical_standing"] = record;
    }
    Case { registry, _gate: gate, input, result, intake, manifest: manifest_text }
}

fn render(case: &Case, input: &Value, texts: bool) -> Result<Value, CommandError> {
    let mut args = json!({"input": input});
    if texts {
        args["exactResultText"] = json!(case.result);
        args["exactIntakeText"] = json!(case.intake);
        args["inputManifestText"] = json!(case.manifest);
    }
    let (mut decoded, mut lease) = admit_json(&case.registry, "render_calculation_report", ArgsDecoding::Moved, &args).unwrap();
    crate::render_calculation_report_args(&mut decoded, &case.registry, &mut lease)
}

#[track_caller]
fn refused(case: &Case, input: &Value, texts: bool, code: &str, what: &str) {
    match render(case, input, texts) {
        Ok(rendered) => panic!("{what}: rendered (blocked: {})", rendered["export_blocked"]),
        Err(CommandError::Command(message)) => assert!(message.starts_with(code), "{what}: expected {code}, got {message}"),
        Err(other) => panic!("{what}: {other:?}"),
    }
}

fn arc_index(input: &Value) -> usize {
    input["report_sections"]["diagnostics"].as_array().unwrap().iter().position(|d| d["code"] == REALIZED_ARCS_DIAGNOSTIC).unwrap()
}

#[test]
fn a_coherent_timoshenko_input_binds_and_renders_its_projection() {
    let case = case("timoshenko_annulus_energy_v1");
    let rendered = render(&case, &case.input, true).unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(rendered["export_blocked"], json!(false), "{}", rendered["blocking_reasons"]);
    let html = rendered["html"].as_str().unwrap();
    let limitation = open_pipe_stress_report_renderer::escape_html(preview_physics_timoshenko_contract()["supported_profile_limitations"][0].as_str().unwrap());
    assert!(html.contains(&limitation), "the identity's limitation 0 is rendered");
    assert!(html.contains(&open_pipe_stress_report_renderer::escape_html(ARC_MESSAGE)) && html.contains(REALIZED_ARCS_DIAGNOSTIC));
}

/// DEL-08-01 REQ-024: the pressure-free Timoshenko render re-derives the standing record from the
/// bound result and requires equality, as the exact render does: an altered, absent or null record
/// is refused by name, and the coherent one renders (above).
#[test]
fn an_altered_or_absent_standing_record_is_refused_on_the_timoshenko_render() {
    let case = case("timoshenko_annulus_energy_v1");
    assert!(case.input["numerical_standing"].is_object(), "the coherent input carries the derived record");
    let mut altered = case.input.clone();
    let health = altered["numerical_standing"]["cases"][0]["health"].as_str().unwrap().to_string();
    altered["numerical_standing"]["cases"][0]["health"] = json!(if health == "checks_passed" { "sensitive" } else { "checks_passed" });
    refused(&case, &altered, true, SECTIONS_MISMATCH, "standing record altered");
    let mut absent = case.input.clone();
    absent.as_object_mut().unwrap().remove("numerical_standing");
    refused(&case, &absent, true, SECTIONS_MISMATCH, "standing record absent");
    let mut null = case.input.clone();
    null["numerical_standing"] = Value::Null;
    refused(&case, &null, true, SECTIONS_MISMATCH, "standing record null");
}

#[test]
fn removing_or_altering_the_limitation_keeping_the_result_is_refused() {
    let case = case("timoshenko_annulus_energy_v1");
    let mut removed = case.input.clone();
    removed["report_sections"]["limitations"].as_array_mut().unwrap().pop();
    refused(&case, &removed, true, SECTIONS_MISMATCH, "limitation removed");
    let mut altered = case.input.clone();
    altered["report_sections"]["limitations"][1]["statement"] = json!("Small-displacement, linear-elastic Euler-Bernoulli frame preview; numerical integrity does not establish physical correctness.");
    refused(&case, &altered, true, SECTIONS_MISMATCH, "limitation altered");
    // The section removed with the texts kept, or the entry kept without the section.
    let mut unsectioned = case.input.clone();
    unsectioned.as_object_mut().unwrap().remove(PF_TIMOSHENKO_SECTION);
    refused(&case, &unsectioned, true, SECTIONS_MISMATCH, "section removed, texts kept");
    refused(&case, &unsectioned, false, SECTIONS_MISMATCH, "entry without the section");
    // Both sections.
    let mut both = case.input.clone();
    both["exact_route"] = json!({"semantic_contract_id": PREVIEW_PHYSICS_TIMOSHENKO_ID});
    refused(&case, &both, true, "REPORT-RENDER-ROUTE-NOT-ADMITTED", "with an exact_route");
    // Without the texts the section's binding refuses.
    refused(&case, &case.input, false, "REPORT-EXACT-SOURCE-NOT-DELIVERED", "texts absent");
}

#[test]
fn removing_or_altering_the_arc_diagnostic_keeping_the_result_is_refused() {
    let case = case("timoshenko_annulus_energy_v1");
    let index = arc_index(&case.input);
    let mut removed = case.input.clone();
    removed["report_sections"]["diagnostics"].as_array_mut().unwrap().remove(index);
    refused(&case, &removed, true, SECTIONS_MISMATCH, "diagnostic removed");
    let mut text = case.input.clone();
    text["report_sections"]["diagnostics"][index]["message"] = json!("no realized arcs");
    refused(&case, &text, true, SECTIONS_MISMATCH, "diagnostic text altered");
    let mut refs = case.input.clone();
    refs["report_sections"]["diagnostics"][index]["affected_object"]["ref_id"] = json!("pipe:other");
    refused(&case, &refs, true, SECTIONS_MISMATCH, "diagnostic references altered");
}

/// DEL-08-01 REQ-017: a crossed pair is a reader refusal (the model's shear model does
/// not select the result's identity), so the result is unreadable and refuses by name.
#[test]
fn a_crossed_model_is_not_readable_at_the_native_binding() {
    // The same Timoshenko result delivered from a model that does not select Timoshenko.
    let case = case("euler_bernoulli");
    refused(&case, &case.input, true, RESULT_NOT_READABLE, "crossed pair");
}

/// The product's own Timoshenko result with a realized arc (the frozen
/// `PFT-ARC-TIP-TIMOSHENKO` request, sparse; `pf_timoshenko_envelopes.rs` keeps it
/// current), delivered from its request's model: the native render binds its
/// limitation 0 and the product's arc disclosure, text and references.
const PRODUCT_ARC: &str = include_str!("../../../../fixtures/results/preview_physics_timoshenko_arc_sparse.json");
const PRODUCT_ARC_REQUEST: &str =
    include_str!("../../../../validation/references/pf_timoshenko/requests/PFT-ARC-TIP-TIMOSHENKO.request.json");

#[test]
fn the_products_timoshenko_result_with_a_realized_arc_renders_its_projection() {
    let source: Value = serde_json::from_str(PRODUCT_ARC).unwrap();
    let mut model = serde_json::from_str::<Value>(PRODUCT_ARC_REQUEST).unwrap()["model"].clone();
    // The display name the desktop's report title reads (the request carries none); the solved
    // members, and so the delivered result's binding, are the request's.
    model["project"]["name"] = json!("PFT-ARC-TIP-TIMOSHENKO");
    let arc = source["diagnostics"].as_array().unwrap().iter().find(|d| d["code"] == REALIZED_ARCS_DIAGNOSTIC).unwrap().clone();
    assert_eq!(arc["affected_refs"], json!(["pipe:BC"]));
    let case = case_of(model, source);
    let rendered = render(&case, &case.input, true).unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(rendered["export_blocked"], json!(false), "{}", rendered["blocking_reasons"]);
    let html = rendered["html"].as_str().unwrap();
    let limitation = open_pipe_stress_report_renderer::escape_html(preview_physics_timoshenko_contract()["supported_profile_limitations"][0].as_str().unwrap());
    assert!(html.contains(&limitation), "the identity's limitation 0 is rendered");
    assert!(html.contains(&open_pipe_stress_report_renderer::escape_html(arc["message"].as_str().unwrap())));
    let index = arc_index(&case.input);
    assert_eq!(case.input["report_sections"]["diagnostics"][index]["affected_object"]["ref_id"], "pipe:BC");
    let mut text = case.input.clone();
    text["report_sections"]["diagnostics"][index]["message"] = json!("no realized arcs");
    refused(&case, &text, true, SECTIONS_MISMATCH, "the product's arc text altered");
    let mut removed = case.input.clone();
    removed["report_sections"]["limitations"].as_array_mut().unwrap().pop();
    refused(&case, &removed, true, SECTIONS_MISMATCH, "the product's limitation removed");
}

const PRODUCT_STRAIGHT: &str = include_str!("../../../../fixtures/results/preview_physics_timoshenko_straight_sparse.json");
const PRODUCT_STRAIGHT_REQUEST: &str =
    include_str!("../../../../validation/references/pf_timoshenko/requests/PFT-SB-L1-CM0-TIMOSHENKO.request.json");

/// DEL-08-01 REQ-024: a pressure-free Timoshenko report states each load case's numerical health
/// from the standing record the native render derives, not from generic `numerical-health:<case>`
/// rows, which no boundary derives again. The product's eligible straight result renders the
/// standing line and one health statement per load case, in the renderer's words; the same input
/// with such a row appended to its result rows, as the desktop's report builder appends one for
/// a Current pressure-free result, is refused as `result_rows`.
#[test]
fn a_timoshenko_report_states_health_from_its_standing_record_and_refuses_an_appended_health_row() {
    let source: Value = serde_json::from_str(PRODUCT_STRAIGHT).unwrap();
    let mut model = serde_json::from_str::<Value>(PRODUCT_STRAIGHT_REQUEST).unwrap()["model"].clone();
    model["project"]["name"] = json!("PFT-SB-L1-CM0-TIMOSHENKO");
    let case = case_of(model, source);
    let cases = case.input["numerical_standing"]["cases"].as_array().expect("the derived standing record").clone();
    assert!(!cases.is_empty());
    let rendered = render(&case, &case.input, true).unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(rendered["export_blocked"], json!(false), "{}", rendered["blocking_reasons"]);
    let html = rendered["html"].as_str().unwrap();
    assert!(html.contains("Numerical health, as the solver reports it: checks passed for"), "the standing line");
    for standing in &cases {
        assert_eq!(standing["health"], json!("checks_passed"));
        let id = open_pipe_stress_report_renderer::escape_html(standing["case_id"].as_str().unwrap());
        assert!(html.contains(&format!("<tr><td>{id}</td><td>Numerical health: checks passed</td>")), "{id}'s health by load case");
    }
    let rows = case.input["result_rows"].as_array().unwrap();
    assert!(rows.iter().all(|row| !row["row_id"].as_str().unwrap_or("").starts_with("numerical-health:")));
    let mut appended = case.input.clone();
    let id = cases[0]["case_id"].as_str().unwrap();
    appended["result_rows"].as_array_mut().unwrap().push(json!({
        "row_id": format!("numerical-health:{id}"), "label": "Numerical health: checks passed",
        "case_ref": format!("load_case:{id}"), "quantity_display": "", "source_ref": "numerical_quality"}));
    match render(&case, &appended, true) {
        Err(CommandError::Command(message)) => {
            assert!(message.starts_with(&format!("{SECTIONS_MISMATCH}: result_rows")), "expected result_rows, got {message}")
        }
        Ok(rendered) => panic!("an appended health row rendered (blocked: {})", rendered["export_blocked"]),
        Err(other) => panic!("{other:?}"),
    }
}

const SENSITIVE_TORSION_RAW: &str = include_str!("../../../../fixtures/results/preview_physics_timoshenko_sensitive_torsion_sparse.json");
const APP_NOT_ELIGIBLE_RENDER_REQUEST: &str =
    include_str!("../../../../fixtures/reports/invented/pf_timoshenko_not_eligible/sensitive_torsion.app_render_request.json");

/// DEL-08-01 REQ-017, REQ-024, across the IPC boundary: the render request the desktop App sends
/// for the product's solved pressure-free Timoshenko result that is not numerically eligible (its
/// one load case sensitive; `timoshenkoReportAnyStanding.app.test.tsx` writes it) renders through
/// the production render command with live custody, and the report says what a person reads of its
/// standing: the standing line, the reader's finding and the load case's numerical health. The
/// same request with its standing record altered refuses.
#[test]
fn the_app_render_request_of_a_not_eligible_timoshenko_result_states_its_standing() {
    let file: Value = serde_json::from_str(APP_NOT_ELIGIBLE_RENDER_REQUEST).unwrap();
    assert_eq!(file["raw_path"], json!("fixtures/results/preview_physics_timoshenko_sensitive_torsion_sparse.json"));
    let intake = file["exact_intake_text"].as_str().unwrap().to_string();
    let manifest = file["input_manifest_text"].as_str().unwrap().to_string();
    let (registry, gate, job) = delivered_in_custody(ScriptedHost::normal(), intake.as_bytes(), Some(MODE), SENSITIVE_TORSION_RAW);
    let mut input = file["input"].clone();
    input[PF_TIMOSHENKO_SECTION]["admission"]["native_job_id"] = json!(job);
    let case = Case { registry, _gate: gate, input: input.clone(), result: SENSITIVE_TORSION_RAW.to_string(), intake, manifest };
    let rendered = render(&case, &input, true).unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(rendered["export_blocked"], json!(false), "{}", rendered["blocking_reasons"]);
    let html = rendered["html"].as_str().unwrap();
    let cases = input["numerical_standing"]["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 1);
    let id = open_pipe_stress_report_renderer::escape_html(cases[0]["case_id"].as_str().unwrap());
    for phrase in [
        "Numerical health, as the solver reports it: 0 checks passed, 1 sensitive, 0 quality unresolved, 0 not assessed, of 1 load case.".to_string(),
        "The product reader&#39;s findings on this result&#39;s standing:".to_string(),
        open_pipe_stress_report_renderer::escape_html(
            "Not every load case of this result is checks passed, so the product reader does not find it numerically eligible. (NUMERICAL_INTEGRITY_NOT_QUALIFIED)",
        ),
        open_pipe_stress_report_renderer::escape_html(
            "At least one load case's record is not a checks-passed record; each load case's numerical health is stated by load case. (NUMERICAL_CASE_EVIDENCE_INCOMPLETE)",
        ),
        format!("<tr><td>{id}</td><td>Numerical health: sensitive</td>"),
    ] {
        assert!(html.contains(&phrase), "{phrase}");
    }
    assert!(!html.contains("integrity checked"), "never \"integrity checked\" for a result that is not checks passed");
    let mut altered = input.clone();
    altered["numerical_standing"]["cases"][0]["health"] = json!("checks_passed");
    refused(&case, &altered, true, SECTIONS_MISMATCH, "standing record altered");
}

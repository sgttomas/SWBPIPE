//! G10: the F2a milestone model (RF-SKEW-T-CANT-OFF-122-r1e-04) shaped for the
//! desktop app. `rf_skew_t_cant_off_122_r1e-04.desktop_model.json` is the request's
//! `model` with display fields added so the desktop shell can open it. Through the
//! desktop request and the ordinary entry used by the solve process it
//! publishes the milestone's protected bytes.
use open_pipe_stress_product_physics::{
    run_linear_static_preview_value_with_mode, run_linear_static_preview_with_mode, LinearStaticPreviewRequest, PreviewSolverMode,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const REQUEST: &str = include_str!("../../../../fixtures/product_preview/rf_skew_t_cant_off_122_r1e-04.request.json");
const DESKTOP_MODEL: &str =
    include_str!("../../../../fixtures/product_preview/rf_skew_t_cant_off_122_r1e-04.desktop_model.json");
const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
// Why: the measured ordinary build at 99e6c95a0c gives the same bytes on the request and its desktop variant.
const ORDINARY_SHA256: [(&str, usize, &str); 2] = [
    ("sparse_interactive", 94158, "91102dbb19f8959893fda0fe84cc46db403830f54b43027d9b3011fb505b2d13"),
    ("dense_scrutiny", 94160, "83322c96292b626aea4157b954f36bbf994b30b14ac3e88fdeae299073b4742e"),
];
/// Fields of the request's model entries that receive a `label` equal to their `id`.
const LABELLED: [&str; 4] = ["materials", "nodes", "pipe_segments", "supports"];

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn desktop_model() -> Value {
    serde_json::from_str(DESKTOP_MODEL).unwrap()
}


#[test]
fn desktop_request_publishes_the_milestone_ordinary_bytes() {
    for (mode, (name, len, digest)) in MODES.into_iter().zip(ORDINARY_SHA256) {
        assert_eq!(mode.as_str(), name);
        let request = json!({"model": desktop_model(), "materials": []});
        let envelope = run_linear_static_preview_value_with_mode(request, mode).unwrap();
        let bytes = serde_json::to_vec(&envelope).unwrap();
        assert_eq!((bytes.len(), sha(&bytes).as_str()), (len, digest), "{name}: milestone ordinary bytes");
        // Why: The re-encoded view must retain every value even when it sorts object keys.
        let original = run_linear_static_preview_value_with_mode(serde_json::from_str(REQUEST).unwrap(), mode).unwrap();
        assert!(serde_json::to_vec(&original).unwrap() == bytes);
        let pinned: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(serde_json::to_value(&envelope).unwrap(), pinned, "{name}: the desktop's re-encoded value");
    }
}

/// The variant is the request's model plus the display fields only: removing them gives
/// the request's model back, and each added field has its stated value.
#[test]
fn desktop_model_adds_only_display_fields() {
    let request: Value = serde_json::from_str(REQUEST).unwrap();
    assert_eq!(request["materials"], json!([]));
    let mut variant = desktop_model();
    let top = variant.as_object_mut().unwrap();

    let demo: Value =
        serde_json::from_str(include_str!("../../../../fixtures/product_preview/invented_demo_model.json")).unwrap();
    assert_eq!(top.remove("data_boundary").unwrap(), demo["data_boundary"]);
    assert_eq!(top.remove("components").unwrap(), json!([]));
    assert_eq!(top.remove("diagnostics").unwrap(), json!([]));

    let project = top["project"].as_object_mut().unwrap();
    assert_eq!(project.remove("name").unwrap(), json!("RF-SKEW-T-CANT-OFF-122-r1e-04 milestone (G10 witness)"));
    assert!(project.remove("description").unwrap().as_str().unwrap().contains("Ids, values and schema_version are unchanged."));

    for field in LABELLED {
        for entry in top[field].as_array_mut().unwrap() {
            let entry = entry.as_object_mut().unwrap();
            let label = entry.remove("label").unwrap_or_else(|| panic!("{field}: label missing"));
            assert_eq!(label, entry["id"], "{field}: label equals id");
        }
    }
    for case in top["load_cases"].as_array_mut().unwrap() {
        assert_eq!(case.as_object_mut().unwrap().remove("status").unwrap(), json!("preview_only"));
    }

    assert_eq!(variant, request["model"], "the variant differs from the request only by the display fields");
}

fn section<'a>(s: &'a str, start: &str, end: &str) -> &'a str {
    let suffix = &s[s.find(start).unwrap_or_else(|| panic!("missing {start}"))..];
    &suffix[..suffix.find(end).unwrap_or_else(|| panic!("missing {end} after {start}"))]
}
// Why: R-1 preserved this check from retained_precision_admission.rs to keep both workers on the ordinary solver entry.
#[test]
fn legacy_native_and_typed_call_graphs_stay_on_the_ordinary_entry() {
    let pp = include_str!("../src/lib.rs");
    let value = section(pp, "pub fn run_linear_static_preview_value_with_mode(", "fn run_linear_static_preview_captured(");
    assert_eq!(value.matches("run_linear_static_preview_captured(").count(), 1);
    for forbidden in ["ProductCapture::", "prepare_observed(", "project_candidate(", "retained_memory::", "admission", "admit(", "permit"] {
        assert!(!value.contains(forbidden), "{forbidden}");
    }
    let typed = section(pp, "pub fn run_linear_static_preview_with_mode(", "pub fn run_linear_static_preview_value_with_mode(");
    assert!(typed.contains("run_linear_static_preview_captured(request, solver_mode, None,"));
    let native = include_str!("../../solve-process/src/mechanics.rs");
    let worker = include_str!("../../solve-process/src/solve_worker.rs");
    let comparison = include_str!("../../solve-process/src/solve_worker/tests.rs");
    let command = include_str!("../../../app/src/solve_command.rs");
    let app = include_str!("../../../app/src/lib.rs");
    let publication = include_str!("../../../app/src/publication.rs");
    assert!(native.contains("run_linear_static_preview_value_with_mode(request, solver_mode)"));
    let original = section(comparison, "if workload == \"original\"", "if workload == \"typed\"");
    assert!(original.contains("crate::mechanics::solve_preview_mechanics_with_mode(request, mode)"));
    let child = section(worker, "pub fn run_solve_worker(", "fn send_result(");
    assert!(child.contains("usize::try_from(request.max_grant)"));
    assert!(child.contains("workload(raw, request.task, publish, limit)"));
    let solve = section(worker, "fn workload(", "pub trait WorkerLauncher");
    assert_eq!(solve.matches("run_linear_static_preview_value_with_mode(").count(), 1);
    let ordinary = section(solve,
        "match swbpipe_case_solving::run_linear_static_preview_value_with_mode(request, mode) {",
        "Err(error) =>");
    assert!(ordinary.split_once("Ok(result) =>").unwrap().1.contains("publish(result, limit)"));
    assert_eq!(solve.matches("publish(result, limit)").count(), 1);
    assert!(app.contains("swbpipe_solve_process::run_solve_worker(publication::encode)"));
    let build = section(publication,
        "let mut table = match Builder::with_context(results.len(), limit, labels) {",
        "table.push(record(item))");
    assert!(build.contains("Ok(table) =>") && build.contains("Err(error) =>"));
    assert!(build.contains("return Err(error)"));
    assert!(build.contains("for item in "));
    assert!(command.contains(".start(&raw, revision, source_state, mode)"));
    for source in [native, original, worker, command, app, publication] {
        assert!(!source.contains("with_retained_direct") && !source.contains("with_retained_headless"));
    }
    let typed: LinearStaticPreviewRequest = serde_json::from_str(REQUEST).unwrap();
    let output = run_linear_static_preview_with_mode(typed, PreviewSolverMode::SparseInteractive);
    assert!(serde_json::to_value(output).unwrap().get("retained_precision").is_none());
}

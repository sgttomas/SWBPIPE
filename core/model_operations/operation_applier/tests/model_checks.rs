//! The desktop engine's on-demand model checks (DEL-04-06 Design
//! `on-demand-model-checks.md`): the report carries the solve's own
//! pre-formation diagnostics for the model, as the desktop's solve request
//! carries it, and the solve's refusal text when the model cannot be read.
//! Models are invented.
use open_pipe_stress_operation_applier::{model_checks, MODEL_CHECKS_DOCUMENT_KIND};
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode};
use serde_json::{json, Value};

const BUNDLED_DEMO: &str = include_str!("../../../../fixtures/product_preview/invented_demo_model.json");

fn solve_diagnostics_with_mode(model: &Value, mode: PreviewSolverMode) -> Vec<Value> {
    let envelope = run_linear_static_preview_value_with_mode(json!({"model": model, "materials": []}), mode).unwrap();
    serde_json::to_value(envelope).unwrap()["diagnostics"].as_array().cloned().unwrap()
}

fn solve_diagnostics(model: &Value) -> Vec<Value> {
    solve_diagnostics_with_mode(model, PreviewSolverMode::SparseInteractive)
}

#[test]
fn the_report_carries_the_solves_leading_diagnostics_and_leaves_the_model_alone() {
    let mut model: Value = serde_json::from_str(BUNDLED_DEMO).unwrap();
    // A second, anchored line that no element joins to the first: one topology warning.
    let nodes = model["nodes"].as_array_mut().unwrap();
    nodes.push(json!({"id":"node:checks-c","position":{"x":40.0,"y":40.0,"z":0.0},"provenance":"checks_invented"}));
    nodes.push(json!({"id":"node:checks-d","position":{"x":41.0,"y":40.0,"z":0.0},"provenance":"checks_invented"}));
    let mut second = model["pipe_segments"][0].clone();
    second["id"] = json!("pipe:checks-c-d");
    second["from"] = json!("node:checks-c");
    second["to"] = json!("node:checks-d");
    model["pipe_segments"].as_array_mut().unwrap().push(second);
    let mut anchor = model["supports"][0].clone();
    anchor["id"] = json!("support:checks-c");
    anchor["node"] = json!("node:checks-c");
    model["supports"].as_array_mut().unwrap().push(anchor);
    let before = model.to_string();

    let report = model_checks(&model);
    assert_eq!(model.to_string(), before, "the checks leave the model unchanged");
    assert_eq!(report["document_kind"], MODEL_CHECKS_DOCUMENT_KIND);
    assert_eq!(report["checked"], true);
    let findings = report["diagnostics"].as_array().unwrap();
    assert!(findings.iter().any(|d| d["code"] == "MODEL_TOPOLOGY_DISCONNECTED" && d["severity"] == "warning"), "{findings:#?}");
    // The demo's variable spring hanger enters an installed load that differs from its
    // cold load: the solve warns of it before formation, so the checks do too.
    assert!(findings.iter().any(|d| d["code"] == "SPRING_HANGER_INSTALLED_LOAD_DIFFERS_FROM_COLD_LOAD" && d["severity"] == "warning" && d["affected_refs"][0] == "support:SH-140"), "{findings:#?}");
    let solved = solve_diagnostics(&model);
    assert_eq!(&solved[..findings.len()], &findings[..], "the findings are the solve's leading diagnostics");

    // The same model with the hanger's installed load equal to its cold load: no such
    // warning, and the findings are still the solve's leading diagnostics.
    let mut model = model;
    let hanger = model["supports"].as_array_mut().unwrap().iter_mut().find(|s| s["id"] == "support:SH-140").unwrap();
    hanger["hanger"]["installed_load"] = hanger["hanger"]["cold_load"].clone();
    let before = model.to_string();
    let report = model_checks(&model);
    assert_eq!(model.to_string(), before, "the checks leave the model unchanged");
    assert_eq!(report["checked"], true);
    let findings = report["diagnostics"].as_array().unwrap();
    assert!(findings.iter().all(|d| d["code"] != "SPRING_HANGER_INSTALLED_LOAD_DIFFERS_FROM_COLD_LOAD"), "{findings:#?}");
    assert!(findings.iter().any(|d| d["code"] == "MODEL_TOPOLOGY_DISCONNECTED"), "{findings:#?}");
    let solved = solve_diagnostics(&model);
    assert_eq!(&solved[..findings.len()], &findings[..], "the findings are the solve's leading diagnostics");
}

#[test]
fn a_model_the_solve_cannot_read_is_reported_unchecked_with_its_refusal() {
    let mut model: Value = serde_json::from_str(BUNDLED_DEMO).unwrap();
    model["nodes"][0]["undeclared_member"] = json!(true);
    let report = model_checks(&model);
    assert_eq!(report["checked"], false);
    let solve = run_linear_static_preview_value_with_mode(json!({"model": model, "materials": []}), PreviewSolverMode::SparseInteractive).err().unwrap();
    assert_eq!(report["refusal"], json!(solve));
    // No solve finding; the slot checks still ran.
    assert_eq!(report["diagnostics"], json!([]));
    assert!(report["slot_findings"].is_array());
}

// Codex reviews r1 and r2 of #1665: the report is bounded whatever the model;
// only display text is shortened, never an id or a reference; the slot checks
// share the bound; the browser engine refuses a model text above its bound
// before parsing it.
#[test]
fn the_report_is_bounded_whatever_the_model() {
    use open_pipe_stress_operation_applier::{
        model_checks_text, MODEL_CHECKS_INPUT_TOO_LARGE, MODEL_CHECKS_MAX_BROWSER_INPUT_BYTES, MODEL_CHECKS_MAX_RESPONSE_BYTES,
        MODEL_CHECKS_MAX_TEXT_BYTES,
    };
    // 4,000 supports with long ids and an unknown family: one blocking finding each,
    // whose references quote the long id (about 11.3 MB of findings unbounded).
    let mut model: Value = serde_json::from_str(BUNDLED_DEMO).unwrap();
    let node = model["nodes"][0]["id"].clone();
    model["supports"] = Value::Array((0..4_000).map(|i| json!({"id": format!("support:review-{i}-{}", "é".repeat(400)), "node": node, "family": "review_unknown", "restraints": ["UX"], "provenance": "review_invented"})).collect());
    let report = model_checks(&model);
    let text = report.to_string();
    assert!(text.len() <= MODEL_CHECKS_MAX_RESPONSE_BYTES + 512, "report {} bytes", text.len());
    let solved = solve_diagnostics(&model);
    let shown = report["diagnostics"].as_array().unwrap();
    // Every listed finding keeps its identifiers whole: they equal the solve's.
    for (finding, solve) in shown.iter().zip(&solved) {
        for key in ["id", "code", "severity", "source", "affected_refs"] {
            assert_eq!(finding.get(key), solve.get(key), "{key}");
        }
        assert!(finding["message"].as_str().unwrap().len() <= MODEL_CHECKS_MAX_TEXT_BYTES);
    }
    assert_eq!(shown.len() as u64 + report["diagnostics_not_shown"].as_u64().unwrap(), solved.len() as u64, "every finding is shown or counted");
    let unbounded = serde_json::to_string(&solved).unwrap().len();
    eprintln!("bounded report {} bytes, {} shown, {} not shown; unbounded findings {unbounded} bytes", text.len(), shown.len(), report["diagnostics_not_shown"]);
    assert!(unbounded > MODEL_CHECKS_MAX_RESPONSE_BYTES && report["diagnostics_not_shown"].as_u64().unwrap() > 0);
    let blocking = |findings: &[Value]| findings.iter().filter(|d| matches!(d["severity"].as_str(), Some("blocking" | "error"))).count() as u64;
    // Codex r3: the findings not shown are counted with their severity.
    assert_eq!(report["diagnostics_not_shown_blocking"].as_u64(), Some(blocking(&solved[shown.len()..])));

    // Codex r2: a 3,008-byte support id stays whole, so its finding still names the support.
    let mut model: Value = serde_json::from_str(BUNDLED_DEMO).unwrap();
    let id = format!("support:{}", "é".repeat(1500));
    model["supports"] = json!([{"id": id, "node": node, "family": "review_unknown", "restraints": ["UX"], "provenance": "review_invented"}]);
    let report = model_checks(&model);
    let finding = report["diagnostics"].as_array().unwrap().iter().find(|d| d["code"] == "SUPPORT_FAMILY_INVALID").expect("listed");
    assert_eq!(finding["affected_refs"][0], json!(id));
    let solve = solve_diagnostics(&model);
    let solve = solve.iter().find(|d| d["code"] == "SUPPORT_FAMILY_INVALID").unwrap();
    assert_eq!(finding["id"], solve["id"], "the diagnostic id is kept whole");

    // Codex r3: a support id of 1.1 million characters cannot be listed whole,
    // so its blocking finding is counted, as blocking, rather than listed.
    let mut model: Value = serde_json::from_str(BUNDLED_DEMO).unwrap();
    model["supports"] = json!([{"id": format!("support:{}", "x".repeat(1_100_000)), "node": node, "family": "review_unknown", "restraints": ["UX"], "provenance": "review_invented"}]);
    let report = model_checks(&model);
    let solved = solve_diagnostics(&model);
    let listed = report["diagnostics"].as_array().unwrap();
    assert!(listed.iter().all(|d| d["code"] != "SUPPORT_FAMILY_INVALID"));
    assert!(report["diagnostics_not_shown"].as_u64().unwrap() >= 1);
    assert_eq!(report["diagnostics_not_shown_blocking"].as_u64(), Some(blocking(&solved[listed.len()..])));
    assert!(report["diagnostics_not_shown_blocking"].as_u64().unwrap() >= 1, "{}", report["diagnostics_not_shown_blocking"]);

    // Codex r2: 4,000 assumptions naming missing entities flood the slot checks; they share the bound.
    let mut model: Value = serde_json::from_str(BUNDLED_DEMO).unwrap();
    model["unresolved_assumptions"] = Value::Array((0..4_000).map(|i| json!({"assumption_id": format!("assumption:review-{i}"), "kind": "assumption", "status": "unresolved", "statement": "Invented probe", "affected_refs": [format!("missing:{}", "x".repeat(600))]})).collect());
    let report = model_checks(&model);
    assert!(report.to_string().len() <= MODEL_CHECKS_MAX_RESPONSE_BYTES + 512);
    let slots = open_pipe_stress_operation_applier::validate_model_document(&model);
    let slot_shown = report["slot_findings"].as_array().unwrap().len();
    assert_eq!(slot_shown as u64 + report["slot_findings_not_shown"].as_u64().unwrap(), slots.len() as u64);
    assert!(report["slot_findings_not_shown"].as_u64().unwrap() > 0, "{} slot findings, {slot_shown} shown", slots.len());
    let omitted_blocking = slots[slot_shown..].iter().filter(|f| f.severity == "blocking").count() as u64;
    assert_eq!(report["slot_findings_not_shown_blocking"].as_u64(), Some(omitted_blocking));

    // A long text the solve quotes in its refusal is cut on a character boundary and marked.
    let long = json!("révïew".repeat(200_000));
    let report = model_checks(&long);
    assert_eq!(report["checked"], false);
    assert!(report["refusal"].as_str().unwrap().len() <= MODEL_CHECKS_MAX_TEXT_BYTES);
    assert_eq!(report["refusal_truncated"], true);

    // The browser bound: refused by name before any parse, at one byte over.
    let over = format!("{}{}", " ".repeat(MODEL_CHECKS_MAX_BROWSER_INPUT_BYTES), "{}");
    let report = model_checks_text(&over).unwrap();
    assert_eq!((report["checked"].clone(), report["refusal_code"].clone()), (json!(false), json!(MODEL_CHECKS_INPUT_TOO_LARGE)));
    assert!(model_checks_text(BUNDLED_DEMO).unwrap()["checked"] == true);
    assert!(model_checks_text("{").is_err());
}

const FOUR_SPAN_READER_MODELS: &str = include_str!("../../../../fixtures/hydrostatic_test/four_span_reader_models.json");

#[test]
fn held_hydrostatic_test_pre_solve_checks_match_the_solve() {
    let reader_models: Value = serde_json::from_str(FOUR_SPAN_READER_MODELS).unwrap();
    let journey = reader_models["models"]["journey"].clone();
    let twin = reader_models["models"]["load_state_twin"].clone();

    let mut held_five_doc_six_replaced = journey.clone();
    held_five_doc_six_replaced["supports"] = json!([
        journey["supports"][0].clone(),
        {
            "id": "support:e",
            "node": "node:e",
            "family": "guide",
            "restraints": ["UY"],
            "provenance": journey["supports"][1]["provenance"].clone()
        },
        journey["supports"][3].clone()
    ]);

    let mut held_under_restrained = journey.clone();
    held_under_restrained["supports"] = json!([
        journey["supports"][0].clone(),
        journey["supports"][3].clone()
    ]);

    let mut mixed_five_doc_six_replaced = twin.clone();
    mixed_five_doc_six_replaced["supports"] = held_five_doc_six_replaced["supports"].clone();
    for case in mixed_five_doc_six_replaced["load_cases"].as_array_mut().unwrap() {
        case["analysis_state"]["support_states"]
            .as_array_mut()
            .unwrap()
            .retain(|state| matches!(state["support_ref"].as_str(), Some("support:a" | "support:e" | "support:c")));
    }

    let mut held_under_restrained_bad_basis = held_under_restrained.clone();
    held_under_restrained_bad_basis["load_cases"][0]["modulus_basis_ref"] = json!("missing-point");

    let mut held_valid_bad_basis = held_five_doc_six_replaced.clone();
    held_valid_bad_basis["load_cases"][0]["modulus_basis_ref"] = json!("missing-point");

    for (name, model, expected_pre_solve_blocking, expected_solve_blocking) in [
        ("journey", &journey, None, None),
        ("load_state_twin", &twin, None, None),
        ("held-only 5 doc / 6 replaced", &held_five_doc_six_replaced, None, None),
        ("held-only 4 doc / 5 replaced", &held_under_restrained, Some("SOLVER_SYSTEM_BLOCKED"), Some("SOLVER_SYSTEM_BLOCKED")),
        ("held-only 4 doc / 5 replaced + bad modulus basis", &held_under_restrained_bad_basis, Some("SOLVER_SYSTEM_BLOCKED"), Some("SOLVER_SYSTEM_BLOCKED")),
        ("held-only 5 doc / 6 replaced + bad modulus basis", &held_valid_bad_basis, None, Some("MODULUS_BASIS_UNRESOLVED")),
        ("mixed held + operating 5 doc / 6 replaced", &mixed_five_doc_six_replaced, Some("SOLVER_SYSTEM_BLOCKED"), Some("SOLVER_SYSTEM_BLOCKED")),
    ] {
        let report = model_checks(model);
        assert_eq!(report["checked"], true, "{name}: {report:#?}");
        let findings = report["diagnostics"].as_array().unwrap();
        let blocking: Vec<&str> = findings
            .iter()
            .filter(|d| d["severity"] == "blocking")
            .filter_map(|d| d["code"].as_str())
            .collect();
        match expected_pre_solve_blocking {
            None => assert!(blocking.is_empty(), "{name}: expected no blocking pre-solve findings, got {blocking:?}"),
            Some(code) => assert!(blocking.contains(&code), "{name}: expected pre-solve {code}, got {blocking:?}"),
        }
        for mode in [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] {
            let solved = solve_diagnostics_with_mode(model, mode);
            let solved_blocking: Vec<&str> = solved
                .iter()
                .filter(|d| d["severity"] == "blocking")
                .filter_map(|d| d["code"].as_str())
                .collect();
            match expected_solve_blocking {
                None => assert!(solved_blocking.is_empty(), "{name} {mode:?}: expected no blocking solve diagnostics, got {solved_blocking:?}"),
                Some(code) => assert!(solved_blocking.contains(&code), "{name} {mode:?}: expected solve {code}, got {solved_blocking:?}"),
            }
            assert!(solved.len() >= findings.len(), "{name} {mode:?}: solve published fewer diagnostics");
            assert_eq!(&solved[..findings.len()], &findings[..], "{name} {mode:?}: findings must equal solve's leading diagnostics");
            if expected_pre_solve_blocking.is_some() {
                assert_eq!(solved.len(), findings.len(), "{name} {mode:?}: blocked solve must publish exactly the checks' findings");
            }
        }
    }
}

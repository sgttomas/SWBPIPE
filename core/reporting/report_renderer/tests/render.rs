//! Renderer gate and determinism tests (DEC-021). All data invented.

use open_pipe_stress_protected_content_linter as linter;
use open_pipe_stress_report_renderer::{
    derived_print_view, escape_html, public_report_template, render_calculation_report, status_banner_text,
    RenderableReportInput, ReportContext, ReportExportContext, ReportSetting, ResultRow,
    UserRuleCheckBasisRef, UserRuleCheckOutcome, UserRuleCheckRun, UserRuleCheckStatus,
    USER_RULE_CHECK_COUNT_SCOPE_NOTE,
};
use open_pipe_stress_report_sections as sections;

const FIXTURE: &str =
    include_str!("../../../../fixtures/reports/invented/calculation_report_fixture.json");

fn invented_section_provenance() -> sections::Provenance {
    sections::Provenance {
        source_name: "Invented OpenPipeStress renderer test".to_string(),
        source_location: "core/reporting/report_renderer/tests/render.rs".to_string(),
        source_license: "project_fixture".to_string(),
        contributor: "OpenPipeStress".to_string(),
        contributor_certification: "Invented non-engineering data only.".to_string(),
        redistribution_status: sections::RedistributionStatus::InventedNonEngineeringExample,
        review_status: sections::ReviewStatus::Accepted,
        privacy_classification: sections::PrivacyClassification::InventedPublicExample,
    }
}

fn invented_component_provenance() -> sections::Provenance {
    sections::Provenance {
        source_name: "Invented elbow marker component provenance".to_string(),
        source_location:
            "component.provenance=invented_example_user_entered_bend_values_no_code_table; geometry.bend_geometry_source_reference=invented_user_entered_preview_geometry"
                .to_string(),
        source_license: "project_fixture".to_string(),
        contributor: "OpenPipeStress".to_string(),
        contributor_certification:
            "Invented component metadata only; no protected standards tables, code-derived factors, or catalog defaults bundled."
                .to_string(),
        redistribution_status: sections::RedistributionStatus::InventedNonEngineeringExample,
        review_status: sections::ReviewStatus::Accepted,
        privacy_classification: sections::PrivacyClassification::InventedPublicExample,
    }
}

fn invented_report_sections() -> sections::ReportSections {
    let component_provenance = invented_component_provenance();
    sections::ReportSections {
        report_section_id: "invented-report-sections-001".to_string(),
        model_ref: sections::Reference::new("model", "invented-model"),
        run_ref: sections::Reference::new("analysis_run", "invented-run"),
        diagnostics: vec![],
        analysis_status_disclosures: vec![
            sections::AnalysisStatusDisclosure {
                status: sections::AnalysisStatus::MechanicsSolved,
                source: sections::Reference::new("solver", "invented-solver"),
                affected_object: sections::Reference::new("model", "invented-model"),
                explanation: "Invented linear-static preview mechanics solved.".to_string(),
                human_review_required: true,
                human_acceptance_ref: None,
            },
            sections::AnalysisStatusDisclosure {
                status: sections::AnalysisStatus::HumanReviewRequired,
                source: sections::Reference::new("report_renderer", "invented-render"),
                affected_object: sections::Reference::new("report", "invented-report-001"),
                explanation: "Human professional review is required before any reliance."
                    .to_string(),
                human_review_required: true,
                human_acceptance_ref: None,
            },
        ],
        provenance_notes: vec![invented_section_provenance(), component_provenance.clone()],
        user_supplied_values: vec![sections::UserSuppliedValue {
            value_id: "component-provenance:component:C-110".to_string(),
            value_category: "component_provenance:bend".to_string(),
            source: sections::Reference::new("component", "component:C-110"),
            quantity: None,
            provenance: component_provenance,
            privacy_classification: sections::PrivacyClassification::InventedPublicExample,
            required_for: vec![
                sections::RequiredFor::Reporting,
                sections::RequiredFor::HumanReview,
            ],
            review_status: sections::ReviewStatus::Accepted,
            missing_data_finding: false,
        }],
        assumptions: vec![],
        limitations: vec![sections::Limitation {
            limitation_id: "invented-limitation-001".to_string(),
            source: sections::Reference::new("report_renderer", "invented-render"),
            affected_scope: sections::Reference::new("model", "invented-model"),
            statement: "Invented preview data only; not engineering output.".to_string(),
            effect: sections::ReportEffect {
                mechanics_solve_qualified: true,
                user_rule_check_qualified: false,
                report_completeness: sections::ReportCompleteness::Qualified,
                human_review_required: true,
            },
            provenance: invented_section_provenance(),
        }],
        unresolved_tbds: vec![],
        professional_boundary: sections::ProfessionalBoundary::project_default(),
    }
}

fn fixture_input() -> RenderableReportInput {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture parses");
    let calculation_report = serde_json::from_value(fixture["calculation_report"].clone())
        .expect("calculation_report deserializes via the serde feature");
    RenderableReportInput {
        report_title: "Invented Calculation Report".to_string(),
        calculation_report,
        report_sections: invented_report_sections(),
        result_rows: vec![ResultRow {
            row_id: "invented-row-001".to_string(),
            label: "Max bending stress (invented)".to_string(),
            case_ref: "load_case:invented-weight".to_string(),
            quantity_display: "12.5 MPa".to_string(),
            source_ref: "result_envelope:invented-result".to_string(),
            kind: None,
            entity_ref: None,
            value_text: None,
            unit: None,
        }],
        report_context: None,
        user_rule_checks: None,
        exact_route: None,
        library_references: None,
        report_composition: None,
        model_input_tables: None,
        numerical_standing: None,
    }
}

fn invented_report_context(export_context: ReportExportContext) -> ReportContext {
    ReportContext {
        export_context,
        generated_at: Some("2026-10-22T12:00:00.000Z".to_string()),
        software_name: "SWBPIPE".to_string(),
        software_version: Some("0.1.0".to_string()),
        build_release_identifier: None,
        solver_name: Some("invented_solver".to_string()),
        solver_version: Some("0.2.0".to_string()),
        solver_build_ref: Some("invented_solver@0.2.0".to_string()),
        analysis_run_name: Some("invented run record".to_string()),
        analysis_run_recorded_at: None,
        solver_mode: Some("sparse_interactive".to_string()),
        solver_settings_ref: Some("solver-settings:invented".to_string()),
        solver_settings: vec![ReportSetting {
            key: "invented_policy".to_string(),
            value: "\"invented-policy-v1\"".to_string(),
        }],
        model_coordinate_system: None,
        result_coordinate_systems: vec!["element_local".to_string(), "global".to_string()],
        user_release: None,
    }
}

fn invented_rule_check_run() -> UserRuleCheckRun {
    UserRuleCheckRun {
        rule_pack_id: "invented-rule-pack".to_string(),
        grammar_version: "1.0.0".to_string(),
        aggregate_status: UserRuleCheckStatus::RuleInputsIncomplete,
        checks: vec![
            UserRuleCheckOutcome {
                check_id: "invented-check-a".to_string(),
                basis_ref: None,
                status: UserRuleCheckStatus::UserRuleChecked,
                missing_inputs: vec![],
            },
            UserRuleCheckOutcome {
                check_id: "invented-check-b".to_string(),
                basis_ref: None,
                status: UserRuleCheckStatus::RuleInputsIncomplete,
                missing_inputs: vec!["invented_input_x".to_string(), "invented_input_y".to_string()],
            },
        ],
    }
}

#[test]
fn fixture_report_renders_deterministic_single_file_html() {
    let input = fixture_input();
    let first = render_calculation_report(&input);
    let second = render_calculation_report(&input);

    assert_eq!(first.html, second.html, "render must be deterministic");
    assert_eq!(first.sha256_hex, second.sha256_hex);
    assert_eq!(first.sha256_hex.len(), 64);

    assert!(first.html.starts_with("<!DOCTYPE html>"));
    assert!(
        !first.html.contains("<script"),
        "document must be scriptless"
    );
    assert!(
        !first.html.contains("http://") && !first.html.contains("https://"),
        "document must have no external references"
    );
    assert!(first.html.contains("Model Input Summary"));
    assert!(first.html.contains("Unit storage convention"));
    assert!(first.html.contains("entered_units_preserved"));
    assert!(first.html.contains("Model units"));
    assert!(first.html.contains("force=N, length=m, stress=MPa"));
    assert!(first.html.contains("Result units"));
    assert!(first.html.contains("Report-time conversion"));
    assert!(first.html.contains("component-provenance:component:C-110"));
    assert!(first.html.contains("component_provenance:bend"));
    assert!(first.html.contains("component:component:C-110"));
    assert!(first
        .html
        .contains("Invented elbow marker component provenance"));
    assert!(first.html.contains("Rule Pack References"));
    assert!(first.html.contains("Audit Manifest"));
    assert!(first.html.contains("human_review_required"));
    assert!(first.html.contains("Human Review Record"));
    assert!(first.html.contains("derived views"));
}

#[test]
fn fixture_report_is_not_export_blocked() {
    let outcome = render_calculation_report(&fixture_input());
    assert!(
        !outcome.export_blocked,
        "fixture render must pass all gates; blocking reasons: {:?}",
        outcome.blocking_reasons
    );
    assert!(outcome.blocking_reasons.is_empty());
}

#[test]
fn template_surface_passes_protected_content_lint() {
    // Lint gate (i): the bundled public template surface.
    let mut config = linter::LintConfiguration::public_surfaces_only("template-gate-test");
    config.public_surface_roots = vec!["core/reporting/report_renderer/template".to_string()];
    let run = linter::lint_targets(
        "template-gate-test",
        config,
        vec![linter::LintTarget {
            target_id: "public-report-template".to_string(),
            path: "core/reporting/report_renderer/template".to_string(),
            surface: linter::SurfaceKind::PublicReportTemplate,
            text: public_report_template(),
            provenance: linter::invented_provenance(),
        }],
    );
    assert_eq!(run.summary.scanned_target_count, 1);
    assert_eq!(
        run.summary.blocking_finding_count, 0,
        "template surface must carry no blocking lint findings: {:?}",
        run.findings
    );
}

#[test]
fn prohibited_professional_claim_blocks_export() {
    let mut input = fixture_input();
    input.report_sections.limitations[0].statement =
        "Certified by OpenPipeStress for construction use.".to_string();

    let outcome = render_calculation_report(&input);

    assert!(outcome.export_blocked);
    assert!(outcome
        .blocking_reasons
        .iter()
        .any(|reason| reason.contains("ProhibitedProfessionalClaim")));
    assert!(outcome
        .pre_render_findings
        .iter()
        .any(|finding| finding.blocking && finding.code == "ProhibitedProfessionalClaim"));
    assert!(outcome
        .post_render_findings
        .iter()
        .any(|finding| finding.blocking && finding.code == "ProhibitedProfessionalClaim"));
    assert!(outcome.html.contains("EXPORT BLOCKED"));
}

#[test]
fn incomplete_report_is_export_blocked_with_visible_banner() {
    let mut input = fixture_input();
    input.calculation_report.report_id = String::new();

    let outcome = render_calculation_report(&input);

    assert!(outcome.export_blocked);
    assert!(outcome
        .blocking_reasons
        .iter()
        .any(|reason| reason.contains("REPORT-MISSING-ID")));
    assert!(outcome.html.contains("EXPORT BLOCKED"));
}

#[test]
fn derived_print_view_names_canonical_hash_and_is_labeled() {
    let outcome = render_calculation_report(&fixture_input());
    let derived = derived_print_view(&outcome.html, &outcome.sha256_hex);

    assert!(derived.contains("DERIVED VIEW"));
    assert!(derived.contains(&outcome.sha256_hex));
    assert!(derived.contains("data-derived-view=\"true\""));
    assert_ne!(derived, outcome.html);
    // The canonical bytes are untouched: removing the banner line restores them.
    assert!(outcome.html.starts_with("<!DOCTYPE html>"));
}

#[test]
fn escaped_markup_cannot_inject_tags() {
    let mut input = fixture_input();
    input.result_rows[0].label = "<script>alert('x')</script>".to_string();

    let outcome = render_calculation_report(&input);

    assert!(!outcome.html.contains("<script"));
    assert!(outcome.html.contains("&lt;script&gt;"));
    assert_eq!(
        escape_html("a<b&\"c\"'d'"),
        "a&lt;b&amp;&quot;c&quot;&#39;d&#39;"
    );
}

#[test]
fn renderable_input_round_trips_through_json() {
    let input = fixture_input();
    let json = serde_json::to_value(&input).expect("input serializes");
    let back: RenderableReportInput = serde_json::from_value(json).expect("input deserializes");
    assert_eq!(back, input);
    assert_eq!(
        render_calculation_report(&back).sha256_hex,
        render_calculation_report(&input).sha256_hex
    );
}

#[test]
fn report_context_renders_prd_19_2_identity_settings_and_coordinate_rows() {
    let mut input = fixture_input();
    input.report_context = Some(invented_report_context(ReportExportContext::PublicReport));
    let outcome = render_calculation_report(&input);
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    let html = &outcome.html;
    for expected in [
        "Software, Solver And Run",
        "<td>Software</td><td>SWBPIPE</td>",
        "<td>Software version</td><td>0.1.0</td>",
        "<td>Build/release identifier</td><td>not recorded</td>",
        "<td>Solver version</td><td>0.2.0</td>",
        "<td>Solver build reference</td><td>invented_solver@0.2.0</td>",
        "<td>Report generated at (application clock)</td><td>2026-10-22T12:00:00.000Z</td>",
        "<td>Analysis run recorded at</td><td>not recorded</td>",
        "<td>Solver mode</td><td>sparse_interactive</td>",
        "<td>Solver setting: invented_policy</td><td>&quot;invented-policy-v1&quot;</td>",
        "<td>Model coordinate system</td><td>not recorded</td>",
        "<td>Result coordinate systems</td><td>element_local, global</td>",
        "<td>Report export context</td><td>public_report</td>",
        "No user-rule check run is recorded for this report&#39;s result.",
    ] {
        assert!(html.contains(expected), "missing {expected}");
    }
    assert!(!html.contains("LOCAL PRIVATE REPORT"));
    assert!(!html.contains("local-private-banner\""));
}

#[test]
fn absent_report_context_is_disclosed_as_not_recorded() {
    let outcome = render_calculation_report(&fixture_input());
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    assert!(outcome
        .html
        .contains("<td>Report export context</td><td>not recorded</td>"));
    assert!(outcome
        .html
        .contains("<td>Software version</td><td>not recorded</td>"));
    assert!(outcome
        .html
        .contains("<td>Solver settings</td><td>not recorded</td>"));
    assert!(!outcome.html.contains("LOCAL PRIVATE REPORT"));
}

#[test]
fn local_private_context_records_its_status_in_the_document() {
    let mut input = fixture_input();
    input.report_context = Some(invented_report_context(ReportExportContext::LocalPrivate));
    let private = render_calculation_report(&input);
    assert!(!private.export_blocked, "{:?}", private.blocking_reasons);
    assert!(private.html.contains(
        "<div class=\"local-private-banner\" data-export-context=\"local_private\">LOCAL PRIVATE REPORT"
    ));
    assert!(private.html.contains("not for sharing or publication"));
    assert!(private
        .html
        .contains("<td>Report export context</td><td>local_private</td>"));
    // The PRD section 19.3 notice is unchanged by the context.
    assert!(private.html.contains(
        "SWBPIPE is decision-support software for piping design, flexibility, and stress-analysis workflows."
    ));

    input.report_context = Some(invented_report_context(ReportExportContext::PublicReport));
    let public = render_calculation_report(&input);
    assert_ne!(public.sha256_hex, private.sha256_hex);
    assert!(!public.html.contains("LOCAL PRIVATE REPORT"));
}

#[test]
fn user_rule_check_headline_is_incomplete_while_any_check_is_blocked() {
    // FR-RULE-003: a failed and a blocked check headline INCOMPLETE with both
    // counts, even for a run recorded under the earlier failed-first aggregate.
    let mut input = fixture_input();
    input.report_context = Some(invented_report_context(ReportExportContext::LocalPrivate));
    let mut run = invented_rule_check_run();
    run.aggregate_status = UserRuleCheckStatus::UserRuleFailed;
    run.checks[0].status = UserRuleCheckStatus::UserRuleFailed;
    input.user_rule_checks = Some(run.clone());
    let html = render_calculation_report(&input).html;
    assert!(html.contains("Aggregate status: INCOMPLETE — 1 check(s) failed; 1 check(s) blocked · User-rule-check authority · Rule inputs incomplete (RULE_INPUTS_INCOMPLETE)"));
    assert!(!html.contains("Aggregate status: User-rule-check authority · User-rule failed"));
    // The failed check stays listed with its own status.
    assert!(html.contains("<td>invented-check-a</td><td>load case not recorded</td><td>User-rule-check authority · User-rule failed (USER_RULE_FAILED)</td>"));

    // A recorded failed rule-check analysis status is shown as incomplete in
    // the status banner, with the recorded status kept beside it.
    input.report_sections.analysis_status_disclosures.push(sections::AnalysisStatusDisclosure {
        status: sections::AnalysisStatus::UserRuleFailed,
        source: sections::Reference::new("rule_check_runner", "invented-rule-run"),
        affected_object: sections::Reference::new("model", "invented-model"),
        explanation: "Invented recorded rule-check status.".to_string(),
        human_review_required: true,
        human_acceptance_ref: None,
    });
    let html = render_calculation_report(&input).html;
    assert!(html.contains("rule_inputs_incomplete (recorded: user_rule_failed)"), "banner keeps a recorded fail headline");
    assert!(!html.contains("human_review_required, user_rule_failed"));
    assert_eq!(
        status_banner_text(&input),
        "Analysis status: mechanics_solved, human_review_required, rule_inputs_incomplete (recorded: user_rule_failed)"
    );

    // With every check evaluated, the recorded aggregate is shown as before.
    for check in &mut run.checks {
        check.status = UserRuleCheckStatus::UserRuleChecked;
        check.missing_inputs.clear();
    }
    run.aggregate_status = UserRuleCheckStatus::UserRuleChecked;
    input.user_rule_checks = Some(run);
    let html = render_calculation_report(&input).html;
    assert!(html.contains("Aggregate status: User-rule-check authority · User-rule checked (USER_RULE_CHECKED)"));
    assert!(html.contains("human_review_required, user_rule_failed</div>"), "a recorded status is shown unchanged when no check is blocked");
    assert!(!html.contains("INCOMPLETE —"));
}

#[test]
fn user_rule_check_outcomes_render_identity_status_and_missing_inputs_only() {
    let mut input = fixture_input();
    input.report_context = Some(invented_report_context(ReportExportContext::LocalPrivate));
    input.user_rule_checks = Some(invented_rule_check_run());
    let outcome = render_calculation_report(&input);
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    let html = &outcome.html;
    assert!(html.contains("User-Rule Check Outcomes"));
    assert!(html.contains(
        "Rule pack: invented-rule-pack · Grammar version: 1.0.0 · Aggregate status: INCOMPLETE — 0 check(s) failed; 1 check(s) blocked · User-rule-check authority · Rule inputs incomplete (RULE_INPUTS_INCOMPLETE)"
    ));
    assert!(html.contains(
        "<td>invented-check-a</td><td>load case not recorded</td><td>User-rule-check authority · User-rule checked (USER_RULE_CHECKED)</td><td>none</td>"
    ));
    assert!(html.contains(
        "<td>invented-check-b</td><td>load case not recorded</td><td>User-rule-check authority · Rule inputs incomplete (RULE_INPUTS_INCOMPLETE)</td><td>invented_input_x, invented_input_y</td>"
    ));
    // The fixture reference records no display name; it is disclosed as such.
    assert!(html.contains("<td>invented-rule-pack</td><td>not recorded</td><td>0.1.0</td>"));
    for raw in [
        "<td>USER_RULE_CHECKED</td>",
        "<td>RULE_INPUTS_INCOMPLETE</td>",
        "Aggregate status: RULE_INPUTS_INCOMPLETE",
    ] {
        assert!(!html.contains(raw), "raw status token shown without its display form: {raw}");
    }
    let again = render_calculation_report(&input);
    assert_eq!(again.sha256_hex, outcome.sha256_hex);
}

#[test]
fn rule_check_run_for_an_unreferenced_rule_pack_blocks_export() {
    let mut input = fixture_input();
    let mut run = invented_rule_check_run();
    run.rule_pack_id = "invented-other-pack".to_string();
    input.user_rule_checks = Some(run);
    let outcome = render_calculation_report(&input);
    assert!(outcome.export_blocked);
    assert!(outcome
        .blocking_reasons
        .iter()
        .any(|reason| reason == "report context: USER-RULE-CHECK-RULE-PACK-UNREFERENCED"));
}

#[test]
fn empty_rule_pack_refs_are_stated_explicitly() {
    let mut input = fixture_input();
    input.calculation_report.rule_pack_refs.clear();
    let outcome = render_calculation_report(&input);
    assert!(outcome
        .html
        .contains("No rule pack is referenced by this report."));
}

#[test]
fn report_context_round_trips_through_json() {
    let mut input = fixture_input();
    input.report_context = Some(invented_report_context(ReportExportContext::LocalPrivate));
    input.user_rule_checks = Some(invented_rule_check_run());
    let json = serde_json::to_value(&input).expect("input serializes");
    assert_eq!(json["report_context"]["export_context"], "local_private");
    assert_eq!(json["user_rule_checks"]["checks"][1]["status"], "RULE_INPUTS_INCOMPLETE");
    let back: RenderableReportInput = serde_json::from_value(json).expect("input deserializes");
    assert_eq!(back, input);
}

#[test]
fn demo_rule_pack_safe_metadata_and_local_private_context_pass_the_lint_gates() {
    let mut input = fixture_input();
    let rule_pack = &mut input.calculation_report.rule_pack_refs[0];
    rule_pack.rule_pack_id = "invented_demo_rule_pack".to_string();
    // The checksum names the pack it is attached to (checksum subjects).
    rule_pack.checksum.payload_ref.ref_id = "invented_demo_rule_pack".to_string();
    rule_pack.version = "0.2.0".to_string();
    rule_pack.source_notice = "Original invented demonstration data only. Not an engineering design basis, not a standards interpretation, and not suitable for professional reliance.".to_string();
    rule_pack.completeness_status = "incomplete".to_string();
    let mut context = invented_report_context(ReportExportContext::LocalPrivate);
    context.solver_settings = vec![
        ReportSetting {
            key: "nonlinear_iteration_policy".to_string(),
            value: "\"DEC-046-CV-B-product-preview-active-set-count-v1\"".to_string(),
        },
        ReportSetting {
            key: "sparse_evidence_lane".to_string(),
            value: "true".to_string(),
        },
    ];
    context.solver_build_ref = Some("open_pipe_stress_product_physics@0.2.0".to_string());
    input.report_context = Some(context);
    let mut run = invented_rule_check_run();
    run.rule_pack_id = "invented_demo_rule_pack".to_string();
    input.user_rule_checks = Some(run);

    let outcome = render_calculation_report(&input);
    assert!(
        !outcome.export_blocked,
        "blocking reasons: {:?}",
        outcome.blocking_reasons
    );
}

const DEMO_RULE_PACK: &str =
    include_str!("../../../../fixtures/product_preview/invented_demo_rule_pack.json");

/// The rule-pack reference the desktop builder derives from the unchanged demo
/// pack: safe metadata only, including its display name.
fn demo_rule_pack_ref() -> open_pipe_stress_report_generator::RulePackRef {
    let pack: serde_json::Value = serde_json::from_str(DEMO_RULE_PACK).expect("demo pack parses");
    let metadata = &pack["metadata"];
    let checksum = &pack["checksums"]["rule_pack_checksum"];
    serde_json::from_value(serde_json::json!({
        "rule_pack_id": metadata["rule_pack_id"],
        "name": metadata["name"],
        "version": metadata["rule_pack_version"],
        "checksum": {
            "algorithm": checksum["algorithm"],
            "canonicalization": checksum["canonicalization"],
            "payload_ref": {"ref_type": "rule_pack", "ref_id": metadata["rule_pack_id"]},
            "value": checksum["value"]
        },
        "source_notice": metadata["source_notice"],
        "redistribution_status": pack["classification"]["redistribution_status"],
        "completeness_status": "incomplete",
        "private_payload_redacted": true
    }))
    .expect("demo rule-pack reference deserializes")
}

#[test]
fn demo_rule_pack_name_version_and_checksum_render() {
    let mut input = fixture_input();
    input.calculation_report.rule_pack_refs = vec![demo_rule_pack_ref()];
    let outcome = render_calculation_report(&input);
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    assert!(outcome.html.contains(
        "<td>invented_demo_rule_pack</td><td>Invented Demonstration Rule Pack</td><td>0.3.0</td>"
    ));
    assert!(outcome
        .html
        .contains("c96d28d94a1d4eee99ae2f501c3d4d5748fb81bfa7feb034cc8d96d60651e68f"));
    let json = serde_json::to_value(&input.calculation_report.rule_pack_refs[0]).expect("serializes");
    assert_eq!(json["name"], "Invented Demonstration Rule Pack");
}

#[test]
fn blank_rule_pack_name_is_an_unsafe_reference() {
    let mut input = fixture_input();
    let mut reference = demo_rule_pack_ref();
    reference.name = Some("  ".to_string());
    input.calculation_report.rule_pack_refs = vec![reference];
    let outcome = render_calculation_report(&input);
    assert!(outcome
        .blocking_reasons
        .iter()
        .any(|reason| reason == "report validation: REPORT-RULE-PACK-REF-UNSAFE"));
}

// ---------------------------------------------------------------------------
// W-11 (DEL-08-01 Design `exact-route-report-sections.md` §3.2-§3.5, §4.2 and
// §7, slice (a)): the exact-route block, its admission binding and composed
// standing line, the exact limitation entries, Library Records, and the
// byte identity of every input without these fields.
// ---------------------------------------------------------------------------

#[path = "common/exact_input.rs"]
mod exact_input;

use exact_input::{with_exact_route, BYTES, DERIVATIVE, LOAD_REFERENCE_LINE, MANIFEST, MODEL, PRESSURE_3, RECEIVED, WITHHELD};
use open_pipe_stress_report_renderer::exact_statements::{exact_statement_table, producer_sha256, EXACT_STATEMENT_COUNT};
use open_pipe_stress_report_renderer::{
    exact_route_blocking_reasons, exact_standing_line, EXACT_ADMISSION_BINDING_MISMATCH, EXACT_HEADLINES_HEADER,
    EXACT_HEADLINES_PARAGRAPH, EXACT_HEADLINES_SUBHEADING, EXACT_HEADLINE_UNREADABLE, EXACT_LIMITATION_UNREGISTERED,
    EXACT_ROUTE_SUBHEADING, NOT_AVAILABLE,
};

/// The base commit's canonical HTML hashes of the existing invented inputs,
/// captured on main without W-11 (`aed4de9fbd`): the fields' absence keeps
/// their bytes. The private input's hash carries W-17's rule-check section
/// (#1629); the base and public hashes equal their `3a104e1e71` captures.
/// Release exit criterion 18 (DEL-08-01 REQ-024) re-pinned all three: each document
/// differs from its former capture (a137f51d…, e962c4ae…, 43f9ac50…) only by the
/// frame's two integrity-bound lines of a report with no standing record.
const BASE_HTML_SHA256: &str = "8efb24da73db378d35c59f5e57f2aa74dc3b5c6b88cc288a528d18bfbc825770";
const PRIVATE_HTML_SHA256: &str = "600333794d4814cc6dc52989cf895f139e6c9bfef8050d1c89ee8664d72f73ee";
const PUBLIC_HTML_SHA256: &str = "ca8d42681c026c31488f295797786dc9b84a7a4027002d04c019baa285895175";

const COVERAGE: &str = include_str!("../../../../fixtures/reports/exact_route_limitations.json");

fn exact_input() -> RenderableReportInput {
    let mut input = with_exact_route(fixture_input());
    input.report_context = Some(invented_report_context(ReportExportContext::LocalPrivate));
    input
}

fn has_reason(outcome: &open_pipe_stress_report_renderer::RenderOutcome, reason: &str) -> bool {
    outcome.blocking_reasons.iter().any(|item| item == reason)
}

#[test]
fn existing_invented_inputs_render_byte_identical() {
    let base = fixture_input();
    let mut private = fixture_input();
    private.report_context = Some(invented_report_context(ReportExportContext::LocalPrivate));
    private.user_rule_checks = Some(invented_rule_check_run());
    let mut public = fixture_input();
    public.report_context = Some(invented_report_context(ReportExportContext::PublicReport));
    for (input, expected) in [(&base, BASE_HTML_SHA256), (&private, PRIVATE_HTML_SHA256), (&public, PUBLIC_HTML_SHA256)] {
        assert_eq!(render_calculation_report(input).sha256_hex, expected);
        // Absent fields serialize to nothing; explicit nulls and an empty
        // library list render the same bytes.
        let json = serde_json::to_value(input).unwrap();
        assert!(json.get("exact_route").is_none() && json.get("library_references").is_none());
        let mut nulls = json.clone();
        nulls["exact_route"] = serde_json::Value::Null;
        nulls["library_references"] = serde_json::Value::Null;
        let back: RenderableReportInput = serde_json::from_value(nulls).unwrap();
        assert_eq!(&back, input);
        let mut empty = input.clone();
        empty.library_references = Some(vec![]);
        assert_eq!(render_calculation_report(&empty).sha256_hex, expected);
    }
}

#[test]
fn exact_block_and_library_records_render_with_the_composed_standing_line() {
    let input = exact_input();
    let outcome = render_calculation_report(&input);
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    let html = &outcome.html;
    let binding = &input.exact_route.as_ref().unwrap().admission;
    let reading = format!(
        "read by the Rust reader for the result bound to this report in this session (received result sha256 {RECEIVED}, model sha256 {MODEL}, input manifest {} sha256 {MANIFEST}); its numerical health is stated at the start of Results and by load case",
        binding.input_manifest_ref
    );
    assert_eq!(exact_standing_line(binding), reading);
    let standing = escape_html(&reading);
    // DEL-08-01 REQ-024: the standing line, composed from the standing record, opens Results.
    let line = escape_html(&open_pipe_stress_report_renderer::standing::standing_line(input.numerical_standing.as_ref().unwrap()));
    let block = format!(
        "<h3>{EXACT_ROUTE_SUBHEADING}</h3>\n<p class=\"meta\">Semantic contract: {PRESSURE_3} · Numerical standing: {standing}</p>\n<p>{LOAD_REFERENCE_LINE}</p>\n<h3>{EXACT_HEADLINES_SUBHEADING}</h3>\n<table>\n<tr><th>Section basis</th><th>Stress maximum</th><th>Location</th><th>Source</th></tr>\n<tr><td>Nominal section (nominal wall)</td><td>41.3549 MPa</td><td>pipe:invented-span</td><td>result:invented-nominal-maximum</td></tr>\n<tr><td>Reduced section (wall minus mill tolerance and corrosion allowance)</td><td>{WITHHELD}</td><td>{NOT_AVAILABLE}</td><td>{NOT_AVAILABLE}</td></tr>\n</table>\n<p>{EXACT_HEADLINES_PARAGRAPH}</p>\n"
    );
    // At the start of the Results section, before the rows.
    assert!(html.contains(&format!("<h2>Results</h2>\n<p>{line}</p>\n{block}<table>\n<tr><th>Result</th>")), "{html}");
    assert!(html.contains("<h3>Library Records</h3>\n<table>\n<tr><th>Library kind</th><th>Library</th><th>Version</th><th>Record</th><th>Referenced by</th></tr>\n<tr><td>material</td><td>invented-material-library</td><td>sha256:7777777777777777777777777777777777777777777777777777777777777777</td><td>not recorded</td><td>material:invented-a, material:invented-b</td></tr>\n</table>\n"));
    let provenance = html.find("<h3>Provenance Notes</h3>").unwrap();
    assert!(html.find("<h3>Library Records</h3>").unwrap() > provenance);
    // Every exact limitation statement is in the Limitations table.
    for (_, statement) in exact_statement_table().unwrap().entries() {
        assert!(html.contains(&escape_html(statement)));
    }
    // The PRD §19.3 notice keeps its place; no exact-route text sits beside it.
    let boundary = html.find("<div class=\"boundary\">").unwrap();
    assert!(html.find(EXACT_ROUTE_SUBHEADING).unwrap() < boundary);
    // An exact report has no blocking linter finding.
    assert!(outcome.pre_render_findings.iter().all(|finding| !finding.blocking));
    assert!(outcome.post_render_findings.iter().all(|finding| !finding.blocking));
}

#[test]
fn each_binding_field_that_disagrees_with_the_report_refuses() {
    type Edit = fn(&mut RenderableReportInput);
    let cases: [(&str, Edit); 11] = [
        ("semantic_contract_id", |i| i.exact_route.as_mut().unwrap().semantic_contract_id = "openpipestress.result_semantics/0.3.0/pressure-source-1".into()),
        ("run_ref", |i| i.exact_route.as_mut().unwrap().admission.run_ref = "invented-other-run".into()),
        ("result_envelope_id", |i| i.exact_route.as_mut().unwrap().admission.result_envelope_id = "result-envelope:invented-other-run".into()),
        ("received_result_sha256", |i| i.exact_route.as_mut().unwrap().admission.received_result_sha256 = BYTES.into()),
        ("model_sha256", |i| i.calculation_report.model_input_summary.model_hash.value = DERIVATIVE.into()),
        ("input_manifest_ref", |i| i.exact_route.as_mut().unwrap().admission.input_manifest_ref = "invented-other-manifest".into()),
        ("input_manifest_sha256", |i| i.exact_route.as_mut().unwrap().admission.input_manifest_sha256 = MANIFEST[..63].into()),
        ("derivative_sha256", |i| i.exact_route.as_mut().unwrap().admission.derivative_sha256 = DERIVATIVE.replace('4', "A")),
        ("native_job_id", |i| i.exact_route.as_mut().unwrap().admission.native_job_id = " ".into()),
        ("received_bytes_sha256", |i| i.exact_route.as_mut().unwrap().admission.received_bytes_sha256 = "sha256:5555".into()),
        ("model_sha256", |i| {
            i.calculation_report.model_input_summary.model_hash.value = "invented-hash".into();
            i.exact_route.as_mut().unwrap().admission.model_sha256 = "invented-hash".into();
        }),
    ];
    for (field, edit) in cases {
        let mut input = exact_input();
        edit(&mut input);
        let outcome = render_calculation_report(&input);
        assert!(outcome.export_blocked, "{field}");
        let reason = format!("exact route: {EXACT_ADMISSION_BINDING_MISMATCH}: {field}");
        assert!(has_reason(&outcome, &reason), "{field}: {:?}", outcome.blocking_reasons);
        assert!(outcome.html.contains(&format!("Numerical standing: not stated ({EXACT_ADMISSION_BINDING_MISMATCH}: ")), "{field}");
        assert!(!outcome.html.contains("integrity checked (the Rust reader"), "{field}");
    }
}

// W-11 opening, observation 4 (owner, 2026-10-26: "#1648 I approve option A.";
// DEL-08-01 Design `exact-route-report-sections.md` §3.2, §6.3): beside an
// integrity warning in the Diagnostics, the standing line names it and points
// to it, and never reads only "integrity checked".

const PRESSURE_SOURCE_1_WITNESS: &str =
    include_str!("../../../../fixtures/reports/invented/exact_report_package_requests/pressure_source_1.json");
const POINTER: &str = "see the Diagnostics table under Warnings, Assumptions, And Provenance";

/// The witness request's report: the render input of the committed
/// pressure-source-1 (synthetic n05) witness.
fn pressure_source_1_report() -> RenderableReportInput {
    let witness: serde_json::Value = serde_json::from_str(PRESSURE_SOURCE_1_WITNESS).unwrap();
    serde_json::from_value(witness["request"]["report"].clone()).expect("the witness report reads")
}

/// The text after "Numerical standing: " in the exact block, HTML-escaped as rendered.
fn rendered_standing(html: &str) -> &str {
    let start = html.find("Numerical standing: ").expect("a standing line") + "Numerical standing: ".len();
    &html[start..start + html[start..].find("</p>").unwrap()]
}

#[test]
fn the_pressure_source_1_standing_line_states_its_integrity_warning_and_points_to_it() {
    let input = pressure_source_1_report();
    assert_eq!(open_pipe_stress_report_renderer::exact_integrity_warning_codes(&input), vec!["NUMERICAL_INTEGRITY_SENSITIVE".to_string()]);
    let outcome = render_calculation_report(&input);
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    let html = &outcome.html;
    let binding = &input.exact_route.as_ref().unwrap().admission;
    let expected = format!("integrity warning present in the Diagnostics: NUMERICAL_INTEGRITY_SENSITIVE ({POINTER}); {}", exact_standing_line(binding));
    assert_eq!(rendered_standing(html), escape_html(&expected));
    assert!(!html.contains("Numerical standing: integrity checked"), "never only \"integrity checked\" beside an integrity warning");
    // The pointer's target: the Diagnostics table carries the warning.
    let diagnostics = html.find("<h2>Warnings, Assumptions, And Provenance</h2>\n<h3>Diagnostics</h3>").expect("the Diagnostics table");
    assert!(html[diagnostics..].contains("<tr><td>NUMERICAL_INTEGRITY_SENSITIVE</td><td>warning</td>"));
    // Not a numerical-health line (§6.1): no such row, and the line is the block's meta paragraph.
    assert!(!html.contains("numerical-health:"));
    // The PDF emits the same section model: its Results block carries the same line.
    let results = open_pipe_stress_report_renderer::assemble_report_sections(&input).into_iter().find(|section| section.key == "results").unwrap();
    let standing_text = format!("Numerical standing: {expected}");
    assert!(results.blocks.iter().any(|block| matches!(block, open_pipe_stress_report_renderer::SectionBlock::Paragraph { text, meta: true } if text.ends_with(&standing_text))));
}

#[test]
fn every_integrity_warning_is_named_and_a_passed_check_alone_keeps_the_line() {
    let witness = pressure_source_1_report();
    let sensitive = witness.report_sections.diagnostics.iter().find(|item| item.code == "NUMERICAL_INTEGRITY_SENSITIVE").unwrap().clone();
    let with = |entries: &[(&str, sections::Severity)]| {
        let mut input = exact_input();
        for (code, severity) in entries {
            let mut diagnostic = sensitive.clone();
            diagnostic.code = code.to_string();
            diagnostic.severity = *severity;
            input.report_sections.diagnostics.push(diagnostic);
        }
        input
    };
    let plain = exact_standing_line(&exact_input().exact_route.unwrap().admission);
    // No integrity warning: the line is byte-identical to the line without diagnostics.
    for entries in [&[][..], &[("NUMERICAL_INTEGRITY_CHECKS_PASSED", sections::Severity::Info)][..], &[("LOAD_CATEGORY_PREVIEW_MAPPED", sections::Severity::Warning)][..]] {
        let outcome = render_calculation_report(&with(entries));
        assert_eq!(rendered_standing(&outcome.html), escape_html(&plain), "{entries:?}");
    }
    // Each integrity warning, whatever its severity, and a passed code out of its `info` severity.
    for (code, severity) in [
        ("NUMERICAL_INTEGRITY_SENSITIVE", sections::Severity::Warning),
        ("NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED", sections::Severity::Warning),
        ("NUMERICAL_INTEGRITY_UNRESOLVED", sections::Severity::Blocking),
        ("NUMERICAL_INTEGRITY_FAILED", sections::Severity::Blocking),
        ("NUMERICAL_INTEGRITY_SENSITIVE", sections::Severity::Info),
        ("NUMERICAL_INTEGRITY_CHECKS_PASSED", sections::Severity::Warning),
    ] {
        let outcome = render_calculation_report(&with(&[(code, severity)]));
        assert_eq!(
            rendered_standing(&outcome.html),
            format!("integrity warning present in the Diagnostics: {code} ({POINTER}); {}", escape_html(&plain)),
            "{code} {severity:?}"
        );
    }
    // Several: each code once, in the Diagnostics table's order (blocking first).
    let outcome = render_calculation_report(&with(&[
        ("NUMERICAL_INTEGRITY_SENSITIVE", sections::Severity::Warning),
        ("NUMERICAL_INTEGRITY_CHECKS_PASSED", sections::Severity::Info),
        ("NUMERICAL_INTEGRITY_SENSITIVE", sections::Severity::Warning),
        ("NUMERICAL_INTEGRITY_FAILED", sections::Severity::Blocking),
    ]));
    assert_eq!(
        rendered_standing(&outcome.html),
        format!("integrity warnings present in the Diagnostics: NUMERICAL_INTEGRITY_FAILED, NUMERICAL_INTEGRITY_SENSITIVE ({POINTER}); {}", escape_html(&plain))
    );
    // A binding that does not hold states no standing, warning or not (unchanged).
    let mut mismatched = with(&[("NUMERICAL_INTEGRITY_SENSITIVE", sections::Severity::Warning)]);
    mismatched.exact_route.as_mut().unwrap().admission.run_ref = "invented-other-run".into();
    let outcome = render_calculation_report(&mismatched);
    assert!(has_reason(&outcome, &format!("exact route: {EXACT_ADMISSION_BINDING_MISMATCH}: run_ref")));
    assert_eq!(rendered_standing(&outcome.html), format!("not stated ({EXACT_ADMISSION_BINDING_MISMATCH}: run_ref)"));
    // A report without exact_route has no standing line, warning or not.
    let mut pressure_free = with(&[("NUMERICAL_INTEGRITY_SENSITIVE", sections::Severity::Warning)]);
    pressure_free.exact_route = None;
    assert!(!render_calculation_report(&pressure_free).html.contains("Numerical standing"));
}

#[test]
fn exact_limitation_entries_outside_the_table_or_without_exact_route_refuse() {
    let coverage: serde_json::Value = serde_json::from_str(COVERAGE).unwrap();
    let source_paragraph = coverage["lists"][0]["limitations"][8].as_str().unwrap().to_string();
    let run = "invented-run";
    let first = format!("limitation:{run}:exact:1");
    // A statement outside the table: the producer's whole source paragraph,
    // and an invented text.
    for statement in [source_paragraph.as_str(), "An invented limitation statement."] {
        let mut input = exact_input();
        input.report_sections.limitations[1].statement = statement.to_string();
        assert_eq!(input.report_sections.limitations[1].limitation_id, first);
        let outcome = render_calculation_report(&input);
        assert!(outcome.export_blocked);
        assert!(has_reason(&outcome, &format!("exact limitations: {EXACT_LIMITATION_UNREGISTERED}: {first}: the statement is not a reviewed exact-route statement")), "{:?}", outcome.blocking_reasons);
    }
    // Entries an id does not place in this run's exact series.
    for id in [format!("limitation:{run}:exact:0"), format!("limitation:{run}:exact:x"), "limitation:invented-other-run:exact:1".to_string()] {
        let mut input = exact_input();
        input.report_sections.limitations[1].limitation_id = id.clone();
        let outcome = render_calculation_report(&input);
        assert!(has_reason(&outcome, &format!("exact limitations: {EXACT_LIMITATION_UNREGISTERED}: {id}: the entry id is not an exact-route limitation id of this report's run")), "{id}");
    }
    // Exact entries without exact_route, each refused.
    let mut input = exact_input();
    input.exact_route = None;
    let outcome = render_calculation_report(&input);
    let refused = outcome
        .blocking_reasons
        .iter()
        .filter(|reason| reason.contains(EXACT_LIMITATION_UNREGISTERED) && reason.ends_with("an exact-route limitation entry without an exact_route section"))
        .count();
    assert_eq!(refused, EXACT_STATEMENT_COUNT + 1, "every table statement and the profile reference");
    // A malformed statement table refuses every exact statement.
    let input = exact_input();
    let reasons = exact_route_blocking_reasons(&input, Err("REPORT-EXACT-STATEMENT-TABLE-INVALID: invented"));
    assert_eq!(reasons.len(), EXACT_STATEMENT_COUNT);
    assert!(reasons.iter().all(|reason| reason.contains(EXACT_LIMITATION_UNREGISTERED) && reason.ends_with("REPORT-EXACT-STATEMENT-TABLE-INVALID: invented")));
    assert!(exact_route_blocking_reasons(&input, exact_statement_table()).is_empty());
    // The table keys producer strings by digest; the source paragraph has one.
    assert!(exact_statement_table().unwrap().statement_for(&producer_sha256(&source_paragraph)).is_some());
}

#[test]
fn headlines_out_of_basis_order_refuse() {
    for edit in [
        (|route: &mut open_pipe_stress_report_renderer::ExactRouteSection| route.headlines.reverse()) as fn(&mut _),
        |route| {
            route.headlines.pop();
        },
        |route| route.headlines[1].basis = "governing".to_string(),
    ] {
        let mut input = exact_input();
        edit(input.exact_route.as_mut().unwrap());
        let outcome = render_calculation_report(&input);
        assert!(outcome.export_blocked);
        assert!(outcome.blocking_reasons.iter().any(|reason| reason.starts_with(&format!("exact route: {EXACT_HEADLINE_UNREADABLE}"))));
    }
}

#[test]
fn an_unknown_field_in_the_new_structs_refuses() {
    let input = exact_input();
    let json = serde_json::to_value(&input).unwrap();
    let back: RenderableReportInput = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(back, input);
    assert_eq!(render_calculation_report(&back).sha256_hex, render_calculation_report(&input).sha256_hex);
    for pointer in ["/exact_route", "/exact_route/admission", "/exact_route/headlines/0", "/library_references/0"] {
        let mut changed = json.clone();
        changed.pointer_mut(pointer).unwrap().as_object_mut().unwrap().insert("standing".to_string(), "invented".into());
        let error = serde_json::from_value::<RenderableReportInput>(changed).unwrap_err().to_string();
        assert!(error.contains("unknown field"), "{pointer}: {error}");
    }
}

#[test]
fn exact_route_texts_pass_the_claims_check() {
    // The claim-litany vocabulary the exact-route texts must not use.
    const LITANY: [&str; 11] = [
        "certif", "seal", "authenticat", "code-compliance", "code compliance", "professional", "approval", "approve",
        "endorse", "release-readiness", "production-readiness",
    ];
    let input = exact_input();
    let binding = &input.exact_route.as_ref().unwrap().admission;
    let mut texts = vec![
        exact_standing_line(binding),
        open_pipe_stress_report_renderer::exact_integrity_warning_lead(&["NUMERICAL_INTEGRITY_SENSITIVE".to_string()]).unwrap(),
        open_pipe_stress_report_renderer::exact_integrity_warning_lead(&["NUMERICAL_INTEGRITY_FAILED".to_string(), "NUMERICAL_INTEGRITY_SENSITIVE".to_string()]).unwrap(),
        format!("not stated ({EXACT_ADMISSION_BINDING_MISMATCH}: model_sha256)"),
        EXACT_ROUTE_SUBHEADING.to_string(),
        EXACT_HEADLINES_SUBHEADING.to_string(),
        EXACT_HEADLINES_PARAGRAPH.to_string(),
        NOT_AVAILABLE.to_string(),
        "Library Records".to_string(),
    ];
    texts.extend(EXACT_HEADLINES_HEADER.iter().map(|text| text.to_string()));
    texts.extend(exact_route_blocking_reasons(&{
        let mut changed = exact_input();
        changed.exact_route = None;
        changed
    }, exact_statement_table()));
    for text in texts {
        let folded = text.to_lowercase();
        assert!(!folded.contains("acceptance"), "{text}");
        assert!(LITANY.iter().filter(|term| folded.contains(*term)).count() < 3, "{text}");
        assert!(text.chars().all(|ch| (' '..='~').contains(&ch) || ('\u{a0}'..='\u{ff}').contains(&ch)), "{text}");
    }
}

// --- Rule-pack format 0.5.0: one outcome per check and load case (DEL-06-01
// Design `rule-pack-0.5.0.md` §2.7, §6) -------------------------------------

fn outcome_on(check_id: &str, ref_type: &str, ref_id: &str, status: UserRuleCheckStatus) -> UserRuleCheckOutcome {
    UserRuleCheckOutcome {
        check_id: check_id.to_string(),
        basis_ref: Some(UserRuleCheckBasisRef { ref_type: ref_type.to_string(), ref_id: ref_id.to_string() }),
        status,
        missing_inputs: vec![],
    }
}

#[test]
fn one_check_on_two_load_cases_lists_both_named_with_the_count_scope_note() {
    let mut input = fixture_input();
    input.report_context = Some(invented_report_context(ReportExportContext::LocalPrivate));
    let mut run = invented_rule_check_run();
    run.aggregate_status = UserRuleCheckStatus::UserRuleFailed;
    run.checks = vec![
        outcome_on("invented-check-a", "load_case", "load:L-100", UserRuleCheckStatus::UserRuleChecked),
        outcome_on("invented-check-a", "combination", "combo:C-1", UserRuleCheckStatus::UserRuleFailed),
    ];
    input.user_rule_checks = Some(run);
    let outcome = render_calculation_report(&input);
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    let html = &outcome.html;
    assert!(html.contains("<th>Check</th><th>Load case or combination</th><th>Status</th><th>Missing inputs</th>"), "{html}");
    assert!(html.contains(
        "<td>invented-check-a</td><td>load_case load:L-100</td><td>User-rule-check authority · User-rule checked (USER_RULE_CHECKED)</td><td>none</td>"
    ));
    assert!(html.contains(
        "<td>invented-check-a</td><td>combination combo:C-1</td><td>User-rule-check authority · User-rule failed (USER_RULE_FAILED)</td><td>none</td>"
    ));
    // The headline is unchanged; the note says what its counts count, once.
    assert!(html.contains("Aggregate status: User-rule-check authority · User-rule failed (USER_RULE_FAILED)"));
    assert_eq!(html.matches(USER_RULE_CHECK_COUNT_SCOPE_NOTE).count(), 1);
    assert_eq!(
        USER_RULE_CHECK_COUNT_SCOPE_NOTE,
        "Counts are per check and load case or combination; one check can contribute more than once."
    );
}

#[test]
fn an_outcome_recorded_without_basis_ref_renders_load_case_not_recorded() {
    // A 2.0.0 renderer input written before the member existed still reads.
    let mut value: serde_json::Value = serde_json::to_value(fixture_input()).unwrap();
    value["report_context"] = serde_json::to_value(invented_report_context(ReportExportContext::LocalPrivate)).unwrap();
    value["user_rule_checks"] = serde_json::json!({
        "rule_pack_id": "invented-rule-pack",
        "grammar_version": "1.0.0",
        "aggregate_status": "USER_RULE_CHECKED",
        "checks": [{"check_id": "invented-check-a", "status": "USER_RULE_CHECKED", "missing_inputs": []}]
    });
    let input: RenderableReportInput = serde_json::from_value(value).expect("an input without basis_ref reads");
    assert_eq!(input.user_rule_checks.as_ref().unwrap().checks[0].basis_ref, None);
    let outcome = render_calculation_report(&input);
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    assert!(outcome.html.contains(
        "<td>invented-check-a</td><td>load case not recorded</td><td>User-rule-check authority · User-rule checked (USER_RULE_CHECKED)</td><td>none</td>"
    ));
    // An absent member is not written back.
    let written = serde_json::to_value(&input).unwrap();
    assert!(written["user_rule_checks"]["checks"][0].get("basis_ref").is_none());
}

#[test]
fn an_empty_or_unknown_recorded_basis_blocks_export() {
    for (ref_type, ref_id) in [("load_case", " "), ("load_case", ""), ("support", "load:L-100")] {
        let mut input = fixture_input();
        input.report_context = Some(invented_report_context(ReportExportContext::LocalPrivate));
        let mut run = invented_rule_check_run();
        run.checks = vec![outcome_on("invented-check-a", ref_type, ref_id, UserRuleCheckStatus::UserRuleChecked)];
        run.aggregate_status = UserRuleCheckStatus::UserRuleChecked;
        input.user_rule_checks = Some(run);
        let outcome = render_calculation_report(&input);
        assert!(outcome.export_blocked, "{ref_type} {ref_id:?}");
        assert!(outcome
            .blocking_reasons
            .iter()
            .any(|reason| reason == "report context: USER-RULE-CHECK-BASIS-REF-INVALID"), "{:?}", outcome.blocking_reasons);
    }
}

// ---------------------------------------------------------------------------
// W-11 slice (c) (DEL-08-01 Design `exact-route-report-sections.md` §4.3,
// §6.2): FR-REP-003 records by disposition and context. The renderer refuses
// a record the library import and the package save block (`quarantined`,
// `rejected`; `protected_suspected` through the section validation), an
// `unknown` redistribution status through the section validation, the same
// rules on a library reference's record, an assumption's own blocking review,
// and any private record outside the local-private context. A `private_only`
// record renders only under `local_private`.
// ---------------------------------------------------------------------------

use open_pipe_stress_report_renderer::{
    provenance_disposition_blocking_reasons, LibraryReference, REPORT_PROVENANCE_CONTEXT_NOT_LOCAL_PRIVATE,
    REPORT_PROVENANCE_DISPOSITION_BLOCKED,
};

const REMEDIATION: &str = "review that record's disposition in the model before reporting";
const VALUE_ID: &str = "material-provenance:material:invented-steel";

fn private_record(review: sections::ReviewStatus, redistribution: sections::RedistributionStatus) -> sections::Provenance {
    sections::Provenance {
        source_name: "Invented material datasheet".to_string(),
        source_location: "invented-datasheet-shelf".to_string(),
        source_license: "invented-license".to_string(),
        contributor: "invented contributor".to_string(),
        contributor_certification: "invented certification".to_string(),
        redistribution_status: redistribution,
        review_status: review,
        privacy_classification: sections::PrivacyClassification::PrivateProjectData,
    }
}

/// The fixture input with one material record (note and value), under
/// `context` (`None`: no report context).
fn with_material_record(record: sections::Provenance, context: Option<ReportExportContext>) -> RenderableReportInput {
    let mut input = fixture_input();
    input.report_context = context.map(invented_report_context);
    let value_review = record.review_status;
    input.report_sections.provenance_notes.push(record.clone());
    input.report_sections.user_supplied_values.push(sections::UserSuppliedValue {
        value_id: VALUE_ID.to_string(),
        value_category: "report_metadata".to_string(),
        source: sections::Reference::new("material", "material:invented-steel"),
        quantity: None,
        provenance: record,
        privacy_classification: sections::PrivacyClassification::PrivateProjectData,
        required_for: vec![sections::RequiredFor::Reporting, sections::RequiredFor::HumanReview],
        review_status: value_review,
        missing_data_finding: false,
    });
    input
}

fn disposition_reasons(outcome: &open_pipe_stress_report_renderer::RenderOutcome) -> Vec<&str> {
    outcome
        .blocking_reasons
        .iter()
        .map(String::as_str)
        .filter(|reason| reason.starts_with("report provenance: ") || reason.starts_with("library references: "))
        .collect()
}

fn blocked(place: &str, status: &str) -> String {
    format!("report provenance: {REPORT_PROVENANCE_DISPOSITION_BLOCKED} ({place} review_status {status}; {REMEDIATION})")
}

#[test]
fn fr_rep_003_records_render_only_locally_and_refuse_blocking_dispositions_in_every_context() {
    use sections::RedistributionStatus as R;
    use sections::ReviewStatus as V;
    let local = Some(ReportExportContext::LocalPrivate);
    for review in [V::Pending, V::Accepted] {
        let outcome = render_calculation_report(&with_material_record(private_record(review, R::PrivateOnly), local));
        assert!(!outcome.export_blocked, "{review:?}: {:?}", outcome.blocking_reasons);
        assert!(outcome.html.contains(VALUE_ID));
        assert!(outcome.html.contains("Invented material datasheet"));
    }
    // Outside local_private (public_report, or no context at all) private
    // record content refuses, whatever its review.
    for (context, named) in [(Some(ReportExportContext::PublicReport), "public_report"), (None, "not recorded")] {
        for review in [V::Pending, V::Accepted] {
            let outcome = render_calculation_report(&with_material_record(private_record(review, R::PrivateOnly), context));
            assert!(outcome.export_blocked, "{named} {review:?}");
            assert_eq!(
                disposition_reasons(&outcome),
                [format!("report provenance: {REPORT_PROVENANCE_CONTEXT_NOT_LOCAL_PRIVATE} (private record content at provenance_notes[2] under export context {named}; render it only under the local-private selection)")]
            );
        }
        // An invented public fixture still renders publicly.
        let mut public = fixture_input();
        public.report_context = context.map(invented_report_context);
        assert!(!render_calculation_report(&public).export_blocked, "{named}");
    }
    for context in [local, Some(ReportExportContext::PublicReport), None] {
        for (review, status) in [(V::Quarantined, "quarantined"), (V::Rejected, "rejected")] {
            let input = with_material_record(private_record(review, R::PrivateOnly), context);
            let outcome = render_calculation_report(&input);
            assert!(outcome.export_blocked, "{status}");
            let reasons = disposition_reasons(&outcome);
            assert_eq!(
                reasons[..3],
                [blocked("provenance_notes[2]", status), blocked("user_supplied_values[1].provenance", status), blocked("user_supplied_values[1]", status)],
                "{status}"
            );
            assert_eq!(reasons.len(), if context == local { 3 } else { 4 });
            // The value's own status blocks even where its record does not.
            let mut value_only = fixture_input();
            value_only.report_sections.user_supplied_values[0].review_status = review;
            assert_eq!(
                provenance_disposition_blocking_reasons(&value_only),
                [blocked("user_supplied_values[0]", status)]
            );
        }
        // protected_suspected: the section validation refuses in every context.
        let outcome = render_calculation_report(&with_material_record(private_record(V::Pending, R::ProtectedSuspected), context));
        assert!(outcome.export_blocked);
        assert!(has_reason(&outcome, "section validation: REPORT_SECTION_PROTECTED_CONTENT_SUSPECTED"), "{:?}", outcome.blocking_reasons);
        // unknown: blocks outside local_private (owner ruling "C1 b").
        if context != local {
            let outcome = render_calculation_report(&with_material_record(private_record(V::Pending, R::Unknown), context));
            assert!(outcome.export_blocked);
            assert!(has_reason(&outcome, "section validation: REPORT_SECTION_PROVENANCE_UNRESOLVED"), "{:?}", outcome.blocking_reasons);
        }
    }
}

/// Owner ruling on #1639 ("C1 b, C2 a", owner, 2026-10-26): the same record
/// with an unresolved (`unknown` or `TBD`) status renders in a local-private
/// report with a non-blocking warning in the warnings section naming the
/// record and the field, and blocks under `public_report` and without a
/// context. This fails without the context split.
#[test]
fn an_unresolved_record_warns_in_local_private_and_blocks_elsewhere() {
    use sections::PrivacyClassification as P;
    use sections::RedistributionStatus as R;
    use sections::ReviewStatus as V;
    let cases: [(fn(&mut sections::Provenance), &str); 4] = [
        (|p| p.redistribution_status = R::Unknown, "redistribution status unknown"),
        (|p| p.redistribution_status = R::Tbd, "redistribution status TBD"),
        (|p| p.review_status = V::Tbd, "review status TBD"),
        (|p| p.privacy_classification = P::Tbd, "privacy classification TBD"),
    ];
    for (edit, field) in cases {
        let mut record = private_record(V::Pending, R::PrivateOnly);
        edit(&mut record);
        let local = render_calculation_report(&with_material_record(record.clone(), Some(ReportExportContext::LocalPrivate)));
        assert!(!local.export_blocked, "{field}: {:?}", local.blocking_reasons);
        let row = format!(
            "<tr><td>REPORT_SECTION_PROVENANCE_UNRESOLVED</td><td>warning</td><td>user_supplied_value {VALUE_ID}: {field}; the source&#39;s status is not recorded, so this record&#39;s provenance is unresolved in this local-private report.</td>"
        );
        assert!(local.html.contains(&row), "{field}: {}", local.html);
        assert!(local.html.contains("<td>REPORT_SECTION_PROVENANCE_UNRESOLVED</td><td>warning</td><td>provenance Invented material datasheet: "), "{field}");
        assert!(local.section_validation_diagnostics.iter().all(|item| item.severity != "blocking"), "{field}");
        for context in [Some(ReportExportContext::PublicReport), None] {
            let refused = render_calculation_report(&with_material_record(record.clone(), context));
            assert!(refused.export_blocked, "{field} {context:?}");
            assert!(has_reason(&refused, "section validation: REPORT_SECTION_PROVENANCE_UNRESOLVED"), "{field} {context:?}: {:?}", refused.blocking_reasons);
        }
    }
    // A record without an unresolved status adds no warning row.
    let clean = render_calculation_report(&with_material_record(private_record(V::Pending, R::PrivateOnly), Some(ReportExportContext::LocalPrivate)));
    assert!(!clean.html.contains("REPORT_SECTION_PROVENANCE_UNRESOLVED"));
}

#[test]
fn an_assumption_with_a_blocking_review_refuses() {
    for (review, status) in [(sections::ReviewStatus::Quarantined, "quarantined"), (sections::ReviewStatus::Rejected, "rejected")] {
        let mut input = fixture_input();
        input.report_sections.assumptions.push(sections::Assumption {
            assumption_id: "assumption:invented-1".to_string(),
            owner: "invented owner".to_string(),
            source: sections::Reference::new("model", "invented-model"),
            affected_scope: sections::Reference::new("model", "invented-model"),
            statement: "Invented assumption.".to_string(),
            review_status: review,
            expiration_or_re_review_trigger: None,
            effect: sections::ReportEffect {
                mechanics_solve_qualified: true,
                user_rule_check_qualified: false,
                report_completeness: sections::ReportCompleteness::Qualified,
                human_review_required: true,
            },
            provenance: invented_section_provenance(),
        });
        let outcome = render_calculation_report(&input);
        assert!(outcome.export_blocked, "{status}");
        assert_eq!(disposition_reasons(&outcome), [blocked("assumptions[0]", status)]);
    }
}

#[test]
fn a_library_reference_record_is_judged_by_the_section_rules_and_the_disposition_rule() {
    let library = |provenance: sections::Provenance| LibraryReference {
        reference_id: "library-ref:1".to_string(),
        library_kind: "material".to_string(),
        library_id: "invented-material-library".to_string(),
        library_version: "not recorded".to_string(),
        record_id: "not recorded".to_string(),
        entity_refs: vec!["material:invented-steel".to_string()],
        provenance,
    };
    let mut clean = fixture_input();
    clean.report_context = Some(invented_report_context(ReportExportContext::LocalPrivate));
    clean.library_references = Some(vec![library(private_record(sections::ReviewStatus::Pending, sections::RedistributionStatus::PrivateOnly))]);
    assert!(provenance_disposition_blocking_reasons(&clean).is_empty());
    assert!(!render_calculation_report(&clean).export_blocked);
    let section_rule = |code: &str| format!("library references: {code} (library_references[0].provenance; {REMEDIATION})");
    let cases: [(fn(&mut sections::Provenance), String); 6] = [
        (|p| p.review_status = sections::ReviewStatus::Quarantined, blocked("library_references[0].provenance", "quarantined")),
        (|p| p.review_status = sections::ReviewStatus::Rejected, blocked("library_references[0].provenance", "rejected")),
        (|p| p.redistribution_status = sections::RedistributionStatus::ProtectedSuspected, section_rule("REPORT_SECTION_PROTECTED_CONTENT_SUSPECTED")),
        (|p| p.privacy_classification = sections::PrivacyClassification::ProtectedSuspected, section_rule("REPORT_SECTION_PROTECTED_CONTENT_SUSPECTED")),
        (|p| p.source_name = " ".to_string(), section_rule("REPORT_SECTION_PROVENANCE_INCOMPLETE")),
        (|p| p.review_status = sections::ReviewStatus::Rejected, blocked("library_references[0].provenance", "rejected")),
    ];
    for (edit, reason) in cases {
        let mut input = clean.clone();
        edit(&mut input.library_references.as_mut().unwrap()[0].provenance);
        let outcome = render_calculation_report(&input);
        assert!(outcome.export_blocked, "{reason}");
        assert_eq!(disposition_reasons(&outcome), [reason]);
    }
    // An unknown library record warns under local_private (owner ruling "C1
    // b") and blocks elsewhere, as a report-section record does.
    let mut unknown = clean.clone();
    unknown.library_references.as_mut().unwrap()[0].provenance.redistribution_status = sections::RedistributionStatus::Unknown;
    let local = render_calculation_report(&unknown);
    assert!(!local.export_blocked, "{:?}", local.blocking_reasons);
    assert!(local.html.contains("<td>REPORT_SECTION_PROVENANCE_UNRESOLVED</td><td>warning</td><td>library_reference library-ref:1 (referenced by material:invented-steel): redistribution status unknown; "));
    unknown.report_context = Some(invented_report_context(ReportExportContext::PublicReport));
    assert!(disposition_reasons(&render_calculation_report(&unknown)).contains(&section_rule("REPORT_SECTION_PROVENANCE_UNRESOLVED").as_str()));
    unknown.report_context = None;
    assert!(disposition_reasons(&render_calculation_report(&unknown)).contains(&section_rule("REPORT_SECTION_PROVENANCE_UNRESOLVED").as_str()));
    // A private library record outside local_private refuses too.
    let mut public = clean.clone();
    public.report_context = Some(invented_report_context(ReportExportContext::PublicReport));
    assert_eq!(
        disposition_reasons(&render_calculation_report(&public)),
        [format!("report provenance: {REPORT_PROVENANCE_CONTEXT_NOT_LOCAL_PRIVATE} (private record content at library_references[0].provenance under export context public_report; render it only under the local-private selection)")]
    );
}

#[test]
fn inputs_without_a_blocking_disposition_have_no_provenance_reason() {
    // The existing invented inputs (accepted, invented public records) and the
    // exact input (local private) carry none.
    assert!(provenance_disposition_blocking_reasons(&fixture_input()).is_empty());
    assert!(provenance_disposition_blocking_reasons(&exact_input()).is_empty());
}

/// The desktop builder's representative records (`renderedReport.test.tsx`
/// writes them; `tests/test_report_sections_provenance_records.py` validates
/// them against the schema).
const PROVENANCE_RECORDS: &str =
    include_str!("../../../../fixtures/reports/invented/report_sections_provenance_records.json");

#[test]
fn the_desktop_records_validate_and_refuse_only_their_blocking_dispositions() {
    let fixture: serde_json::Value = serde_json::from_str(PROVENANCE_RECORDS).unwrap();
    let records: sections::ReportSections = serde_json::from_value(fixture["report_sections"].clone()).expect("the desktop records deserialize");
    // A copied accepted review never makes a missing-data value accepted; the
    // only blocking section diagnostics are the nested protected_suspected
    // record's, carried from its provenance_record.
    let validation = sections::validate_report_sections(&records);
    assert!(
        validation.diagnostics.iter().all(|item| item.code != "REPORT_SECTION_MISSING_VALUE_MARKED_ACCEPTED"),
        "{:?}",
        validation.diagnostics
    );
    let blocking: Vec<(&str, &str)> = validation
        .diagnostics
        .iter()
        .filter(|item| item.severity == sections::Severity::Blocking)
        .map(|item| (item.code.as_str(), item.affected_object.ref_id.as_str()))
        .collect();
    assert_eq!(
        blocking,
        [
            ("REPORT_SECTION_PROTECTED_CONTENT_SUSPECTED", "Invented suspected table"),
            ("REPORT_SECTION_PROTECTED_CONTENT_SUSPECTED", "section-provenance:section:nested-suspected"),
        ]
    );
    let mut input = fixture_input();
    input.report_context = Some(invented_report_context(ReportExportContext::LocalPrivate));
    input.report_sections = records;
    let outcome = render_calculation_report(&input);
    assert!(outcome.export_blocked);
    assert_eq!(
        disposition_reasons(&outcome),
        [
            blocked("provenance_notes[2]", "quarantined"),
            blocked("provenance_notes[7]", "rejected"),
            blocked("provenance_notes[9]", "rejected"),
            blocked("provenance_notes[10]", "quarantined"),
            blocked("user_supplied_values[1].provenance", "quarantined"),
            blocked("user_supplied_values[1]", "quarantined"),
            blocked("user_supplied_values[6].provenance", "rejected"),
            blocked("user_supplied_values[6]", "rejected"),
            blocked("user_supplied_values[8].provenance", "rejected"),
            blocked("user_supplied_values[8]", "rejected"),
            blocked("user_supplied_values[9].provenance", "quarantined"),
            blocked("user_supplied_values[9]", "quarantined"),
        ]
    );
    assert!(outcome.blocking_reasons.iter().any(|reason| reason == "section validation: REPORT_SECTION_PROTECTED_CONTENT_SUSPECTED"));
    // Without the blocking records the same report renders.
    let blocks = |record: &sections::Provenance| {
        matches!(record.review_status, sections::ReviewStatus::Quarantined | sections::ReviewStatus::Rejected)
            || record.redistribution_status == sections::RedistributionStatus::ProtectedSuspected
    };
    let mut clean = input.clone();
    clean.report_sections.provenance_notes.retain(|note| !blocks(note));
    clean.report_sections.user_supplied_values.retain(|value| !blocks(&value.provenance));
    let rendered = render_calculation_report(&clean);
    assert!(!rendered.export_blocked, "{:?}", rendered.blocking_reasons);
    for text in ["material-provenance:material:accepted", "Invented accepted datasheet", "material provenance missing", "MATERIAL_PROVENANCE_MISSING"] {
        assert!(rendered.html.contains(text), "{text}");
    }
    // The same records under public_report refuse as private record content.
    let mut public = clean.clone();
    public.report_context = Some(invented_report_context(ReportExportContext::PublicReport));
    assert!(render_calculation_report(&public).blocking_reasons.iter().any(|reason| reason.contains(REPORT_PROVENANCE_CONTEXT_NOT_LOCAL_PRIVATE)));
}

/// Owner ruling on #1639 ("C1 b, C2 a", owner, 2026-10-26) and Codex review
/// round 2: a user-typed path in a record's `source_location` is shown as
/// written in a local-private report. A render refused for its provenance
/// records (under `public_report`, without a context, or for a blocking
/// disposition in any context) is metadata-only: no field of the outcome,
/// nor of the PDF emission, carries the record's text or the path.
#[test]
fn a_typed_path_stays_local() {
    use open_pipe_stress_report_renderer::WITHHELD_SECTION_MESSAGE;
    for path in ["/Users/invented-user/datasheets/steel-a.pdf", "C:/x.pdf"] {
        let mut record = private_record(sections::ReviewStatus::Pending, sections::RedistributionStatus::Unknown);
        record.source_location = path.to_string();
        let local = render_calculation_report(&with_material_record(record.clone(), Some(ReportExportContext::LocalPrivate)));
        assert!(!local.export_blocked && !local.content_withheld, "{:?}", local.blocking_reasons);
        assert!(local.html.contains(&format!("<td>{path}</td>")));
        let mut quarantined = record.clone();
        quarantined.review_status = sections::ReviewStatus::Quarantined;
        let refusals = [
            (with_material_record(record.clone(), Some(ReportExportContext::PublicReport)), REPORT_PROVENANCE_CONTEXT_NOT_LOCAL_PRIVATE),
            (with_material_record(record.clone(), None), REPORT_PROVENANCE_CONTEXT_NOT_LOCAL_PRIVATE),
            (with_material_record(quarantined, Some(ReportExportContext::LocalPrivate)), REPORT_PROVENANCE_DISPOSITION_BLOCKED),
        ];
        for (input, code) in refusals {
            let refused = render_calculation_report(&input);
            assert!(refused.export_blocked && refused.content_withheld, "{code}");
            assert!(refused.blocking_reasons.iter().any(|reason| reason.contains(code)), "{code}: {:?}", refused.blocking_reasons);
            assert_eq!(refused.html, "");
            assert!(refused.pre_render_findings.is_empty() && refused.post_render_findings.is_empty());
            assert!(refused.section_validation_diagnostics.iter().all(|item| item.message == WITHHELD_SECTION_MESSAGE));
            let text = serde_json::to_string(&refused).unwrap();
            for private in [path, "Invented material datasheet", "invented-datasheet-shelf", "invented-license", "invented contributor", "invented certification"] {
                assert!(!text.contains(private), "{code}: {private} in {text}");
            }
            // The reasons name the affected value and the member, and nothing of its text.
            assert!(text.contains("report provenance: "));
        }
    }
}

/// Authored text that ids may carry (Codex review round 3 of #1639): a long
/// path, a short path and private text.
pub const PRIVATE_ID_TEXTS: [&str; 3] = ["/Users/invented-user/private-datasheets/steel-a.pdf", "C:/x.pdf", "Invented Private Client Project"];

/// The fixture input with a quarantined record for each entity kind, whose
/// value ids carry the private texts, a quarantined assumption and a
/// quarantined library reference whose ids carry them too, under `context`.
fn with_private_ids(context: Option<ReportExportContext>) -> RenderableReportInput {
    let [long, short, text] = PRIVATE_ID_TEXTS;
    let mut input = fixture_input();
    input.report_context = context.map(invented_report_context);
    let quarantined = private_record(sections::ReviewStatus::Quarantined, sections::RedistributionStatus::PrivateOnly);
    for (kind, id) in [("material", long.to_string()), ("section", short.to_string()), ("component", text.to_string()), ("support", format!("{long}#{short}"))] {
        input.report_sections.user_supplied_values.push(sections::UserSuppliedValue {
            value_id: format!("{kind}-provenance:{kind}:{id}"),
            value_category: "report_metadata".to_string(),
            source: sections::Reference::new(kind, format!("{kind}:{id}")),
            quantity: None,
            provenance: quarantined.clone(),
            privacy_classification: sections::PrivacyClassification::PrivateProjectData,
            required_for: vec![sections::RequiredFor::Reporting],
            review_status: sections::ReviewStatus::Quarantined,
            missing_data_finding: false,
        });
    }
    input.report_sections.assumptions.push(sections::Assumption {
        assumption_id: format!("assumption:{text} {short}"),
        owner: text.to_string(),
        source: sections::Reference::new("model", long),
        affected_scope: sections::Reference::new("model", short),
        statement: text.to_string(),
        review_status: sections::ReviewStatus::Quarantined,
        expiration_or_re_review_trigger: None,
        effect: sections::ReportEffect {
            mechanics_solve_qualified: true,
            user_rule_check_qualified: false,
            report_completeness: sections::ReportCompleteness::Qualified,
            human_review_required: true,
        },
        provenance: invented_section_provenance(),
    });
    input.library_references = Some(vec![LibraryReference {
        reference_id: format!("library-ref:{short}"),
        library_kind: "material".to_string(),
        library_id: text.to_string(),
        library_version: "not recorded".to_string(),
        record_id: long.to_string(),
        entity_refs: vec![format!("material:{long}"), format!("support:{text}")],
        provenance: quarantined,
    }]);
    input
}

#[test]
fn authored_ids_never_enter_a_withheld_outcome() {
    for context in [Some(ReportExportContext::PublicReport), None, Some(ReportExportContext::LocalPrivate)] {
        let input = with_private_ids(context);
        let outcome = render_calculation_report(&input);
        assert!(outcome.export_blocked && outcome.content_withheld, "{context:?}");
        let text = serde_json::to_string(&outcome).unwrap();
        for private in PRIVATE_ID_TEXTS {
            assert!(!text.contains(private), "{context:?}: {private} in {text}");
        }
        // Positions and fields name every refusal.
        for reason in [
            blocked("user_supplied_values[1]", "quarantined"),
            blocked("user_supplied_values[4]", "quarantined"),
            blocked("assumptions[0]", "quarantined"),
            blocked("library_references[0].provenance", "quarantined"),
        ] {
            assert!(outcome.blocking_reasons.contains(&reason), "{context:?}: {reason} not in {:?}", outcome.blocking_reasons);
        }
    }
}

/// Codex review round 3 of #1639: the value-free decode is the whole decode
/// for every valid input, and refuses an invalid one by path and kind only.
#[test]
fn the_value_free_decode_equals_the_whole_decode() {
    use open_pipe_stress_report_renderer::decode_renderable_report_input;
    let mut nulls = serde_json::to_value(fixture_input()).unwrap();
    nulls["report_context"] = serde_json::Value::Null;
    nulls["exact_route"] = serde_json::Value::Null;
    nulls["unknown_top_level_member"] = serde_json::json!({"ignored": true});
    for value in [
        serde_json::to_value(fixture_input()).unwrap(),
        serde_json::to_value(exact_input()).unwrap(),
        serde_json::to_value(with_private_ids(Some(ReportExportContext::LocalPrivate))).unwrap(),
        nulls,
    ] {
        let whole: RenderableReportInput = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(decode_renderable_report_input(value).unwrap(), whole);
    }
    // The positional (array) form decodes as the whole decode reads it.
    let object = serde_json::to_value(fixture_input()).unwrap();
    let positional = serde_json::json!([object["report_title"], object["calculation_report"], object["report_sections"], object["result_rows"]]);
    let whole: RenderableReportInput = serde_json::from_value(positional.clone()).unwrap();
    assert_eq!(decode_renderable_report_input(positional.clone()).unwrap(), whole);
    let mut short_form = positional.clone();
    short_form.as_array_mut().unwrap().pop();
    assert!(serde_json::from_value::<RenderableReportInput>(short_form.clone()).is_err());
    assert_eq!(decode_renderable_report_input(short_form).unwrap_err(), "RENDER-INPUT-INVALID: invalid length at the input");
    let [long, short, _] = PRIVATE_ID_TEXTS;
    let mut bad = serde_json::to_value(fixture_input()).unwrap();
    bad["report_sections"]["user_supplied_values"][0]["provenance"]["redistribution_status"] = serde_json::json!(long);
    assert_eq!(
        decode_renderable_report_input(bad).unwrap_err(),
        "RENDER-INPUT-INVALID: unknown variant at report_sections.user_supplied_values[0].provenance.redistribution_status"
    );
    let mut bad = serde_json::to_value(with_private_ids(None)).unwrap();
    bad["library_references"][0]["provenance"]["privacy_classification"] = serde_json::json!(short);
    assert_eq!(
        decode_renderable_report_input(bad).unwrap_err(),
        "RENDER-INPUT-INVALID: unknown variant at library_references[0].provenance.privacy_classification"
    );
    let mut bad = serde_json::to_value(fixture_input()).unwrap();
    bad.as_object_mut().unwrap().remove("result_rows");
    assert_eq!(decode_renderable_report_input(bad).unwrap_err(), "RENDER-INPUT-INVALID: missing field at result_rows");
    assert_eq!(decode_renderable_report_input(serde_json::json!(long)).unwrap_err(), "RENDER-INPUT-INVALID: invalid type at the input");
}

// ---------------------------------------------------------------------------
// Readability (DEL-08-01 Design `exact-route-report-sections.md` §3.7, §6.3
// items 1-3): the Diagnostics evidence block, the display rule statement and
// the run-name note, on every route; the HTML and the PDF's section model
// carry them alike.
// ---------------------------------------------------------------------------

use open_pipe_stress_report_renderer::{
    assemble_report_sections, diagnostic_evidence_cell, display_rule_statement, run_name_note_text, SectionBlock,
    DESKTOP_FIXED_RUN_NAME, DIAGNOSTIC_EVIDENCE_SUBHEADING, DIAGNOSTIC_MESSAGE_TABLE_LIMIT, DISPLAY_RULE_STATEMENT,
    QUANTITY_DISPLAY_POLICY,
};

fn invented_diagnostic(code: &str, severity: sections::Severity, affected: &str, message: String) -> sections::Diagnostic {
    sections::Diagnostic {
        code: code.to_string(),
        class: sections::DiagnosticClass::AssumptionWarning,
        severity,
        source: sections::Reference::new("diagnostic_source", "core/product_physics"),
        affected_object: sections::Reference::new("affected_refs", affected),
        message,
        remediation: "Human review required: evaluate this diagnostic against its referenced results before any reliance.".to_string(),
        provenance: invented_section_provenance(),
    }
}

fn section<'a>(sections: &'a [open_pipe_stress_report_renderer::AssembledSection], key: &str) -> &'a [SectionBlock] {
    &sections.iter().find(|section| section.key == key).unwrap().blocks
}

#[test]
fn integrity_and_long_diagnostics_show_a_short_cell_and_their_full_text_as_evidence() {
    let integrity = format!("M03-INTEGRITY-v1 represented original-equation structural evidence for load case case:a: StructuralReport {{ {} }}", "x ".repeat(3000));
    let long = "y".repeat(DIAGNOSTIC_MESSAGE_TABLE_LIMIT + 1);
    let at_limit = "z".repeat(DIAGNOSTIC_MESSAGE_TABLE_LIMIT);
    let mut input = fixture_input();
    input.report_sections.diagnostics = vec![
        invented_diagnostic("NUMERICAL_INTEGRITY_CHECKS_PASSED", sections::Severity::Info, "case:a", integrity.clone()),
        invented_diagnostic("NUMERICAL_INTEGRITY_SENSITIVE", sections::Severity::Warning, "case:b", "short integrity text".to_string()),
        invented_diagnostic("LONG_INVENTED_NOTE", sections::Severity::Warning, "component:C-1", long.clone()),
        invented_diagnostic("AT_LIMIT_INVENTED_NOTE", sections::Severity::Warning, "component:C-2", at_limit.clone()),
    ];
    let outcome = render_calculation_report(&input);
    let html = &outcome.html;
    // The table order (sorted: class, affected object, code) numbers the evidence.
    let assembled = assemble_report_sections(&input);
    let blocks = section(&assembled, "warnings_assumptions_provenance");
    let SectionBlock::Table { rows, .. } = &blocks[1] else { panic!("the Diagnostics table") };
    let by_code = |code: &str| rows.iter().find(|row| row[0] == code).unwrap();
    // Every code stays in the table (the standing line's pointer stays true).
    assert_eq!(rows.len(), 4);
    // Table order (non-blocking, class, affected object, code), which numbers the evidence.
    let order: Vec<&str> = rows.iter().map(|row| row[0].as_str()).collect();
    assert_eq!(order, ["NUMERICAL_INTEGRITY_CHECKS_PASSED", "NUMERICAL_INTEGRITY_SENSITIVE", "LONG_INVENTED_NOTE", "AT_LIMIT_INVENTED_NOTE"]);
    let label_of = |code: &str| {
        let cell = &by_code(code)[2];
        cell.rsplit_once("full text: Diagnostic evidence ").map(|(_, label)| label.to_string())
    };
    let passed = label_of("NUMERICAL_INTEGRITY_CHECKS_PASSED").unwrap();
    let sensitive = label_of("NUMERICAL_INTEGRITY_SENSITIVE").unwrap();
    let long_label = label_of("LONG_INVENTED_NOTE").unwrap();
    assert_eq!(label_of("AT_LIMIT_INVENTED_NOTE"), None, "a message at the limit stays in the table");
    assert_eq!(by_code("AT_LIMIT_INVENTED_NOTE")[2], at_limit);
    assert_eq!(by_code("NUMERICAL_INTEGRITY_CHECKS_PASSED")[2], format!("Numerical integrity checks passed (load case case:a); full text: Diagnostic evidence {passed}"));
    assert_eq!(by_code("NUMERICAL_INTEGRITY_SENSITIVE")[2], format!("Numerical integrity sensitive (load case case:b); full text: Diagnostic evidence {sensitive}"));
    assert_eq!(by_code("LONG_INVENTED_NOTE")[2], format!("Long invented note (affected: component:C-1); full text: Diagnostic evidence {long_label}"));
    assert_eq!([passed.as_str(), sensitive.as_str(), long_label.as_str()], ["E1", "E2", "E3"]);
    // The section's last block: the subheading, then per label its heading and the message verbatim.
    let start = blocks.iter().position(|block| matches!(block, SectionBlock::Subheading { text } if text == DIAGNOSTIC_EVIDENCE_SUBHEADING)).unwrap();
    assert_eq!(blocks.len(), start + 1 + 2 * 3, "the evidence block is the section's last");
    for (index, (label, code, message, affected)) in [
        ("E1", "NUMERICAL_INTEGRITY_CHECKS_PASSED (info)", integrity.as_str(), "load case case:a"),
        ("E2", "NUMERICAL_INTEGRITY_SENSITIVE (warning)", "short integrity text", "load case case:b"),
        ("E3", "LONG_INVENTED_NOTE (warning)", long.as_str(), "affected: component:C-1"),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(blocks[start + 1 + 2 * index], SectionBlock::Paragraph { text: format!("{label}: {code}, {affected}"), meta: true });
        assert_eq!(blocks[start + 2 + 2 * index], SectionBlock::Paragraph { text: message.to_string(), meta: false }, "verbatim");
    }
    // The HTML carries the full text verbatim and the short cell, once each.
    assert!(html.contains(&format!("<h3>{DIAGNOSTIC_EVIDENCE_SUBHEADING}</h3>")));
    assert_eq!(html.matches(&escape_html(&integrity)).count(), 1);
    assert_eq!(html.matches(&long).count(), 1);
    assert!(html.contains(&format!("<td>Numerical integrity checks passed (load case case:a); full text: Diagnostic evidence {passed}</td>")));
    assert!(html.find(DIAGNOSTIC_EVIDENCE_SUBHEADING).unwrap() > html.find("<h3>Provenance Notes</h3>").unwrap());
    assert!(html.find(DIAGNOSTIC_EVIDENCE_SUBHEADING).unwrap() < html.find("<h2>Audit Manifest</h2>").unwrap());
    // No such diagnostic: no evidence block, and the table is as before.
    let plain = fixture_input();
    assert!(!render_calculation_report(&plain).html.contains(DIAGNOSTIC_EVIDENCE_SUBHEADING));
    let mut short = fixture_input();
    short.report_sections.diagnostics = vec![invented_diagnostic("SHORT_INVENTED_NOTE", sections::Severity::Warning, "component:C-1", "a short note".to_string())];
    let short_html = render_calculation_report(&short).html;
    assert!(short_html.contains("<tr><td>SHORT_INVENTED_NOTE</td><td>warning</td><td>a short note</td>"));
    assert!(!short_html.contains(DIAGNOSTIC_EVIDENCE_SUBHEADING));
    assert_eq!(
        diagnostic_evidence_cell(&invented_diagnostic("NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED", sections::Severity::Warning, "case:c", String::new()), "E7"),
        "Numerical integrity recovery basis unqualified (load case case:c); full text: Diagnostic evidence E7"
    );
}

/// DEL-04-07: the cancellation-screen exception's warning keeps its whole
/// message in its Diagnostics cell whatever its length (its code is in
/// `DIAGNOSTIC_MESSAGE_IN_TABLE_CODES`), while another message over the limit
/// still moves to the evidence block, numbered as before.
#[test]
fn the_cancellation_exception_warning_stays_whole_in_its_cell_whatever_its_length() {
    let code = "PRESSURE_REGION_CAP_REMAINDER_RETAINED";
    let sentence = "where it is 2.9802322387695313e-8 N; that force is not a bound on the resulting displacement.";
    let message = format!("In case case:{}, the retained remainder is largest at node node:{}, {sentence}", "c".repeat(400), "n".repeat(700));
    assert!(message.chars().count() > DIAGNOSTIC_MESSAGE_TABLE_LIMIT);
    let long = "y".repeat(DIAGNOSTIC_MESSAGE_TABLE_LIMIT + 1);
    let mut input = fixture_input();
    input.report_sections.diagnostics = vec![
        invented_diagnostic(code, sections::Severity::Warning, "case:P, region:P, node:N", message.clone()),
        invented_diagnostic("LONG_INVENTED_NOTE", sections::Severity::Warning, "component:C-1", long.clone()),
    ];
    let html = render_calculation_report(&input).html;
    // The rendered Diagnostics table's row for the warning: its Message cell is the whole message.
    let start = html.find("<h3>Diagnostics</h3>\n<table>\n").expect("the Diagnostics table");
    let table = &html[start..start + html[start..].find("</table>").unwrap()];
    let cell = |code: &str| {
        let opening = format!("<tr><td>{code}</td>");
        assert_eq!(table.matches(&opening).count(), 1, "{code}");
        let row = &table[table.find(&opening).unwrap()..];
        let row = &row[..row.find("</tr>").unwrap()];
        let cells = row.strip_prefix("<tr><td>").unwrap().strip_suffix("</td>").unwrap().split("</td><td>").map(str::to_string).collect::<Vec<_>>();
        assert_eq!(cells.len(), 4);
        cells[2].clone()
    };
    let warning = cell(code);
    assert!(warning.contains(sentence), "the force and the not-a-bound clause in the cell: {warning}");
    assert_eq!(warning, escape_html(&message));
    assert_eq!(cell("LONG_INVENTED_NOTE"), "Long invented note (affected: component:C-1); full text: Diagnostic evidence E1");
    // One evidence entry, the other long note's.
    let evidence = &html[html.find(&format!("<h3>{DIAGNOSTIC_EVIDENCE_SUBHEADING}</h3>")).unwrap()..];
    assert_eq!(evidence.matches("E1: ").count(), 1);
    assert!(!evidence.contains("E2: ") && !evidence.contains(code));
    assert_eq!(html.matches(&long).count(), 1);
    assert_eq!(html.matches(sentence).count(), 1);
}

/// The committed pressure-source-1 witness: its integrity diagnostic's text
/// is preserved verbatim in the evidence block, and the standing line's
/// pointer still finds its code in the Diagnostics table.
#[test]
fn the_witness_integrity_evidence_is_preserved_verbatim() {
    let input = pressure_source_1_report();
    let outcome = render_calculation_report(&input);
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    let html = &outcome.html;
    let sensitive = input.report_sections.diagnostics.iter().find(|item| item.code == "NUMERICAL_INTEGRITY_SENSITIVE").unwrap();
    assert!(sensitive.message.contains("StructuralReport {"));
    assert!(html.contains(&format!("<p>{}</p>", escape_html(&sensitive.message))));
    let diagnostics = html.find("<h3>Diagnostics</h3>").unwrap();
    let evidence = html.find(&format!("<h3>{DIAGNOSTIC_EVIDENCE_SUBHEADING}</h3>")).unwrap();
    let table = &html[diagnostics..evidence];
    assert!(table.contains("<tr><td>NUMERICAL_INTEGRITY_SENSITIVE</td><td>warning</td><td>Numerical integrity sensitive (load case "));
    assert!(!table.contains("StructuralReport {"), "the table carries no evidence dump");
    for diagnostic in &input.report_sections.diagnostics {
        assert!(html.contains(&escape_html(&diagnostic.message)), "{}: full text kept", diagnostic.code);
    }
}

#[test]
fn the_display_rule_is_stated_once_near_the_results_when_the_report_declares_it() {
    let mut input = exact_input();
    input.calculation_report.model_input_summary.unit_display_summary.as_mut().unwrap().quantity_display_policy = QUANTITY_DISPLAY_POLICY.to_string();
    assert_eq!(display_rule_statement(&input), Some(DISPLAY_RULE_STATEMENT));
    let html = render_calculation_report(&input).html;
    assert_eq!(html.matches(DISPLAY_RULE_STATEMENT).count(), 1);
    // At the start of the Results section, after the standing line (DEL-08-01 REQ-024) and
    // before the exact block and the rows.
    let line = open_pipe_stress_report_renderer::standing::standing_line(input.numerical_standing.as_ref().unwrap());
    assert!(html.contains(&format!("<h2>Results</h2>\n<p>{}</p>\n<p>{}</p>\n<h3>{EXACT_ROUTE_SUBHEADING}</h3>", escape_html(&line), escape_html(DISPLAY_RULE_STATEMENT))));
    let assembled = assemble_report_sections(&input);
    assert_eq!(section(&assembled, "results")[1], SectionBlock::Paragraph { text: DISPLAY_RULE_STATEMENT.to_string(), meta: false });
    // The policy text is shown verbatim in the Model Input Summary as before.
    assert!(html.contains(&escape_html(QUANTITY_DISPLAY_POLICY)));
    // A report declaring another policy (the committed invented fixture's) states none.
    let other = fixture_input();
    assert_eq!(display_rule_statement(&other), None);
    assert!(!render_calculation_report(&other).html.contains(DISPLAY_RULE_STATEMENT));
}

#[test]
fn the_fixed_desktop_run_name_is_stated_with_the_received_result_digest() {
    // Exact route: the received-result digest is the admission binding's.
    let mut input = fixture_input();
    input.report_sections.run_ref.ref_id = DESKTOP_FIXED_RUN_NAME.to_string();
    let exact = {
        let mut exact = with_exact_route(input.clone());
        exact.report_context = Some(invented_report_context(ReportExportContext::LocalPrivate));
        exact
    };
    let note = run_name_note_text(&exact).unwrap();
    assert_eq!(
        note,
        format!("Run name: {DESKTOP_FIXED_RUN_NAME} is the producer's fixed run name for every desktop solve, not an identity of this run; the report, result and limitation identifiers derived from it repeat across runs. This run is identified by its received result sha256 {RECEIVED}.")
    );
    let outcome = render_calculation_report(&exact);
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    assert!(outcome.html.contains(&format!("</p>\n<p class=\"meta\">{}</p>\n<div class=\"status-banner\">", escape_html(&note))), "in the header, after the meta line");
    // Pressure-free route: the same audit reference (result_envelope
    // result-envelope:<run>) carries the received result's digest.
    let mut pressure_free = input.clone();
    let mut received = pressure_free.calculation_report.audit_manifest_refs[0].clone();
    received.reference = open_pipe_stress_report_generator::Reference::new("result_envelope", format!("result-envelope:{DESKTOP_FIXED_RUN_NAME}"));
    received.checksum.value = MODEL.to_string();
    pressure_free.calculation_report.audit_manifest_refs.push(received);
    assert!(run_name_note_text(&pressure_free).unwrap().ends_with(&format!("This run is identified by its received result sha256 {MODEL}.")));
    // Without that reference the note says so.
    assert!(run_name_note_text(&input).unwrap().ends_with("This report records no received result sha256 that identifies the run."));
    // Another run name: no note, bytes unchanged.
    let other = fixture_input();
    assert_eq!(run_name_note_text(&other), None);
    assert_eq!(render_calculation_report(&other).sha256_hex, BASE_HTML_SHA256);
}

#[test]
fn the_readability_texts_pass_the_claims_check() {
    const LITANY: [&str; 11] = [
        "certif", "seal", "authenticat", "code-compliance", "code compliance", "professional", "approval", "approve",
        "endorse", "release-readiness", "production-readiness",
    ];
    let mut input = fixture_input();
    input.report_sections.run_ref.ref_id = DESKTOP_FIXED_RUN_NAME.to_string();
    let texts = [
        DISPLAY_RULE_STATEMENT.to_string(),
        QUANTITY_DISPLAY_POLICY.to_string(),
        DIAGNOSTIC_EVIDENCE_SUBHEADING.to_string(),
        run_name_note_text(&input).unwrap(),
        diagnostic_evidence_cell(&invented_diagnostic("NUMERICAL_INTEGRITY_SENSITIVE", sections::Severity::Warning, "case:a", String::new()), "E1"),
    ];
    for text in texts {
        let folded = text.to_lowercase();
        assert!(!folded.contains("acceptance"), "{text}");
        assert!(LITANY.iter().filter(|term| folded.contains(*term)).count() < 3, "{text}");
        assert!(text.chars().all(|ch| (' '..='~').contains(&ch) || ('\u{a0}'..='\u{ff}').contains(&ch)), "{text}");
    }
}

// --- W-18b (r2c): the user-released class rule, the notice and the rows
// (DEL-08-01 Design `report-user-release.md` §2.6, §4, §5.1) -----------------

fn invented_user_release_record() -> open_pipe_stress_report_renderer::UserReleaseRecord {
    use open_pipe_stress_report_renderer::*;
    UserReleaseRecord {
        record_kind: USER_RELEASE_RECORD_KIND.to_string(),
        record_version: USER_RELEASE_RECORD_VERSION.to_string(),
        statement: USER_RELEASE_STATEMENT.to_string(),
        statement_basis: USER_RELEASE_STATEMENT_BASIS.to_string(),
        standing: USER_RELEASE_STANDING.to_string(),
        scope: UserReleaseScope {
            scope_kind: USER_RELEASE_SCOPE_KIND.to_string(),
            report_id: "report:invented-run".to_string(),
            package_id: "desktop-user-released-report-invented-run".to_string(),
            user_released_data_class: USER_RELEASED_DATA_CLASS.to_string(),
            not_carried: USER_RELEASE_NOT_CARRIED.iter().map(|item| item.to_string()).collect(),
        },
        bound_to: UserReleaseBoundTo {
            model_ref: "invented-model".to_string(),
            model_document_sha256: "a".repeat(64),
            analysis_run_ref: "invented-run".to_string(),
            input_manifest_ref: format!("input-manifest:invented-model:{}", "b".repeat(64)),
            input_manifest_sha256: "b".repeat(64),
            result_envelope_id: "result-envelope:invented-run".to_string(),
            result_document_derivative_sha256: "c".repeat(64),
        },
        user_released_at: "2026-10-27T00:00:00Z".to_string(),
    }
}

/// The fixture input with one record whose class is `record`'s, under
/// `user_released_report` with a record.
fn user_released_with(record: sections::Provenance) -> RenderableReportInput {
    let mut input = with_material_record(record, Some(ReportExportContext::UserReleasedReport));
    input.report_context.as_mut().unwrap().user_release = Some(invented_user_release_record());
    input
}

fn context_refused(outcome: &open_pipe_stress_report_renderer::RenderOutcome) -> Option<&String> {
    outcome.blocking_reasons.iter().find(|reason| reason.contains("REPORT_PROVENANCE_CONTEXT_NOT_LOCAL_PRIVATE"))
}

#[test]
fn user_release_render_admits_only_the_user_released_class() {
    use sections::{PrivacyClassification as Privacy, RedistributionStatus as Redistribution, ReviewStatus as Review};
    // The session provenance's class (private_project_data, private_only,
    // pending) is the user-released class: it renders.
    let session = private_record(Review::Pending, Redistribution::PrivateOnly);
    let outcome = render_calculation_report(&user_released_with(session.clone()));
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    assert!(context_refused(&outcome).is_none());
    // A record of another non-public class is refused, naming the context.
    for class in [Privacy::PrivateRulePackData, Privacy::Redacted] {
        let mut other = session.clone();
        other.privacy_classification = class;
        let outcome = render_calculation_report(&user_released_with(other));
        let reason = context_refused(&outcome).unwrap_or_else(|| panic!("{class:?}: {:?}", outcome.blocking_reasons));
        assert!(reason.contains("under export context user_released_report"), "{reason}");
        assert!(outcome.content_withheld && outcome.html.is_empty());
    }
    // An unknown or TBD record stays report-blocking (C1 b).
    for redistribution in [Redistribution::Unknown, Redistribution::Tbd] {
        let outcome = render_calculation_report(&user_released_with(private_record(Review::Pending, redistribution)));
        assert!(outcome.export_blocked, "{redistribution:?}");
        assert!(outcome.blocking_reasons.iter().any(|reason| reason.contains("REPORT_SECTION_PROVENANCE_UNRESOLVED")), "{:?}", outcome.blocking_reasons);
    }
    // The same record without the record, or under public_report, is still refused.
    let mut no_record = user_released_with(session.clone());
    no_record.report_context.as_mut().unwrap().user_release = None;
    assert!(context_refused(&render_calculation_report(&no_record)).is_some());
    let public = with_material_record(session, Some(ReportExportContext::PublicReport));
    assert!(context_refused(&render_calculation_report(&public)).unwrap().contains("under export context public_report"));
}

#[test]
fn user_release_record_and_context_must_go_together() {
    let mut without = fixture_input();
    without.report_context = Some(invented_report_context(ReportExportContext::UserReleasedReport));
    let outcome = render_calculation_report(&without);
    assert!(outcome.blocking_reasons.iter().any(|reason| reason == "report context: REPORT-CONTEXT-USER-RELEASE-MISMATCH"), "{:?}", outcome.blocking_reasons);
    assert!(!outcome.html.contains("user-release-banner"));
    for context in [ReportExportContext::LocalPrivate, ReportExportContext::PublicReport] {
        let mut stray = fixture_input();
        stray.report_context = Some(invented_report_context(context));
        stray.report_context.as_mut().unwrap().user_release = Some(invented_user_release_record());
        let outcome = render_calculation_report(&stray);
        assert!(outcome.blocking_reasons.iter().any(|reason| reason == "report context: REPORT-CONTEXT-USER-RELEASE-MISMATCH"), "{context:?}");
        assert!(!outcome.html.contains("USER-RELEASED REPORT"), "{context:?}");
    }
}

#[test]
fn user_release_notice_and_rows_are_rendered_and_bound() {
    use open_pipe_stress_report_renderer::{user_release_notice_for, user_release_notice_text, USER_RELEASE_STATEMENT};
    let mut input = fixture_input();
    input.report_context = Some(invented_report_context(ReportExportContext::UserReleasedReport));
    input.report_context.as_mut().unwrap().user_release = Some(invented_user_release_record());
    let outcome = render_calculation_report(&input);
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    let record = invented_user_release_record();
    let notice = user_release_notice_text(&input).unwrap();
    assert_eq!(notice, user_release_notice_for(&record));
    for bound in [&record.bound_to.model_document_sha256, &record.bound_to.result_envelope_id, &record.bound_to.result_document_derivative_sha256, &record.user_released_at] {
        assert!(notice.contains(bound.as_str()), "{bound}");
    }
    let banner = format!("<div class=\"user-release-banner\" data-export-context=\"user_released_report\">{}</div>", escape_html(&notice));
    assert_eq!(outcome.html.matches(&banner).count(), 1);
    assert!(!outcome.html.contains("LOCAL PRIVATE REPORT") && !outcome.html.contains("content_binding"));
    for row in ["Report export context", "user_released_report", "User release statement", "User release time (application clock)", "User release bound to"] {
        assert!(outcome.html.contains(row), "{row}");
    }
    assert!(outcome.html.contains(&escape_html(USER_RELEASE_STATEMENT)));
    // Absent from every other render.
    assert_eq!(user_release_notice_text(&fixture_input()), None);
    // The record refuses an unknown member and takes no content_binding.
    let mut value = serde_json::to_value(&record).unwrap();
    value["content_binding"] = serde_json::json!({});
    assert!(serde_json::from_value::<open_pipe_stress_report_renderer::UserReleaseRecord>(value).is_err());
}

#[test]
fn user_release_record_form_defects_name_the_member() {
    let record = invented_user_release_record();
    assert_eq!(record.form_defect(), None);
    let cases: [(&str, fn(&mut open_pipe_stress_report_renderer::UserReleaseRecord)); 8] = [
        ("statement", |r| r.statement.push('!')),
        ("standing", |r| r.standing = "issued".to_string()),
        ("scope.not_carried", |r| { r.scope.not_carried.pop(); }),
        ("bound_to.model_document_sha256", |r| r.bound_to.model_document_sha256 = "A".repeat(64)),
        ("bound_to.result_document_derivative_sha256", |r| r.bound_to.result_document_derivative_sha256.pop().map(drop).unwrap_or(())),
        ("scope.report_id", |r| r.scope.report_id = " ".to_string()),
        ("user_released_at", |r| r.user_released_at = "2026-10-27T00:00:00.000Z".to_string()),
        ("user_released_at", |r| r.user_released_at = "2026-13-27T00:00:00Z".to_string()),
    ];
    for (member, edit) in cases {
        let mut edited = record.clone();
        edit(&mut edited);
        assert_eq!(edited.form_defect(), Some(member));
    }
}

#[test]
fn user_release_texts_pass_the_claims_check() {
    use open_pipe_stress_report_renderer::user_release_notice_for;
    const LITANY: [&str; 11] = [
        "certif", "seal", "authenticat", "code-compliance", "code compliance", "professional", "approval", "approve",
        "endorse", "release-readiness", "production-readiness",
    ];
    let notice = user_release_notice_for(&invented_user_release_record());
    let folded = notice.to_lowercase();
    assert!(LITANY.iter().filter(|term| folded.contains(*term)).count() < 3, "{notice}");
    for word in ["issued", "approved", "accepted", "certified", "released version", "release of swbpipe"] {
        assert!(!folded.contains(word), "{word}");
    }
}

// ---------------------------------------------------------------------------
// Report composition (DEL-08-01 Design `report-section-composer.md`, slice C2).

const COMPOSITION_VECTORS: &str = include_str!("../../../../fixtures/reports/invented/report_composition_vectors.json");

/// The composer vectors' rows, under a local-private context, with
/// `composition` (a JSON value) when given.
fn composed_input(composition: Option<serde_json::Value>) -> RenderableReportInput {
    let vectors: serde_json::Value = serde_json::from_str(COMPOSITION_VECTORS).unwrap();
    let mut input = fixture_input();
    input.report_context = Some(invented_report_context(ReportExportContext::LocalPrivate));
    input.result_rows = serde_json::from_value(vectors["rows"].clone()).unwrap();
    input.report_composition = composition.map(|value| serde_json::from_value(value).unwrap());
    input
}

fn composition_of(sections: &[(&str, serde_json::Value)]) -> serde_json::Value {
    serde_json::json!({
        "composition_version": "1.0.0",
        "sections": sections.iter().map(|(id, view)| serde_json::json!({"section_id": id, "cases": "all", "view": view})).collect::<Vec<_>>(),
    })
}

/// K2: without a composition, rows carrying the bound members render the
/// bytes of the same rows without them, so the members change no existing
/// output; and the pinned fixtures keep their hashes.
#[test]
fn bound_row_members_without_a_composition_change_no_byte() {
    let with_members = composed_input(None);
    let mut without = with_members.clone();
    for row in &mut without.result_rows {
        row.kind = None;
        row.entity_ref = None;
        row.value_text = None;
        row.unit = None;
    }
    let (left, right) = (render_calculation_report(&with_members), render_calculation_report(&without));
    assert!(!left.export_blocked, "{:?}", left.blocking_reasons);
    assert_eq!(left.html, right.html);
    assert!(!left.html.contains("Result rows shown"));
    assert!(!left.html.contains("Report Composition"));
    assert!(!left.html.contains("node:N-1"), "the entity is printed only in composed sections");
    // An absent composition serializes to nothing; null decodes to absent.
    let json = serde_json::to_value(&with_members).unwrap();
    assert!(json.get("report_composition").is_none());
    assert!(json["result_rows"][16].get("kind").is_none());
    let mut nulls = json.clone();
    nulls["report_composition"] = serde_json::Value::Null;
    let back: RenderableReportInput = serde_json::from_value(nulls).unwrap();
    assert_eq!(render_calculation_report(&back).html, left.html);
    assert_eq!(render_calculation_report(&fixture_input()).sha256_hex, BASE_HTML_SHA256);
}

/// K1: every governed section, the frame and the notice render under every
/// admitted subset of the catalogue, in two orders, unblocked.
#[test]
fn every_composition_keeps_the_frame_and_the_governed_sections() {
    use open_pipe_stress_report_renderer::composer::{CATALOGUE, RESULT_ROWS_ALL};
    // The result subsections; the model-input subsections (slice C5) are
    // covered by `every_model_input_composition_keeps_the_governed_sections`.
    let families: Vec<&str> = CATALOGUE.iter().filter(|entry| entry.parent == "results").map(|entry| entry.id).filter(|id| *id != RESULT_ROWS_ALL).collect();
    let mut compositions: Vec<Vec<&str>> = vec![vec![RESULT_ROWS_ALL]];
    for mask in 0u32..(1 << families.len()) {
        let subset: Vec<&str> = families.iter().enumerate().filter(|(bit, _)| mask & (1 << bit) != 0).map(|(_, id)| *id).collect();
        let mut reversed = subset.clone();
        reversed.reverse();
        compositions.push(subset);
        compositions.push(reversed);
    }
    for ids in compositions {
        let sections: Vec<(&str, serde_json::Value)> = ids.iter().map(|id| (*id, serde_json::json!({"kind": "all"}))).collect();
        let outcome = render_calculation_report(&composed_input(Some(composition_of(&sections))));
        assert!(!outcome.export_blocked, "{ids:?}: {:?}", outcome.blocking_reasons);
        for heading in [
            "<h2>Model Input Summary</h2>",
            "<h2>Load Cases</h2>",
            "<h2>Results</h2>",
            "<h2>Warnings, Assumptions, And Provenance</h2>",
            "<h2>Audit Manifest</h2>",
            "<h2>Rule Pack References</h2>",
            "<h2>Limitations</h2>",
            "<h2>Professional Boundary And Human Review</h2>",
            "<h3>Software, Solver And Run</h3>",
            "<h3>Human Review Record</h3>",
            "<h3>Report Composition</h3>",
            "Referenced result export",
            "Model hash",
            "LOCAL PRIVATE REPORT",
            "SWBPIPE is decision-support software for piping design, flexibility, and stress-analysis workflows.",
            "derived views",
            // The disclosure line is shown under every composition.
            "Numerical health: invented disclosure line",
        ] {
            assert!(outcome.html.contains(heading), "{ids:?}: {heading}");
        }
        // Governed sections keep their order.
        let at = |text: &str| outcome.html.find(text).unwrap();
        assert!(at("<h2>Load Cases</h2>") < at("<h2>Results</h2>") && at("<h2>Results</h2>") < at("<h2>Warnings, Assumptions"));
        assert!(at("<h2>Limitations</h2>") < at("<h2>Professional Boundary"));
    }
}

/// K3/K4: the coverage line, the subsection statements, list order, the
/// composition table and digest; the same input renders the same bytes.
#[test]
fn a_composed_report_states_its_composition_and_coverage() {
    use open_pipe_stress_report_renderer::composer::composition_sha256;
    let composition = composition_of(&[
        ("result_stresses", serde_json::json!({"kind": "largest", "limit": 2})),
        ("result_support_loads", serde_json::json!({"kind": "all"})),
    ]);
    let input = composed_input(Some(composition));
    let first = render_calculation_report(&input);
    let second = render_calculation_report(&input);
    assert!(!first.export_blocked, "{:?}", first.blocking_reasons);
    assert_eq!(first.html, second.html);
    let html = &first.html;
    assert!(html.contains("<p>Result rows shown: 7 of 18.</p>"), "3 stresses and 4 support loads of 18 bound rows");
    assert!(html.contains("Cases: all cases. View: largest 2 by magnitude within each display unit."));
    assert!(html.contains("Cases: all cases. View: all rows, grouped by support, then case."));
    assert!(html.find("<h3>Stresses</h3>").unwrap() < html.find("<h3>Support loads</h3>").unwrap());
    // Exact ranking: the 1.234574 MPa rows, not the 1.2345675 MPa row that displays alike.
    assert!(html.contains("result:r06") && html.contains("result:r07") && html.contains("result:r18"));
    let stresses = &html[html.find("<h3>Stresses</h3>").unwrap()..html.find("<h3>Support loads</h3>").unwrap()];
    assert!(!stresses.contains("result:r05") && !stresses.contains("result:r08"));
    assert!(stresses.contains("<th>Entity</th>"));
    // Every row is still listed with its checksum under Referenced result export.
    assert!(html.contains("Referenced result export"));
    let audit = &html[html.find("<h3>Report Composition</h3>").unwrap()..];
    for row in [
        "<td>result_rows_all</td><td>omitted</td>",
        "<td>result_stresses</td><td>included, position 1</td><td>all cases</td>",
        "<td>result_support_loads</td><td>included, position 2</td>",
        "<td>result_other_rows</td><td>omitted</td>",
    ] {
        assert!(audit.contains(row), "{row}");
    }
    assert!(audit.contains(&composition_sha256(input.report_composition.as_ref().unwrap())));
    // The flat table is not emitted when composed.
    assert!(!html.contains("<tr><th>Result</th><th>Case</th><th>Value</th><th>Source</th>"));
    assert!(html.contains("<th>Disclosure</th><th>Case</th><th>Value</th><th>Source</th>"));
}

/// K5: a refused composition blocks export with its code, and the rows are
/// shown uncomposed; nothing is silently accepted.
#[test]
fn a_refused_composition_blocks_export_and_is_not_applied() {
    let vectors: serde_json::Value = serde_json::from_str(COMPOSITION_VECTORS).unwrap();
    let plain = render_calculation_report(&composed_input(None));
    for vector in vectors["refusal_vectors"].as_array().unwrap() {
        let name = vector["name"].as_str().unwrap();
        let outcome = render_calculation_report(&composed_input(Some(vector["composition"].clone())));
        assert!(outcome.export_blocked, "{name}");
        for code in vector["codes"].as_array().unwrap() {
            let prefix = format!("report composition: {}", code.as_str().unwrap());
            assert!(outcome.blocking_reasons.iter().any(|reason| reason.starts_with(&prefix)), "{name}: {:?}", outcome.blocking_reasons);
        }
        assert!(!outcome.html.contains("Result rows shown"), "{name}");
        assert!(!outcome.html.contains("<h3>Report Composition</h3>"), "{name}");
        // The uncomposed table, under the blocked banner.
        assert!(outcome.html.contains("blocked-banner"), "{name}");
        let table_at = |html: &str| html[html.find("<h2>Results</h2>").unwrap()..html.find("<h2>Warnings").unwrap()].to_string();
        assert_eq!(table_at(&outcome.html), table_at(&plain.html), "{name}");
    }
    // A partial bound row refuses only under a composition.
    let mut partial = composed_input(Some(composition_of(&[("result_rows_all", serde_json::json!({"kind": "all"}))])));
    partial.result_rows[0].value_text = None;
    let outcome = render_calculation_report(&partial);
    assert!(outcome.blocking_reasons.iter().any(|reason| reason.starts_with("report composition: REPORT-COMPOSITION-ROW-FIELDS-INVALID")));
    partial.report_composition = None;
    assert!(!render_calculation_report(&partial).export_blocked);
}

/// Slice C4 (K8): a user-released report admits a composition, and every
/// required disclosure stays: the user-release banner, its record rows and
/// statement, the PRD section 19.3 notice, the governed sections and the
/// composition's own disclosures.
#[test]
fn user_release_composed_keeps_required_disclosures() {
    use open_pipe_stress_report_renderer::{user_release_notice_text, USER_RELEASE_STATEMENT};
    let mut input = composed_input(Some(composition_of(&[
        ("result_stresses", serde_json::json!({"kind": "largest", "limit": 1})),
        ("result_support_loads", serde_json::json!({"kind": "all"})),
    ])));
    input.report_context = Some(invented_report_context(ReportExportContext::UserReleasedReport));
    input.report_context.as_mut().unwrap().user_release = Some(invented_user_release_record());
    let outcome = render_calculation_report(&input);
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    let notice = user_release_notice_text(&input).unwrap();
    let banner = format!("<div class=\"user-release-banner\" data-export-context=\"user_released_report\">{}</div>", escape_html(&notice));
    assert_eq!(outcome.html.matches(&banner).count(), 1);
    for required in [
        "Report export context",
        "user_released_report",
        "User release statement",
        "User release time (application clock)",
        "User release bound to",
        "SWBPIPE is decision-support software for piping design, flexibility, and stress-analysis workflows.",
        "<h2>Model Input Summary</h2>",
        "<h2>Load Cases</h2>",
        "<h2>Limitations</h2>",
        "<h2>Professional Boundary And Human Review</h2>",
        "<h3>Human Review Record</h3>",
        "<h3>Report Composition</h3>",
        "Referenced result export",
        "Result rows shown:",
        "Numerical health: invented disclosure line",
    ] {
        assert!(outcome.html.contains(required), "{required}");
    }
    assert!(outcome.html.contains(&escape_html(USER_RELEASE_STATEMENT)));
    assert!(!outcome.html.contains("LOCAL PRIVATE REPORT"));
    // A malformed composition is still refused under the user-released context.
    input.report_composition = Some(serde_json::from_value(composition_of(&[("result_rows_all", serde_json::json!({"kind": "all"})), ("result_stresses", serde_json::json!({"kind": "all"}))])).unwrap());
    let refused = render_calculation_report(&input);
    assert!(refused.export_blocked);
    assert!(refused.blocking_reasons.iter().any(|reason| reason.contains("REPORT-COMPOSITION-ROWS-OVERLAP")));
}

/// The row-free form check refuses what the catalogue and the options refuse,
/// and leaves an unknown case to the check with rows.
#[test]
fn the_form_check_needs_no_rows() {
    use open_pipe_stress_report_renderer::composer::{form_refusals, ReportComposition};
    let decode = |value: serde_json::Value| -> ReportComposition { serde_json::from_value(value).unwrap() };
    assert!(form_refusals(&decode(composition_of(&[("result_stresses", serde_json::json!({"kind": "largest", "limit": 5}))]))).is_empty());
    for (value, code) in [
        (composition_of(&[("results", serde_json::json!({"kind": "all"}))]), "REPORT-COMPOSITION-SECTION-UNKNOWN"),
        (composition_of(&[("professional_boundary_notice", serde_json::json!({"kind": "all"}))]), "REPORT-COMPOSITION-SECTION-UNKNOWN"),
        (composition_of(&[("result_stresses", serde_json::json!({"kind": "all"})), ("result_stresses", serde_json::json!({"kind": "all"}))]), "REPORT-COMPOSITION-SECTION-DUPLICATE"),
        (composition_of(&[("result_stresses", serde_json::json!({"kind": "largest", "limit": 0}))]), "REPORT-COMPOSITION-OPTION-INVALID"),
        (composition_of(&[("result_rows_all", serde_json::json!({"kind": "all"})), ("result_other_rows", serde_json::json!({"kind": "all"}))]), "REPORT-COMPOSITION-ROWS-OVERLAP"),
        (serde_json::json!({"composition_version": "2.0.0", "sections": []}), "REPORT-COMPOSITION-VERSION-UNSUPPORTED"),
    ] {
        let refusals = form_refusals(&decode(value));
        assert!(refusals.iter().any(|reason| reason.starts_with(code)), "{code}: {refusals:?}");
    }
    // A repeated case is refused by position; its text is not quoted.
    let repeated = form_refusals(&decode(serde_json::json!({"composition_version": "1.0.0", "sections": [{"section_id": "result_stresses", "cases": ["unattested-marker", "unattested-marker"], "view": {"kind": "all"}}]})));
    assert_eq!(repeated, ["REPORT-COMPOSITION-OPTION-INVALID: sections[0].cases[1] repeats an earlier case"]);
    let unknown_case = decode(serde_json::json!({"composition_version": "1.0.0", "sections": [{"section_id": "result_stresses", "cases": ["load_case:not-carried"], "view": {"kind": "all"}}]}));
    assert!(form_refusals(&unknown_case).is_empty());
}

/// The composition decodes as a closed object through the renderer's
/// value-free decode, and a positional composition is found by the shared
/// object-form check.
#[test]
fn the_composition_is_decoded_closed_and_in_object_form() {
    use open_pipe_stress_report_renderer::decode_renderable_report_input;
    use open_pipe_stress_report_renderer::object_form::report_positional_struct_path;
    let composition = composition_of(&[("result_stresses", serde_json::json!({"kind": "largest", "limit": 3}))]);
    let base = serde_json::to_value(composed_input(Some(composition))).unwrap();
    assert!(decode_renderable_report_input(base.clone()).is_ok());
    assert_eq!(report_positional_struct_path(&base), None);
    let mut extra = base.clone();
    extra["report_composition"]["sections"][0]["view"]["heading"] = serde_json::json!("x");
    let error = decode_renderable_report_input(extra).unwrap_err();
    assert_eq!(error, "RENDER-INPUT-INVALID: unknown field at report_composition");
    for (pointer, path) in [
        ("/report_composition", "report_composition"),
        ("/report_composition/sections/0", "report_composition.sections[0]"),
        ("/report_composition/sections/0/view", "report_composition.sections[0].view"),
    ] {
        let mut positional = base.clone();
        let target = positional.pointer_mut(pointer).unwrap();
        let members: Vec<serde_json::Value> = target.as_object().unwrap().values().cloned().collect();
        let names: Vec<String> = target.as_object().unwrap().keys().cloned().collect();
        // Positional order is declaration order.
        let order: &[&str] = match path {
            "report_composition" => &["composition_version", "sections"],
            "report_composition.sections[0]" => &["section_id", "cases", "view"],
            _ => &["kind", "limit"],
        };
        let by_name: std::collections::BTreeMap<String, serde_json::Value> = names.into_iter().zip(members).collect();
        *target = serde_json::Value::Array(order.iter().map(|name| by_name[*name].clone()).collect());
        assert_eq!(report_positional_struct_path(&positional).as_deref(), Some(path), "{pointer}");
    }
}

#[test]
fn composed_reports_require_an_explicit_local_private_context() {
    let mut input = composed_input(Some(composition_of(&[("result_rows_all", serde_json::json!({"kind": "all"}))])));
    for context in [None, Some(invented_report_context(ReportExportContext::PublicReport))] {
        input.report_context = context;
        let rendered = render_calculation_report(&input);
        assert!(rendered.export_blocked);
        assert!(rendered.blocking_reasons.iter().any(|reason| reason.contains("REPORT-COMPOSITION-CONTEXT-NOT-ADMITTED")));
    }
}

// ---------------------------------------------------------------------------
// Model-input sections (DEL-08-01 Design `report-section-composer.md` §2.7,
// slice C5).

/// Invented model-input tables, with the members of `ids` only.
fn invented_model_input_tables(ids: &[&str]) -> serde_json::Value {
    let all = serde_json::json!({
        "load_combinations": [
            {"id": "combination:MI-C1", "label": "Invented sum", "basis": "mechanics", "operands": "1 × load_case:MI-A; 1.5 × load_case:MI-B", "mode": null},
            {"id": "combination:MI-C2", "label": null, "basis": "range_envelope", "operands": "load_case:MI-A, load_case:MI-B", "mode": "max_abs"}
        ],
        "input_geometry": {
            "nodes": [
                {"id": "node:MI-1", "label": null, "x": "0", "y": "1.5", "z": "-2"},
                {"id": "node:MI-2", "label": "MI tip", "x": "3", "y": "1.5", "z": "-2"}
            ],
            "pipes": [
                {"id": "pipe:MI-1", "label": "MI span", "from": "node:MI-1", "to": "node:MI-2", "material": "material:MI", "outside_diameter": "0.1683 m", "wall_thickness": "0.00711 m", "section_ref": null}
            ],
            "components": []
        },
        "input_materials_sections": {
            "materials": [
                {"id": "material:MI", "label": "MI steel", "elastic_modulus": "200000000000 Pa", "shear_modulus": null, "poisson_ratio": "0.3 1", "thermal_expansion_coefficient": null}
            ],
            "sections": [
                {"id": "section:MI", "name": "MI section", "section_type": "pipe", "outside_diameter": "0.1683 m", "wall_thickness": null}
            ]
        },
        "input_supports": [
            {"id": "support:MI-1", "label": "MI anchor", "node": "node:MI-1", "family": "anchor", "restraints": "UX, UY, UZ, RX, RY, RZ", "stiffness": null, "nonlinear_behavior": null},
            {"id": "support:MI-2", "label": null, "node": "node:MI-2", "family": null, "restraints": "UY", "stiffness": "UY: 1000000 N/m", "nonlinear_behavior": "one_way"}
        ],
        "input_loads": [
            {"case_id": "load_case:MI-A", "load_id": "load:MI-1", "category": "concentrated_force", "target": "node:node:MI-2", "direction": "global_y", "magnitude": "-1000 N"}
        ]
    });
    let all = all.as_object().unwrap();
    serde_json::Value::Object(ids.iter().map(|id| (id.to_string(), all[*id].clone())).collect())
}

/// `result_rows_all`, then `ids`, each with all cases and the `all` view; with
/// their tables.
fn model_input_input(ids: &[&str], context: ReportExportContext) -> RenderableReportInput {
    let mut sections = vec![("result_rows_all", serde_json::json!({"kind": "all"}))];
    sections.extend(ids.iter().map(|id| (*id, serde_json::json!({"kind": "all"}))));
    let mut input = composed_input(Some(composition_of(&sections)));
    if context == ReportExportContext::UserReleasedReport {
        input.report_context = Some(invented_report_context(ReportExportContext::UserReleasedReport));
        input.report_context.as_mut().unwrap().user_release = Some(invented_user_release_record());
    }
    input.model_input_tables = Some(serde_json::from_value(invented_model_input_tables(ids)).unwrap());
    input
}

/// K1 for slice C5: every subset of the model-input sections, in two orders,
/// under the local-private and the user-released context, keeps the frame,
/// every governed section and the notices; each table is a subsection of its
/// governed parent, in list order, with its disclosure statements, and the
/// result rows are unchanged.
#[test]
fn every_model_input_composition_keeps_the_governed_sections() {
    use open_pipe_stress_report_renderer::composer::catalogue_entry;
    use open_pipe_stress_report_renderer::model_input::{MODEL_INPUT_SECTIONS, VALUES_AS_ENTERED_TEXT};
    use open_pipe_stress_report_renderer::user_release_notice_text;
    for context in [ReportExportContext::LocalPrivate, ReportExportContext::UserReleasedReport] {
        for mask in 0u32..(1 << MODEL_INPUT_SECTIONS.len()) {
            let subset: Vec<&str> = MODEL_INPUT_SECTIONS.iter().enumerate().filter(|(bit, _)| mask & (1 << bit) != 0).map(|(_, id)| *id).collect();
            let mut reversed = subset.clone();
            reversed.reverse();
            for ids in [subset, reversed] {
                let mut input = model_input_input(&ids, context);
                if ids.is_empty() {
                    // §2.7: with no model-input id listed, the member is absent.
                    input.model_input_tables = None;
                }
                let outcome = render_calculation_report(&input);
                assert!(!outcome.export_blocked, "{context:?} {ids:?}: {:?}", outcome.blocking_reasons);
                let html = &outcome.html;
                for heading in [
                    "<h2>Model Input Summary</h2>",
                    "<h2>Load Cases</h2>",
                    "<h2>Results</h2>",
                    "<h2>Warnings, Assumptions, And Provenance</h2>",
                    "<h2>Audit Manifest</h2>",
                    "<h2>Rule Pack References</h2>",
                    "<h2>Limitations</h2>",
                    "<h2>Professional Boundary And Human Review</h2>",
                    "<h3>Software, Solver And Run</h3>",
                    "<h3>Human Review Record</h3>",
                    "<h3>Report Composition</h3>",
                    "Referenced result export",
                    "Model hash",
                    "SWBPIPE is decision-support software for piping design, flexibility, and stress-analysis workflows.",
                    "derived views",
                    "Numerical health: invented disclosure line",
                    "<p>Result rows shown: 18 of 18.</p>",
                ] {
                    assert!(html.contains(heading), "{context:?} {ids:?}: {heading}");
                }
                match context {
                    ReportExportContext::LocalPrivate => assert!(html.contains("LOCAL PRIVATE REPORT")),
                    _ => assert!(html.contains(&escape_html(&user_release_notice_text(&input).unwrap()))),
                }
                let at = |text: &str| html.find(text).unwrap();
                let (summary, load_cases, results) = (at("<h2>Model Input Summary</h2>"), at("<h2>Load Cases</h2>"), at("<h2>Results</h2>"));
                assert!(summary < load_cases && load_cases < results);
                let mut last_in_summary = summary;
                for id in &ids {
                    let entry = catalogue_entry(id).unwrap();
                    let place = at(&format!("<h3>{}</h3>", entry.title));
                    if entry.parent == "load_cases" {
                        assert!(load_cases < place && place < results, "{id}");
                    } else {
                        assert!(summary < place && place < load_cases, "{id}");
                        assert!(last_in_summary < place, "{ids:?}: list order within the parent");
                        last_in_summary = place;
                    }
                    let audit = &html[at("<h3>Report Composition</h3>")..];
                    assert!(audit.contains(&format!("<td>{id}</td><td>included, position ")), "{id}");
                }
                assert_eq!(html.matches(&escape_html(VALUES_AS_ENTERED_TEXT)).count(), ids.len(), "{ids:?}");
                for id in MODEL_INPUT_SECTIONS.iter().filter(|id| !ids.contains(id)) {
                    assert!(!html.contains(&format!("<h3>{}</h3>", catalogue_entry(id).unwrap().title)), "{id}");
                }
            }
        }
    }
    // The cells, the null dash and the section statements.
    let all = render_calculation_report(&model_input_input(&MODEL_INPUT_SECTIONS, ReportExportContext::LocalPrivate)).html;
    for text in [
        "<td>combination:MI-C1</td><td>Invented sum</td><td>mechanics</td><td>1 × load_case:MI-A; 1.5 × load_case:MI-B</td><td>\u{2014}</td>",
        "<td>node:MI-1</td><td>\u{2014}</td><td>0</td><td>1.5</td><td>-2</td>",
        "<td>support:MI-2</td><td>\u{2014}</td><td>node:MI-2</td><td>\u{2014}</td><td>UY</td><td>UY: 1000000 N/m</td><td>one_way</td>",
        "<td>load_case:MI-A</td><td>load:MI-1</td><td>concentrated_force</td>",
        "<p>None entered in the model.</p>",
        "Node coordinates x, y and z are stored numbers",
        "Hanger details and nonlinear details other than the behaviour are not listed.",
        "Pressure regions, equivalent-static inputs and analysis states are not listed.",
        "<td>input_loads</td><td>included, position 6</td><td>all cases</td><td>all entries, as entered, in model order</td>",
    ] {
        assert!(all.contains(text), "{text}");
    }
}

/// The renderer refuses a listed model-input id without its table, a table
/// whose id is not listed, a tables member (even empty) under a composition
/// that lists no model-input id, and tables without a composition, and applies
/// no such composition.
#[test]
fn model_input_tables_and_their_listing_go_together() {
    let unbound = |outcome: &open_pipe_stress_report_renderer::RenderOutcome| {
        outcome.export_blocked
            && outcome.blocking_reasons.iter().any(|reason| reason.starts_with("report composition: REPORT-COMPOSITION-MODEL-INPUT-UNBOUND"))
            && !outcome.html.contains("<h3>Report Composition</h3>")
    };
    let mut listed_without = model_input_input(&["input_loads", "input_geometry"], ReportExportContext::LocalPrivate);
    listed_without.model_input_tables = Some(serde_json::from_value(invented_model_input_tables(&["input_loads"])).unwrap());
    assert!(unbound(&render_calculation_report(&listed_without)));
    let mut table_without = model_input_input(&["input_loads"], ReportExportContext::LocalPrivate);
    table_without.model_input_tables = Some(serde_json::from_value(invented_model_input_tables(&["input_loads", "input_supports"])).unwrap());
    assert!(unbound(&render_calculation_report(&table_without)));
    // An empty tables member under a composition that lists no model-input id.
    let mut empty_without = model_input_input(&[], ReportExportContext::LocalPrivate);
    empty_without.model_input_tables = Some(serde_json::from_value(serde_json::json!({})).unwrap());
    assert!(unbound(&render_calculation_report(&empty_without)));
    let mut no_composition = model_input_input(&["input_loads"], ReportExportContext::LocalPrivate);
    no_composition.report_composition = None;
    let outcome = render_calculation_report(&no_composition);
    assert!(unbound(&outcome), "{:?}", outcome.blocking_reasons);
    assert!(!outcome.html.contains("<h3>Applied loads</h3>"));
    // Under a refused composition no table is shown.
    let mut refused = model_input_input(&["input_loads"], ReportExportContext::LocalPrivate);
    refused.report_composition.as_mut().unwrap().sections.push(serde_json::from_value(serde_json::json!({"section_id": "result_stresses", "cases": "all", "view": {"kind": "all"}})).unwrap());
    let outcome = render_calculation_report(&refused);
    assert!(outcome.export_blocked && !outcome.html.contains("<h3>Applied loads</h3>"));
}

/// The tables decode closed through the value-free decode (every cell
/// present, a string or null, no other member) and a positional row is found
/// by the shared object-form check.
#[test]
fn model_input_tables_are_decoded_closed_and_in_object_form() {
    use open_pipe_stress_report_renderer::decode_renderable_report_input;
    use open_pipe_stress_report_renderer::object_form::report_positional_struct_path;
    let base = serde_json::to_value(model_input_input(&["input_geometry", "input_supports"], ReportExportContext::LocalPrivate)).unwrap();
    assert!(decode_renderable_report_input(base.clone()).is_ok());
    assert_eq!(report_positional_struct_path(&base), None);
    for (edit, kind) in [
        (("/model_input_tables/input_supports/0", "extra", serde_json::json!("x")), "unknown field"),
        (("/model_input_tables/input_geometry/nodes/0", "x", serde_json::json!(0)), "invalid type"),
        (("/model_input_tables", "result_rows", serde_json::json!([])), "unknown field"),
    ] {
        let mut value = base.clone();
        let (pointer, key, member) = edit;
        value.pointer_mut(pointer).unwrap()[key] = member;
        assert_eq!(decode_renderable_report_input(value).unwrap_err(), format!("RENDER-INPUT-INVALID: {kind} at model_input_tables"));
    }
    let mut missing = base.clone();
    missing.pointer_mut("/model_input_tables/input_supports/0").unwrap().as_object_mut().unwrap().remove("stiffness");
    assert_eq!(decode_renderable_report_input(missing).unwrap_err(), "RENDER-INPUT-INVALID: missing field at model_input_tables");
    let mut positional = base.clone();
    let row = positional.pointer_mut("/model_input_tables/input_geometry/components").unwrap();
    *row = serde_json::json!([["component:MI", null, "tee"]]);
    assert_eq!(report_positional_struct_path(&positional).as_deref(), Some("model_input_tables.input_geometry.components[0]"));
    // Without the member the input serializes and renders as before.
    let plain = composed_input(None);
    assert!(serde_json::to_value(&plain).unwrap().get("model_input_tables").is_none());
}

// ---------------------------------------------------------------------------
// Release exit criterion 18 (DEL-08-01 REQ-024, "Package and user release";
// LIM-026): every report states that the integrity bound is not verified. With
// a standing record the frame states the status and the numerical standing
// section gives the reason; with none, both are frame lines, in that order.
// ---------------------------------------------------------------------------

#[test]
fn a_report_with_a_standing_record_states_the_integrity_bound_in_its_frame_and_its_reason_in_the_standing_section() {
    use open_pipe_stress_report_renderer::standing::{frame_statements, integrity_bound_frame_statement, integrity_bound_reason_text, standing_line};
    use open_pipe_stress_report_renderer::{integrity_bound_reason_banner_text, STANDING_BY_LOAD_CASE_SUBHEADING};
    let input = exact_input();
    let outcome = render_calculation_report(&input);
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    let html = &outcome.html;
    let record = input.numerical_standing.as_ref().unwrap();
    let bound = format!("<div class=\"standing-integrity-bound\">{}</div>\n", escape_html(&integrity_bound_frame_statement()));
    // The frame: after the standing line (this record has no nonlinear support and no
    // recovery-basis mark), before the context notice; the dialog's last line is the same.
    let standing = format!("<div class=\"standing-line\">{}</div>\n", escape_html(&standing_line(record)));
    assert!(html.contains(&format!("{standing}{bound}<div class=\"local-private-banner\"")), "{html}");
    assert_eq!(frame_statements(record), vec![integrity_bound_frame_statement()]);
    assert_eq!(html.matches(&bound).count(), 1);
    // The reason: in the numerical standing section, directly under its subheading, and not in the frame.
    assert_eq!(integrity_bound_reason_banner_text(&input), None);
    assert!(!html.contains("standing-integrity-bound-reason"));
    let reason = escape_html(integrity_bound_reason_text());
    assert!(html.contains(&format!("<h3>{STANDING_BY_LOAD_CASE_SUBHEADING}</h3>\n<p>{reason}</p>\n")), "{html}");
    assert_eq!(html.matches(&reason).count(), 1);
}

#[test]
fn a_report_with_no_standing_record_states_the_integrity_bound_and_its_reason_in_its_frame() {
    use open_pipe_stress_report_renderer::standing::{integrity_bound_frame_statement, integrity_bound_reason_text};
    use open_pipe_stress_report_renderer::STANDING_BY_LOAD_CASE_SUBHEADING;
    for context in [None, Some(ReportExportContext::LocalPrivate), Some(ReportExportContext::PublicReport)] {
        let mut input = fixture_input();
        input.report_context = context.map(invented_report_context);
        assert!(input.numerical_standing.is_none());
        let outcome = render_calculation_report(&input);
        let html = &outcome.html;
        let status = format!("<div class=\"status-banner\">{}</div>\n", escape_html(&status_banner_text(&input)));
        let bound = format!("<div class=\"standing-integrity-bound\">{}</div>\n", escape_html(&integrity_bound_frame_statement()));
        let reason = format!("<div class=\"standing-integrity-bound-reason\">{}</div>\n", escape_html(integrity_bound_reason_text()));
        // Two frame lines, after the status banner, the lead line first.
        assert!(html.contains(&format!("{status}{bound}{reason}")), "{context:?}: {html}");
        assert_eq!(html.matches(&escape_html(integrity_bound_reason_text())).count(), 1, "{context:?}");
        assert!(!html.contains(STANDING_BY_LOAD_CASE_SUBHEADING), "{context:?}");
        assert!(!html.contains("<div class=\"standing-line\">"), "{context:?}");
    }
}

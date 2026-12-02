//! Deterministic PDF emitter gate and byte-golden determinism tests
//! (DEC-061), mirroring the renderer's determinism suite. All data invented.

use open_pipe_stress_pdf_emitter::{assemble_full_report_package, emit_calculation_report_pdf};
use open_pipe_stress_report_renderer::{
    assemble_report_sections, render_calculation_report, RenderableReportInput, ReportContext,
    ReportExportContext, ResultRow, UserRuleCheckOutcome, UserRuleCheckRun, UserRuleCheckStatus,
};
use open_pipe_stress_report_sections as sections;

const FIXTURE: &str =
    include_str!("../../../../fixtures/reports/invented/calculation_report_fixture.json");

fn invented_section_provenance() -> sections::Provenance {
    sections::Provenance {
        source_name: "Invented OpenPipeStress PDF emitter test".to_string(),
        source_location: "core/reporting/pdf_emitter/tests/emit.rs".to_string(),
        source_license: "project_fixture".to_string(),
        contributor: "OpenPipeStress".to_string(),
        contributor_certification: "Invented non-engineering data only.".to_string(),
        redistribution_status: sections::RedistributionStatus::InventedNonEngineeringExample,
        review_status: sections::ReviewStatus::Accepted,
        privacy_classification: sections::PrivacyClassification::InventedPublicExample,
    }
}

fn invented_report_sections() -> sections::ReportSections {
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
                source: sections::Reference::new("pdf_emitter", "invented-emit"),
                affected_object: sections::Reference::new("report", "invented-report-001"),
                explanation: "Human professional review is required before any reliance."
                    .to_string(),
                human_review_required: true,
                human_acceptance_ref: None,
            },
        ],
        provenance_notes: vec![invented_section_provenance()],
        user_supplied_values: vec![],
        assumptions: vec![],
        limitations: vec![sections::Limitation {
            limitation_id: "invented-limitation-001".to_string(),
            source: sections::Reference::new("pdf_emitter", "invented-emit"),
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

fn pdf_contains(pdf_bytes: &[u8], needle: &str) -> bool {
    pdf_bytes
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
}

#[test]
fn fixture_report_emits_deterministic_hash_bound_pdf() {
    let input = fixture_input();
    let first = emit_calculation_report_pdf(&input);
    let second = emit_calculation_report_pdf(&input);

    assert_eq!(
        first.pdf_bytes, second.pdf_bytes,
        "PDF emission must be byte-deterministic"
    );
    assert_eq!(first.sha256_hex, second.sha256_hex);
    assert_eq!(first.sha256_hex.len(), 64);
    assert!(first
        .sha256_hex
        .chars()
        .all(|ch| ch.is_ascii_hexdigit() && !ch.is_ascii_uppercase()));
    assert!(first.page_count >= 1);
    assert!(
        !first.export_blocked,
        "fixture emission must pass all gates; blocking reasons: {:?}",
        first.blocking_reasons
    );

    assert!(first.pdf_bytes.starts_with(b"%PDF-1.4\n"));
    assert!(first.pdf_bytes.ends_with(b"%%EOF\n"));
    assert!(
        !pdf_contains(&first.pdf_bytes, "/CreationDate")
            && !pdf_contains(&first.pdf_bytes, "/ModDate"),
        "document metadata must carry no timestamps"
    );
    assert!(
        !pdf_contains(&first.pdf_bytes, "/ID"),
        "trailer must carry no document ID"
    );
    assert!(
        !pdf_contains(&first.pdf_bytes, "http://") && !pdf_contains(&first.pdf_bytes, "https://"),
        "document must have no external references"
    );
}

#[test]
fn pdf_hash_is_recorded_alongside_the_canonical_html_hash() {
    let input = fixture_input();
    let render = render_calculation_report(&input);
    let pdf = emit_calculation_report_pdf(&input);

    assert_eq!(pdf.canonical_html_sha256_hex, render.sha256_hex);
    assert_ne!(pdf.sha256_hex, render.sha256_hex);
}

#[test]
fn pdf_and_html_emit_from_one_assembled_section_model() {
    let input = fixture_input();
    let render = render_calculation_report(&input);
    let pdf = emit_calculation_report_pdf(&input);

    for section in assemble_report_sections(&input) {
        assert!(
            render.html.contains(section.title),
            "HTML emission must carry section title {:?}",
            section.title
        );
        assert!(
            pdf_contains(&pdf.pdf_bytes, section.title),
            "PDF emission must carry section title {:?}",
            section.title
        );
    }
    assert!(pdf_contains(&pdf.pdf_bytes, "Human Review Record"));
    assert!(pdf_contains(&pdf.pdf_bytes, "Analysis status:"));
    assert!(pdf_contains(&pdf.pdf_bytes, "Report ID:"));
}

#[test]
fn prohibited_professional_claim_blocks_pdf_export() {
    let mut input = fixture_input();
    input.report_sections.limitations[0].statement =
        "Certified by OpenPipeStress for construction use.".to_string();

    let outcome = emit_calculation_report_pdf(&input);

    assert!(outcome.export_blocked);
    assert!(outcome
        .blocking_reasons
        .iter()
        .any(|reason| reason.contains("ProhibitedProfessionalClaim")));
    assert!(outcome
        .text_model_findings
        .iter()
        .any(|finding| finding.blocking && finding.code == "ProhibitedProfessionalClaim"));
    assert!(
        pdf_contains(&outcome.pdf_bytes, "EXPORT BLOCKED"),
        "blocked document must carry a visible blocked banner"
    );
}

#[test]
fn incomplete_report_is_export_blocked() {
    let mut input = fixture_input();
    input.calculation_report.report_id = String::new();

    let outcome = emit_calculation_report_pdf(&input);

    assert!(outcome.export_blocked);
    assert!(outcome
        .blocking_reasons
        .iter()
        .any(|reason| reason.contains("REPORT-MISSING-ID")));
    assert!(pdf_contains(&outcome.pdf_bytes, "EXPORT BLOCKED"));
}

#[test]
fn full_report_package_binds_html_and_pdf_hashes() {
    let input = fixture_input();
    let first = assemble_full_report_package(&input);
    let second = assemble_full_report_package(&input);

    assert!(
        !first.export_blocked,
        "fixture package must pass all gates; blocking reasons: {:?}",
        first.blocking_reasons
    );
    assert_eq!(first.members.len(), 2);

    let html_member = &first.members[0];
    assert_eq!(html_member.role, "canonical_rendered_report_html");
    assert_eq!(html_member.media_type, "text/html");
    assert_eq!(html_member.sha256_hex, first.render.sha256_hex);
    assert_eq!(html_member.byte_length, first.render.html.len());

    let pdf_member = &first.members[1];
    assert_eq!(pdf_member.role, "canonical_rendered_report_pdf");
    assert_eq!(pdf_member.media_type, "application/pdf");
    assert_eq!(pdf_member.sha256_hex, first.pdf.sha256_hex);
    assert_eq!(pdf_member.byte_length, first.pdf.pdf_bytes.len());

    // Both emissions and their recorded hashes are deterministic.
    assert_eq!(first.render.html, second.render.html);
    assert_eq!(first.pdf.pdf_bytes, second.pdf.pdf_bytes);
    assert_eq!(first.members, second.members);

    // The package members carry the same hashes the standalone emissions
    // record.
    let render = render_calculation_report(&input);
    assert_eq!(first.render.sha256_hex, render.sha256_hex);
}

#[test]
fn result_row_content_reaches_the_pdf_bytes() {
    let input = fixture_input();
    let outcome = emit_calculation_report_pdf(&input);

    assert!(pdf_contains(&outcome.pdf_bytes, "Max bending stress"));
    assert!(pdf_contains(&outcome.pdf_bytes, "12.5 MPa"));
    // Cell text word-wraps deterministically, so assert a fragment that
    // stays on one wrapped line.
    assert!(pdf_contains(
        &outcome.pdf_bytes,
        "Invented preview data only;"
    ));
}

#[test]
fn non_winansi_characters_degrade_deterministically() {
    let mut input = fixture_input();
    input.result_rows[0].label = "Stress \u{03C3} max (invented)".to_string();

    let first = emit_calculation_report_pdf(&input);
    let second = emit_calculation_report_pdf(&input);

    assert_eq!(first.pdf_bytes, second.pdf_bytes);
    assert!(pdf_contains(&first.pdf_bytes, "Stress ? max"));
}

#[test]
fn local_private_notice_reaches_the_pdf_only_for_a_local_private_context() {
    let mut input = fixture_input();
    let public = emit_calculation_report_pdf(&input);
    assert!(!pdf_contains(&public.pdf_bytes, "LOCAL PRIVATE REPORT"));

    input.report_context = Some(ReportContext {
        export_context: ReportExportContext::LocalPrivate,
        generated_at: Some("2026-10-22T12:00:00.000Z".to_string()),
        software_name: "SWBPIPE".to_string(),
        software_version: Some("0.1.0".to_string()),
        build_release_identifier: None,
        solver_name: None,
        solver_version: None,
        solver_build_ref: None,
        analysis_run_name: None,
        analysis_run_recorded_at: None,
        solver_mode: None,
        solver_settings_ref: None,
        solver_settings: vec![],
        model_coordinate_system: None,
        result_coordinate_systems: vec![],
        user_release: None,
    });
    let private = emit_calculation_report_pdf(&input);
    assert!(!private.export_blocked, "{:?}", private.blocking_reasons);
    assert!(pdf_contains(&private.pdf_bytes, "LOCAL PRIVATE REPORT"));
    assert_eq!(private.pdf_bytes, emit_calculation_report_pdf(&input).pdf_bytes);
}

#[test]
fn rule_pack_name_and_registered_status_forms_reach_the_pdf() {
    let mut input = fixture_input();
    input.calculation_report.rule_pack_refs[0].name = Some("Invented Pack".to_string());
    input.user_rule_checks = Some(UserRuleCheckRun {
        rule_pack_id: input.calculation_report.rule_pack_refs[0].rule_pack_id.clone(),
        grammar_version: "1.0.0".to_string(),
        aggregate_status: UserRuleCheckStatus::UserRuleChecked,
        checks: vec![UserRuleCheckOutcome {
            check_id: "chk-a".to_string(),
            basis_ref: None,
            status: UserRuleCheckStatus::UserRuleChecked,
            missing_inputs: vec![],
        }],
    });
    let outcome = emit_calculation_report_pdf(&input);
    assert!(!outcome.export_blocked, "{:?}", outcome.blocking_reasons);
    assert!(pdf_contains(&outcome.pdf_bytes, "Invented Pack"));
    // The aggregate meta line carries domain, display form and token.
    assert!(pdf_contains(&outcome.pdf_bytes, "User-rule checked"));
    // PDF literal strings escape parentheses.
    assert!(pdf_contains(&outcome.pdf_bytes, r"\(USER_RULE_CHECKED\)"));
    assert!(pdf_contains(&outcome.pdf_bytes, "User-rule-check authority"));
}

#[test]
fn a_recorded_rule_fail_with_a_blocked_check_is_bannered_incomplete() {
    // FR-RULE-003: the PDF status banner follows the recorded checks, keeping
    // the recorded status beside the correction.
    let mut input = fixture_input();
    input.report_sections.analysis_status_disclosures.push(sections::AnalysisStatusDisclosure {
        status: sections::AnalysisStatus::UserRuleFailed,
        source: sections::Reference::new("rule_check_runner", "invented-rule-run"),
        affected_object: sections::Reference::new("model", "invented-model"),
        explanation: "Invented recorded rule-check status.".to_string(),
        human_review_required: true,
        human_acceptance_ref: None,
    });
    input.user_rule_checks = Some(UserRuleCheckRun {
        rule_pack_id: "invented-rule-pack".to_string(),
        grammar_version: "1.0.0".to_string(),
        aggregate_status: UserRuleCheckStatus::UserRuleFailed,
        checks: vec![
            UserRuleCheckOutcome {
                check_id: "invented-check-failed".to_string(),
                basis_ref: None,
                status: UserRuleCheckStatus::UserRuleFailed,
                missing_inputs: vec![],
            },
            UserRuleCheckOutcome {
                check_id: "invented-check-blocked".to_string(),
                basis_ref: None,
                status: UserRuleCheckStatus::RuleInputsIncomplete,
                missing_inputs: vec!["invented_input_x".to_string()],
            },
        ],
    });
    let outcome = emit_calculation_report_pdf(&input);
    // The banner word-wraps, so assert fragments that stay on one line.
    assert!(pdf_contains(&outcome.pdf_bytes, "rule_inputs_incomplete"));
    assert!(pdf_contains(&outcome.pdf_bytes, "recorded:"));
    let mut without = input.clone();
    without.user_rule_checks = None;
    let plain = emit_calculation_report_pdf(&without);
    assert!(!pdf_contains(&plain.pdf_bytes, "recorded:"), "no correction without a blocked check");
}

// ---------------------------------------------------------------------------
// W-11 (DEL-08-01 Design `exact-route-report-sections.md` §3.2, §4.2 and §7,
// slice (a)): the exact-route block and Library Records are emitted from the
// one assembled section model, and inputs without them keep their bytes.
// ---------------------------------------------------------------------------

#[path = "../../report_renderer/tests/common/exact_input.rs"]
mod exact_input;

/// The base commit's PDF and canonical HTML hashes of the fixture input,
/// captured on main without W-11 (`aed4de9fbd`; equal to the `3a104e1e71`
/// capture). Release exit criterion 18 (DEL-08-01 REQ-024) re-pinned both: the PDF's
/// text model and the HTML differ from their former captures (38f385b2…, a0a80cd6…)
/// only by the frame's two integrity-bound lines of a report with no standing record.
const BASE_PDF_SHA256: &str = "d90445b53914950b16fad9842e2a84750f56546bfcaa33ce62a42e00efdb334c";
const BASE_HTML_SHA256: &str = "565aad3e36c8330e85827b3729fbaa23075f219a99a16bae30be9613478e7833";

#[test]
fn existing_fixture_input_emits_byte_identical_pdf() {
    let outcome = emit_calculation_report_pdf(&fixture_input());
    assert_eq!(outcome.sha256_hex, BASE_PDF_SHA256);
    assert_eq!(outcome.canonical_html_sha256_hex, BASE_HTML_SHA256);
    let mut empty = fixture_input();
    empty.library_references = Some(vec![]);
    assert_eq!(emit_calculation_report_pdf(&empty).sha256_hex, BASE_PDF_SHA256);
}

#[test]
fn exact_block_and_library_records_emit_in_the_pdf() {
    let input = exact_input::with_exact_route(fixture_input());
    let render = render_calculation_report(&input);
    let pdf = emit_calculation_report_pdf(&input);
    assert!(!pdf.export_blocked, "{:?}", pdf.blocking_reasons);
    assert_eq!(pdf.canonical_html_sha256_hex, render.sha256_hex);
    assert!(pdf.text_model_findings.iter().all(|finding| !finding.blocking));
    for needle in [
        "Exact-Route Result",
        "Semantic contract: openpipestress.result_semantics/0.3.0/pressure-3",
        "Stress Headlines by Section Basis",
        "Section basis",
        "Stress maximum",
        "Nominal section",
        "Reduced section",
        "41.3549 MPa",
        "not available",
        "Library Records",
        "Library kind",
        "Referenced by",
    ] {
        assert!(pdf_contains(&pdf.pdf_bytes, needle), "PDF emission must carry {needle:?}");
        assert!(render.html.contains(needle), "{needle}");
    }
    // The section model is shared: the standing line opens the Results section
    // (DEL-08-01 REQ-024), then the exact block; the frame carries the same line.
    let results = assemble_report_sections(&input).into_iter().find(|section| section.key == "results").unwrap();
    let line = open_pipe_stress_report_renderer::standing::standing_line(input.numerical_standing.as_ref().unwrap());
    assert!(matches!(&results.blocks[0], open_pipe_stress_report_renderer::SectionBlock::Paragraph { text, .. } if *text == line));
    assert!(matches!(&results.blocks[1], open_pipe_stress_report_renderer::SectionBlock::Subheading { text } if text == "Exact-Route Result"));
    assert!(pdf_contains(&pdf.pdf_bytes, "Numerical health, as the solver reports it"), "the PDF frame carries the standing line");
    // A binding mismatch blocks the PDF as it blocks the HTML.
    let mut mismatched = input.clone();
    mismatched.exact_route.as_mut().unwrap().admission.run_ref = "invented-other-run".to_string();
    let blocked = emit_calculation_report_pdf(&mismatched);
    assert!(blocked.export_blocked);
    assert!(blocked.blocking_reasons.iter().any(|reason| reason == "exact route: REPORT-EXACT-ADMISSION-BINDING-MISMATCH: run_ref"));
    assert!(pdf_contains(&blocked.pdf_bytes, "EXPORT BLOCKED"));
}

// W-11 slice (c) (DEL-08-01 Design `exact-route-report-sections.md` §4.3,
// §6.2): a report provenance record the renderer refuses blocks the PDF too.
#[test]
fn a_quarantined_or_rejected_provenance_record_blocks_the_pdf() {
    for (status, value) in [(sections::ReviewStatus::Quarantined, "quarantined"), (sections::ReviewStatus::Rejected, "rejected")] {
        let mut input = fixture_input();
        let mut record = invented_section_provenance();
        record.source_name = "Invented blocked material record".to_string();
        record.redistribution_status = sections::RedistributionStatus::PrivateOnly;
        record.privacy_classification = sections::PrivacyClassification::PrivateProjectData;
        record.review_status = status;
        input.report_sections.provenance_notes.push(record);
        let index = input.report_sections.provenance_notes.len() - 1;
        let pdf = emit_calculation_report_pdf(&input);
        assert!(pdf.export_blocked, "{value}");
        let reason = format!("report provenance: REPORT_PROVENANCE_DISPOSITION_BLOCKED (provenance_notes[{index}] review_status {value}; review that record's disposition in the model before reporting)");
        assert!(pdf.blocking_reasons.contains(&reason), "{:?}", pdf.blocking_reasons);
        // Metadata-only (Codex review round 2 of #1639): no PDF is emitted.
        assert!(pdf.pdf_bytes.is_empty() && pdf.page_count == 0 && pdf.text_model_findings.is_empty());
        assert!(!serde_json::to_string(&pdf).unwrap().contains("Invented blocked material record"));
    }
}

/// W-11 slice (c) (§6.2), builder to render to PDF: the desktop builder's
/// representative records (`renderedReport.test.tsx` writes them), with
/// blocking dispositions nested in structured notes and records carried into
/// their report records, block the PDF as they block the HTML; without the
/// blocking records the PDF emits, and outside local_private it refuses.
#[test]
fn the_desktop_builder_records_block_the_pdf_by_disposition_and_context() {
    const RECORDS: &str = include_str!("../../../../fixtures/reports/invented/report_sections_provenance_records.json");
    let fixture: serde_json::Value = serde_json::from_str(RECORDS).unwrap();
    let mut input = fixture_input();
    input.report_sections = serde_json::from_value(fixture["report_sections"].clone()).unwrap();
    let context: ReportContext = serde_json::from_value(serde_json::json!({
        "export_context": "local_private", "generated_at": null, "software_name": "Invented", "software_version": null,
        "build_release_identifier": null, "solver_name": null, "solver_version": null, "solver_build_ref": null,
        "analysis_run_name": null, "analysis_run_recorded_at": null, "solver_mode": null, "solver_settings_ref": null,
        "solver_settings": [], "model_coordinate_system": null, "result_coordinate_systems": []
    }))
    .unwrap();
    input.report_context = Some(context);
    let pdf = emit_calculation_report_pdf(&input);
    assert!(pdf.export_blocked);
    for needle in [
        "(provenance_notes[9] review_status rejected;",
        "(provenance_notes[10] review_status quarantined;",
        "(user_supplied_values[8] review_status rejected;",
    ] {
        assert!(pdf.blocking_reasons.iter().any(|reason| reason.contains(needle)), "{needle}: {:?}", pdf.blocking_reasons);
    }
    assert!(pdf.blocking_reasons.iter().any(|reason| reason == "section validation: REPORT_SECTION_PROTECTED_CONTENT_SUSPECTED"));
    // Metadata-only: no PDF bytes, so no record text.
    assert!(pdf.pdf_bytes.is_empty());
    let blocks = |record: &sections::Provenance| {
        matches!(record.review_status, sections::ReviewStatus::Quarantined | sections::ReviewStatus::Rejected)
            || record.redistribution_status == sections::RedistributionStatus::ProtectedSuspected
    };
    let mut clean = input.clone();
    clean.report_sections.provenance_notes.retain(|note| !blocks(note));
    clean.report_sections.user_supplied_values.retain(|value| !blocks(&value.provenance));
    let emitted = emit_calculation_report_pdf(&clean);
    assert!(!emitted.export_blocked, "{:?}", emitted.blocking_reasons);
    assert!(pdf_contains(&emitted.pdf_bytes, "report_metadata"));
    let mut public = clean.clone();
    public.report_context.as_mut().unwrap().export_context = ReportExportContext::PublicReport;
    let refused = emit_calculation_report_pdf(&public);
    assert!(refused.export_blocked);
    assert!(refused.blocking_reasons.iter().any(|reason| reason.contains("REPORT_PROVENANCE_CONTEXT_NOT_LOCAL_PRIVATE")));
    // Metadata-only under public_report and without a context: no bytes, and no
    // field of the outcome carries a record's text.
    let mut absent = clean.clone();
    absent.report_context = None;
    for outcome in [refused, emit_calculation_report_pdf(&absent)] {
        assert!(outcome.export_blocked && outcome.pdf_bytes.is_empty() && outcome.page_count == 0);
        let text = serde_json::to_string(&outcome).unwrap();
        for private in ["Invented accepted datasheet", "invented-datasheet-shelf", "invented_user_note", "Invented support record"] {
            assert!(!text.contains(private), "{private}");
        }
        let package = open_pipe_stress_pdf_emitter::assemble_full_report_package(&public);
        assert!(package.export_blocked && package.render.html.is_empty() && package.pdf.pdf_bytes.is_empty());
    }
}

/// Codex review round 3 of #1639: authored ids (paths, private text) enter
/// neither the withheld PDF outcome nor the full package assembly, in any
/// context. The input is the renderer test's private-id input, built here.
#[test]
fn authored_ids_never_enter_a_withheld_pdf_or_package_outcome() {
    let texts = ["/Users/invented-user/private-datasheets/steel-a.pdf", "C:/x.pdf", "Invented Private Client Project"];
    let mut record = invented_section_provenance();
    record.redistribution_status = sections::RedistributionStatus::PrivateOnly;
    record.privacy_classification = sections::PrivacyClassification::PrivateProjectData;
    record.review_status = sections::ReviewStatus::Quarantined;
    for local in [false, true] {
        let mut input = fixture_input();
        if local {
            input.report_context = Some(serde_json::from_value(serde_json::json!({
                "export_context": "local_private", "generated_at": null, "software_name": "Invented", "software_version": null,
                "build_release_identifier": null, "solver_name": null, "solver_version": null, "solver_build_ref": null,
                "analysis_run_name": null, "analysis_run_recorded_at": null, "solver_mode": null, "solver_settings_ref": null,
                "solver_settings": [], "model_coordinate_system": null, "result_coordinate_systems": []
            })).unwrap());
        }
        for (kind, id) in [("material", texts[0]), ("section", texts[1]), ("component", texts[2])] {
            input.report_sections.user_supplied_values.push(sections::UserSuppliedValue {
                value_id: format!("{kind}-provenance:{kind}:{id}"),
                value_category: "report_metadata".to_string(),
                source: sections::Reference::new(kind, format!("{kind}:{id}")),
                quantity: None,
                provenance: record.clone(),
                privacy_classification: sections::PrivacyClassification::PrivateProjectData,
                required_for: vec![sections::RequiredFor::Reporting],
                review_status: sections::ReviewStatus::Quarantined,
                missing_data_finding: false,
            });
        }
        let pdf = emit_calculation_report_pdf(&input);
        let package = assemble_full_report_package(&input);
        assert!(pdf.export_blocked && pdf.pdf_bytes.is_empty() && package.export_blocked);
        let text = format!("{} {}", serde_json::to_string(&pdf).unwrap(), serde_json::to_string(&package).unwrap());
        for private in texts {
            assert!(!text.contains(private), "local={local}: {private}");
        }
    }
}

// Readability (DEL-08-01 Design `exact-route-report-sections.md` §3.7, §6.3
// items 1-3): the run-name note in the header, the display rule statement and
// the diagnostic evidence block reach the PDF as they reach the HTML.
#[test]
fn the_readability_texts_reach_the_pdf() {
    use open_pipe_stress_report_renderer::{
        run_name_note_text, DESKTOP_FIXED_RUN_NAME, DIAGNOSTIC_EVIDENCE_SUBHEADING, DISPLAY_RULE_STATEMENT, QUANTITY_DISPLAY_POLICY,
    };
    let mut base = fixture_input();
    base.report_sections.run_ref.ref_id = DESKTOP_FIXED_RUN_NAME.to_string();
    let mut input = exact_input::with_exact_route(base);
    input.calculation_report.model_input_summary.unit_display_summary.as_mut().unwrap().quantity_display_policy =
        QUANTITY_DISPLAY_POLICY.to_string();
    let mut diagnostic = sections::Diagnostic {
        code: "NUMERICAL_INTEGRITY_CHECKS_PASSED".to_string(),
        class: sections::DiagnosticClass::AssumptionWarning,
        severity: sections::Severity::Info,
        source: sections::Reference::new("diagnostic_source", "core/product_physics"),
        affected_object: sections::Reference::new("affected_refs", "case:invented"),
        message: "M03-INTEGRITY-v1 invented evidence record for load case case:invented".to_string(),
        remediation: "Human review required.".to_string(),
        provenance: invented_section_provenance(),
    };
    diagnostic.message.push_str(&" StructuralReport invented".repeat(10));
    input.report_sections.diagnostics = vec![diagnostic];
    let render = render_calculation_report(&input);
    let pdf = emit_calculation_report_pdf(&input);
    assert!(!pdf.export_blocked, "{:?}", pdf.blocking_reasons);
    assert_eq!(pdf.canonical_html_sha256_hex, render.sha256_hex);
    let note = run_name_note_text(&input).unwrap();
    for needle in [
        // Short needles without parentheses: the PDF wraps long lines and
        // escapes parentheses in its strings.
        "Run name: run:preview-linear-static-001",
        "Displayed values: result values",
        "Diagnostic Evidence",
        "E1: NUMERICAL_INTEGRITY_CHECKS_PASSED",
        "M03-INTEGRITY-v1 invented evidence",
    ] {
        assert!(pdf_contains(&pdf.pdf_bytes, needle), "PDF emission must carry {needle:?}");
    }
    assert!(render.html.contains(&open_pipe_stress_report_renderer::escape_html(&note)));
    assert!(render.html.contains(&open_pipe_stress_report_renderer::escape_html(DISPLAY_RULE_STATEMENT)));
    // The shared section model carries the evidence block the PDF emits.
    let warnings = assemble_report_sections(&input).into_iter().find(|section| section.key == "warnings_assumptions_provenance").unwrap();
    assert!(warnings.blocks.iter().any(|block| matches!(block, open_pipe_stress_report_renderer::SectionBlock::Subheading { text } if text == DIAGNOSTIC_EVIDENCE_SUBHEADING)));
    assert!(warnings.blocks.iter().any(|block| matches!(block, open_pipe_stress_report_renderer::SectionBlock::Table { rows, .. }
        if rows.iter().any(|row| row[2] == "Numerical integrity checks passed (load case case:invented); full text: Diagnostic evidence E1"))));
}

/// Report composition (DEL-08-01 Design `report-section-composer.md`, slice
/// C2): the PDF emits the same composed sections as the HTML; bound row
/// members without a composition change no PDF byte; a refused composition
/// blocks the PDF and the package.
#[test]
fn composed_sections_emit_in_the_pdf_alike() {
    const VECTORS: &str = include_str!("../../../../fixtures/reports/invented/report_composition_vectors.json");
    let vectors: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
    let mut plain = fixture_input();
    plain.result_rows = serde_json::from_value(vectors["rows"].clone()).unwrap();
    let mut stripped = plain.clone();
    for row in &mut stripped.result_rows {
        row.kind = None;
        row.entity_ref = None;
        row.value_text = None;
        row.unit = None;
    }
    assert_eq!(emit_calculation_report_pdf(&plain).pdf_bytes, emit_calculation_report_pdf(&stripped).pdf_bytes);

    let mut composed = plain.clone();
    composed.report_context = Some(serde_json::from_value(serde_json::json!({
        "export_context": "local_private", "software_name": "Invented composer test",
        "solver_settings": [], "result_coordinate_systems": []
    })).unwrap());
    composed.report_composition = Some(
        serde_json::from_value(serde_json::json!({
            "composition_version": "1.0.0",
            "sections": [{"section_id": "result_stresses", "cases": "all", "view": {"kind": "largest", "limit": 1}}]
        }))
        .unwrap(),
    );
    let render = render_calculation_report(&composed);
    let pdf = emit_calculation_report_pdf(&composed);
    assert!(!pdf.export_blocked, "{:?}", pdf.blocking_reasons);
    assert_eq!(pdf.canonical_html_sha256_hex, render.sha256_hex);
    for needle in ["Result rows shown: 2 of 18.", "Stresses", "Report Composition", "Result Disclosure Lines", "result:r06", "result:r18"] {
        assert!(render.html.contains(needle), "html: {needle}");
        assert!(pdf_contains(&pdf.pdf_bytes, needle), "pdf: {needle}");
    }

    let mut refused = composed.clone();
    refused.report_composition.as_mut().unwrap().sections[0].view.limit = Some(0);
    assert!(emit_calculation_report_pdf(&refused).export_blocked);
    assert!(assemble_full_report_package(&refused).export_blocked);
}

/// Slice C5 (DEL-08-01 Design `report-section-composer.md` §2.7): model-input
/// subsections are emitted in the PDF as in the HTML, under their governed
/// parents.
#[test]
fn model_input_sections_emit_in_the_pdf_alike() {
    const VECTORS: &str = include_str!("../../../../fixtures/reports/invented/report_composition_vectors.json");
    let vectors: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
    let mut composed = fixture_input();
    composed.result_rows = serde_json::from_value(vectors["rows"].clone()).unwrap();
    composed.report_context = Some(serde_json::from_value(serde_json::json!({
        "export_context": "local_private", "software_name": "Invented composer test",
        "solver_settings": [], "result_coordinate_systems": []
    })).unwrap());
    composed.report_composition = Some(serde_json::from_value(serde_json::json!({
        "composition_version": "1.0.0",
        "sections": [
            {"section_id": "load_combinations", "cases": "all", "view": {"kind": "all"}},
            {"section_id": "input_loads", "cases": "all", "view": {"kind": "all"}}
        ]
    })).unwrap());
    composed.model_input_tables = Some(serde_json::from_value(serde_json::json!({
        "load_combinations": [{"id": "combination:PDF-C1", "label": null, "basis": "srss", "operands": "1 × case:PDF-A", "mode": null}],
        "input_loads": [{"case_id": "case:PDF-A", "load_id": "load:PDF-1", "category": "weight", "target": "element:pipe:PDF", "direction": "global_y", "magnitude": "-9.81 N/m"}]
    })).unwrap());
    let render = render_calculation_report(&composed);
    let pdf = emit_calculation_report_pdf(&composed);
    assert!(!pdf.export_blocked, "{:?}", pdf.blocking_reasons);
    assert_eq!(pdf.canonical_html_sha256_hex, render.sha256_hex);
    for needle in ["Load combinations", "combination:PDF-C1", "Applied loads", "load:PDF-1", "element:pipe:PDF", "Values as entered in the model"] {
        assert!(render.html.contains(needle), "html: {needle}");
        assert!(pdf_contains(&pdf.pdf_bytes, needle), "pdf: {needle}");
    }
    let mut unlisted = composed.clone();
    unlisted.report_composition = None;
    assert!(emit_calculation_report_pdf(&unlisted).export_blocked);
    assert!(assemble_full_report_package(&unlisted).export_blocked);
}

/// Release exit criterion 18 (DEL-08-01 REQ-024, "Package and user release"; LIM-026): the
/// PDF frame states the integrity bound as the HTML frame does, from the same functions:
/// with a standing record, its line after the standing line and the reason in the numerical
/// standing section; with none, its line and then the reason on a line of its own.
#[test]
fn the_pdf_states_the_integrity_bound_as_the_html_does() {
    use open_pipe_stress_report_renderer::standing::{integrity_bound_frame_statement, integrity_bound_reason_text};
    use open_pipe_stress_report_renderer::{integrity_bound_banner_text, integrity_bound_reason_banner_text, SectionBlock, STANDING_BY_LOAD_CASE_SUBHEADING};
    // The leading words of each, which sit on the first line of their wrapped block.
    const BOUND: &str = "Integrity bound: Reported by the solver";
    const REASON: &str = "SWBPIPE has not verified an error bound";
    assert!(integrity_bound_frame_statement().starts_with(BOUND) && integrity_bound_reason_text().starts_with(REASON));
    let at = |bytes: &[u8], needle: &str| bytes.windows(needle.len()).position(|window| window == needle.as_bytes());

    // No standing record: both in the frame, the status banner, then the bound, then the reason.
    let plain = fixture_input();
    let pdf = emit_calculation_report_pdf(&plain);
    assert_eq!(integrity_bound_banner_text(&plain), integrity_bound_frame_statement());
    assert_eq!(integrity_bound_reason_banner_text(&plain), Some(integrity_bound_reason_text()));
    let (status, bound, reason) = (at(&pdf.pdf_bytes, "Analysis status").unwrap(), at(&pdf.pdf_bytes, BOUND).unwrap(), at(&pdf.pdf_bytes, REASON).unwrap());
    assert!(status < bound && bound < reason, "{status} {bound} {reason}");
    assert_eq!(pdf.pdf_bytes.windows(REASON.len()).filter(|window| *window == REASON.as_bytes()).count(), 1);

    // A standing record: the bound in the frame after the standing line; the reason opens the
    // numerical standing section, in the section model the PDF shares with the HTML.
    let input = exact_input::with_exact_route(fixture_input());
    let pdf = emit_calculation_report_pdf(&input);
    assert!(!pdf.export_blocked, "{:?}", pdf.blocking_reasons);
    assert_eq!(integrity_bound_reason_banner_text(&input), None);
    let (line, bound, reason) =
        (at(&pdf.pdf_bytes, "Numerical health, as the solver reports it").unwrap(), at(&pdf.pdf_bytes, BOUND).unwrap(), at(&pdf.pdf_bytes, REASON).unwrap());
    assert!(line < bound && bound < reason, "{line} {bound} {reason}");
    let cases = assemble_report_sections(&input).into_iter().find(|section| section.key == "load_cases").unwrap();
    let under = cases.blocks.iter().position(|block| matches!(block, SectionBlock::Subheading { text } if text == STANDING_BY_LOAD_CASE_SUBHEADING)).unwrap();
    assert!(matches!(&cases.blocks[under + 1], SectionBlock::Paragraph { text, .. } if text == integrity_bound_reason_text()));
}

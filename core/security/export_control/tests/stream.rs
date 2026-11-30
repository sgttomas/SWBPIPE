//! A walk over a content source equals a walk over the same content as a value: the result export
//! document emitted by `open_pipe_stress_result_document_stream` (the shape the report package's
//! result document will be walked in, without the document being held) is controlled through its
//! emission, and the same document, read back from the bytes that emission staged, is controlled
//! as a value. The two controls agree in every count, every record, every member count and every
//! outcome, in every setting and in each records mode; and the walk staged the whole document.
//! A source that breaks its promises is refused.
//!
//! Run: `cargo test --manifest-path core/security/export_control/Cargo.toml --test stream`.
//! Invented data only.

mod common;

use common::*;
use open_pipe_stress_export_control::vocab::utf16_cmp;
use open_pipe_stress_export_control::{
    control_route, control_user_released_report_package_request, Content, ControlledExport, DecisionRecord, ExportContext, Records, RuleError,
};
use open_pipe_stress_export_decision::{Member, Peek, SourceObject, WalkStopped};
use open_pipe_stress_result_document_stream::DocumentSource;
use open_pipe_stress_result_export::derivative as d;
use serde_json::{json, Value};
use std::borrow::Cow;

const BASE: &str = include_str!("../../../../fixtures/results/invented/tp_phys_015_canonical_solve_result_envelope.json");
const SOURCES: &[(&str, &str)] = &[
    (
        "fixtures/reports/invented/report_standing_witnesses/pressure_3_gap_unresolved-sparse_interactive.raw.json",
        include_str!("../../../../fixtures/reports/invented/report_standing_witnesses/pressure_3_gap_unresolved-sparse_interactive.raw.json"),
    ),
    (
        "fixtures/results/preview_physics_connected_sparse.json",
        include_str!("../../../../fixtures/results/preview_physics_connected_sparse.json"),
    ),
    (
        "fixtures/results/pressure_connected_mechanics_sparse.json",
        include_str!("../../../../fixtures/results/pressure_connected_mechanics_sparse.json"),
    ),
];

/// The six row lists, as counted members.
const ROW_LISTS: [&str; 6] = [
    "$.result_envelope.result_sets[0].values",
    "$.result_envelope.review_evidence",
    "$.result_envelope.row_accounting",
    "$.result_envelope.row_disclosures",
    "$.result_envelope.source_annotations",
    "$.result_envelope.unit_preservation_witnesses",
];

/// An attested headless origin, as the result export contract tests bind one.
fn origin(source: &Value) -> Value {
    let carrier = d::checksum(source, "attested_headless_producer_carrier", d::reference("test_carrier", "export-control")).unwrap();
    json!({"origin_id":"export-control-test","origin_class":"attested_headless_producer","qualification_ref":d::reference("test_fixture","not-authentication"),"authentic_producer_available":true,"received_carrier_checksum":carrier,"original_producer_checksum":carrier,"origin_limit":"Committed producer bytes; export control test only","actual_model_ref":d::reference("model_payload",source["model_ref"].as_str().unwrap_or("")),"mechanics_run_ref":d::reference("mechanics_run",source["run_id"].as_str().unwrap_or("")),"request_model_ref":null,"request_run_ref":null,"request_alias_disclosure":null})
}

fn sorted(records: &[DecisionRecord]) -> Vec<String> {
    let mut lines: Vec<String> = records.iter().map(DecisionRecord::digest_line).collect();
    lines.sort_by(|a, b| utf16_cmp(a, b));
    lines
}

fn same(name: &str, streamed: &ControlledExport, held: &ControlledExport) {
    assert_eq!(streamed.summary, held.summary, "{name}");
    assert_eq!(streamed.tally, held.tally, "{name}");
    assert_eq!(sorted(&streamed.records), sorted(&held.records), "{name}");
    assert_eq!(streamed.member_counts, held.member_counts, "{name}");
    assert_eq!(
        (streamed.blocked, streamed.decisions_block, streamed.materialization_withheld, streamed.controlled_copy_differs),
        (held.blocked, held.decisions_block, held.materialization_withheld, held.controlled_copy_differs),
        "{name}"
    );
    assert_eq!(streamed.local_first, held.local_first, "{name}");
    assert_eq!(streamed.reserved_name_paths, held.reserved_name_paths, "{name}");
}

#[test]
fn a_walk_over_the_emission_equals_a_walk_over_the_document() {
    let base: Value = parse(BASE);
    let mut compared = 0;
    for (name, text) in SOURCES {
        let source: Value = parse(text);
        let model = json!({"project": {"id": source["model_ref"]}});
        let stream = DocumentSource::new(base.clone(), &model, &source, origin(&source), None).unwrap_or_else(|error| panic!("{name}: {error}"));
        let mut whole = Vec::new();
        stream.write_to(&mut whole).unwrap();
        let document: Value = serde_json::from_slice(&whole).unwrap();
        let routes = [("DREP-PACKAGE-SAVE-009", true), ("DREP-JSON-002", false)];
        let mut cases: Vec<(ExportContext, bool)> =
            [ExportContext::PublicReport, ExportContext::PublicExample, ExportContext::SharedModel, ExportContext::DownstreamTool].iter().map(|c| (*c, false)).collect();
        cases.push((ExportContext::LocalPrivate, false));
        cases.push((ExportContext::LocalPrivate, true));
        for (route_id, lossless) in routes {
            for (context, intent) in &cases {
                for records in [Records::All, Records::Counted(&ROW_LISTS), Records::Blocking(3)] {
                    let request = request(route_id, *context, *intent, lossless);
                    let mut staged = Vec::new();
                    let emission = stream.emission(&mut staged);
                    let streamed = control_route(Content::Object(&emission), &request, records, false).unwrap();
                    emission.finish().unwrap_or_else(|error| panic!("{name}: the emission failed: {error}"));
                    assert_eq!(staged, whole, "{name}: the walk staged the whole document");
                    let held = control_route(Content::Value(&document), &request, records, false).unwrap();
                    same(&format!("{name} {route_id} {context} {intent} {records:?}"), &streamed, &held);
                    compared += 1;
                }
            }
        }
        // The user-release projector over the emission as the request, and the document.
        for intent in [false, true] {
            let mut staged = Vec::new();
            let emission = stream.emission(&mut staged);
            let streamed = control_user_released_report_package_request(Content::Object(&emission), Content::Value(&model), intent, Records::All, false).unwrap();
            emission.finish().unwrap();
            let held = control_user_released_report_package_request(Content::Value(&document), Content::Value(&model), intent, Records::All, false).unwrap();
            same(&format!("{name} user release {intent}"), &streamed, &held);
            compared += 1;
        }
    }
    assert_eq!(compared, SOURCES.len() * (2 * 6 * 3 + 2));
}

/// A source that names a member twice, walks out of order or pairs a peek with another kind.
struct Broken {
    fault: &'static str,
}

impl SourceObject for Broken {
    fn member_names(&self) -> Vec<String> {
        match self.fault {
            "duplicate" => vec!["a".into(), "a".into()],
            _ => vec!["a".into(), "b".into()],
        }
    }

    fn peek(&self, name: &str) -> Option<Peek<'_>> {
        match (self.fault, name) {
            ("kind", "b") => Some(Peek::Object),
            ("provenance", _) => Some(Peek::Object),
            (_, "a" | "b") => Some(Peek::Value(Cow::Owned(json!(1)))),
            _ => None,
        }
    }

    fn walk(&self, visit: &mut dyn FnMut(&str, Member<'_>) -> Result<(), WalkStopped>) -> Result<(), WalkStopped> {
        let one = json!(1);
        match self.fault {
            "order" => {
                visit("b", Member::Value(&one))?;
                visit("a", Member::Value(&one))
            }
            "short" => visit("a", Member::Value(&one)),
            "value" => {
                visit("a", Member::Value(&one))?;
                visit("b", Member::Value(&json!(2)))
            }
            _ => {
                visit("a", Member::Value(&one))?;
                visit("b", Member::Value(&one))
            }
        }
    }
}

struct Provenance;

impl SourceObject for Provenance {
    fn member_names(&self) -> Vec<String> {
        vec!["provenance".into()]
    }
    fn peek(&self, name: &str) -> Option<Peek<'_>> {
        (name == "provenance").then_some(Peek::Object)
    }
    fn walk(&self, visit: &mut dyn FnMut(&str, Member<'_>) -> Result<(), WalkStopped>) -> Result<(), WalkStopped> {
        visit("provenance", Member::Object(&Broken { fault: "none" }))
    }
}

#[test]
fn a_source_that_breaks_its_promises_is_refused() {
    let request = request("DREP-PACKAGE-SAVE-009", ExportContext::LocalPrivate, true, true);
    for fault in ["duplicate", "order", "short", "value", "kind"] {
        let refused = control_route(Content::Object(&Broken { fault }), &request, Records::All, false);
        assert!(matches!(refused, Err(RuleError::ContentSourceInconsistent { .. })), "{fault}: {refused:?}");
    }
    assert!(control_route(Content::Object(&Broken { fault: "none" }), &request, Records::All, false).is_ok());
    assert!(matches!(control_route(Content::Object(&Provenance), &request, Records::All, false), Err(RuleError::ContentSourceInconsistent { .. })));
}

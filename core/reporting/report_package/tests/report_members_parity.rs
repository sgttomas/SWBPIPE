//! The native producers of a report input's row-scale members
//! (`report_package::report_members`, DEL-08-01) against report inputs the
//! desktop's builder wrote: the six exact-route witness requests
//! (`fixtures/reports/invented/exact_report_package_requests/`, written by
//! `apps/desktop/src/features/report/exactReportBelowGate.test.tsx`), the two
//! exact user-release fixtures (`fixtures/reports/invented/user_release_exact/`),
//! the pressure-free user-release vectors
//! (`fixtures/reports/invented/user_release_derivation_vectors.json`), the
//! two standing witnesses' render inputs
//! (`fixtures/reports/invented/report_standing_witnesses/`) and the report
//! members vectors (`fixtures/reports/invented/report_members_vectors/`, written
//! by `apps/desktop/src/features/report/reportMembersVectors.test.ts`), which put
//! builder output behind the units' and the coordinate systems' order, the
//! trimming of coordinate systems and section-basis tokens, a coordinate system
//! that is not text, an empty row set and the session's Diagnostics entries.
//!
//! Three branches cannot be produced by the desktop, so they are stated here on
//! constructed inputs from a reading of the builder: an exact stress headline in
//! Pa beside no row in Pa (an exact Pa headline must bind a row of the same
//! unit), a recognised section-basis token ending in U+0085 (the builder refuses
//! it as an unreadable basis) and, as the reason the section-basis vectors use
//! the solver-mode row, an edited basis on an exact stress row (it must match
//! that row's signature). Some other constructed cases stand beside the vectors
//! where no vector was made for them, each saying so.
//!
//! Equality is on canonical bytes (RFC 8785): a produced member's canonical
//! text is the committed member's. Invented data only.

use open_pipe_stress_canonical_json::canonical_json;
use open_pipe_stress_report_package::bindings::{check_report_diagnostics, check_report_result_refs, check_unit_display_summary};
use open_pipe_stress_report_package::report_members::{
    derivative_sha256, place_members, result_coordinate_systems, result_diagnostics, result_document, result_export_refs, result_rows,
    seal_report_sections, unit_display_summary, MEMBERS_NOT_PLACED,
};
use open_pipe_stress_report_package::user_release::{first_difference, session_provenance};
use open_pipe_stress_result_export::derivative::digest;
use serde_json::{json, Value};

const WITNESS_REQUESTS: [(&str, &str); 6] = [
    ("pressure_2_straight", include_str!("../../../../fixtures/reports/invented/exact_report_package_requests/pressure_2_straight.json")),
    (
        "pressure_2_load_reference_states",
        include_str!("../../../../fixtures/reports/invented/exact_report_package_requests/pressure_2_load_reference_states.json"),
    ),
    ("pressure_2_connector", include_str!("../../../../fixtures/reports/invented/exact_report_package_requests/pressure_2_connector.json")),
    ("pressure_2_realized_bend", include_str!("../../../../fixtures/reports/invented/exact_report_package_requests/pressure_2_realized_bend.json")),
    ("pressure_source_1", include_str!("../../../../fixtures/reports/invented/exact_report_package_requests/pressure_source_1.json")),
    (
        "pressure_2_connector_combinations",
        include_str!("../../../../fixtures/reports/invented/exact_report_package_requests/pressure_2_connector_combinations.json"),
    ),
];
const USER_RELEASE_EXACT: [(&str, &str); 2] = [
    ("user_release_exact/pressure_2_straight", include_str!("../../../../fixtures/reports/invented/user_release_exact/pressure_2_straight.json")),
    ("user_release_exact/pressure_source_1", include_str!("../../../../fixtures/reports/invented/user_release_exact/pressure_source_1.json")),
];
const USER_RELEASE_VECTORS: &str = include_str!("../../../../fixtures/reports/invented/user_release_derivation_vectors.json");
const VECTOR_MODEL: &str = include_str!("../../../../fixtures/model_operations/precision_connected_ui_model.json");
const VECTOR_SOURCES: [(&str, &str); 2] = [
    ("fixtures/results/preview_physics_connected_sparse.json", include_str!("../../../../fixtures/results/preview_physics_connected_sparse.json")),
    ("fixtures/results/preview_physics_connected_dense.json", include_str!("../../../../fixtures/results/preview_physics_connected_dense.json")),
];
/// The standing witnesses' render inputs (`reportStandingWitness.test.tsx`), each with the
/// raw result it was built from.
const STANDING_WITNESSES: [(&str, &str, &str); 2] = [
    (
        "standing witness pressure_3_coupled_friction_sensitive",
        include_str!("../../../../fixtures/reports/invented/report_standing_witnesses/pressure_3_coupled_friction_sensitive.render.json"),
        include_str!("../../../../fixtures/reports/invented/report_standing_witnesses/pressure_3_coupled_friction_sensitive-sparse_interactive.raw.json"),
    ),
    (
        "standing witness pressure_3_gap_unresolved",
        include_str!("../../../../fixtures/reports/invented/report_standing_witnesses/pressure_3_gap_unresolved.render.json"),
        include_str!("../../../../fixtures/reports/invented/report_standing_witnesses/pressure_3_gap_unresolved-sparse_interactive.raw.json"),
    ),
];
/// The report members vectors (`reportMembersVectors.test.ts`): report inputs the desktop's
/// builder wrote for invented edits of a committed result or its model, each with the
/// delivered result bytes it was built from and the model, or where that model sits.
const MEMBERS_VECTORS: [(&str, &str); 7] = [
    (
        "coordinate_systems_order_and_trim",
        include_str!("../../../../fixtures/reports/invented/report_members_vectors/coordinate_systems_order_and_trim.json"),
    ),
    ("section_basis_trim", include_str!("../../../../fixtures/reports/invented/report_members_vectors/section_basis_trim.json")),
    ("section_basis_nel_alone", include_str!("../../../../fixtures/reports/invented/report_members_vectors/section_basis_nel_alone.json")),
    (
        "coordinate_system_not_text",
        include_str!("../../../../fixtures/reports/invented/report_members_vectors/coordinate_system_not_text.json"),
    ),
    ("empty_rows", include_str!("../../../../fixtures/reports/invented/report_members_vectors/empty_rows.json")),
    ("exact_unknown_kind_units", include_str!("../../../../fixtures/reports/invented/report_members_vectors/exact_unknown_kind_units.json")),
    (
        "session_diagnostics_after_results",
        include_str!("../../../../fixtures/reports/invented/report_members_vectors/session_diagnostics_after_results.json"),
    ),
];
const EXACT_AUTHORING_MODEL: &str = include_str!("../../../../fixtures/model_operations/exact_pressure_authoring_model.json");
const DIAGNOSTICS_VECTORS: &str = include_str!("../../../../fixtures/reports/invented/report_diagnostics_parity.json");

/// One report input the desktop's builder wrote, with the model and the
/// source result it was built from.
struct Built {
    name: String,
    model: Value,
    source: Value,
    report: Value,
}

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// The committed report inputs the desktop's builder wrote: six full
/// local-private exact inputs, two minimal exact inputs, four minimal
/// pressure-free inputs, the two standing witnesses' render inputs and the
/// report members vectors.
fn built_reports() -> Vec<Built> {
    let mut built = Vec::new();
    for (name, text) in WITNESS_REQUESTS {
        let fixture = parse(text);
        built.push(Built {
            name: name.to_string(),
            model: fixture["model"].clone(),
            source: fixture["request"]["source_results"][0].clone(),
            report: fixture["request"]["report"].clone(),
        });
    }
    for (name, text) in USER_RELEASE_EXACT {
        let fixture = parse(text);
        built.push(Built { name: name.to_string(), model: fixture["model"].clone(), source: fixture["source"].clone(), report: fixture["request"]["report"].clone() });
    }
    let model = parse(VECTOR_MODEL);
    for vector in parse(USER_RELEASE_VECTORS)["vectors"].as_array().unwrap() {
        let path = vector["source_fixture"].as_str().unwrap();
        let source = VECTOR_SOURCES.iter().find(|(name, _)| *name == path).unwrap_or_else(|| panic!("no committed fixture {path}")).1;
        built.push(Built {
            name: format!("vector {}", vector["name"].as_str().unwrap()),
            model: model.clone(),
            source: parse(source),
            report: vector["expected"]["report"].clone(),
        });
    }
    for (name, render, raw) in STANDING_WITNESSES {
        let fixture = parse(render);
        built.push(Built { name: name.to_string(), model: parse(fixture["exact_intake_text"].as_str().unwrap()), source: parse(raw), report: fixture["input"].clone() });
    }
    // The one model a vector names rather than carries: the exact-pressure authoring model.
    let authoring_model = parse(EXACT_AUTHORING_MODEL);
    for (name, text) in MEMBERS_VECTORS {
        let fixture = parse(text);
        assert_eq!(fixture["name"], name);
        let model = match fixture.get("model_pointer") {
            None => fixture["model"].clone(),
            Some(pointer) => {
                assert_eq!((&fixture["model_fixture"], pointer), (&json!("fixtures/model_operations/exact_pressure_authoring_model.json"), &json!("")), "{name}");
                authoring_model.clone()
            }
        };
        built.push(Built {
            name: format!("members vector {name}"),
            model,
            source: parse(fixture["source_text"].as_str().unwrap()),
            report: fixture["report"].clone(),
        });
    }
    assert_eq!(built.len(), 14 + MEMBERS_VECTORS.len());
    built
}

fn members_vector(name: &str) -> Built {
    built_reports().into_iter().find(|built| built.name == format!("members vector {name}")).unwrap_or_else(|| panic!("no members vector {name}"))
}

#[track_caller]
fn assert_canonical_eq(produced: &Value, committed: &Value, what: &str) {
    if canonical_json(produced) != canonical_json(committed) {
        panic!("{what}: differs from the desktop builder's at {:?}", first_difference(committed, produced));
    }
}

/// The report input without the members the host derives: no result rows,
/// references, unit display summary or coordinate systems, and only the
/// Diagnostics entries that follow the result's. Where the source has
/// diagnostics, the sections checksum the input still states is then stale.
fn without_row_scale_members(built: &Built) -> Value {
    let mut report = built.report.clone();
    let source_diagnostics = built.source["diagnostics"].as_array().unwrap().len();
    assert!(report.as_object_mut().unwrap().remove("result_rows").is_some());
    assert!(report["calculation_report"].as_object_mut().unwrap().remove("result_export_refs").is_some());
    assert!(report["calculation_report"]["model_input_summary"].as_object_mut().unwrap().remove("unit_display_summary").is_some());
    assert!(report["report_context"].as_object_mut().unwrap().remove("result_coordinate_systems").is_some());
    report["report_sections"]["diagnostics"].as_array_mut().unwrap().drain(..source_diagnostics);
    report
}

#[test]
fn each_producer_gives_the_desktop_builders_member() {
    for built in built_reports() {
        let Built { name, model, source, report } = &built;
        let provenance = session_provenance(model).unwrap();
        let rows = source["results"].as_array().unwrap().len();
        // Every input has rows but the vector made to have none.
        assert!(rows > 0 || name == "members vector empty_rows", "{name}");

        assert_canonical_eq(&Value::Array(result_rows(source).unwrap()), &report["result_rows"], &format!("{name}: result_rows"));

        let refs = result_export_refs(source, &provenance).unwrap();
        assert_eq!(refs.len(), rows, "{name}");
        assert_canonical_eq(&Value::Array(refs), &report["calculation_report"]["result_export_refs"], &format!("{name}: result_export_refs"));

        let diagnostics = result_diagnostics(source, &provenance).unwrap();
        let committed = report["report_sections"]["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), source["diagnostics"].as_array().unwrap().len(), "{name}");
        assert_canonical_eq(&Value::Array(diagnostics.clone()), &Value::Array(committed[..diagnostics.len()].to_vec()), &format!("{name}: diagnostics"));

        assert_canonical_eq(
            &unit_display_summary(model, source).unwrap(),
            &report["calculation_report"]["model_input_summary"]["unit_display_summary"],
            &format!("{name}: unit_display_summary"),
        );
        assert_canonical_eq(
            &json!(result_coordinate_systems(source).unwrap()),
            &report["report_context"]["result_coordinate_systems"],
            &format!("{name}: result_coordinate_systems"),
        );
    }
}

/// The whole report input: the builder's input without its row-scale members,
/// completed natively and sealed, is the builder's input, byte for byte in
/// canonical form, and passes the request checks that bind those members.
#[test]
fn a_report_input_completed_natively_is_the_desktop_builders() {
    for built in built_reports() {
        let mut report = without_row_scale_members(&built);
        assert_ne!(canonical_json(&report), canonical_json(&built.report), "{}", built.name);
        place_members(&mut report, &built.model, &built.source).unwrap_or_else(|error| panic!("{}: {error}", built.name));
        seal_report_sections(&mut report).unwrap_or_else(|error| panic!("{}: {error}", built.name));
        assert_canonical_eq(&report, &built.report, &built.name);
        check_report_result_refs(&report, &built.source).unwrap();
        check_unit_display_summary(&report, &built.source).unwrap();
        check_report_diagnostics(&report, &built.source).unwrap();
    }
}

/// The session's Diagnostics entries follow the result's, in their own order:
/// the builder's input for a model whose component and material have blank
/// provenance notes carries the session's two entries after the result's. Without the
/// result's entries the input keeps the session's as the builder wrote them, and
/// placing puts the result's before them, giving the builder's list.
#[test]
fn the_sessions_diagnostics_follow_the_results() {
    let built = members_vector("session_diagnostics_after_results");
    let from_result = built.source["diagnostics"].as_array().unwrap().len();
    assert!(from_result > 0);
    let committed = built.report["report_sections"]["diagnostics"].as_array().unwrap();
    let session = &committed[from_result..];
    let codes: Vec<&str> = session.iter().map(|entry| entry["code"].as_str().unwrap()).collect();
    assert_eq!(codes, ["COMPONENT_PROVENANCE_MISSING", "MATERIAL_PROVENANCE_MISSING"]);
    let mut report = without_row_scale_members(&built);
    assert_eq!(report["report_sections"]["diagnostics"], Value::Array(session.to_vec()));
    place_members(&mut report, &built.model, &built.source).unwrap();
    assert_canonical_eq(&report["report_sections"]["diagnostics"], &built.report["report_sections"]["diagnostics"], "the result's entries, then the session's");
    check_report_diagnostics(&report, &built.source).unwrap();

    // Constructed, as every entry the builder writes after the result's names an
    // affected object: a caller's entries that carry a code only are kept as sent,
    // in their own order, after the result's.
    let sent = json!([{"code": "INVENTED_SESSION_FIRST"}, {"code": "INVENTED_SESSION_SECOND"}]);
    let mut report = without_row_scale_members(&built);
    report["report_sections"]["diagnostics"] = sent.clone();
    place_members(&mut report, &built.model, &built.source).unwrap();
    let placed = report["report_sections"]["diagnostics"].as_array().unwrap();
    assert_eq!(placed.len(), from_result + 2);
    assert_canonical_eq(&Value::Array(placed[..from_result].to_vec()), &Value::Array(committed[..from_result].to_vec()), "the result's entries");
    assert_eq!(Value::Array(placed[from_result..].to_vec()), sent);
    check_report_diagnostics(&report, &built.source).unwrap();
}

/// The seal is the builder's sections checksum: recomputed over the committed
/// sections it gives the committed value, and it follows a later change.
#[test]
fn the_sections_seal_is_the_desktop_builders_checksum() {
    for built in built_reports() {
        let committed = built.report["calculation_report"]["report_section_refs"][0]["checksum"]["value"].as_str().unwrap().to_string();
        let mut report = built.report.clone();
        report["calculation_report"]["report_section_refs"][0]["checksum"]["value"] = json!("TBD");
        seal_report_sections(&mut report).unwrap();
        assert_eq!(report["calculation_report"]["report_section_refs"][0]["checksum"]["value"], committed.as_str(), "{}", built.name);
        report["report_sections"]["assumptions"] = json!([{"changed": true}]);
        seal_report_sections(&mut report).unwrap();
        assert_ne!(report["calculation_report"]["report_section_refs"][0]["checksum"]["value"], committed.as_str(), "{}", built.name);
    }
}

/// A host that derives a member does not also take it from its caller: each of
/// the four members, present, refuses by name, and names no value.
#[test]
fn a_report_input_that_carries_a_derived_member_refuses() {
    let built = built_reports().into_iter().next().unwrap();
    let stripped = without_row_scale_members(&built);
    for (pointer, key, path) in [
        ("", "result_rows", "result_rows"),
        ("/calculation_report", "result_export_refs", "calculation_report.result_export_refs"),
        ("/calculation_report/model_input_summary", "unit_display_summary", "calculation_report.model_input_summary.unit_display_summary"),
        ("/report_context", "result_coordinate_systems", "report_context.result_coordinate_systems"),
    ] {
        for carried in [json!([]), json!(["invented-carried-value"]), json!({"invented": "carried-value"})] {
            let mut report = stripped.clone();
            report.pointer_mut(pointer).unwrap().as_object_mut().unwrap().insert(key.to_string(), carried);
            let before = report.clone();
            let error = place_members(&mut report, &built.model, &built.source).unwrap_err();
            assert_eq!(error, format!("{MEMBERS_NOT_PLACED}: the report input already carries {path}"));
            // Decided before anything is written: no derived member sits beside the caller's.
            assert_eq!(report, before, "{path}");
        }
        // A null member is an absent one.
        let mut report = stripped.clone();
        report.pointer_mut(pointer).unwrap().as_object_mut().unwrap().insert(key.to_string(), Value::Null);
        place_members(&mut report, &built.model, &built.source).unwrap();
    }
}

#[test]
fn a_report_input_with_no_place_for_a_member_refuses() {
    let built = built_reports().into_iter().next().unwrap();
    let stripped = without_row_scale_members(&built);
    for pointer in [
        "/calculation_report",
        "/calculation_report/model_input_summary",
        "/report_context",
        "/report_sections/diagnostics",
        "/report_sections",
        "/calculation_report/report_section_refs",
        "/calculation_report/report_section_refs/0/checksum",
    ] {
        let mut report = stripped.clone();
        *report.pointer_mut(pointer).unwrap() = Value::Null;
        let before = report.clone();
        let error = place_members(&mut report, &built.model, &built.source).unwrap_err();
        assert!(error.starts_with(&format!("{MEMBERS_NOT_PLACED}: ")), "{pointer}: {error}");
        assert_eq!(report, before, "{pointer}");
    }
    let error = place_members(&mut json!([]), &built.model, &built.source).unwrap_err();
    assert!(error.starts_with(&format!("{MEMBERS_NOT_PLACED}: ")), "{error}");
}

/// The seal writes only into the builder's own reference to these sections:
/// one entry, naming the sections by their id, stating SHA-256 over RFC 8785
/// for that same reference. Anything else refuses and writes nothing.
#[test]
fn the_seal_refuses_any_other_sections_reference() {
    let built = built_reports().into_iter().next().unwrap();
    let entry = built.report["calculation_report"]["report_section_refs"][0].clone();
    let with = |pointer: &str, value: Value| {
        let mut entry = entry.clone();
        *entry.pointer_mut(pointer).unwrap() = value;
        json!([entry])
    };
    for (what, refs) in [
        ("no entry", json!([])),
        ("two entries", json!([entry.clone(), entry.clone()])),
        ("no checksum", json!([{"ref": entry["ref"]}])),
        ("not a list", Value::Null),
        ("another algorithm", with("/checksum/algorithm", json!("sha512"))),
        ("another canonical form", with("/checksum/canonicalization", json!("JCS"))),
        ("a checksum of another payload", with("/checksum/payload_ref/ref_id", json!("sections:another"))),
        ("a reference to other sections", with("/ref/ref_id", json!("sections:another"))),
        ("a reference of another type", with("/ref/ref_type", json!("report"))),
    ] {
        let mut report = built.report.clone();
        report["calculation_report"]["report_section_refs"] = refs;
        let before = report.clone();
        let error = seal_report_sections(&mut report).unwrap_err();
        assert!(error.starts_with(&format!("{MEMBERS_NOT_PLACED}: ")), "{what}: {error}");
        assert_eq!(report, before, "{what}");
    }
    for (what, sections) in [("no sections", Value::Null), ("sections without an id", json!({"diagnostics": []}))] {
        let mut report = built.report.clone();
        report["report_sections"] = sections;
        let error = seal_report_sections(&mut report).unwrap_err();
        assert!(error.starts_with(&format!("{MEMBERS_NOT_PLACED}: ")), "{what}: {error}");
    }
    // A number the canonical form does not admit, anywhere in the sections.
    let mut report = built.report.clone();
    report["report_sections"]["assumptions"] = json!([1e21]);
    let before = report.clone();
    assert!(seal_report_sections(&mut report).unwrap_err().starts_with("REPORT-PACKAGE-SOURCE-INVALID: "));
    assert_eq!(report, before);
}

/// A caller's Diagnostics entry with the code and affected object of one of the
/// result's entries is a copy and refuses, whatever else it says; the refusal
/// names its index and the input is unchanged. The same code on another
/// object is not a copy. On an exact-route and on a pressure-free source.
#[test]
fn a_callers_copy_of_a_result_diagnostic_refuses() {
    let all = built_reports();
    for name in ["pressure_2_straight", "vector connected_sparse_interactive"] {
        let built = all.iter().find(|built| built.name == name).unwrap();
        let stripped = without_row_scale_members(built);
        let of_the_result = built.report["report_sections"]["diagnostics"].as_array().unwrap();
        let last = of_the_result.len() - 1;
        let mut edited = of_the_result[last].clone();
        edited["message"] = json!("invented edit");
        edited["severity"] = json!("info");
        for (what, copy) in [("a copy", of_the_result[0].clone()), ("an edited copy", edited)] {
            let mut report = stripped.clone();
            report["report_sections"]["diagnostics"] = json!([{"code": "INVENTED_SESSION"}, copy]);
            let before = report.clone();
            let error = place_members(&mut report, &built.model, &built.source).unwrap_err();
            assert_eq!(error, format!("{MEMBERS_NOT_PLACED}: report_sections.diagnostics entry 1 copies a result diagnostic's code and affected object"), "{name}: {what}");
            assert_eq!(report, before, "{name}: {what}");
        }
        let mut elsewhere = of_the_result[0].clone();
        elsewhere["affected_object"]["ref_id"] = json!("invented:other-object");
        let mut report = stripped.clone();
        report["report_sections"]["diagnostics"] = json!([elsewhere]);
        place_members(&mut report, &built.model, &built.source).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(report["report_sections"]["diagnostics"].as_array().unwrap().len(), of_the_result.len() + 1);
    }
}

/// A report input placed and not sealed states no sections checksum, and so
/// does not decode as a renderer input; sealed, it does.
#[test]
fn a_placed_input_is_not_a_renderer_input_until_it_is_sealed() {
    use open_pipe_stress_report_renderer::decode_renderable_report_input;
    let built = built_reports().into_iter().next().unwrap();
    let committed = built.report["calculation_report"]["report_section_refs"][0]["checksum"]["value"].clone();
    // Whatever the input states is removed: the builder's own digest (which the
    // stripped input no longer matches, and which placing the result's Diagnostics
    // makes right again) and a placeholder alike. Only the seal writes one.
    for stated in [committed.clone(), json!("TBD"), json!("0".repeat(64))] {
        let mut report = without_row_scale_members(&built);
        report["calculation_report"]["report_section_refs"][0]["checksum"]["value"] = stated;
        place_members(&mut report, &built.model, &built.source).unwrap();
        assert!(report["calculation_report"]["report_section_refs"][0]["checksum"].get("value").is_none());
        assert!(decode_renderable_report_input(report.clone()).is_err());
        seal_report_sections(&mut report).unwrap();
        assert_eq!(report["calculation_report"]["report_section_refs"][0]["checksum"]["value"], committed);
        assert!(decode_renderable_report_input(report).is_ok());
    }
    assert_eq!(committed.as_str().unwrap().len(), 64);
}

/// Nothing is derived from an unreadable source, and the report input offered
/// with it is unchanged.
#[test]
fn an_unreadable_source_derives_nothing() {
    let built = built_reports().into_iter().next().unwrap();
    let provenance = session_provenance(&built.model).unwrap();
    for source in [json!({}), json!({"results": "rows"})] {
        assert!(result_export_refs(&source, &provenance).unwrap_err().starts_with("REPORT-PACKAGE-BINDING-MISMATCH: "));
        assert!(unit_display_summary(&built.model, &source).unwrap_err().starts_with("REPORT-PACKAGE-BINDING-MISMATCH: "));
        assert!(result_coordinate_systems(&source).unwrap_err().starts_with("REPORT-PACKAGE-BINDING-MISMATCH: "));
        let mut report = without_row_scale_members(&built);
        let before = report.clone();
        assert!(place_members(&mut report, &built.model, &source).is_err());
        assert_eq!(report, before);
    }
    // A row with no id, and a row whose value the canonical form does not admit.
    assert!(result_export_refs(&json!({"results": [{"kind": "k"}]}), &provenance).unwrap_err().starts_with("REPORT-PACKAGE-BINDING-MISMATCH: "));
    let unsafe_row = json!({"results": [{"id": "a", "kind": "k", "unit": "N", "value": 1e21}]});
    assert!(result_export_refs(&unsafe_row, &provenance).unwrap_err().starts_with("REPORT-PACKAGE-SOURCE-INVALID: "));
    assert!(unit_display_summary(&json!({"project": {"units": []}}), &built.source).unwrap_err().starts_with("REPORT-PACKAGE-BINDING-MISMATCH: "));
}

/// The coordinate systems are each listed once, in UTF-16 code unit order, as
/// the desktop's default sort gives them, and a name is kept as written unless
/// it is blank after JavaScript's `trim` or exactly `TBD`. On the builder's input
/// for rows naming U+1F600 (a surrogate pair, which sorts before U+FF2E though
/// its code point is greater), U+FF2E, a no-break space, U+FEFF (blank to
/// JavaScript's `trim`, not to Rust's), U+0085 (blank to Rust's `trim`, not to
/// JavaScript's), padded names and `TBD`; and for a row naming the number 7,
/// which is not one.
///
/// The stored units follow the same order: on the builder's input for an exact
/// result with two rows of a kind the reader does not know, in U+1F600 and
/// U+FF2E. An empty row set gives empty members.
#[test]
fn units_and_coordinate_systems_follow_the_desktops_order() {
    let built = members_vector("coordinate_systems_order_and_trim");
    let expected = [" TBD ", " global ", "element_local", "global", "pipe_section", "\u{85}", "\u{1F600}", "\u{FF2E}"];
    assert_eq!(built.report["report_context"]["result_coordinate_systems"], json!(expected));
    assert_eq!(result_coordinate_systems(&built.source).unwrap(), expected);

    let built = members_vector("coordinate_system_not_text");
    assert_eq!(built.source["results"][0]["metadata"]["coordinate_system"], json!(7));
    let expected = ["element_local", "global", "pipe_section"];
    assert_eq!(built.report["report_context"]["result_coordinate_systems"], json!(expected));
    assert_eq!(result_coordinate_systems(&built.source).unwrap(), expected);

    let built = members_vector("exact_unknown_kind_units");
    let expected = json!(["MPa", "N", "N*m", "Pa", "mm", "mode_code", "rad", "\u{1F600}", "\u{FF2E}"]);
    assert_eq!(built.report["calculation_report"]["model_input_summary"]["unit_display_summary"]["result_units"], expected);
    assert_eq!(unit_display_summary(&built.model, &built.source).unwrap()["result_units"], expected);

    let built = members_vector("empty_rows");
    assert_eq!(built.source["results"], json!([]));
    assert_eq!(built.report["result_rows"], json!([]));
    assert_eq!(result_rows(&built.source).unwrap(), Vec::<Value>::new());
    assert_eq!(result_export_refs(&built.source, &session_provenance(&built.model).unwrap()).unwrap(), Vec::<Value>::new());
    assert_eq!(result_coordinate_systems(&built.source).unwrap(), Vec::<String>::new());
    assert_eq!(unit_display_summary(&built.model, &built.source).unwrap()["result_units"], json!([]));

    // Constructed, as no vector was made for them: an empty unit, a null one and a
    // missing one add none, and a unit that is not text refuses.
    let model = json!({"project": {"units": {"length": "m"}}});
    let source = json!({"results": [{"id": "a", "unit": null}, {"id": "b"}, {"id": "c", "unit": "N"}, {"id": "d", "unit": ""}]});
    assert_eq!(unit_display_summary(&model, &source).unwrap()["result_units"], json!(["N"]));
    for unit in [json!(7), json!(true), json!(["N"]), json!({"unit": "N"})] {
        let error = unit_display_summary(&model, &json!({"results": [{"id": "a", "unit": unit}]})).unwrap_err();
        assert_eq!(error, "REPORT-PACKAGE-BINDING-MISMATCH: a source row's unit is not text");
    }
}

/// `conversion_performed` without a row stored in Pa: on an exact-route source
/// a stress headline stored in Pa is displayed in MPa; on any other source the
/// summary is not read. Constructed: the exact case cannot be produced by the
/// desktop (an exact Pa headline must bind a row of the same unit), and no vector
/// was made for the other.
#[test]
fn a_stress_headline_stored_in_pa_is_a_conversion_on_an_exact_source_only() {
    let built = built_reports().into_iter().next().unwrap();
    let exact_identity = built.source["producer"]["semantic_contract_id"].clone();
    let model = json!({"project": {"units": {}}});
    let source = |identity: Value, headline_unit: &str| {
        json!({
            "producer": {"semantic_contract_id": identity},
            "summary": {"max_open_formula_stress_reduced_section": {"value": 1.0, "unit": headline_unit}},
            "results": [{"id": "a", "kind": "k", "value": 1, "unit": "N"}]
        })
    };
    let performed = |source: &Value| unit_display_summary(&model, source).unwrap()["conversion_performed"].clone();
    assert_eq!(performed(&source(exact_identity.clone(), "Pa")), true);
    assert_eq!(performed(&source(exact_identity, "MPa")), false);
    assert_eq!(performed(&source(json!("openpipestress.result_semantics/invented"), "Pa")), false);
}

/// The section-basis token is trimmed as JavaScript trims. On the builder's
/// input for a solver-mode row whose basis carries a token wrapped in U+FEFF
/// (which JavaScript's `trim` removes and Rust's does not) and a token led by
/// U+0085 (which Rust's `trim` removes and JavaScript's does not), the first
/// names the nominal section and the second names none; and a lone token led by
/// U+0085 names none, so its row's label carries no section basis. A recognised
/// token that U+0085 trails cannot be produced by the desktop as a report input
/// (the builder refuses it as an unreadable basis), so it is constructed here:
/// the producer refuses it too.
#[test]
fn a_section_basis_token_is_trimmed_as_the_desktop_trims() {
    let built = members_vector("section_basis_trim");
    let basis = built.source["results"][0]["metadata"]["basis"].as_str().unwrap();
    assert!(basis.ends_with(";\u{feff}section_basis=nominal_section\u{feff};\u{85}section_basis=reduced_section"), "{basis}");
    let label = "linear_solver_mode_basis (linear_solver_mode) [nominal section]";
    assert_eq!(built.report["result_rows"][0]["label"], label);
    assert_eq!(result_rows(&built.source).unwrap()[0]["label"], label);
    let built = members_vector("section_basis_nel_alone");
    let basis = built.source["results"][0]["metadata"]["basis"].as_str().unwrap();
    assert!(basis.ends_with(";\u{85}section_basis=nominal_section"), "{basis}");
    let label = "linear_solver_mode_basis (linear_solver_mode)";
    assert_eq!(built.report["result_rows"][0]["label"], label);
    assert_eq!(result_rows(&built.source).unwrap()[0]["label"], label);
    let row = |basis: &str| json!({"results": [{"id": "a", "kind": "k", "value": 1, "unit": "N", "metadata": {"component": "c", "basis": basis}}]});
    assert!(result_rows(&row("section_basis=nominal_section\u{85}")).unwrap_err().contains("unreadable section basis"));
}

/// The Diagnostics producer is the shared projection with the provenance
/// member, on every shared vector.
#[test]
fn result_diagnostics_are_the_shared_projection_with_provenance() {
    let provenance = json!({"source_name": "invented"});
    let vectors = parse(DIAGNOSTICS_VECTORS);
    let vectors = vectors["vectors"].as_array().unwrap();
    assert!(!vectors.is_empty());
    for vector in vectors {
        // A vector may state the result's combination evidence, rows and numerical cases.
        let mut source = json!({"diagnostics": vector["diagnostics"]});
        for member in ["contract_evidence", "results", "numerical_quality"] {
            if let Some(value) = vector.get(member) {
                source[member] = value.clone();
            }
        }
        let produced = result_diagnostics(&source, &provenance).unwrap();
        let expected: Vec<Value> = vector["expected"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                let mut entry = entry.clone();
                entry["provenance"] = provenance.clone();
                entry
            })
            .collect();
        assert_canonical_eq(&Value::Array(produced), &Value::Array(expected), vector["reason"].as_str().unwrap());
    }
}

/// The result document and its derivative hash, from the committed model,
/// source, run record and input manifest: the desktop assembly's document,
/// and the hash the exact report's admission binds.
#[test]
fn the_result_document_is_the_desktop_assemblys() {
    for (name, text) in USER_RELEASE_EXACT {
        let fixture = parse(text);
        let request = &fixture["request"];
        let manifest_ref = request["audit_manifest"]["manifest_id"].as_str().unwrap();
        let document =
            result_document(&fixture["model"], &fixture["source"], &fixture["run_record"], manifest_ref, &fixture["input_manifest"]["solver_basis"])
                .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_canonical_eq(&document, &request["result_documents"][0], name);
        assert_eq!(derivative_sha256(&document).unwrap(), request["report"]["exact_route"]["admission"]["derivative_sha256"], "{name}");
        // The run record's row references are not read.
        let mut header_only = fixture["run_record"].clone();
        header_only["analysis_run"]["result_refs"] = json!([]);
        let again = result_document(&fixture["model"], &fixture["source"], &header_only, manifest_ref, &fixture["input_manifest"]["solver_basis"]).unwrap();
        assert_eq!(canonical_json(&again), canonical_json(&document), "{name}");
    }
    let model = parse(VECTOR_MODEL);
    for vector in parse(USER_RELEASE_VECTORS)["vectors"].as_array().unwrap() {
        let path = vector["source_fixture"].as_str().unwrap();
        let source = parse(VECTOR_SOURCES.iter().find(|(name, _)| *name == path).unwrap().1);
        let manifest_ref = vector["expected"]["input_manifest_ref"].as_str().unwrap();
        let document = result_document(&model, &source, &vector["run_record"], manifest_ref, &vector["input_manifest"]["solver_basis"]).unwrap();
        assert_eq!(derivative_sha256(&document).unwrap(), vector["expected"]["result_document_derivative_sha256"], "{}", vector["name"]);
        // The whole document, by the digest the desktop's builder recorded for it.
        assert_eq!(digest(&document).unwrap(), vector["expected"]["result_document_sha256"].as_str().unwrap(), "{}", vector["name"]);
    }
    assert!(derivative_sha256(&json!({})).unwrap_err().starts_with("REPORT-PACKAGE-BINDING-MISMATCH: "));
}

/// A stated limit: a run record that carries a diagnostic the source does not
/// (a rule-pack reference exclusion) has no native document. The desktop's
/// assembly accepts such a run and adds a document diagnostic for it.
#[test]
fn a_run_record_with_a_rule_pack_exclusion_has_no_native_document() {
    let fixture = parse(USER_RELEASE_EXACT[0].1);
    let manifest_ref = fixture["request"]["audit_manifest"]["manifest_id"].as_str().unwrap();
    // The run record's diagnostic for an excluded reference, as the desktop's
    // `rulePackRefDiagnostic` and the host's `rule_pack_ref_diagnostic` write it.
    let identity = "invented-pack@1.0.0";
    let exclusion = json!({"source_annotation": {
        "id": format!("diagnostic:rule-pack-ref:{identity}"),
        "code": "MODEL-RULE-PACK-REF-UNRESOLVED",
        "severity": "warning",
        "message": format!("Rule pack {identity} is referenced by the model, but the local rule-pack store held no such pack for this project at solve time; it is not among this run's rule-pack references."),
        "source": "desktop/solve-rule-pack-resolution",
        "affected_refs": [identity]
    }});
    let mut run_record = fixture["run_record"].clone();
    run_record["analysis_run"]["diagnostics"].as_array_mut().unwrap().push(exclusion);
    let error = result_document(&fixture["model"], &fixture["source"], &run_record, manifest_ref, &fixture["input_manifest"]["solver_basis"]).unwrap_err();
    assert_eq!(
        error,
        "REPORT-USER-RELEASE-BASIS-INVALID: the run record carries diagnostics the source does not (a rule-pack reference exclusion is outside scope R)"
    );
    // The same run record without it has a document.
    result_document(&fixture["model"], &fixture["source"], &fixture["run_record"], manifest_ref, &fixture["input_manifest"]["solver_basis"]).unwrap();
}

// ---------------------------------------------------------------------------
// Report by handle (DEL-08-01): the row-scale members placed into the input
// the web view sends (`place_row_members`), the document base of a run with an
// excluded rule-pack reference, the streamed result document and the facts.
// Decisive comparisons (a) to (d) of the by-handle render's first piece; run
// them with `cargo test --test report_members_parity by_handle`.
// ---------------------------------------------------------------------------

use open_pipe_stress_report_package::report_members::{
    is_numerical_health_row, place_row_members, received_result_document, received_result_document_base, report_facts,
    streamed_result_document, Custody, FactsInputs, ReportRoute,
};
use open_pipe_stress_report_package::user_release::input_manifest_ref;

/// The report-by-handle vectors the desktop's builder wrote
/// (`apps/desktop/src/features/report/reportByHandleVectors.test.ts`).
const BY_HANDLE_VECTORS: [(&str, &str); 4] = [
    ("health_lines", include_str!("../../../../fixtures/reports/invented/report_by_handle_vectors/health_lines.json")),
    ("rule_pack_exclusion", include_str!("../../../../fixtures/reports/invented/report_by_handle_vectors/rule_pack_exclusion.json")),
    (
        "rule_pack_exclusion_carried",
        include_str!("../../../../fixtures/reports/invented/report_by_handle_vectors/rule_pack_exclusion_carried.json"),
    ),
    ("witness_run_records", include_str!("../../../../fixtures/reports/invented/report_by_handle_vectors/witness_run_records.json")),
];
/// The pressure-free Timoshenko render request (`timoshenkoReportAnyStanding.app.test.tsx`) and the
/// raw result it was built from.
const PF_REQUEST: &str = include_str!("../../../../fixtures/reports/invented/pf_timoshenko_not_eligible/sensitive_torsion.app_render_request.json");
const PF_RAW: &str = include_str!("../../../../fixtures/results/preview_physics_timoshenko_sensitive_torsion_sparse.json");
const STANDING_PACKAGES: [&str; 2] = [
    include_str!("../../../../fixtures/reports/invented/report_standing_witnesses/pressure_3_coupled_friction_sensitive.package.json"),
    include_str!("../../../../fixtures/reports/invented/report_standing_witnesses/pressure_3_gap_unresolved.package.json"),
];

fn by_handle_vector(name: &str) -> Value {
    let vector = parse(BY_HANDLE_VECTORS.iter().find(|(found, _)| *found == name).unwrap().1);
    assert_eq!(vector["name"], name);
    vector
}

/// The web view's input for a report by handle: the builder's input without
/// the row-scale members the host places (the source rows' projection, their
/// references and the result's Diagnostics entries), the numerical-health lines
/// after the source rows kept, and the sections checksum a placeholder. The
/// unit display summary and the coordinate systems stay: they are facts the
/// web view inserts.
fn skeleton(built: &Built) -> Value {
    let mut report = built.report.clone();
    let source_rows = built.source["results"].as_array().unwrap().len();
    let source_diagnostics = built.source["diagnostics"].as_array().unwrap().len();
    let health: Vec<Value> = report["result_rows"].as_array().unwrap()[source_rows..].to_vec();
    assert!(health.iter().all(is_numerical_health_row), "{}", built.name);
    if health.is_empty() {
        report.as_object_mut().unwrap().remove("result_rows");
    } else {
        report["result_rows"] = Value::Array(health);
    }
    assert!(report["calculation_report"].as_object_mut().unwrap().remove("result_export_refs").is_some());
    report["report_sections"]["diagnostics"].as_array_mut().unwrap().drain(..source_diagnostics);
    report["calculation_report"]["report_section_refs"][0]["checksum"]["value"] = json!("0".repeat(64));
    report
}

/// A by-handle vector's report input as a built one.
fn vector_built(name: &str) -> Built {
    let vector = by_handle_vector(name);
    Built { name: format!("by-handle vector {name}"), model: vector["model"].clone(), source: parse(vector["source_text"].as_str().unwrap()), report: vector["report"].clone() }
}

fn health_lines_built() -> Built {
    vector_built("health_lines")
}

/// The pressure-free Timoshenko render request as a built one.
fn pf_built() -> Built {
    let request = parse(PF_REQUEST);
    assert_eq!(request["raw_path"], "fixtures/results/preview_physics_timoshenko_sensitive_torsion_sparse.json");
    Built { name: "pf_timoshenko_not_eligible/sensitive_torsion".into(), model: parse(request["exact_intake_text"].as_str().unwrap()), source: parse(PF_RAW), report: request["input"].clone() }
}

/// (a), and (d) for the numerical-health lines: every committed report input
/// the desktop's builder wrote, less its row-scale members, completed by
/// `place_row_members` from the committed source, is the builder's input byte
/// for byte in canonical form.
#[test]
fn by_handle_a_every_committed_input_is_placed_natively() {
    let mut inputs = built_reports();
    inputs.extend(["health_lines", "rule_pack_exclusion", "rule_pack_exclusion_carried"].map(vector_built));
    inputs.push(pf_built());
    let mut with_health = 0;
    for built in &inputs {
        let mut report = skeleton(built);
        with_health += usize::from(report.get("result_rows").is_some());
        assert_ne!(canonical_json(&report), canonical_json(&built.report), "{}", built.name);
        place_row_members(&mut report, &built.model, &built.source).unwrap_or_else(|error| panic!("{}: {error}", built.name));
        assert_canonical_eq(&report, &built.report, &built.name);
        check_report_result_refs(&report, &built.source).unwrap();
        check_report_diagnostics(&report, &built.source).unwrap();
    }
    // 14 + 7 inputs, two by-handle vectors and the Timoshenko request without numerical-health
    // lines, and the health-lines vector.
    assert_eq!((inputs.len(), with_health), (25, 1));
}

/// The numerical-health lines are the plain pressure-free route's only: on the
/// exact and pressure-free Timoshenko routes the caller sends no row; any row
/// that is not exactly such a line refuses on every route, and nothing is
/// written.
#[test]
fn by_handle_a_caller_rows_are_numerical_health_lines_on_the_plain_route_only() {
    let health = health_lines_built();
    let lines = skeleton(&health)["result_rows"].clone();
    assert_eq!(lines.as_array().unwrap().len(), 5, "one line per state");
    let first = lines[0].clone();
    let mut routes = std::collections::BTreeSet::new();
    for built in built_reports().into_iter().chain([pf_built()]) {
        let route = ReportRoute::of(&built.source);
        routes.insert(route.name());
        let stripped = skeleton(&built);
        // An empty list is no row, on every route.
        let mut report = stripped.clone();
        report["result_rows"] = json!([]);
        place_row_members(&mut report, &built.model, &built.source).unwrap_or_else(|error| panic!("{}: {error}", built.name));
        assert_canonical_eq(&report, &built.report, &built.name);
        let mut report = stripped.clone();
        report["result_rows"] = json!([first.clone()]);
        let before = report.clone();
        let outcome = place_row_members(&mut report, &built.model, &built.source);
        if route == ReportRoute::PressureFree {
            outcome.unwrap_or_else(|error| panic!("{}: {error}", built.name));
            assert_eq!(report["result_rows"].as_array().unwrap().last(), Some(&first), "{}", built.name);
        } else {
            assert_eq!(
                outcome.unwrap_err(),
                format!("{MEMBERS_NOT_PLACED}: result_rows entry 0 is sent on the {} route, which takes no row from its caller", route.name()),
                "{}",
                built.name
            );
            assert_eq!(report, before, "{}", built.name);
        }
    }
    assert_eq!(routes.into_iter().collect::<Vec<_>>(), ["exact", "pf_timoshenko", "pressure_free"]);
    // What is not exactly a numerical-health line refuses on the plain route.
    let source_row = health.report["result_rows"][0].clone();
    let mut changed = Vec::new();
    for (key, value) in [("row_id", json!("numerical-health:")), ("case_ref", json!("load_case:other")), ("quantity_display", json!("1"))] {
        let mut line = first.clone();
        line[key] = value;
        changed.push(line);
    }
    for (key, value) in [("label", "Numerical health of the ordinary solve: invented.".to_string()), ("source_ref", String::new())] {
        let mut line = first.clone();
        line[key] = json!(value);
        changed.push(line);
    }
    let mut extra = first.clone();
    extra["kind"] = json!("invented");
    changed.push(extra);
    let mut missing = first.clone();
    missing.as_object_mut().unwrap().remove("source_ref");
    changed.push(missing);
    changed.push(source_row);
    changed.push(json!("numerical-health:case"));
    for line in changed {
        assert!(!is_numerical_health_row(&line), "{line}");
        let mut report = skeleton(&health);
        report["result_rows"].as_array_mut().unwrap().push(line.clone());
        let before = report.clone();
        assert_eq!(
            place_row_members(&mut report, &health.model, &health.source).unwrap_err(),
            format!("{MEMBERS_NOT_PLACED}: result_rows entry 5 is not a numerical-health line"),
            "{line}"
        );
        assert_eq!(report, before);
    }
}

/// The host places the references and the result's Diagnostics entries, never
/// takes them; the facts the web view inserted must be the source's.
#[test]
fn by_handle_a_placement_refuses_what_the_host_derives_or_contradicts() {
    let built = built_reports().into_iter().next().unwrap();
    let stripped = skeleton(&built);
    let mut report = stripped.clone();
    report["calculation_report"]["result_export_refs"] = json!([]);
    assert_eq!(
        place_row_members(&mut report, &built.model, &built.source).unwrap_err(),
        format!("{MEMBERS_NOT_PLACED}: the report input already carries calculation_report.result_export_refs")
    );
    let mut report = stripped.clone();
    let flag = &mut report["calculation_report"]["model_input_summary"]["unit_display_summary"]["conversion_performed"];
    *flag = json!(!flag.as_bool().unwrap());
    assert_eq!(
        place_row_members(&mut report, &built.model, &built.source).unwrap_err(),
        "REPORT-PACKAGE-BINDING-MISMATCH: calculation_report.model_input_summary.unit_display_summary is not the source's"
    );
    let mut report = stripped.clone();
    report["report_context"]["result_coordinate_systems"] = json!(["invented"]);
    assert_eq!(
        place_row_members(&mut report, &built.model, &built.source).unwrap_err(),
        "REPORT-PACKAGE-BINDING-MISMATCH: report_context.result_coordinate_systems is not the source's"
    );
    let mut report = stripped.clone();
    let copy = result_diagnostics(&built.source, &session_provenance(&built.model).unwrap()).unwrap()[0].clone();
    report["report_sections"]["diagnostics"].as_array_mut().unwrap().push(copy);
    let before = report.clone();
    assert!(place_row_members(&mut report, &built.model, &built.source).unwrap_err().contains("copies a result diagnostic's code and affected object"));
    assert_eq!(report, before);
    let mut report = stripped.clone();
    report["calculation_report"]["report_section_refs"][0]["checksum"]["canonicalization"] = json!("invented");
    let before = report.clone();
    assert!(place_row_members(&mut report, &built.model, &built.source).unwrap_err().starts_with(MEMBERS_NOT_PLACED));
    assert_eq!(report, before);
}

/// One run whose result document the native side can derive: the model, the
/// source, the session's run record (or one restated from the committed
/// document's own members) and input manifest, the custody facts, the report
/// input the desktop's builder wrote, and what the desktop committed of the
/// document.
struct Run {
    name: String,
    model: Value,
    source: Value,
    report: Value,
    run_record: Value,
    input_manifest: Value,
    custody: (String, String),
    /// The desktop's whole document, where committed.
    document: Option<Value>,
    /// The document's envelope members a package states (`solver_version`,
    /// `unit_system_ref`, `load_basis_refs`, `model_hash`), where committed.
    envelope: Option<Value>,
    /// The desktop's derivative hash, where committed.
    derivative: Option<String>,
    /// The canonical SHA-256 of the desktop's document, where committed.
    document_sha256: Option<String>,
}

/// The run record header the document base reads, restated from a committed
/// document's own members (the requests carry the document, not the record):
/// the run, the source's diagnostics, the load bases, the run hashes, the
/// statuses and the boundary, with the input manifest it names.
fn run_record_from_document(document: &Value, source: &Value, manifest: &Value) -> Value {
    let e = &document["result_envelope"];
    let sha = digest(manifest).unwrap();
    let manifest_ref = input_manifest_ref(manifest["model_basis"]["model_ref"].as_str().unwrap(), &sha);
    let object = |reference: &Value, load_case: bool| {
        let kind = reference["ref_type"].as_str().unwrap();
        json!({"object_type": if load_case && kind == "load_case" { "LoadCase" } else { kind }, "ref": reference["ref_id"]})
    };
    json!({"analysis_run": {
        "run_id": e["run_ref"]["ref_id"],
        "diagnostics": source["diagnostics"].as_array().unwrap().iter().map(|d| json!({"source_annotation": d})).collect::<Vec<_>>(),
        "load_basis_refs": e["load_basis_refs"].as_array().unwrap().iter().map(|r| object(r, true)).collect::<Vec<_>>(),
        "hashes": e["reproducibility"]["run_hashes"].as_array().unwrap().iter().map(|h| json!({
            "algorithm": h["algorithm"], "canonicalization": h["canonicalization"], "payload_ref": object(&h["payload_ref"], false), "value": h["value"]
        })).collect::<Vec<_>>(),
        "analysis_status": e["analysis_status"],
        "professional_boundary": e["professional_boundary"],
        "reproducibility": {"input_manifest_refs": [{"object_type": "InputManifest", "ref": manifest_ref}], "input_manifest_hashes": [{"value": sha}]}
    }})
}

fn envelope_of(document: &Value) -> Value {
    let e = &document["result_envelope"];
    json!({"solver_version": e["solver_version"], "unit_system_ref": e["unit_system_ref"], "load_basis_refs": e["load_basis_refs"], "model_hash": e["reproducibility"]["model_hash"]})
}

fn custody_of(report: &Value) -> Option<(String, String)> {
    let admission = report.pointer("/exact_route/admission").or_else(|| report.pointer("/pf_timoshenko/admission"))?;
    Some((admission["native_job_id"].as_str()?.to_string(), admission["received_bytes_sha256"].as_str()?.to_string()))
}

const INVENTED_JOB: &str = "invented-by-handle-job:1";

fn invented_custody() -> (String, String) {
    (INVENTED_JOB.to_string(), "ab".repeat(32))
}

/// Every committed run with a run record or a document: the six exact witness
/// requests, the two exact user-release fixtures, the four pressure-free
/// user-release vectors, the two standing witnesses, the pressure-free
/// Timoshenko render request and the three by-handle vectors with a run.
fn runs() -> Vec<Run> {
    let mut runs = Vec::new();
    for (name, text) in WITNESS_REQUESTS {
        let fixture = parse(text);
        let request = &fixture["request"];
        let document = request["result_documents"][0].clone();
        let source = request["source_results"][0].clone();
        let report = request["report"].clone();
        runs.push(Run {
            name: name.into(),
            run_record: run_record_from_document(&document, &source, &fixture["input_manifest"]),
            input_manifest: fixture["input_manifest"].clone(),
            custody: custody_of(&report).unwrap(),
            derivative: Some(document["result_envelope"]["reproducibility"]["derivative_hash"]["value"].as_str().unwrap().into()),
            document_sha256: Some(digest(&document).unwrap()),
            envelope: Some(envelope_of(&document)),
            document: Some(document),
            model: fixture["model"].clone(),
            source,
            report,
        });
    }
    for (name, text) in USER_RELEASE_EXACT {
        let fixture = parse(text);
        let document = fixture["request"]["result_documents"][0].clone();
        let report = fixture["request"]["report"].clone();
        runs.push(Run {
            name: name.into(),
            model: fixture["model"].clone(),
            source: fixture["source"].clone(),
            run_record: fixture["run_record"].clone(),
            input_manifest: fixture["input_manifest"].clone(),
            custody: custody_of(&report).unwrap(),
            derivative: Some(document["result_envelope"]["reproducibility"]["derivative_hash"]["value"].as_str().unwrap().into()),
            document_sha256: Some(digest(&document).unwrap()),
            envelope: Some(envelope_of(&document)),
            document: Some(document),
            report,
        });
    }
    let model = parse(VECTOR_MODEL);
    for vector in parse(USER_RELEASE_VECTORS)["vectors"].as_array().unwrap() {
        let path = vector["source_fixture"].as_str().unwrap();
        runs.push(Run {
            name: format!("vector {}", vector["name"].as_str().unwrap()),
            model: model.clone(),
            source: parse(VECTOR_SOURCES.iter().find(|(name, _)| *name == path).unwrap().1),
            report: vector["expected"]["report"].clone(),
            run_record: vector["run_record"].clone(),
            input_manifest: vector["input_manifest"].clone(),
            custody: invented_custody(),
            document: None,
            envelope: None,
            derivative: Some(vector["expected"]["result_document_derivative_sha256"].as_str().unwrap().into()),
            document_sha256: Some(vector["expected"]["result_document_sha256"].as_str().unwrap().into()),
        });
    }
    let records = by_handle_vector("witness_run_records");
    for ((name, render, raw), package) in STANDING_WITNESSES.into_iter().zip(STANDING_PACKAGES) {
        let (render, package) = (parse(render), parse(package));
        let shape = render["shape"].as_str().unwrap();
        assert_eq!(package["shape"], shape);
        let entry = records["witnesses"].as_array().unwrap().iter().find(|entry| entry["shape"] == shape).unwrap();
        // The vector's record is the witness's: the desktop's builder checked its
        // whole record's canonical SHA-256 against the committed one before writing
        // the members the document base reads.
        assert_eq!(entry["run_record_sha256"], package["run_record_sha256"], "{name}");
        let report = render["input"].clone();
        runs.push(Run {
            name: name.into(),
            model: parse(render["exact_intake_text"].as_str().unwrap()),
            source: parse(raw),
            run_record: json!({"analysis_run": entry["analysis_run"]}),
            input_manifest: package["input_manifest"]["manifest"].clone(),
            custody: custody_of(&report).unwrap(),
            document: None,
            envelope: None,
            derivative: Some(report["exact_route"]["admission"]["derivative_sha256"].as_str().unwrap().into()),
            document_sha256: None,
            report,
        });
    }
    // The Timoshenko request: its vector record's derivative hash is the one its admission binds
    // (checked by the desktop's builder before writing, and by (b) here).
    let pf = parse(PF_REQUEST);
    let entry = records["witnesses"].as_array().unwrap().iter().find(|entry| entry["shape"] == pf["shape"]).unwrap();
    assert!(entry["run_record_sha256"].is_null());
    let built = pf_built();
    runs.push(Run {
        name: built.name,
        model: built.model,
        source: built.source,
        run_record: json!({"analysis_run": entry["analysis_run"]}),
        input_manifest: parse(pf["input_manifest_text"].as_str().unwrap()),
        custody: custody_of(&built.report).unwrap(),
        document: None,
        envelope: None,
        derivative: Some(built.report["pf_timoshenko"]["admission"]["derivative_sha256"].as_str().unwrap().into()),
        document_sha256: None,
        report: built.report,
    });
    for name in ["health_lines", "rule_pack_exclusion", "rule_pack_exclusion_carried"] {
        let vector = by_handle_vector(name);
        runs.push(Run {
            name: format!("by-handle vector {name}"),
            model: vector["model"].clone(),
            source: parse(vector["source_text"].as_str().unwrap()),
            report: vector["report"].clone(),
            run_record: vector["run_record"].clone(),
            input_manifest: vector["input_manifest"].clone(),
            custody: invented_custody(),
            derivative: Some(vector["document_summary"]["derivative_sha256"].as_str().unwrap().into()),
            document_sha256: Some(vector["document_summary"]["sha256"].as_str().unwrap().into()),
            document: None,
            envelope: Some(json!({
                "solver_version": vector["document_summary"]["solver_version"],
                "unit_system_ref": vector["document_summary"]["unit_system_ref"],
                "load_basis_refs": vector["document_summary"]["load_basis_refs"],
                "model_hash": vector["document_summary"]["model_hash"]
            })),
        });
    }
    assert_eq!(runs.len(), 18);
    runs
}

fn manifest_ref_of(run: &Run) -> String {
    input_manifest_ref(run.input_manifest["model_basis"]["model_ref"].as_str().unwrap(), &digest(&run.input_manifest).unwrap())
}

/// (b), and (d) for the runs with an excluded rule-pack reference: the
/// streamed producer's derivative hash, without the document in memory, is
/// the desktop's for every committed run, the standing witnesses' admissions
/// included; it is the hash the in-memory document states; and its second
/// emission is that document's canonical bytes.
#[test]
fn by_handle_b_the_streamed_derivative_hash_is_the_desktops() {
    let mut compared = (0, 0, 0);
    for run in runs() {
        let manifest_ref = manifest_ref_of(&run);
        let solver_basis = &run.input_manifest["solver_basis"];
        let streamed = streamed_result_document(&run.model, &run.source, &run.run_record, &manifest_ref, solver_basis)
            .unwrap_or_else(|error| panic!("{}: {error}", run.name));
        let document = received_result_document(&run.model, &run.source, &run.run_record, &manifest_ref, solver_basis).unwrap();
        assert_eq!(streamed.derivative_sha256(), derivative_sha256(&document).unwrap(), "{}", run.name);
        let emitted = streamed.write_to(&mut std::io::sink()).unwrap();
        assert_eq!(emitted.sha256, digest(&document).unwrap(), "{}", run.name);
        assert_eq!(emitted.bytes, canonical_json(&document).len() as u64, "{}", run.name);
        assert_eq!(Some(streamed.derivative_sha256()), run.derivative.as_deref(), "{}", run.name);
        compared.0 += 1;
        if let Some(sha) = &run.document_sha256 {
            assert_eq!(&emitted.sha256, sha, "{}", run.name);
            compared.1 += 1;
        }
        if let Some(committed) = &run.document {
            assert_canonical_eq(&document, committed, &run.name);
            compared.2 += 1;
        }
    }
    // 18 derivative hashes; 15 whole documents by digest, 8 of them committed whole.
    assert_eq!(compared, (18, 15, 8));
}

/// (d), the excluded rule-pack references: each appears once among the
/// document's diagnostics, after the source's, unless a source diagnostic
/// already carries it; a run record without one has exactly the base the
/// existing producer builds.
#[test]
fn by_handle_d_a_run_with_an_excluded_rule_pack_reference_has_its_document() {
    for (name, expected_added) in [("rule_pack_exclusion", 2), ("rule_pack_exclusion_carried", 1)] {
        let run = runs().into_iter().find(|run| run.name == format!("by-handle vector {name}")).unwrap();
        let manifest_ref = manifest_ref_of(&run);
        let base = received_result_document_base(&run.model, &run.source, &run.run_record, &manifest_ref, &run.input_manifest["solver_basis"]).unwrap();
        let produced = run.source["diagnostics"].as_array().unwrap().len();
        assert_eq!(base["result_envelope"]["diagnostics"].as_array().unwrap().len(), produced + expected_added, "{name}");
        assert_canonical_eq(&base["result_envelope"]["diagnostics"], &by_handle_vector(name)["document_summary"]["diagnostics"], name);
        // The existing producer refuses the run, as it states.
        let error = result_document(&run.model, &run.source, &run.run_record, &manifest_ref, &run.input_manifest["solver_basis"]).unwrap_err();
        assert!(error.starts_with("REPORT-USER-RELEASE-BASIS-INVALID: "), "{name}: {error}");
    }
    // Without exclusions, the two bases are one.
    for run in runs().into_iter().filter(|run| !run.name.contains("rule_pack")) {
        let manifest_ref = manifest_ref_of(&run);
        let solver_basis = &run.input_manifest["solver_basis"];
        assert_eq!(
            canonical_json(&received_result_document_base(&run.model, &run.source, &run.run_record, &manifest_ref, solver_basis).unwrap()),
            canonical_json(&open_pipe_stress_report_package::user_release::current_result_document_base(&run.model, &run.source, &run.run_record, &manifest_ref, solver_basis).unwrap()),
            "{}",
            run.name
        );
    }
    // Appended diagnostics that are not exactly rule-pack reference diagnostics refuse.
    let run = runs().into_iter().find(|run| run.name == "by-handle vector rule_pack_exclusion").unwrap();
    let manifest_ref = manifest_ref_of(&run);
    let produced = run.source["diagnostics"].as_array().unwrap().len();
    let mut edits: Vec<Box<dyn Fn(&mut Value)>> = vec![
        Box::new(|item| item["source_annotation"]["message"] = json!("invented")),
        Box::new(|item| item["extra"] = json!(true)),
        Box::new(|item| item["source_annotation"]["affected_refs"] = json!(["invented@1@2"])),
        Box::new(|item| item["source_annotation"]["code"] = json!("INVENTED-CODE")),
    ];
    edits.push(Box::new(|item| *item = item["source_annotation"].clone()));
    for edit in edits {
        let mut record = run.run_record.clone();
        edit(&mut record["analysis_run"]["diagnostics"][produced]);
        let error = received_result_document_base(&run.model, &run.source, &record, &manifest_ref, &run.input_manifest["solver_basis"]).unwrap_err();
        assert!(error.starts_with("ANALYSIS_SOURCE_DIAGNOSTICS_MISMATCH: "), "{error}");
    }
    // The same identity twice refuses.
    let mut record = run.run_record.clone();
    let again = record["analysis_run"]["diagnostics"][produced].clone();
    record["analysis_run"]["diagnostics"].as_array_mut().unwrap().push(again);
    assert!(received_result_document_base(&run.model, &run.source, &record, &manifest_ref, &run.input_manifest["solver_basis"])
        .unwrap_err()
        .starts_with("ANALYSIS_SOURCE_DIAGNOSTICS_MISMATCH: "));
    // Fewer diagnostics than the source refuses.
    let mut record = run.run_record.clone();
    record["analysis_run"]["diagnostics"] = json!([]);
    if produced > 0 {
        assert_eq!(
            received_result_document_base(&run.model, &run.source, &record, &manifest_ref, &run.input_manifest["solver_basis"]).unwrap_err(),
            "REPORT-USER-RELEASE-BASIS-INVALID: the run record carries fewer diagnostics than the source"
        );
    }
}

/// The limitation entries of `report` whose id carries `infix`, in order.
fn limitations_with(report: &Value, infix: &str) -> Vec<Value> {
    report["report_sections"]["limitations"].as_array().unwrap().iter().filter(|l| l["limitation_id"].as_str().unwrap().contains(infix)).cloned().collect()
}

/// (c): the facts are the members of each committed input the desktop's
/// builder wrote: the unit display summary, the coordinate systems, the exact
/// block with its admission, the exact limitation entries, the pressure-free
/// Timoshenko limitation entry and section, the numerical standing, and the
/// result document's envelope members.
#[test]
fn by_handle_c_the_facts_are_the_desktop_builders_members() {
    let mut counted = std::collections::BTreeMap::new();
    for run in runs() {
        let custody = Custody { native_job_id: &run.custody.0, received_bytes_sha256: &run.custody.1 };
        let inputs = FactsInputs { model: &run.model, source: &run.source, run_record: &run.run_record, input_manifest: &run.input_manifest, custody, standing: None };
        let facts = report_facts(&inputs).unwrap_or_else(|error| panic!("{}: {error}", run.name));
        let report = &run.report;
        let name = &run.name;
        let route = ReportRoute::of(&run.source);
        assert_eq!(facts["route"], route.name(), "{name}");
        assert_canonical_eq(&facts["unit_display_summary"], &report["calculation_report"]["model_input_summary"]["unit_display_summary"], &format!("{name}: unit_display_summary"));
        assert_canonical_eq(&facts["result_coordinate_systems"], &report["report_context"]["result_coordinate_systems"], &format!("{name}: result_coordinate_systems"));
        assert_eq!(facts["admission"]["derivative_sha256"].as_str(), run.derivative.as_deref(), "{name}");
        assert_canonical_eq(&json!(limitations_with(report, ":exact:")), &facts["exact_limitations"], &format!("{name}: exact limitations"));
        let pf = limitations_with(report, ":pf-timoshenko:");
        assert_canonical_eq(&json!(pf), &json!(if facts["pf_timoshenko_limitation"].is_null() { vec![] } else { vec![facts["pf_timoshenko_limitation"].clone()] }), &format!("{name}: pf limitation"));
        match route {
            ReportRoute::Exact => {
                assert_canonical_eq(&facts["exact_route"], &report["exact_route"], &format!("{name}: exact_route"));
                assert_canonical_eq(&facts["admission"], &report["exact_route"]["admission"], &format!("{name}: admission"));
            }
            ReportRoute::PfTimoshenko => {
                if report.get("pf_timoshenko").is_some() {
                    assert_canonical_eq(&facts["pf_timoshenko"], &report["pf_timoshenko"], &format!("{name}: pf_timoshenko"));
                }
                assert!(facts["exact_route"].is_null());
            }
            ReportRoute::PressureFree => {
                assert!(facts["exact_route"].is_null() && facts["pf_timoshenko"].is_null() && facts["numerical_standing"].is_null(), "{name}");
                assert!(report.get("exact_route").is_none() && report.get("pf_timoshenko").is_none() && report.get("numerical_standing").is_none(), "{name}");
            }
        }
        if let Some(standing) = report.get("numerical_standing") {
            assert_canonical_eq(&facts["numerical_standing"], standing, &format!("{name}: numerical_standing"));
        }
        // What every route's admission recomputes, beside the exact block's.
        assert_eq!(facts["admission"]["received_result_sha256"], digest(&run.source).unwrap(), "{name}");
        assert_eq!(facts["admission"]["model_sha256"], digest(&run.model).unwrap(), "{name}");
        assert_eq!(facts["admission"]["input_manifest_ref"], manifest_ref_of(&run), "{name}");
        if let Some(envelope) = &run.envelope {
            assert_canonical_eq(&facts["envelope"], envelope, &format!("{name}: envelope"));
        }
        *counted.entry(route.name()).or_insert(0) += 1;
    }
    assert_eq!(counted, [("exact", 10), ("pf_timoshenko", 1), ("pressure_free", 7)].into_iter().collect());
}

/// A standing the host already holds is the one the facts state; the facts
/// refuse a manifest the run record does not name, a model the manifest does
/// not carry, and custody facts of the wrong form.
#[test]
fn by_handle_c_the_facts_refuse_an_unbound_manifest_or_custody() {
    let run = runs().into_iter().find(|run| run.name == "user_release_exact/pressure_2_straight").unwrap();
    let custody = Custody { native_job_id: &run.custody.0, received_bytes_sha256: &run.custody.1 };
    let base = FactsInputs { model: &run.model, source: &run.source, run_record: &run.run_record, input_manifest: &run.input_manifest, custody, standing: None };
    let derived = report_facts(&base).unwrap();
    let invocation = json!({"request": {"model": run.model, "materials": []}, "solver_mode": run.input_manifest["solver_basis"]["solver_mode"]});
    let standing = open_pipe_stress_result_export::reader_verdict::standing(&run.source, Some(&run.model), Some(&invocation));
    assert_eq!(report_facts(&FactsInputs { standing: Some(&standing), ..base }).unwrap(), derived);
    let mut manifest = run.input_manifest.clone();
    manifest["external_assets"] = json!(["invented"]);
    assert_eq!(report_facts(&FactsInputs { input_manifest: &manifest, ..base }).unwrap_err(), "REPORT-PACKAGE-BINDING-MISMATCH: the run record does not name the input manifest");
    let mut model = run.model.clone();
    model["project"]["name"] = json!("invented other name");
    assert_eq!(report_facts(&FactsInputs { model: &model, ..base }).unwrap_err(), "REPORT-PACKAGE-BINDING-MISMATCH: the input manifest's model payload is not the model");
    for (job, bytes, field) in [(" ", run.custody.1.as_str(), "native_job_id"), (run.custody.0.as_str(), "ABC", "received_bytes_sha256")] {
        let custody = Custody { native_job_id: job, received_bytes_sha256: bytes };
        assert_eq!(report_facts(&FactsInputs { custody, ..base }).unwrap_err(), format!("REPORT-PACKAGE-BINDING-MISMATCH: admission.{field}"));
    }
}

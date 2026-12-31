mod adverse;
mod layout;
mod recorded;
mod support;

use recorded::Available;
use std::sync::Arc;
use support::pages;
use swbpipe_model_records::model::{
    Attribution, Author, Draft, Model, Origin, Record, definition::MODEL,
};
use swbpipe_project_store::{NewSolve, Project, Solver};
use swbpipe_report::{RecordedParts, Units, recorded_pdf};
use swbpipe_results::reader::{Basis, Builder, Frame, Held, Identity, Kinds, Metadata, Query, Row};

fn kinds() -> Arc<Kinds> {
    let files = [
        include_str!("../../results/kinds/combination_modulus_basis_record.json"),
        include_str!("../../results/kinds/global_nodal_displacement_x.json"),
        include_str!("../../results/kinds/element_local_axial_normal_stress.json"),
        include_str!("../../results/kinds/nonlinear_support_active_set_state_code.json"),
        include_str!("../../results/kinds/element_local_axial_force.json"),
        include_str!("../../results/kinds/support_reaction_force_magnitude_v2.json"),
        include_str!("../../results/kinds/support_reaction_component_v2.json"),
        include_str!("../../results/kinds/spring_hanger_user_input_review.json"),
        include_str!("../../results/kinds/nonlinear_support_free_dof_work_residual.json"),
        include_str!("../../results/kinds/global_nodal_rotation_x.json"),
    ];
    Arc::new(Kinds::from_resources(files.map(str::to_owned)).unwrap())
}

fn identity(project: &str, solve: &str) -> (Model, Identity) {
    let model = Model::from_records(Draft {
        schema_version: MODEL.version.clone(),
        project: Record {
            kind: "project".into(),
            id: project.into(),
            source: Attribution {
                author: Author::Person,
                origin: Origin::Entered {},
                pending: false,
                confirmation: None,
                note: None,
            },
            fields: Default::default(),
            kept: vec![],
        },
        records: vec![],
    })
    .unwrap();
    let id = Identity {
        solve: solve.into(),
        state: model.state_id(),
        revision: 18,
    };
    (model, id)
}

fn results_pdf(
    model: &Model,
    selected: &Identity,
    table: &Held,
    units: Units,
) -> Result<Vec<u8>, String> {
    with_declarations(model, selected, table, units, kinds())
}

fn with_declarations(
    model: &Model,
    selected: &Identity,
    table: &Held,
    units: Units,
    declarations: Arc<Kinds>,
) -> Result<Vec<u8>, String> {
    let project = Project::new().unwrap();
    project
        .record_solved_state(
            NewSolve {
                state: &table.identity().state,
                model,
                table,
                mode: "sparse_interactive",
                solver: Solver::Person,
                build: "invented-solver",
                cases: vec![],
            },
            &Available,
        )
        .unwrap();
    recorded_pdf(
        &project,
        selected,
        declarations,
        RecordedParts::Results(units),
        &Available,
    )
    .map_err(|e| e.to_string())
}

fn held(identity: &Identity, rows: Vec<Row>) -> Held {
    let mut frame =
        Builder::with_context(rows.len(), usize::MAX, r#"{"diagnostics":[]}"#.into()).unwrap();
    for row in rows {
        frame.push(row).unwrap();
    }
    Held::new(
        identity.clone(),
        Frame::open(frame.finish().unwrap()).unwrap(),
        kinds(),
    )
    .unwrap()
}

fn words(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn printed_key(key: &str) -> String {
    key.chars()
        .map(|c| match c {
            '~' => "~~".into(),
            ' '..='}' | '¡'..='¬' | '®'..='ÿ' => c.to_string(),
            _ => format!("~{{{:04X}}}", c as u32),
        })
        .collect()
}

fn disallowed(text: &str) -> bool {
    text.split(|c: char| !c.is_alphabetic()).any(|token| {
        matches!(
            token.to_ascii_lowercase().as_str(),
            "certify"
                | "certified"
                | "certification"
                | "approval"
                | "approved"
                | "compliance"
                | "compliant"
                | "pass"
                | "passed"
                | "fail"
                | "failed"
                | "standing"
                | "release"
        )
    })
}

#[test]
fn catches_punctuated_or_inflected_claims() {
    for text in ["Compliance.", "failed!", "PASSED", "Certified,"] {
        assert!(disallowed(text));
    }
}

fn extracted(bytes: &[u8], selected: &Identity) -> Vec<String> {
    let pages = identified(bytes, selected);
    for page in &pages {
        assert!(
            page.contains("Ordinal Place / item Component Location Value Unit"),
            "{page}"
        );
        assert!(
            page.contains("Values rounded to six significant digits"),
            "{page}"
        );
    }
    pages
}

fn identified(bytes: &[u8], selected: &Identity) -> Vec<String> {
    let pages = pages(bytes);
    assert!(!pages.is_empty());
    pages
        .iter()
        .enumerate()
        .map(|(i, page)| {
            let text = words(page);
            for phrase in [
                format!("Page {} ", i + 1),
                format!("Version {} ", env!("CARGO_PKG_VERSION")),
                format!("Revision {} ", selected.revision),
                format!("Model state {} ", printed_key(&selected.state)),
                format!("Solve {} ", printed_key(&selected.solve)),
                "This report is not a statement of code compliance.".into(),
            ] {
                assert!(
                    text.contains(&phrase),
                    "Missing {phrase:?} on page {}: {text}",
                    i + 1
                );
            }
            let rest = text.replace("This report is not a statement of code compliance.", "");
            assert!(!disallowed(&rest), "{rest}");
            text
        })
        .collect()
}

fn displacement_rows(count: usize, direction: f64) -> Vec<Row> {
    let template = kinds()
        .get("global_nodal_displacement_x")
        .unwrap()
        .example
        .clone();
    (1..=count)
        .map(|i| {
            let mut row = template.clone();
            row.id = format!("d{i}");
            row.entity_ref = format!("N{i}");
            row.basis_ref = Some(Basis::new(
                "load_case",
                if i % 2 == 0 { "HOT" } else { "COLD" },
            ));
            row.value = Some(direction * i as f64);
            row
        })
        .collect()
}

fn results_match(pdf: &[u8], reader: &Held) -> bool {
    let pages = extracted(pdf, reader.identity());
    let mut seen = vec![false; reader.len()];
    let mut count = 0;
    for page in pages {
        let (_, body) = page.split_once("Value Unit ").unwrap();
        let (mut body, _) = body.split_once(" Recorded units").unwrap();
        let mut heading = String::new();
        while !body.is_empty() {
            let new_group = body.starts_with("load_case ");
            let Some((prefix, tail)) = body.split_once(" Node ") else {
                return false;
            };
            let ordinal = if let Some((group, number)) = prefix.rsplit_once(' ') {
                if !new_group {
                    return false;
                }
                heading = group.to_string();
                number
            } else {
                prefix
            };
            let Ok(index) = ordinal.parse::<usize>() else {
                return false;
            };
            if index >= seen.len() || seen[index] || index / 128 != count / 128 {
                return false;
            }
            let query = Query {
                offset: index,
                limit: 1,
                filter: Default::default(),
                sort: None,
                locate: None,
            };
            let rows = reader.page(&query).unwrap().rows;
            let row = &rows[0].row;
            let kind = reader.kinds().get(&row.kind).unwrap();
            let basis = row.basis_ref.as_ref().unwrap();
            let group = format!(
                "{} {} {} | Kind {} | Axes {} | Frame - Sign {}",
                basis.ref_type, basis.ref_id, kind.label, row.kind, kind.axes, kind.sign
            );
            if heading != group {
                return false;
            }
            let integer = row.value.unwrap() as i32;
            let digits = 6 - integer.abs().to_string().len();
            let expected = format!(
                "{} - - {integer}.{zeros} {} ID {}",
                row.entity_ref,
                row.unit,
                row.id,
                zeros = "0".repeat(digits)
            );
            let Some(rest) = tail.strip_prefix(&expected) else {
                return false;
            };
            if !rest.is_empty() && !rest.starts_with(' ') {
                return false;
            }
            seen[index] = true;
            body = rest.trim_start();
            count += 1;
        }
    }
    seen.iter().all(|present| *present)
}

#[test]
fn every_printed_row_matches_the_requested_solve_across_reader_and_paper_pages() {
    let (early_model, first) = identity("P1", "solve-A");
    let (later_model, second) = identity("P2", "solve-B");
    let early = held(&first, displacement_rows(137, -1.));
    let latest = held(&second, displacement_rows(16, 1.));
    let pdf = results_pdf(&early_model, &first, &early, Units::Stored).unwrap();
    assert!(results_match(&pdf, &early));
    assert!(results_match(
        &results_pdf(&later_model, &second, &latest, Units::Stored).unwrap(),
        &latest
    ));
    for incorrect in [
        second.clone(),
        Identity {
            state: second.state.clone(),
            ..first.clone()
        },
        Identity {
            solve: second.solve.clone(),
            ..first.clone()
        },
        Identity {
            revision: first.revision + 1,
            ..first.clone()
        },
    ] {
        assert!(results_pdf(&early_model, &incorrect, &early, Units::Stored).is_err());
    }
    assert!(results_pdf(&early_model, &first, &held(&first, vec![]), Units::Stored).is_err());
}

fn changed(pdf: &[u8], original: &str, replacement: &str) -> Vec<u8> {
    assert_eq!(original.len(), replacement.len());
    let mut bytes = pdf.to_vec();
    let start = bytes
        .windows(original.len())
        .position(|s| s == original.as_bytes())
        .unwrap_or_else(|| panic!("Missing PDF text to replace: {original}"));
    bytes[start..start + original.len()].copy_from_slice(replacement.as_bytes());
    bytes
}

#[test]
fn final_file_comparison_detects_sign_unit_case_and_population_errors() {
    let (original, id) = identity("P3", "solve-C");
    let table = held(&id, displacement_rows(3, -1.));
    let pdf = results_pdf(&original, &id, &table, Units::Stored).unwrap();
    assert!(results_match(&pdf, &table));
    for (before, after) in [
        ("-2.00000", "+2.00000"),
        ("(mm)", "(in)"),
        ("COLD", "WARM"),
        ("ID d2", "ID d1"),
    ] {
        assert!(!results_match(&changed(&pdf, before, after), &table));
    }
    for count in [2, 4] {
        let other = held(&id, displacement_rows(count, -1.));
        assert!(!results_match(
            &results_pdf(&original, &id, &other, Units::Stored).unwrap(),
            &table
        ));
    }
}

#[test]
fn shows_member_section_station_support_state_and_conversions() {
    let (original, id) = identity("P4", "run (cold)\\1");
    let kinds = kinds();
    let mut stress = kinds
        .get("element_local_axial_normal_stress")
        .unwrap()
        .example
        .clone();
    stress.metadata = Some(Metadata {
        component: "AXIAL".into(),
        coordinate_system: "local".into(),
        location: "end_j".into(),
        basis: "recovery; section_basis=reduced_section".into(),
        sign_convention: "positive in tension".into(),
    });
    stress.value = Some(-2.5);
    let mut data = displacement_rows(2, 1.);
    data[0].value = Some(25.4);
    data[1].value = Some(-0.);
    data.push(stress);
    let mut state = kinds
        .get("nonlinear_support_active_set_state_code")
        .unwrap()
        .example
        .clone();
    state.id = "support-state".into();
    state.value = Some(2.);
    data.push(state);
    let table = held(&id, data);
    for (units, length, zero, pressure) in [
        (Units::Si, "0.0254000 m", "-0.00000 m", "-2.50000e6 Pa"),
        (
            Units::UsCustomary,
            "1.00000 in",
            "-0.00000 in",
            "-362.594 psi",
        ),
    ] {
        let pdf = results_pdf(&original, &id, &table, units).unwrap();
        let text = extracted(&pdf, &id).join(" ");
        for token in [
            length,
            zero,
            pressure,
            "Member member-1",
            "Support support-1",
            "2.00000 state_code",
            "Frame local",
            "Member member-1 AXIAL end_j",
            "section_basis=reduced_section",
            "Zero means inactive, one active, two sticking and three sliding.",
            "Positive normal stress is tension",
        ] {
            assert!(text.contains(token), "Missing {token} in {text}");
        }
    }
}

#[test]
fn retains_original_labels_and_source_links_through_a_long_combination() {
    let (original, id) = identity("P5", "solve-E");
    let mut row = kinds()
        .get("element_local_axial_force")
        .unwrap()
        .example
        .clone();
    row.basis_ref = Some(Basis::new("combination", "=A(2)"));
    row.entity_ref = "@Café\\B".into();
    row.id = "Δ~{0394}".into();
    row.value = None;
    row.metadata = Some(Metadata {
        component: "X".into(),
        coordinate_system: "member".into(),
        location: "station-9".into(),
        basis: "explicit_user_absolute_sum".into(),
        sign_convention: "unsigned value: the absolute sum".into(),
    });
    row.source_result_refs = (0..90).map(|n| format!("source-{n:03}")).collect();
    let mut envelope = row.clone();
    envelope.id = "envelope-1".into();
    envelope.basis_ref = Some(Basis::new("envelope", "range"));
    let metadata = envelope.metadata.as_mut().unwrap();
    metadata.basis = "explicit_user_range_envelope".into();
    metadata.sign_convention = "value is the min mode-selected source result".into();
    envelope.source_result_refs.truncate(2);
    envelope.value = Some(-13.);
    let table = held(&id, vec![row, envelope]);
    let pdf = results_pdf(&original, &id, &table, Units::Stored).unwrap();
    let pages = extracted(&pdf, &id);
    assert!(pages.len() >= 3);
    assert!(pages[1].contains("(cont.)"));
    let text = pages.join(" ");
    for expected in [
        "combination =A(2)",
        "Member @Café\\B",
        "ID ~{0394}~~{0394}",
        "No value N",
        "Unsigned value with no direction.",
        "Operand factors unavailable",
        "Governing source unavailable",
        "Envelope. Minimum",
        "Different sources can govern each row.",
        "-13.0000 N",
    ] {
        assert!(text.contains(expected), "Missing {expected} in {text}");
    }
    let refs: Vec<_> = text
        .split_whitespace()
        .filter(|s| s.starts_with("source-"))
        .collect();
    assert_eq!(
        refs,
        (0..90)
            .chain(0..2)
            .map(|i| format!("source-{i:03}"))
            .collect::<Vec<_>>()
    );
}

#[test]
fn refuses_a_late_unrepresentable_conversion_and_an_oversized_identity() {
    let (original, id) = identity("P6", "solve-F");
    let mut data = displacement_rows(135, 1.);
    let mut stress = kinds()
        .get("element_local_axial_normal_stress")
        .unwrap()
        .example
        .clone();
    stress.value = Some(f64::MAX);
    data.push(stress);
    let table = held(&id, data);
    let error = results_pdf(&original, &id, &table, Units::Si).unwrap_err();
    assert!(error.contains("outside the display range"), "{error}");
    let (long_model, long) = identity("P6", &"s".repeat(200));
    let table = held(&long, displacement_rows(1, 1.));
    assert!(
        results_pdf(&long_model, &long, &table, Units::Stored)
            .unwrap_err()
            .contains("too long")
    );
}

#[test]
fn model_result_and_customary_load_remain_distinct_on_the_same_page() {
    let (original, id) = identity("P7", "solve-G");
    let mut model = displacement_rows(1, 1.).pop().unwrap();
    model.basis_ref = None;
    model.value = Some(-25.4);
    let mut force = kinds()
        .get("element_local_axial_force")
        .unwrap()
        .example
        .clone();
    force.value = Some(-4.4482216152605);
    force.source_result_refs = vec!["F1".into()];
    let table = held(&id, vec![model, force]);
    let pdf = results_pdf(&original, &id, &table, Units::UsCustomary).unwrap();
    let matches = |pdf: &[u8]| {
        let text = extracted(pdf, &id).join(" ");
        text.contains("Model Nodal displacement X")
            && text.contains("0 Node N1 - - -1.00000 in")
            && text.contains("load_case Example Local axial force")
            && text.contains("1 Member member-1 - - -1.00000 lbf")
            && text.contains("Source 0 F1")
    };
    assert!(matches(&pdf));
    assert!(!matches(&changed(&pdf, "F1) Tj", "F2) Tj")));
    assert!(!matches(&changed(&pdf, "-1.00000", "-2.00000")));
}

use super::*;

fn named_model(shared: &str, sum: &str, idle: Option<&str>) -> Model {
    model_with_bases(&[
        ("case", "HOT", Some(shared)),
        ("case", "COLD", Some(shared)),
        ("case", "IDLE", idle),
        ("combination", "C", Some(sum)),
    ])
}

pub(super) fn model_with_bases(bases: &[(&str, &str, Option<&str>)]) -> Model {
    let mut draft = model(1.).records().clone();
    draft.records.retain(|item| item.kind != "case");
    for &(kind, id, name) in bases {
        let mut item = Record {
            kind: kind.into(),
            id: id.into(),
            source: draft.project.source.clone(),
            fields: Default::default(),
            kept: vec![],
        };
        if let Some(name) = name {
            item.fields.insert(
                "name".into(),
                Field {
                    entered: Some(Entry {
                        value: Datum::Text(name.into()),
                        source: item.source.clone(),
                    }),
                    offered: None,
                },
            );
        }
        draft.records.push(item);
    }
    Model::from_records(draft).unwrap()
}

// Why: Same-named cases can share a page and readings can be grouped out of publication order.
fn matches_groups(text: &str) -> bool {
    let expected = [
        ("load_case COLD / Run (A)", "0 Node N1 - - 1.00000 mm ID d1"),
        ("load_case HOT / Run (A)", "1 Node N2 - - 2.00000 mm ID d2"),
        (
            "combination C / Sum + X",
            "2 Node N3 - - 3.00000 mm ID d3 Source 0 d1 Source 1 d2",
        ),
        ("load_case IDLE", "3 Node N4 - - 4.00000 mm ID d4"),
    ];
    matches_displacements(text, &expected)
}

fn matches_displacements(text: &str, expected: &[(&str, &str)]) -> bool {
    let quantity = "Nodal displacement X";
    text.matches(quantity).count() == expected.len()
        && expected.iter().all(|(label, row)| {
            text.split_once(&format!("{label} {quantity} "))
                .is_some_and(|(_, rest)| {
                    let group = rest.split(quantity).next().unwrap();
                    group.contains(&format!(" {row} "))
                })
        })
}

#[test]
fn moved_project_prints_the_solved_names_and_ids_in_results_and_warnings() {
    let trial = Trial::new();
    let project = Project::new().unwrap();
    let solved = named_model("Run (A)", "Sum + X", None);
    let renamed = named_model("Later run", "Later sum", Some("Later idle"));
    let mut rows = displacement_rows(4, 1.);
    rows[2].basis_ref = Some(Basis::new("combination", "C"));
    rows[2].source_result_refs = vec!["d1".into(), "d2".into()];
    rows[3].basis_ref = Some(Basis::new("load_case", "IDLE"));
    let diagnostics = r#"{"diagnostics":[
        {"code":"LOW","severity":"warning","affected_refs":["d1"]},
        {"code":"HIGH","severity":"warning","affected_refs":["HOT"]},
        {"code":"TOTAL","severity":"warning","affected_refs":["d3"]},
        {"code":"REST","severity":"warning","affected_refs":["IDLE"]},
        {"code":"GENERAL","severity":"warning"}
    ]}"#;
    let id = record(&project, &solved, "named", 9, rows, diagnostics, vec![]);
    project.save(&trial.file(), &renamed, &Available).unwrap();
    drop(project);
    let moved = trial.0.join("moved.swbpipe");
    fs::rename(trial.file(), &moved).unwrap();
    let opened = Project::open(&moved, &Available).unwrap();
    assert_eq!(opened.model.state_id(), renamed.state_id());
    assert_ne!(opened.model.state_id(), id.state);
    let pdf = |parts| report(&opened.project, &id, parts);
    let results = pdf(Results(Units::Stored));
    let warnings = pdf(Warnings);
    let both = identified(&pdf(ResultsAndWarnings(Units::Stored)), &id);
    let (last, groups) = both.split_last().unwrap();
    assert_eq!(groups, identified(&results, &id));
    let text = groups.join(" ");
    assert!(matches_groups(&text), "{text}");
    assert!(!both.join(" ").contains("Later"));
    let expected = "1 combination C / Sum + X TOTAL 2 load_case COLD / Run (A) LOW \
                    3 load_case HOT / Run (A) HIGH 4 load_case IDLE REST 5 No case named GENERAL";
    assert_eq!(warning_rows(last), expected);
    let alone = identified(&warnings, &id);
    assert_eq!(alone.len(), 1);
    assert_eq!(warning_rows(&alone[0]), expected);
    for (from, to) in [("Run", "New"), ("COLD", "WARM"), ("Sum", "Mix")] {
        let altered = identified(&changed(&results, from, to), &id);
        assert!(!matches_groups(&altered.join(" ")), "{from}");
        let altered = identified(&changed(&warnings, from, to), &id);
        assert_ne!(warning_rows(&altered[0]), expected, "{from}");
    }
    for (from, to) in [("ID d2", "ID d1"), ("Source 0 d1", "Source 0 d2")] {
        let altered = identified(&changed(&results, from, to), &id);
        assert!(!matches_groups(&altered.join(" ")), "{from}");
    }
}

#[test]
fn slashes_at_the_id_or_name_boundary_keep_rows_and_warnings_distinct() {
    let project = Project::new().unwrap();
    let solved = model_with_bases(&[
        ("case", "case /", Some("run")),
        ("case", "case", Some("/ run")),
    ]);
    let mut rows = displacement_rows(2, 1.);
    rows[0].basis_ref = Some(Basis::new("load_case", "case /"));
    rows[1].basis_ref = Some(Basis::new("load_case", "case"));
    let diagnostics = r#"{"diagnostics":[
        {"code":"W_ONE","severity":"warning","affected_refs":["case /"]},
        {"code":"W_TWO","severity":"warning","affected_refs":["case"]}
    ]}"#;
    let cases = vec![case("case /", &["W_ONE"]), case("case", &["W_TWO"])];
    let id = record(&project, &solved, "slashes", 1, rows, diagnostics, cases);
    let pdf = report(&project, &id, ResultsAndWarnings(Units::Stored));
    let pages = identified(&pdf, &id);
    let (warnings, results) = pages.split_last().unwrap();
    let expected = [
        (
            r#"load_case "case /" / run"#,
            "0 Node N1 - - 1.00000 mm ID d1",
        ),
        (
            r#"load_case case / "/ run""#,
            "1 Node N2 - - 2.00000 mm ID d2",
        ),
    ];
    let text = results.join(" ");
    assert!(matches_displacements(&text, &expected), "{text}");
    assert_eq!(
        warning_rows(warnings),
        r#"1 load_case case / "/ run" W_TWO 2 load_case "case /" / run W_ONE"#
    );
}

#[test]
fn envelope_names_follow_result_and_rowless_warning_targets() {
    let project = Project::new().unwrap();
    let solved = model_with_bases(&[
        ("envelope", "ENV1", Some("Support Peak Envelope")),
        ("envelope", "ENV2", Some("/")),
    ]);
    let mut rows = displacement_rows(1, 1.);
    rows[0].basis_ref = Some(Basis::new("envelope", "ENV1"));
    let diagnostics = r#"{"diagnostics":[
        {"code":"PEAK","severity":"warning","affected_refs":["d1"]},
        {"code":"ROWLESS","severity":"warning","affected_refs":["ENV2"]},
        {"code":"GENERAL","severity":"warning"}
    ]}"#;
    let id = record(&project, &solved, "envelopes", 1, rows, diagnostics, vec![]);
    let pdf = report(&project, &id, ResultsAndWarnings(Units::Stored));
    let pages = identified(&pdf, &id);
    let (warnings, results) = pages.split_last().unwrap();
    let expected = [(
        "envelope ENV1 / Support Peak Envelope",
        "0 Node N1 - - 1.00000 mm ID d1",
    )];
    let text = results.join(" ");
    assert!(matches_displacements(&text, &expected), "{text}");
    assert_eq!(
        warning_rows(warnings),
        r#"1 envelope ENV1 / Support Peak Envelope PEAK 2 envelope ENV2 / "/" ROWLESS 3 No case named GENERAL"#
    );
}

#[test]
fn a_synthetic_basis_cannot_impersonate_a_warning_without_a_case() {
    let project = Project::new().unwrap();
    let mut rows = displacement_rows(1, 1.);
    rows[0].basis_ref = Some(Basis::new("No", "case named"));
    let id = record(
        &project,
        &model(1.),
        "ambiguous",
        1,
        rows,
        r#"{"diagnostics":[{"code":"LOCAL","severity":"warning","affected_refs":["d1"]}]}"#,
        vec![],
    );
    for parts in [
        Results(Units::Stored),
        Warnings,
        ResultsAndWarnings(Units::Stored),
    ] {
        let reason = recorded_pdf(&project, &id, kinds(), parts, &Available).unwrap_err();
        assert!(matches!(reason, ProjectError::Refused(_)), "{reason}");
    }
}

#[test]
fn solved_name_keeps_unicode_quotes_and_a_literal_separator_in_both_sections() {
    let project = Project::new().unwrap();
    let solved = named_model("Run / \"Δ\" (A)~", "Sum", None);
    let rows = displacement_rows(1, 1.);
    let id = record(
        &project,
        &solved,
        "label",
        4,
        rows,
        r#"{"diagnostics":[{"code":"LOW","severity":"warning","affected_refs":["COLD"]}]}"#,
        vec![case("COLD", &["LOW"])],
    );
    let pdf = report(&project, &id, ResultsAndWarnings(Units::Stored));
    let pages = identified(&pdf, &id);
    assert_eq!(pages.len(), 2);
    for page in pages {
        assert!(
            page.contains(r#"load_case COLD / "Run / ""~{0394}"" (A)~~""#),
            "{page}"
        );
    }
}

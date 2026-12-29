pub(super) mod extract;
mod fixture;
use super::*;
use extract::{InputRow, rows};
use swbpipe_model_records::model::{Confirmation, PressureBasis};

const ONLY: RecordedParts = Input {
    cases: false,
    results: None,
    warnings: false,
};

fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

fn value(data: &Datum, basis: Option<PressureBasis>) -> String {
    match data {
        Datum::Text(s) => quote(s),
        Datum::List(v) => {
            if v.is_empty() {
                "None".into()
            } else {
                v.iter().map(|s| quote(s)).collect::<Vec<_>>().join(", ")
            }
        }
        Datum::Flag(v) => {
            if *v {
                "Yes".into()
            } else {
                "No".into()
            }
        }
        Datum::Quantity(q) => {
            let suffix = match basis {
                None => "",
                Some(PressureBasis::Gauge) => " gauge",
                Some(PressureBasis::Absolute) => " absolute",
                Some(PressureBasis::NotStated) => " (basis not entered)",
                Some(PressureBasis::NotApplicable) => " (surface pressure)",
            };
            format!("{} [{}]{suffix}", q.value, q.unit)
        }
    }
}

fn attribution(source: &Attribution) -> String {
    let mut parts: Vec<String> = match &source.origin {
        Origin::Entered {} => vec!["Entered".into()],
        Origin::EnteredByAssistant {} => vec!["Assistant entry".into()],
        Origin::Imported { file, record } => vec![
            "Imported".into(),
            format!("File {}", quote(file)),
            format!("Record {}", quote(record)),
        ],
        Origin::Proposed { proposal } => {
            vec!["Proposed".into(), format!("Proposal {}", quote(proposal))]
        }
        Origin::Carried { record, field } => vec![
            "Carried".into(),
            format!("Record {}", quote(record)),
            format!("Field {}", quote(field)),
        ],
        Origin::Library {
            file,
            version,
            record,
            content_sha256,
        } => vec![
            "Library".into(),
            format!("File {}", quote(file)),
            format!("Version {}", quote(version)),
            format!("Record {}", quote(record)),
            format!("SHA-256 {content_sha256}"),
        ],
    };
    parts.push(format!("Author {:?}", source.author));
    if source.pending {
        parts.push("Pending confirmation".into())
    }
    if let Some(c) = &source.confirmation {
        parts.push(format!("Confirmed by {:?}", c.by));
        parts.push(format!("Change {}", quote(&c.change)));
    }
    if let Some(note) = &source.note {
        parts.push(format!("Note {}", quote(note)))
    }
    parts.join(" | ")
}

// Why: Read each original record directly so a wrong unit, origin or note names the affected identity.
fn differences(model: &Model, printed: &[InputRow]) -> Vec<String> {
    let mut errors = vec![];
    let mut seen = 0;
    let data = model.records();
    for record in std::iter::once(&data.project).chain(&data.records) {
        let id = quote(&record.id);
        let group = format!("Record {} | {} {id}", seen + 1, record.kind);
        let mut check = |field: String, amount: String, source: String| {
            let expected = [field, amount, source];
            if !printed
                .get(seen)
                .is_some_and(|actual| actual.group == group && actual.columns == expected)
            {
                errors.push(format!(
                    "{} {:?} row {} got {:?}",
                    group,
                    expected,
                    seen + 1,
                    printed.get(seen)
                ));
            }
            seen += 1;
        };
        check("Record ID".into(), id, attribution(&record.source));
        for (key, field) in &record.fields {
            let domain = &MODEL.records[&record.kind].fields[key];
            if let Some(entry) = &field.entered {
                check(
                    format!("{key} [{domain}]"),
                    value(&entry.value, record.pressure_basis(key)),
                    attribution(&entry.source),
                );
            }
            if let Some(offer) = &field.offered {
                check(
                    format!("Offer {key} [{domain}]"),
                    value(offer, None),
                    "Offer only".into(),
                );
            }
        }
    }
    if seen != printed.len() {
        errors.push(format!("Expected {seen} rows, found {}", printed.len()))
    }
    errors
}

fn verify(model: &Model, pdf: &[u8]) {
    let printed = rows(pdf);
    let errors = differences(model, &printed);
    assert!(
        errors.is_empty(),
        "{} differences:\n{}",
        errors.len(),
        errors.join("\n")
    );
}

#[test]
fn all_fields_are_present_on_their_original_records() {
    let model = fixture::complete();
    let gaps = fixture::missing(&model);
    assert!(gaps.is_empty(), "{gaps:?}");
    let project = Project::new().unwrap();
    let id = record(&project, &model, "all-input", 5, vec![], "{}", vec![]);
    let pdf = report(&project, &id, ONLY);
    let pages = identified(&pdf, &id);
    assert!(pages.len() > 1 && pages.iter().all(|p| p.contains("SWBPIPE / Model input")));
    verify(&model, &pdf);
}

fn attributed(confirmed: bool, label: &str) -> Model {
    let mut data = model(7.).records().clone();
    let node = data.records.iter_mut().find(|r| r.id == "N1").unwrap();
    let person = node.source.clone();
    let quantity = || {
        Datum::Quantity(Quantity {
            value: 7.,
            unit: "mm".into(),
        })
    };
    let mut input = |key: &str, value, origin, author, note: Option<&str>| {
        let assistant = author == Author::Assistant;
        let source = Attribution {
            author,
            origin,
            note: note.map(str::to_owned),
            pending: assistant && !confirmed,
            confirmation: (assistant && confirmed).then(|| Confirmation {
                by: Author::Person,
                change: format!("accept-{key}"),
            }),
        };
        node.fields.insert(
            key.into(),
            Field {
                entered: Some(Entry { value, source }),
                offered: None,
            },
        );
    };
    input(
        "x",
        quantity(),
        Origin::Entered {},
        Author::Person,
        Some("survey_A"),
    );
    input(
        "y",
        quantity(),
        Origin::EnteredByAssistant {},
        Author::Assistant,
        Some("survey_B"),
    );
    input(
        "z",
        quantity(),
        Origin::Imported {
            file: "grid.dat".into(),
            record: "N:23".into(),
        },
        Author::Person,
        None,
    );
    input(
        "number",
        Datum::Text("23".into()),
        Origin::Proposed {
            proposal: "proposal-23".into(),
        },
        Author::Assistant,
        None,
    );
    input(
        "name",
        Datum::Text(label.into()),
        Origin::Library {
            file: "fixture.lib".into(),
            version: "rev-57".into(),
            content_sha256: "9d".repeat(32),
            record: "position-2".into(),
        },
        Author::Person,
        None,
    );
    input(
        "tags",
        Datum::List(vec!["A | B".into(), "C, D".into()]),
        Origin::Carried {
            record: "earlier".into(),
            field: "tags".into(),
        },
        Author::Person,
        Some("moved separately"),
    );
    node.fields.get_mut("number").unwrap().offered = Some(Datum::Text("24".into()));
    let case = data.records.iter_mut().find(|r| r.id == "HOT").unwrap();
    case.fields.insert(
        "category".into(),
        Field {
            entered: None,
            offered: Some(Datum::Text("occasional".into())),
        },
    );
    data.project.source = Attribution {
        note: Some("record only".into()),
        ..person
    };
    Model::from_records(data).unwrap()
}

#[test]
fn origins_and_notes_belong_to_each_equal_value_in_the_selected_saved_state() {
    let project = Project::new().unwrap();
    let trial = Trial::new();
    let mut history = vec![];
    for (revision, step, confirmed, label) in [
        (1, "pending", false, "East"),
        (2, "confirmed", true, "East"),
        (3, "renamed", true, "North"),
    ] {
        let model = attributed(confirmed, label);
        let id = record(
            &project,
            &model,
            step,
            revision,
            displacement_rows(1, 1.),
            r#"{"diagnostics":[]}"#,
            vec![],
        );
        history.push((model, id));
    }
    let live = attributed(true, "Later edit");
    project.save(&trial.file(), &live, &Available).unwrap();
    drop(project);
    let destination = trial.0.join("moved.swbpipe");
    fs::rename(trial.file(), &destination).unwrap();
    let opened = Project::open(&destination, &Available).unwrap();
    assert_eq!(opened.model.state_id(), live.state_id());
    for (original, id) in history {
        let pdf = report(&opened.project, &id, ONLY);
        let pages = identified(&pdf, &id);
        assert!(!pages.join(" ").contains("Later edit"));
        verify(&original, &pdf);
        if id.solve == "confirmed" {
            for (from, to) in [
                ("survey_A", "survey_B"),
                ("7 [mm]", "7 [in]"),
                ("grid.dat", "else.dat"),
                ("rev-57", "rev-58"),
                ("accept-y", "accept-x"),
                ("proposal-23", "proposal-24"),
                ("Author Person", "Author Nobody"),
                ("x [length]", "y [length]"),
            ] {
                let wrong = changed(&pdf, from, to);
                let errors = differences(&original, &rows(&wrong));
                assert!(!errors.is_empty(), "{from}");
            }
        }
    }
}

#[test]
fn selected_input_can_precede_or_be_omitted_from_other_parts() {
    let project = Project::new().unwrap();
    let original = attributed(false, "Marked");
    let id = record(
        &project,
        &original,
        "choose",
        3,
        displacement_rows(1, 1.),
        r#"{"diagnostics":[{"severity":"warning","code":"CHECK_N1","affected_refs":["COLD"]}]}"#,
        vec![],
    );
    let alone = identified(&report(&project, &id, ONLY), &id);
    for cases in [false, true] {
        for results in [None, Some(Units::Si)] {
            for warnings in [false, true] {
                let pdf = report(
                    &project,
                    &id,
                    Input {
                        cases,
                        results,
                        warnings,
                    },
                );
                let pages = identified(&pdf, &id);
                assert!(pages.starts_with(&alone));
                let other = pages[alone.len()..].join(" ");
                assert_eq!(other.contains("Cases and combinations"), cases);
                assert_eq!(other.contains("SI units"), results.is_some());
                assert_eq!(other.contains("CHECK_N1"), warnings);
                assert!(!other.contains("survey_A"));
            }
        }
    }
    let omitted = identified(
        &report(
            &project,
            &id,
            CasesAndCombinations {
                results: Some(Units::Si),
                warnings: true,
            },
        ),
        &id,
    )
    .join(" ");
    assert!(
        !omitted.contains("Model input")
            && !omitted.contains("survey_A")
            && !omitted.contains("fixture.lib")
    );
}

#[test]
fn long_wrapped_values_and_sources_stay_on_their_own_row() {
    let project = Project::new().unwrap();
    let label = "  東京 (north) \\Δ~+ | \"Ö\"  ".repeat(90);
    let mut data = attributed(true, &label).records().clone();
    let node = data.records.iter_mut().find(|r| r.id == "N1").unwrap();
    node.fields
        .get_mut("name")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source
        .note = Some("Σ tube ~~{0020}  № 17\n".repeat(167));
    let original = Model::from_records(data).unwrap();
    let id = record(&project, &original, "wrapping", 1, vec![], "{}", vec![]);
    let pdf = report(&project, &id, ONLY);
    let docs = identified(&pdf, &id);
    assert!(docs.len() >= 4);
    assert!(docs.iter().any(|p| p.contains("Continued | name [text]")));
    verify(&original, &pdf);
}

#[test]
fn oversized_identity_has_a_named_row_on_every_continuation() {
    let mut data = model(7.).records().clone();
    data.records.retain(|record| record.kind == "node");
    let key = "line / Δ~\"23\" ".repeat(150) + "end";
    data.records[0].id = key.clone();
    let original = Model::from_records(data).unwrap();
    let project = Project::new().unwrap();
    let id = record(&project, &original, "oversized", 1, vec![], "{}", vec![]);
    let pdf = report(&project, &id, ONLY);
    let docs = identified(&pdf, &id);
    assert!(docs.len() >= 3);
    assert!(docs[0].contains("Record 1 | project"));
    assert!(!docs[0].contains("Record 2 | node"));
    for page in &docs[1..] {
        assert!(page.contains("Record 2 | node | Full ID in row 2"));
    }
    let input = rows(&pdf);
    assert_eq!(input.len(), 3);
    assert_eq!(input[1].columns[0], "Record ID");
    assert_eq!(input[1].columns[1], quote(&key));
    assert_eq!(input[2].group, input[1].group);
    assert_eq!(input[2].columns[0], "x [length]");
    assert_eq!(input[2].columns[1], "7 [mm]");
}

fn wrapped_band(second: &str) {
    let mut data = model(7.).records().clone();
    data.records.retain(|r| r.kind == "node");
    let node = &mut data.records[0];
    let prefix = "A".repeat(99);
    node.id = format!("{prefix} {second} end");
    node.fields
        .get_mut("x")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source
        .note = Some("survey line ".repeat(200));
    let original = Model::from_records(data).unwrap();
    let project = Project::new().unwrap();
    let id = record(&project, &original, "band", 2, vec![], "{}", vec![]);
    let pdf = report(&project, &id, ONLY);
    let sheets = pages(&pdf);
    let heading = [
        format!("Record 2 | node \"{prefix}"),
        format!("{second} end\""),
    ];
    for sheet in &sheets {
        let lines: Vec<_> = sheet.lines().map(words).collect();
        assert!(lines.windows(2).any(|pair| pair == heading), "{sheet}");
    }
    assert!(
        sheets
            .iter()
            .any(|page| words(page).contains("Continued | x [length]"))
    );
    verify(&original, &pdf);
    let wrong = changed(&pdf, "7 [mm]", "8 [mm]");
    let errors = differences(&original, &rows(&wrong));
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("x [length]"));
}

#[test]
fn wrapped_band_can_start_with_a_number() {
    wrapped_band("23456");
}

#[test]
fn wrapped_band_can_start_with_a_continuation_marker() {
    wrapped_band("(cont.)");
}

#[test]
fn wrapped_band_can_start_with_record() {
    wrapped_band("Record");
}

use super::*;

fn definitions(category: &str, scale: f64) -> Model {
    let mut draft = model(1.).records().clone();
    draft.records.retain(|r| r.kind != "case");
    let text = |s: &str| Datum::Text(s.into());
    let factor = |value| {
        Datum::Quantity(Quantity {
            value,
            unit: "1".into(),
        })
    };
    let entered = |value| Field {
        entered: Some(Entry {
            value,
            source: draft.project.source.clone(),
        }),
        offered: None,
    };
    let offered = |value| Field {
        entered: None,
        offered: Some(value),
    };
    let mut add = |kind: &str, id: &str, fields: Vec<(&str, Field)>| {
        draft.records.push(Record {
            kind: kind.into(),
            id: id.into(),
            source: draft.project.source.clone(),
            fields: fields
                .into_iter()
                .map(|(key, field)| (key.into(), field))
                .collect(),
            kept: vec![],
        });
    };
    add(
        "case",
        "HOT",
        vec![
            ("name", entered(text(r#"Run "A""#))),
            ("category", entered(text(category))),
        ],
    );
    add(
        "case",
        "COLD",
        vec![
            ("name", entered(text("Weight"))),
            ("category", entered(text("  Seismic OBE  "))),
        ],
    );
    add("case", "IDLE", vec![("category", offered(text("test")))]);
    for (id, method, category) in [
        ("D", "algebraic", offered(text("expansion"))),
        ("ABS", "absolute", entered(text("test: ΔP"))),
        ("RSS", "srss", entered(text("sustained"))),
    ] {
        let mut fields = vec![("method", entered(text(method))), ("category", category)];
        if id == "ABS" {
            fields.push(("name", entered(text("Total"))));
        }
        add("combination", id, fields);
    }
    for (id, parent, operand, value) in [
        ("t1", "D", "HOT", entered(factor(1.))),
        ("t2", "D", "COLD", entered(factor(-1.))),
        ("t3", "ABS", "D", entered(factor(scale))),
        ("t4", "ABS", "COLD", entered(factor(-0.5))),
        ("t5", "RSS", "ABS", entered(factor(3.))),
        ("t6", "RSS", "HOT", offered(factor(1.))),
    ] {
        add(
            "term",
            id,
            vec![
                ("combination", entered(text(parent))),
                ("operand", entered(text(operand))),
                ("factor", value),
            ],
        );
    }
    for (id, name, members) in [("E", "Range", ["HOT", "D"]), ("F", "Outer", ["ABS", "E"])] {
        add(
            "envelope",
            id,
            vec![
                ("name", entered(text(name))),
                ("category", entered(text("test"))),
                (
                    "operands",
                    entered(Datum::List(members.map(String::from).into())),
                ),
            ],
        );
    }
    Model::from_records(draft).unwrap()
}

// Why: A reference to another record is no substitute for that record's own definition.
fn differences(text: &str, category: &str, scale: f64) -> Vec<String> {
    let expected = [
        format!(r#"Case "HOT" | Name "Run ""A""" | Category "{category}""#),
        r#"Case "COLD" | Name "Weight" | Category " ~{0020}Seismic OBE ~{0020}""#.into(),
        r#"Case "IDLE" | Name Not entered | Category Not entered"#.into(),
        r#"Combination "D" | Name Not entered | Category Not entered
           Method Algebraic sum | Difference "HOT" minus "COLD"
           Term "t1" | Case "HOT" | Factor 1 [1]
           Term "t2" | Case "COLD" | Factor -1 [1]"#
            .into(),
        format!(
            r#"Combination "ABS" | Name "Total" | Category "test: ~{{0394}}P"
           Method Absolute sum
           Term "t3" | Combination "D" | Factor {scale} [1]
           Term "t4" | Case "COLD" | Factor -0.5 [1]"#
        ),
        r#"Combination "RSS" | Name Not entered | Category "sustained"
           Method Square root of the sum of squares
           Term "t5" | Combination "ABS" | Factor 3 [1]
           Term "t6" | Case "HOT" | Factor Not entered"#
            .into(),
        r#"Envelope "E" | Name "Range" | Category "test"
           Method Envelope | Greatest and least per quantity | No factors
           Operand 1 | Case "HOT"
           Operand 2 | Combination "D""#
            .into(),
        r#"Envelope "F" | Name "Outer" | Category "test"
           Method Envelope | Greatest and least per quantity | No factors
           Operand 1 | Combination "ABS"
           Operand 2 | Envelope "E""#
            .into(),
    ];
    let mut errors = vec![];
    for definition in &expected {
        let (key, _) = definition.split_once(" | Name ").unwrap();
        if text.matches(&format!("{key} | Name ")).count() != 1
            || !text.contains(&format!("{} ", words(definition)))
        {
            errors.push(key.to_owned());
        }
    }
    let all = expected.join(" ");
    for label in [" | Name ", "Method ", "Term \"", "Factor ", "Operand "] {
        if text.matches(label).count() != all.matches(label).count() {
            errors.push(format!("count of {label}"));
        }
    }
    errors
}

#[test]
fn reopened_definitions_follow_each_recorded_solve() {
    let trial = Trial::new();
    let project = Project::new().unwrap();
    let save = |name, revision, category, scale| {
        let input = definitions(category, scale);
        let id = record(
            &project,
            &input,
            name,
            revision,
            displacement_rows(2, 1.),
            r#"{"diagnostics":[]}"#,
            vec![case("HOT", &[]), case("COLD", &[])],
        );
        project.save(&trial.file(), &input, &Available).unwrap();
        id
    };
    let first = save("first", 1, "operating", 2.5);
    let second = save("second", 2, "occasional", 3.25);
    assert_ne!(first.state, second.state);
    drop(project);
    let opened = Project::open(&trial.file(), &Available).unwrap();
    assert_eq!(opened.model.state_id(), second.state);
    for (id, category, scale) in [(&first, "operating", 2.5), (&second, "occasional", 3.25)] {
        let pdf = report(
            &opened.project,
            id,
            CasesAndCombinations {
                results: None,
                warnings: false,
            },
        );
        let text = identified(&pdf, id).join(" ");
        let errors = differences(&text, category, scale);
        assert!(errors.is_empty(), "{errors:?} in {text}");
        if id == &first {
            for (before, after, owner) in [
                ("Weight", "Winter", r#"Case "COLD""#),
                ("Factor -1", "Factor +1", r#"Combination "D""#),
                (
                    r#"Operand 2 | Envelope "E""#,
                    r#"Operand 2 | Envelope "F""#,
                    r#"Envelope "F""#,
                ),
            ] {
                let altered = identified(&changed(&pdf, before, after), id).join(" ");
                assert_eq!(differences(&altered, category, scale), [owner]);
            }
        }
    }
}

const ONLY: RecordedParts = CasesAndCombinations {
    results: None,
    warnings: false,
};

fn put(record: &mut Record, key: &str, value: Datum) {
    record.fields.insert(
        key.into(),
        Field {
            entered: Some(Entry {
                value,
                source: record.source.clone(),
            }),
            offered: None,
        },
    );
}

fn loaded(count: usize, force: f64) -> Model {
    let mut draft = model(1.).records().clone();
    let mut ids = vec![];
    for i in 0..count {
        let mut load = Record {
            kind: "point_load".into(),
            id: format!("F-{i:03}"),
            source: draft.project.source.clone(),
            fields: Default::default(),
            kept: vec![],
        };
        put(&mut load, "node", Datum::Text("N1".into()));
        put(&mut load, "axes", Datum::Text("model".into()));
        put(
            &mut load,
            "force_y",
            Datum::Quantity(Quantity {
                value: force - i as f64,
                unit: "N".into(),
            }),
        );
        put(
            &mut load,
            "moment_x",
            Datum::Quantity(Quantity {
                value: 0.0125,
                unit: "N*m".into(),
            }),
        );
        put(&mut load, "is_weight", Datum::Flag(false));
        put(&mut load, "notes", Datum::Text("OMIT_LOAD_NOTE".into()));
        ids.push(load.id.clone());
        draft.records.push(load);
    }
    let case = |key: &str| draft.records.iter().position(|r| r.id == key).unwrap();
    let (hot, cold) = (case("HOT"), case("COLD"));
    ids.reverse();
    put(&mut draft.records[hot], "loads", Datum::List(ids));
    put(&mut draft.records[cold], "loads", Datum::List(vec![]));
    put(
        &mut draft.records[hot],
        "category",
        Datum::Text("operating-upset".into()),
    );
    Model::from_records(draft).unwrap()
}

#[test]
fn every_selection_keeps_only_the_requested_sections_and_original_loads() {
    let trial = Trial::new();
    let project = Project::new().unwrap();
    let id = record(
        &project,
        &loaded(2, -6.25),
        "old",
        9,
        displacement_rows(1, 1.),
        r#"{"diagnostics":[{"code":"ON_ONE","severity":"warning","affected_refs":["COLD"]}]}"#,
        vec![case("COLD", &["ON_ONE"])],
    );
    project
        .save(&trial.file(), &loaded(1, 437.), &Available)
        .unwrap();
    drop(project);
    let opened = Project::open(&trial.file(), &Available).unwrap();
    assert_ne!(opened.model.state_id(), id.state);
    for (parts, cases, results, warnings) in [
        (ONLY, true, false, false),
        (
            CasesAndCombinations {
                results: Some(Units::Si),
                warnings: false,
            },
            true,
            true,
            false,
        ),
        (
            CasesAndCombinations {
                results: None,
                warnings: true,
            },
            true,
            false,
            true,
        ),
        (
            CasesAndCombinations {
                results: Some(Units::Si),
                warnings: true,
            },
            true,
            true,
            true,
        ),
        (Results(Units::Si), false, true, false),
        (Warnings, false, false, true),
        (ResultsAndWarnings(Units::Si), false, true, true),
    ] {
        let pdf = report(&opened.project, &id, parts);
        let sheets = identified(&pdf, &id);
        let mut expected = vec![];
        if cases {
            expected.push("Cases and combinations")
        }
        if results {
            expected.push("Results")
        }
        if warnings {
            expected.push("Warnings")
        }
        assert_eq!(sheets.len(), expected.len());
        for (page, title) in sheets.iter().zip(expected) {
            assert!(page.contains(&format!("SWBPIPE / {title} ")), "{page}");
        }
        let text = sheets.join(" ");
        assert_eq!(text.contains("ON_ONE"), warnings);
        assert_eq!(text.contains("0.00100000 m ID d1"), results, "{text}");
        assert_eq!(text.contains("operating-upset"), cases);
        assert_eq!(text.contains("point load"), cases);
        assert!(!text.contains("437 [N]") && !text.contains("OMIT_LOAD_NOTE"));
        if cases {
            let loads = words(
                r#"Case "HOT" | Name Not entered | Category "operating-upset"
               Load "F-001" | point load | axes "model" | force y -7.25 [N] | is weight No | moment x 0.0125 [N*m] | node "N1"
               Load "F-000" | point load | axes "model" | force y -6.25 [N] | is weight No | moment x 0.0125 [N*m] | node "N1"
               2 Case "COLD" | Name Not entered | Category Not entered Loads None
               3 Case "IDLE" | Name Not entered | Category Not entered Loads Not entered"#,
            );
            assert!(text.contains(&loads), "{text}");
            assert_eq!(text.matches("point load").count(), 2);
            if !results && !warnings {
                for (from, to) in [("-7.25", "+7.25"), ("F-001", "F-000"), ("N*m", "N/m")] {
                    assert!(
                        !identified(&changed(&pdf, from, to), &id)
                            .join(" ")
                            .contains(&loads)
                    );
                }
            }
        }
    }
}

#[test]
fn long_case_repeats_its_identity_and_preserves_load_order_without_result_rows() {
    let project = Project::new().unwrap();
    let id = record(
        &project,
        &loaded(85, -2.25),
        "long",
        5,
        vec![],
        "{}",
        vec![],
    );
    let pages = identified(&report(&project, &id, ONLY), &id);
    assert!(pages.len() >= 3);
    let mut count = 0;
    for (i, page) in pages.iter().enumerate() {
        if !page.contains("point load") {
            continue;
        }
        assert!(
            page.contains(r#"Case "HOT" | Name Not entered | Category "operating-upset""#),
            "{page}"
        );
        assert_eq!(page.contains("(cont.)"), i > 0);
        for part in page.split("Load \"").skip(1) {
            let n = 84 - count;
            let expected = format!(
                r#"F-{n:03}" | point load | axes "model" | force y -{n_force}.25 [N] | is weight No | moment x 0.0125 [N*m] | node "N1""#,
                n_force = n + 2
            );
            assert!(part.starts_with(&expected), "{part}");
            count += 1;
        }
    }
    assert_eq!(count, 85);
    for parts in [
        CasesAndCombinations {
            results: Some(Units::Stored),
            warnings: false,
        },
        CasesAndCombinations {
            results: None,
            warnings: true,
        },
    ] {
        assert!(recorded_pdf(&project, &id, kinds(), parts, &Available).is_err());
    }
}

fn definition_text(model: &Model) -> String {
    let project = Project::new().unwrap();
    let id = record(&project, model, "definition", 1, vec![], "{}", vec![]);
    identified(&report(&project, &id, ONLY), &id).join(" ")
}

#[test]
fn difference_direction_comes_only_from_the_two_signed_case_factors() {
    let mut data = definitions("operating", 1.).records().clone();
    for row in &mut data.records {
        if row.id == "t1" || row.id == "t2" {
            put(
                row,
                "factor",
                Datum::Quantity(Quantity {
                    value: if row.id == "t1" { -1. } else { 1. },
                    unit: "1".into(),
                }),
            );
        }
    }
    let read = |d: &Draft| definition_text(&Model::from_records(d.clone()).unwrap());
    assert!(read(&data).contains(r#"Difference "COLD" minus "HOT""#));
    let term = data.records.iter().position(|r| r.id == "t2").unwrap();
    put(
        &mut data.records[term],
        "factor",
        Datum::Quantity(Quantity {
            value: 1. + f64::EPSILON,
            unit: "1".into(),
        }),
    );
    let text = read(&data);
    assert!(text.contains("Factor 1.0000000000000002 [1]"));
    assert!(!text.contains("Difference"));
    data.records[term].fields.remove("combination");
    let text = read(&data);
    assert!(text.contains(r#"Terms without a recorded combination Term "t2" | Case "COLD" | Factor 1.0000000000000002 [1]"#),"{text}");
    assert_eq!(text.matches(r#"Term "t2""#).count(), 1);
    assert!(!text.contains("Difference"));
}

#[test]
fn an_empty_section_and_an_entered_pressure_are_explicit() {
    let mut data = model(1.).records().clone();
    data.records.clear();
    assert!(
        definition_text(&Model::from_records(data).unwrap())
            .contains("No cases or combinations recorded.")
    );
    let mut data = loaded(1, 0.).records().clone();
    let action = data.records.iter_mut().find(|r| r.id == "F-000").unwrap();
    action.kind = "pressure_load".into();
    action.fields.clear();
    put(
        action,
        "pressure",
        Datum::Quantity(Quantity {
            value: 0.625,
            unit: "MPa".into(),
        }),
    );
    let text = definition_text(&Model::from_records(data).unwrap());
    assert!(
        text.contains(r#"Load "F-000" | pressure load | pressure 0.625 [MPa] gauge"#),
        "{text}"
    );
}

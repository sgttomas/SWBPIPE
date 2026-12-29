use super::*;

fn unsolved(basis: &str, id: &str, reason: &str, places: &[&str]) -> CaseOutcome {
    CaseOutcome {
        basis: basis.into(),
        id: id.into(),
        result: CaseEnd::NotSolved {
            reason: reason.into(),
            places: places.iter().map(|s| s.to_string()).collect(),
        },
    }
}

fn outcomes(page: &str) -> &str {
    assert!(page.contains("SWBPIPE / Results"));
    page.split_once("Row Recorded case and combination outcomes ")
        .unwrap()
        .1
        .split_once(" Text key:")
        .unwrap()
        .0
}

fn readings(page: &str) -> &str {
    assert!(page.contains("SWBPIPE / Results"));
    page.split_once("Value Unit ")
        .unwrap()
        .1
        .split_once(" Recorded units")
        .unwrap()
        .0
}

fn original(tag: &str) -> Model {
    names::model_with_bases(&[
        ("case", "COLD", None),
        ("case", "HOT", None),
        ("case", "IDLE", Some(&format!("Idle {tag}"))),
        ("combination", "D", Some("Difference")),
        ("combination", "NEXT", Some("Chain")),
    ])
}

// Why: A withheld combination can still publish a modulus record, and a blocked case can retain ordinary rows.
fn mixed(tag: &str, direction: f64) -> (Vec<Row>, Vec<CaseOutcome>) {
    let mut rows = displacement_rows(2, direction);
    rows[1].value = None;
    let mut marker = kinds()
        .get("combination_modulus_basis_record")
        .unwrap()
        .example
        .clone();
    marker.id = "marker".into();
    marker.entity_ref = "D".into();
    marker.basis_ref = Some(Basis::new("combination", "D"));
    rows.push(marker);
    let cases = vec![
        unsolved("load_case", "COLD", "Blocked", &["N1"]),
        case("HOT", &["NOTICE"]),
        unsolved(
            "load_case",
            "IDLE",
            &format!("Issue {tag} |  \"Δ\" ~{{0020}}🙂\t\n "),
            &["IDLE", "point  01", "| ~{0020}", "point  01", " Δ🙂\t\n "],
        ),
        unsolved(
            "combination",
            "D",
            "Difference unavailable",
            &["D", "face", "face"],
        ),
        unsolved("combination", "NEXT", "No predecessor", &["NEXT", "D"]),
    ];
    (rows, cases)
}

fn expected(tag: &str) -> String {
    format!(
        concat!(
            r#"1 Not solved | Basis "load_case" | ID "COLD" | Name Missing Reason "Blocked" Affected reference 1 "N1" "#,
            r#"2 Not solved | Basis "load_case" | ID "IDLE" | Name "Idle {0}" "#,
            r#"Reason "Issue {0} | ~{{0020}}""~{{0394}}"" ~~{{0020}}~{{1F642}}~{{0009}}~{{000A}} " "#,
            r#"Affected reference 1 "IDLE" Affected reference 2 "point ~{{0020}}01" Affected reference 3 "| ~~{{0020}}" "#,
            r#"Affected reference 4 "point ~{{0020}}01" Affected reference 5 " ~{{0394}}~{{1F642}}~{{0009}}~{{000A}} " "#,
            r#"3 Not solved | Basis "combination" | ID "D" | Name "Difference" Reason "Difference unavailable" "#,
            r#"Affected reference 1 "D" Affected reference 2 "face" Affected reference 3 "face" "#,
            r#"4 Not solved | Basis "combination" | ID "NEXT" | Name "Chain" Reason "No predecessor" "#,
            r#"Affected reference 1 "NEXT" Affected reference 2 "D""#,
        ),
        tag
    )
}

#[test]
fn reopened_results_keep_each_reading_and_only_the_selected_recorded_outcomes() {
    let trial = Trial::new();
    let project = Project::new().unwrap();
    let add = |tag, revision, direction| {
        let (rows, cases) = mixed(tag, direction);
        record(
            &project,
            &original(tag),
            tag,
            revision,
            rows,
            r#"{"diagnostics":[
            {"code":"NOTICE","severity":"warning","affected_refs":["HOT"]},
            {"code":"CHAIN","severity":"warning","affected_refs":["NEXT","D"]}
        ]}"#,
            cases,
        )
    };
    let a = add("early", 1, -1.);
    let b = add("later", 2, 1.);
    assert_ne!(a.state, b.state);
    project
        .save(&trial.file(), &original("later"), &Available)
        .unwrap();
    drop(project);
    let opened = Project::open(&trial.file(), &Available).unwrap();
    let project = &opened.project;
    for (id, direction) in [(&a, -1.), (&b, 1.)] {
        let (rows, cases) = mixed(&id.solve, direction);
        let head = project
            .history(&Available)
            .unwrap()
            .into_iter()
            .flat_map(|s| s.solves)
            .find(|h| h.solve == id.solve)
            .unwrap();
        assert_eq!(head.cases, cases);
        assert_eq!(head.state, id.state);
        assert_eq!(head.revision, id.revision);
        project
            .table(&id.solve)
            .unwrap()
            .read(
                kinds(),
                head.revision,
                Need::Rows(3),
                &Available,
                |reader| {
                    let page = reader.page(&Query {
                        offset: 0,
                        limit: 3,
                        filter: Default::default(),
                        sort: None,
                        locate: None,
                    })?;
                    assert_eq!(page.identity, id);
                    assert_eq!(page.total, 3);
                    assert_eq!(page.rows.len(), 3);
                    for (i, item) in page.rows.iter().enumerate() {
                        assert_eq!(item.ordinal, i);
                        assert_eq!(item.row, rows[i]);
                    }
                    Ok(())
                },
            )
            .unwrap();
        let values = format!(
            concat!(
                "load_case COLD Nodal displacement X | Kind global_nodal_displacement_x | Axes model | Frame - ",
                "Sign Positive along model X. 0 Node N1 - - {:.5} mm ID d1 ",
                "load_case HOT Nodal displacement X | Kind global_nodal_displacement_x | Axes model | Frame - ",
                "Sign Positive along model X. 1 Node N2 - - No value mm ID d2 ",
                "combination D / Difference Combination modulus basis record | Kind combination_modulus_basis_record | Axes scalar | Frame - ",
                "Sign The record identifies the material modulus basis of the named case or combination. 2 Case D - - 1.00000 record ID marker"
            ),
            rows[0].value.unwrap()
        );
        let pdf = report(project, id, Results(Units::Stored));
        let results = identified(&pdf, id);
        assert_eq!(results.len(), 2);
        assert_eq!(readings(&results[0]), values);
        assert_eq!(outcomes(&results[1]), expected(&id.solve));
        let both = identified(&report(project, id, ResultsAndWarnings(Units::Stored)), id);
        assert_eq!(both.len(), 3);
        assert_eq!(both[..2], results);
        let warnings = identified(&report(project, id, Warnings), id);
        assert_eq!(warnings.len(), 1);
        let codes = "1 combination D / Difference CHAIN 2 combination NEXT / Chain CHAIN 3 load_case HOT NOTICE";
        for page in [&warnings[0], &both[2]] {
            assert_eq!(warning_rows(page), codes);
            assert!(!page.contains("Not solved"));
        }
        let definitions = identified(
            &report(
                project,
                id,
                CasesAndCombinations {
                    results: None,
                    warnings: false,
                },
            ),
            id,
        );
        assert!(
            definitions.iter().all(
                |p| p.contains("SWBPIPE / Cases and combinations") && !p.contains("Not solved")
            )
        );
        if id == &a {
            for (good, bad) in [
                ("Issue early", "Issue later"),
                ("Idle early", "Idle later"),
                ("Basis \"load_case\"", "Basis \"load_name\""),
                ("ID \"IDLE\"", "ID \"ELDI\""),
                ("point", "joint"),
                ("~{0009}", "~{000A}"),
                ("face", "base"),
                ("Affected reference 5", "Affected reference 4"),
                ("Not solved", "Not listed"),
            ] {
                let altered = identified(&changed(&pdf, good, bad), id);
                assert_ne!(outcomes(&altered[1]), expected(&id.solve));
            }
            for (good, bad) in [
                ("-1.00000", "+1.00000"),
                ("ID marker", "ID erased"),
                ("No value", "0.000000"),
            ] {
                let altered = identified(&changed(&pdf, good, bad), id);
                assert_ne!(readings(&altered[0]), values);
            }
        }
    }
}

#[test]
fn only_duplicates_of_an_explicit_not_solved_key_refuse_results() {
    let project = Project::new().unwrap();
    let model = original("early");
    let idle = unsolved("load_case", "IDLE", "No answer", &["N1"]);
    let solved = case("IDLE", &[]);
    let named = case("IDLE", &["NOTICE"]);
    let other = unsolved("load_case", "IDLE", "Different", &["N2"]);
    for (index, cases) in [
        vec![&idle, &solved],
        vec![&solved, &idle],
        vec![&idle, &named],
        vec![&named, &idle],
        vec![&idle, &idle],
        vec![&idle, &other],
        vec![&solved, &solved, &idle],
    ]
    .into_iter()
    .enumerate()
    {
        let id = record(
            &project,
            &model,
            &format!("repeat-{index}"),
            1,
            displacement_rows(1, 1.),
            r#"{"diagnostics":[]}"#,
            cases.into_iter().cloned().collect(),
        );
        for selection in [
            Results(Units::Stored),
            ResultsAndWarnings(Units::Si),
            CasesAndCombinations {
                results: Some(Units::UsCustomary),
                warnings: false,
            },
        ] {
            let refused = recorded_pdf(&project, &id, kinds(), selection, &Available).unwrap_err();
            assert!(
                matches!(refused,ProjectError::Refused(message) if message.contains("duplicate") && message.contains("load_case") && message.contains("IDLE") && message.contains("Not solved"))
            );
        }
        let pages = identified(
            &report(
                &project,
                &id,
                CasesAndCombinations {
                    results: None,
                    warnings: false,
                },
            ),
            &id,
        );
        assert!(pages.iter().all(|page| !page.contains("Not solved")));
    }
    let one = record(
        &project,
        &model,
        "unrelated",
        1,
        displacement_rows(1, 1.),
        "{}",
        vec![
            named.clone(),
            unsolved("combination", "IDLE", "Other basis", &["D"]),
            named,
        ],
    );
    let pages = identified(&report(&project, &one, Results(Units::Stored)), &one);
    assert_eq!(pages.len(), 2);
    assert_eq!(
        outcomes(&pages[1]),
        r#"1 Not solved | Basis "combination" | ID "IDLE" | Name Missing Reason "Other basis" Affected reference 1 "D""#
    );
    assert!(recorded_pdf(&project, &one, kinds(), Warnings, &Available).is_err());
}

#[test]
fn distinguishes_blank_fields_missing_outcomes_and_like_named_typed_keys() {
    let project = Project::new().unwrap();
    let model = original("early");
    let cases = vec![
        unsolved("combination", "IDLE", " \t", &[]),
        unsolved("load_case", "IDLE", "Missing", &["", "Missing", " "]),
        unsolved("", "D", "", &["N1"]),
        unsolved("load_case", " ", "Unknown", &[]),
    ];
    let id = record(
        &project,
        &model,
        "gaps",
        1,
        displacement_rows(1, 1.),
        "{}",
        cases.clone(),
    );
    let pages = identified(&report(&project, &id, Results(Units::Si)), &id);
    assert_eq!(pages.len(), 2);
    assert_eq!(
        outcomes(&pages[1]),
        concat!(
            r#"1 Not solved | Basis "combination" | ID "IDLE" | Name Missing Reason Missing Affected references Missing "#,
            r#"2 Not solved | Basis "load_case" | ID "IDLE" | Name "Idle early" Reason "Missing" Affected reference 1 Missing Affected reference 2 "Missing" Affected reference 3 Missing "#,
            r#"3 Not solved | Basis Missing | ID "D" | Name Missing Reason Missing Affected reference 1 "N1" "#,
            r#"4 Not solved | Basis "load_case" | ID Missing | Name Missing Reason "Unknown" Affected references Missing"#,
        )
    );
    let empty = record(&project, &model, "empty", 2, vec![], "{}", cases);
    for selection in [Results(Units::Si), ResultsAndWarnings(Units::Stored)] {
        let refused = recorded_pdf(&project, &empty, kinds(), selection, &Available).unwrap_err();
        assert!(refused.to_string().contains("no result rows"));
    }
    let legacy = record(
        &project,
        &model,
        "legacy",
        3,
        displacement_rows(1, 1.),
        "{}",
        vec![],
    );
    let pages = identified(&report(&project, &legacy, Results(Units::Si)), &legacy);
    assert_eq!(pages.len(), 1);
    assert!(!pages[0].contains("Not solved"));
}

#[test]
fn continuation_pages_retain_the_outcome_identity_and_every_reference_in_order() {
    let project = Project::new().unwrap();
    let reason = "A123456789".repeat(530);
    let mut items: Vec<_> = (0..85).map(|n| format!("item {}", n % 17)).collect();
    items[20] = "RABCDEFGHIJKLMNOPQRSTUVWXYZ".repeat(200);
    let places: Vec<_> = items.iter().map(String::as_str).collect();
    let id = record(
        &project,
        &original("early"),
        "long",
        3,
        displacement_rows(1, 1.),
        "{}",
        vec![unsolved("combination", "D", &reason, &places)],
    );
    let pages = identified(&report(&project, &id, Results(Units::Stored)), &id);
    assert!(pages.len() > 4);
    let title = r#"Not solved | Basis "combination" | ID "D" | Name "Difference""#;
    let mut content = vec![];
    for (index, page) in pages[1..].iter().enumerate() {
        let row = outcomes(page);
        assert_eq!(row.matches("(cont.)").count(), usize::from(index > 0));
        let flat = words(&row.replace("(cont.)", ""));
        let text = flat
            .strip_prefix("1 ")
            .unwrap()
            .strip_prefix(title)
            .unwrap()
            .trim();
        assert!(
            !text.is_empty(),
            "Isolated outcome heading on page {}",
            index + 2
        );
        content.push(text.to_owned());
    }
    let mut expected = format!("Reason \"{reason}\"");
    for (i, item) in items.iter().enumerate() {
        expected.push_str(&format!(" Affected reference {} \"{item}\"", i + 1));
    }
    assert_eq!(content.join(" ").replace("~+ ", ""), expected);
}

#[test]
fn quoted_outcomes_keep_the_eight_line_title_and_flow_into_the_remaining_space() {
    // Why: The name starts on line two. Six joined 108-character lines and 110 more fit including both quotes.
    for length in [756, 757] {
        let p = Project::new().unwrap();
        let name = "Q".repeat(length);
        let m = names::model_with_bases(&[("case", "COLD", Some(&name))]);
        let reason = format!("{}\"{}{}", "A".repeat(118), "B".repeat(6800), char::MAX);
        let mut references: Vec<String> = (1..=103).map(|i| format!("r{i:03}")).collect();
        references[19] = "P".repeat(3100);
        references[20] = "   ".into();
        let places: Vec<_> = references.iter().map(String::as_str).collect();
        let id = record(
            &p,
            &m,
            "interrupted",
            3,
            displacement_rows(1, -1.),
            "{}",
            vec![unsolved("load_case", "COLD", &reason, &places)],
        );
        let pdf = report(&p, &id, Results(Units::Stored));
        let pages = identified(&pdf, &id);
        assert!(pages.len() >= 4);
        let title = format!(r#"Not solved | Basis "load_case" | ID "COLD" | Name "{name}""#);
        let mut all = Vec::new();
        for (i, page) in pages[1..].iter().enumerate() {
            let body = outcomes(page);
            assert_eq!(body.matches("(cont.)").count(), usize::from(i > 0));
            let text = words(&body.replace("(cont.)", "")).replace("~+ ", "");
            let header = if i == 0 || length == 756 {
                &title
            } else {
                "Outcome row 1"
            };
            let detail = text
                .strip_prefix("1 ")
                .unwrap()
                .strip_prefix(header)
                .unwrap()
                .trim();
            assert!(!detail.is_empty());
            if i == 0 {
                assert!(detail.starts_with("Reason "));
            }
            all.push(detail.to_owned());
        }
        let mut expected = format!(
            "Reason \"{}\"\"{}~{{10FFFF}}\"",
            "A".repeat(118),
            "B".repeat(6800)
        );
        for (i, s) in references.iter().enumerate() {
            let value = if i == 20 {
                "Missing".into()
            } else {
                format!("\"{s}\"")
            };
            expected.push_str(&format!(" Affected reference {} {value}", i + 1));
        }
        assert_eq!(all.join(" ").replace("~+ ", ""), expected);
    }
}

#[test]
fn only_selected_nonempty_indexes_reserve_space_and_ambiguous_outcomes_release_it() {
    let p = Project::new().unwrap();
    let m = model(1.);
    let blocked = unsolved("load_case", "HOT", "Stopped", &[]);
    let both = CasesAndCombinations {
        results: Some(Units::Stored),
        warnings: false,
    };
    let names_only = CasesAndCombinations {
        results: None,
        warnings: false,
    };
    let bytes = size_of::<(usize, bool)>();
    for (name, cases) in [("empty", vec![]), ("solved", vec![case("HOT", &[])])] {
        let id = record(&p, &m, name, 1, displacement_rows(1, 1.), "{}", cases);
        for label in ["PDF term index", "PDF outcome index"] {
            cell_memory::check_index(&p, &id, both, label, 0).unwrap();
        }
    }
    let cases = vec![case("HOT", &[]), blocked.clone(), blocked];
    let id = record(
        &p,
        &m,
        "duplicate",
        1,
        displacement_rows(1, 1.),
        "{}",
        cases,
    );
    cell_memory::check_index(&p, &id, names_only, "PDF outcome index", 0).unwrap();
    let err = cell_memory::check_index(&p, &id, both, "PDF outcome index", 2 * bytes).unwrap_err();
    assert!(
        matches!(err, ProjectError::Refused(s) if s.contains("duplicate") && s.contains("HOT"))
    );
}

#[test]
fn typed_outcomes_follow_record_order_across_pages() {
    let p = Project::new().unwrap();
    let mut cases = vec![case("COLD", &[])];
    let mut expected = Vec::new();
    for i in (0..400).rev() {
        let name = format!("K{i:04}");
        for basis in ["load_case", "combination"] {
            cases.push(unsolved(basis, &name, "Stopped", &["N1"]));
            let row = expected.len() + 1;
            expected.push(format!(
                r#"{row} Not solved | Basis "{basis}" | ID "{name}" | Name Missing Reason "Stopped" Affected reference 1 "N1""#
            ));
        }
    }
    let id = record(
        &p,
        &model(1.),
        "ordered",
        1,
        displacement_rows(1, -1.),
        "{}",
        cases,
    );
    let pdf = cell_memory::check_index(
        &p,
        &id,
        Results(Units::Stored),
        "PDF outcome index",
        800 * size_of::<(usize, bool)>(),
    )
    .unwrap();
    let pages = identified(&pdf, &id);
    let text = pages[1..]
        .iter()
        .map(|p| outcomes(p))
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(text, expected.join(" "));
}

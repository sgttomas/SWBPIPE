mod fixture;
mod origins;
use super::*;
use fixture::*;
use swbpipe_project_store as s;
use swbpipe_rules::{expression_evaluator::NoRatio, rule_check_runner as r};

const STRESS: &str = "element_local_axial_normal_stress";
const FORCE: &str = "support_reaction_force_magnitude_v2";

fn solve(project: &Project, model: &Model, name: &str, value: f64) -> Identity {
    solve_at(project, model, name, value, "P1")
}

fn solve_at(project: &Project, model: &Model, name: &str, value: f64, pipe: &str) -> Identity {
    let reading = |kind: &str, id: &str, entity: &str, n| {
        let mut row = kinds().get(kind).unwrap().example.clone();
        row.value = Some(n);
        row.id = id.into();
        row.entity_ref = entity.into();
        row.basis_ref = Some(Basis::new("load_case", "HOT"));
        row
    };
    // Why: An impossible magnitude requires a prepared reading because a solver cannot produce it.
    record(
        project,
        model,
        name,
        12,
        vec![
            reading(FORCE, "reaction", "S1", -5.),
            reading(STRESS, "normal", pipe, value),
        ],
        r#"{"diagnostics":[{"code":"SEE_PIPE","severity":"warning","affected_refs":["normal"]}]}"#,
        vec![case("HOT", &["SEE_PIPE"])],
    )
}

fn only(run: &str) -> RecordedParts<'_> {
    RuleOutcomes {
        run,
        input: false,
        cases: false,
        results: None,
        warnings: false,
    }
}

// Why: Retain the entire printed body so that a duplicate or unexpected reading also changes the comparison.
fn body(pdf: &[u8], id: &Identity) -> String {
    identified(pdf, id)
        .into_iter()
        .map(|page| {
            assert!(page.contains("SWBPIPE / Rule outcomes"));
            page.split_once("Index Recorded sources and evaluations ")
                .unwrap()
                .1
                .split_once(" Evaluation and result indices")
                .unwrap()
                .0
                .to_owned()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn expected_rows(upper: f64, extra: f64) -> Vec<String> {
    // Why: Independent rational conversions use 1 ksi = 4.4482216152605 / 0.0254² / 1000 MPa.
    let sum = if extra == 1. {
        96.89475729316837
    } else {
        103.78951458633672
    };
    let mut expected = vec![];
    for (i, (key, value, limit)) in [
        ("upper", 90., upper),
        ("near", 90., 89.9999999),
        ("zero", 90., 0.),
        ("converted", 13.05339639571883, 15.),
        ("sum", sum, 100.),
    ]
    .into_iter()
    .enumerate()
    {
        let kind = if value > limit {
            r::Kind::Exceeding
        } else {
            r::Kind::Within
        };
        let ratio = match key {
            "upper" if upper == 100. => "0.900000",
            "upper" => "1.12500",
            "near" => "just above 1",
            "zero" => "No ratio: limit of zero",
            "converted" => "0.870226",
            "sum" if extra == 1. => "0.968948",
            "sum" => "1.03790",
            _ => unreachable!(),
        };
        let (raw, unit) = if i == 3 { (90., "ksi") } else { (value, "MPa") };
        let mut row = format!(
            r#"{i} Evaluation {i} | Pack "Blue limits" | Rule "{key}" | ID "{key}" Outcome {} | Ratio {} Case "HOT" | load_case "HOT" Place P1 Value {} MPa | Must be {} | Limit {} {unit} Recorded value {raw} MPa | Recorded limit {limit} {unit}"#,
            kind.words(),
            ratio,
            swbpipe_results::reader::rounded(raw),
            "less than or equal to",
            swbpipe_results::reader::rounded(limit)
        );
        if i == 3 {
            row.push_str(" | Compared as 13.05339639571883 ksi Value compared as 13.0534 ksi");
        } else if i == 4 {
            row.push_str(" Inputs in different units were converted");
        }
        row.push_str(" Warnings HOT: SEE_PIPE Inputs stress: 90 MPa");
        if i == 4 {
            row.push_str(&format!("; extra: {extra} ksi"))
        }
        row.push_str(r#" Result 1 | ID "normal" | Input "stress" | 90 MPa"#);
        expected.push(row);
    }
    for (i, key, kind) in [
        (5, "missing", r::Kind::NoOutcome),
        (6, "suspect", r::Kind::LooksWrong),
    ] {
        let reason = if i == 6 {
            "magnitude: the value looks wrong: Support reaction force magnitude is -5 N on HOT at S1, and can never be negative there"
        } else {
            "absent: required rule-check input is not supplied"
        };
        let place = if i == 6 { " Place S1" } else { "" };
        let mut row = format!(
            r#"{i} Evaluation {i} | Pack "Blue limits" | Rule "{key}" | ID "{key}" Outcome {} | Ratio {} Case "HOT" | load_case "HOT"{place} Reason {} Warnings HOT: SEE_PIPE"#,
            kind.words(),
            "No ratio: no outcome",
            reason
        );
        if i == 6 {
            row.push_str(
                r#" Inputs magnitude: -5 N Result 0 | ID "reaction" | Input "magnitude" | -5 N"#,
            )
        }
        expected.push(row);
    }
    expected
}

fn differences(text: &str, source: &str, rows: &[String]) -> Vec<String> {
    let mut found = text.to_owned();
    let mut errors = vec![];
    for expected in std::iter::once(source).chain(rows.iter().map(String::as_str)) {
        if !found.contains(expected) {
            errors.push(format!("Absent or changed: {expected}"));
        } else {
            found = found.replacen(expected, "", 1);
        }
    }
    if !found.trim().is_empty() {
        errors.push(format!("Unexpected: {found}"))
    }
    errors
}

#[test]
fn exact_run_after_moving_and_reopening_with_the_same_labels() {
    let trial = Trial::new();
    let p = Project::new().unwrap();
    let id = solve(&p, &model(1.), "first", 90.);
    let repeat = solve(&p, &model(1.), "again", 90.);
    let later = solve(&p, &model(2.), "later", 120.);
    let saved = pack(100.);
    let draft = saved.edited(pack(80.).document()).unwrap();
    let preview = saved.edited(pack(71.).document()).unwrap();
    let mut expected = vec![];
    for (source, upper, extra) in [(&saved, 100., 1.), (&draft, 80., 1.), (&saved, 100., 2.)] {
        let (run, rows, _) = evaluated(&p, &id, source, extra);
        let name = keep(&p, &id, &run, &rows);
        assert_eq!(name, keep(&p, &id, &run, &rows));
        let head = p.run(&name, &Available).unwrap();
        let origin = if upper == 100. {
            r#"Saved file "limits.json""#.to_owned()
        } else {
            format!(
                r#"Draft opened from "limits.json" | Original SHA-256 {}"#,
                saved.source().content_sha256()
            )
        };
        let s::Source::Saved { content_sha256, .. } = &run.library[0].source else {
            unreachable!()
        };
        let heading = format!(
            r#"0 Run {name} Pack "Blue limits" | ID "blue" | Version "v1" {origin} Pack SHA-256 {} Rule language "1.1.0" | Evaluated by SWBPIPE "invented-build" | Recorded "{}" Evaluations 7 | Library inputs 1 1 Library input "extra" | {extra} ksi Library "Blue library" | Version "v3" Saved file "extra.json" Library SHA-256 {content_sha256} Exact library field unknown (not recorded)."#,
            source.source().content_sha256(),
            head.recorded
        );
        expected.push((name, heading, expected_rows(upper, extra)));
    }
    let (_, _, shown) = evaluated(&p, &id, &preview, 1.);
    assert_eq!(
        shown.evaluations[0]
            .result
            .as_ref()
            .unwrap()
            .limit
            .as_ref()
            .unwrap()
            .value,
        71.
    );
    p.save(&trial.file(), &model(2.), &Available).unwrap();
    drop(p);
    let moved = trial.0.join("moved.swbpipe");
    fs::rename(trial.file(), &moved).unwrap();
    let before = fs::read(&moved).unwrap();
    let opened = Project::open(&moved, &Available).unwrap();
    assert_eq!(opened.model.state_id(), later.state);
    let p = opened.project;
    assert_eq!(
        p.run_names(&id.solve, 0, 10, &Available).unwrap(),
        (expected.iter().map(|x| x.0.clone()).collect(), false)
    );
    assert!(
        recorded_pdf(
            &p,
            &id,
            kinds(),
            only(preview.source().content_sha256()),
            &Available
        )
        .is_err()
    );
    for (key, source, rows) in &expected {
        for bad in [
            &repeat,
            &later,
            &Identity {
                state: later.state.clone(),
                ..id.clone()
            },
            &Identity {
                revision: id.revision + 1,
                ..id.clone()
            },
        ] {
            assert!(recorded_pdf(&p, bad, kinds(), only(key), &Available).is_err());
        }
        let pdf = report(&p, &id, only(key));
        let text = body(&pdf, &id);
        let errors = differences(&text, source, rows);
        assert!(errors.is_empty(), "{errors:#?}");
        assert!(text.find("Evaluation 6 ").unwrap() < text.find("Evaluation 5 ").unwrap());
        if key == &expected[0].0 {
            for (old, new) in [
                (key.as_str(), expected[1].0.as_str()),
                ("Within", "Exceeding"),
                ("1 ksi", "2 ksi"),
                ("90 MPa", "-90 MPa"),
                ("13.05339639571883", "13.05339639571884"),
                ("13.0534 ksi", "13.0534 MPa"),
                ("-5 N", "5 N"),
                ("Result 1", "Result 0"),
                ("Place S1", "Place S2"),
                ("Pack \"Blue limits\"", "Pack \"Another\""),
                ("Ratio 0.900000", "Ratio"),
                ("No outcome", "Within"),
                (
                    &NoRatio::ZeroLimit.to_string(),
                    &NoRatio::NegativeLimit.to_string(),
                ),
                (&rows[3], ""),
                (&rows[0], &format!("{} {}", rows[0], rows[0])),
            ] {
                let altered = text.replacen(old, new, 1);
                assert!(
                    !differences(&altered, source, rows).is_empty(),
                    "Missed {old} -> {new}"
                );
            }
        }
    }
    assert_eq!(fs::read(moved).unwrap(), before);
}

#[test]
fn every_reason_and_original_index_across_batches() {
    let p = Project::new().unwrap();
    let id = solve(&p, &model(1.), "many", 90.);
    let (run, rows, pe) = evaluated(&p, &id, &many_rules(), 1.);
    let key = keep(&p, &id, &run, &rows);
    let text = body(&report(&p, &id, only(&key)), &id);
    let n = rows.len();
    assert!(n > 128);
    assert_eq!(text.matches(" Evaluation ").count(), n);
    assert!(
        text.split_once(" Evaluation ")
            .unwrap()
            .1
            .starts_with(&format!("{} |", n - 1))
    );
    let mut reasons = std::collections::BTreeSet::new();
    for (i, row) in pe.evaluations.iter().enumerate() {
        let ratio = match &row.result {
            Err(_) => "No ratio: no outcome".into(),
            Ok(answer) => match answer.ratio {
                r::Ratio::Missing(why) => {
                    reasons.insert(why);
                    why.to_string()
                }
                r::Ratio::Formed(n) if n == 1. => "1".into(),
                r::Ratio::Formed(_) if row.rule_id == "near" => "just above 1".into(),
                r::Ratio::Formed(n) => swbpipe_results::reader::rounded(n),
            },
        };
        let expected = format!(
            r#"{i} Evaluation {i} | Pack "Blue limits" | Rule "{}" | ID "{}" Outcome {} | Ratio {} Case "HOT""#,
            row.rule,
            row.rule_id,
            row.kind().words(),
            ratio
        );
        assert_eq!(text.matches(&expected).count(), 1, "{expected}");
    }
    assert_eq!(reasons, NoRatio::ALL.iter().copied().collect());
}

#[test]
fn unrecognised_records_and_denied_run_reads_cannot_be_printed() {
    let p = Project::new().unwrap();
    let id = solve(&p, &model(1.), "bad", 90.);
    let (run, rows, _) = evaluated(&p, &id, &pack(100.), 1.);
    let refused = |run: &s::Run, rows: &[s::Evaluation], why: &str| {
        let key = keep(&p, &id, run, rows);
        let result = recorded_pdf(&p, &id, kinds(), only(&key), &Available);
        assert!(
            matches!(result,Err(ProjectError::Refused(ref msg)) if msg.contains(why)),
            "{why}"
        );
    };
    for code in ["LIMIT_NOT_POSITIVE", "CONDITION", "", "future_reason"] {
        let mut bad = rows.clone();
        bad[2].result.as_mut().unwrap().ratio = Err(code.into());
        refused(&run, &bad, "reason for no ratio");
    }
    let mut broken = rows.clone();
    broken[0].result.as_mut().unwrap().limit = None;
    refused(&run, &broken, "Incomplete recorded rule comparison");
    let mut bad = run.clone();
    bad.rules[0].relation = Some("Less_than_or_equal".into());
    refused(&bad, &rows, "relation");
    let mut bad = run.clone();
    bad.rules[0].id = bad.rules[1].id.clone();
    refused(&bad, &rows, "identifier");
    let mut bad = run.clone();
    bad.pack = "Red".into();
    refused(&bad, &rows, "pack name");
    struct Deny;
    impl Memory for Deny {
        fn reserve(&self, what: &str, bytes: u64) -> Result<Box<dyn Lease>, String> {
            if what == "evaluations of a run" {
                return Err("No evaluations".into());
            }
            Available.reserve(what, bytes)
        }
    }
    let key = keep(&p, &id, &run, &rows);
    assert!(matches!(
        recorded_pdf(&p, &id, kinds(), only(&key), &Deny),
        Err(ProjectError::Memory { .. })
    ));
}

#[test]
fn selected_parts_keep_their_order_and_sources_stay_paired() {
    let p = Project::new().unwrap();
    let id = solve(&p, &model(1.), "shared", 90.);
    let (mut run, rows, _) = evaluated(&p, &id, &pack(100.), 1.);
    let s::Source::Saved { version, .. } = &mut run.source else {
        unreachable!()
    };
    version.clear();
    run.rules.push(s::RunRule {
        id: "unused".into(),
        name: "Cold only".into(),
        relation: Some("less_than".into()),
    });
    run.rules_without_a_case.push("Cold only".into());
    run.warnings_of_no_case.push("CHECK_ALL".into());
    let source = s::Source::Draft {
        name: "Grey".into(),
        version: "rev B".into(),
        content_sha256: "a".repeat(64),
        opened_from: Some(("source.json".into(), "b".repeat(64))),
    };
    run.library.push(s::LibraryInput {
        origin: None,
        input_id: "another".into(),
        value: Quantity {
            value: 4.,
            unit: "mm".into(),
        },
        source,
    });
    let key = keep(&p, &id, &run, &rows);
    let parts = RuleOutcomes {
        run: &key,
        input: true,
        cases: true,
        results: Some(Units::Stored),
        warnings: true,
    };
    let pdf = report(&p, &id, parts);
    let text = identified(&pdf, &id).join(" ");
    let mut rest = text.as_str();
    for word in [
        "Model input",
        "Cases and combinations",
        "SWBPIPE / Results",
        "SWBPIPE / Warnings",
        "Rule outcomes",
        "No version label",
        "Rule without a matching case \"Cold only\"",
        "Solve warning without a case \"CHECK_ALL\"",
        "Library input \"extra\" | 1 ksi",
        "Library \"Blue library\"",
        "Library input \"another\" | 4 mm",
        "Library \"Grey\" | Version \"rev B\"",
        "Draft opened from \"source.json\"",
        &"b".repeat(64),
        &"a".repeat(64),
    ] {
        rest = rest
            .split_once(word)
            .unwrap_or_else(|| panic!("Missing {word}: {rest}"))
            .1;
    }
    let without = report(&p, &id, Warnings);
    let text = identified(&without, &id).join(" ");
    assert!(
        !text.contains(&key) && !text.contains("Rule outcomes") && !text.contains("Blue limits")
    );
}

#[test]
fn very_long_rule_keeps_its_evaluation_index_on_continuation_pages() {
    let p = Project::new().unwrap();
    let id = solve(&p, &model(1.), "long", 90.);
    let (mut run, rows, _) = evaluated(&p, &id, &pack(100.), 1.);
    run.rules[0].name = format!("start {} end", "long name ".repeat(1_000));
    let key = keep(&p, &id, &run, &rows);
    let pdf = report(&p, &id, only(&key));
    let pages = identified(&pdf, &id);
    let continued: Vec<_> = pages
        .iter()
        .filter(|page| page.contains("(cont.)"))
        .collect();
    assert!(continued.len() >= 2);
    for page in continued {
        assert!(page.contains("Evaluation 0"), "{page}");
    }
    let text = pages.join(" ");
    assert!(
        text.contains("Rule \"start ") && text.contains("end\" | ID \"upper\""),
        "{text}"
    );
    assert_eq!(text.matches("Recorded limit 100 MPa").count(), 2);
    assert_eq!(text.matches("Outcome Within | Ratio 0.900000").count(), 1);
}

#[test]
fn actual_pack_names_survive_without_spreadsheet_quotes() {
    let p = Project::new().unwrap();
    let mut draft = model(1.).records().clone();
    draft
        .records
        .iter_mut()
        .find(|item| item.id == "HOT")
        .unwrap()
        .fields
        .insert(
            "name".into(),
            Field {
                entered: Some(Entry {
                    value: Datum::Text("+X Seismic".into()),
                    source: draft.project.source.clone(),
                }),
                offered: None,
            },
        );
    let original = Model::from_records(draft).unwrap();
    let pipe = r"@Café\B";
    let id = solve_at(&p, &original, "wind", 90., pipe);
    let mut doc = pack(100.).document().clone();
    doc["metadata"]["name"] = "+Piping Limits".into();
    doc["check_definitions"].as_array_mut().unwrap().truncate(1);
    doc["check_definitions"][0]["name"] = "-Z Wind check".into();
    doc["check_definitions"][0]["check_id"] = "-Z_check".into();
    doc["required_inputs"][0]["solver_result_ref"]["entity_ref"] = pipe.into();
    doc["required_inputs"][0]["input_id"] = "+stress".into();
    doc["check_definitions"][0]["required_input_refs"][0]["ref_id"] = "+stress".into();
    doc["formula_declarations"][0]["input_refs"][0]["ref_id"] = "+stress".into();
    doc["formula_declarations"][0]["declaration_payload"]["expression_ast"]["variable_id"] =
        "+stress".into();
    let pack = swbpipe_rules::pack_file::Pack::draft(&doc).unwrap();
    let (run, rows, pe) = evaluated(&p, &id, &pack, 1.);
    let mut csv = Vec::new();
    pe.write_csv(&[], &[0], &mut csv).unwrap();
    let csv = String::from_utf8(csv).unwrap();
    for text in [
        "'-Z Wind check",
        "'+X Seismic",
        r"'@Café\B",
        "'+stress: 90 MPa",
    ] {
        assert!(csv.contains(text), "{csv}")
    }
    let key = keep(&p, &id, &run, &rows);
    let pdf = report(
        &p,
        &id,
        RuleOutcomes {
            run: &key,
            input: false,
            cases: true,
            results: None,
            warnings: false,
        },
    );
    let text = identified(&pdf, &id).join(" ");
    for label in [
        r#"Name "+X Seismic""#,
        "Draft without an original file",
        r#"Pack "+Piping Limits" | Rule "-Z Wind check" | ID "-Z_check""#,
        r#"Case "+X Seismic" | load_case "HOT""#,
        r"Place @Café\B",
        "Warnings +X Seismic: SEE_PIPE",
        "Inputs +stress: 90 MPa",
        r#"Input "+stress" | 90 MPa"#,
    ] {
        assert!(text.contains(label), "Missing {label}: {text}");
    }
}

#[test]
fn raw_labels_keep_apostrophes_controls_and_full_width_prefixes() {
    let p = Project::new().unwrap();
    let id = solve(&p, &model(1.), "labels", 90.);
    let (mut run, mut rows, _) = evaluated(&p, &id, &pack(100.), 1.);
    for (i, name) in [
        "'literal",
        "=formula",
        "\tIndented",
        "\rReturn",
        "\nNew",
        "\u{feff}＠BOM",
        "  ＝Wide",
    ]
    .iter()
    .enumerate()
    {
        run.rules[i].name = (*name).into();
    }
    rows[0].readings[0].input_id = "－original".into();
    rows[0].places[0].entity = "＋place".into();
    rows[5].result.as_mut().unwrap_err()[0].subject = "=subject".into();
    rows[4].entered[0].input_id = "'extra".into();
    run.cases[0].name = "'authentic".into();
    run.cases[0].warnings[0].case = "'authentic".into();
    let answer = rows[0].result.as_mut().unwrap();
    answer.value.as_mut().unwrap().unit = "'unit".into();
    answer.limit.as_mut().unwrap().unit = "'unit".into();
    let key = keep(&p, &id, &run, &rows);
    let text = body(&report(&p, &id, only(&key)), &id);
    for rule in &run.rules {
        let encoded = printed_key(&rule.name).replace("  ", " ~{0020}");
        assert!(
            text.contains(&format!("Rule \"{encoded}\"")),
            "Missing {encoded}: {text}"
        );
    }
    for label in [
        "Inputs ~{FF0D}original: 90 MPa",
        "Place ~{FF0B}place",
        "Reason =subject:",
        "; 'extra: 1 ksi",
        "Case \"'authentic\"",
        "Warnings 'authentic: SEE_PIPE",
        "Value 90.0000 'unit",
        "Limit 100.000 'unit",
    ] {
        assert!(text.contains(label), "Missing {label}: {text}");
    }
}

#[test]
fn malformed_sources_and_unused_run_identifiers_are_refused() {
    let p = Project::new().unwrap();
    let id = solve(&p, &model(1.), "sources", 90.);
    let (original, rows, _) = evaluated(&p, &id, &pack(100.), 1.);
    let mut accepted = vec![];
    let mut expect_refusal = |name: &str, bad: s::Run| {
        let key = keep(&p, &id, &bad, &rows);
        if !matches!(
            recorded_pdf(&p, &id, kinds(), only(&key), &Available),
            Err(ProjectError::Refused(_))
        ) {
            accepted.push(name.to_owned())
        }
    };
    for (name, value) in [("blank version", "   "), ("NUL version", "v1\0bad")] {
        for pack in [true, false] {
            let mut bad = original.clone();
            let src = if pack {
                &mut bad.source
            } else {
                &mut bad.library[0].source
            };
            let s::Source::Saved { version, .. } = src else {
                unreachable!()
            };
            *version = value.into();
            expect_refusal(&format!("{name} pack={pack}"), bad);
        }
    }
    let mut bad = original.clone();
    let s::Source::Saved { name, .. } = &mut bad.library[0].source else {
        unreachable!()
    };
    *name = "  ".into();
    expect_refusal("library name", bad);
    let mut bad = original.clone();
    bad.library[0].input_id.clear();
    expect_refusal("library input", bad);
    let mut bad = original.clone();
    bad.library[0].value.unit = " ".into();
    expect_refusal("library unit", bad);
    let mut bad = original.clone();
    bad.library[0].source = s::Source::Draft {
        name: "Lib".into(),
        version: "v3".into(),
        content_sha256: "a".repeat(64),
        opened_from: Some(("file.json".into(), " ".into())),
    };
    expect_refusal("original digest", bad);
    let mut bad = original.clone();
    let s::Source::Saved { content_sha256, .. } = &mut bad.source else {
        unreachable!()
    };
    content_sha256.clear();
    expect_refusal("pack digest", bad);
    for hash in ["A".repeat(64), "x".repeat(64), "9".repeat(63)] {
        let mut bad = original.clone();
        let s::Source::Saved { content_sha256, .. } = &mut bad.library[0].source else {
            unreachable!()
        };
        *content_sha256 = hash;
        expect_refusal("library digest", bad);
    }
    let mut bad = original.clone();
    bad.library[0].source = s::Source::Draft {
        name: "Lib".into(),
        version: "v3".into(),
        content_sha256: "b".repeat(64),
        opened_from: Some(("bad\0name".into(), "c".repeat(64))),
    };
    expect_refusal("original file", bad);
    let mut bad = original.clone();
    bad.rules[0].id.clear();
    expect_refusal("rule identifier", bad);
    let mut bad = original.clone();
    bad.cases[0].id.clear();
    expect_refusal("case identifier", bad);
    let mut bad = original.clone();
    bad.cases[0].warnings[0].code.clear();
    expect_refusal("case warning", bad);
    let mut bad = original.clone();
    bad.language_version.clear();
    expect_refusal("grammar", bad);
    let mut bad = original.clone();
    bad.swbpipe_version.clear();
    expect_refusal("build", bad);
    let mut bad = original.clone();
    bad.rules.push(s::RunRule {
        id: "unused".into(),
        name: "Unused".into(),
        relation: Some("unknown".into()),
    });
    bad.rules_without_a_case.push("Unused".into());
    expect_refusal("unused relation", bad);
    let mut bad = original.clone();
    bad.cases[0].basis = "bad | basis".into();
    expect_refusal("basis", bad);
    let mut bad = original.clone();
    bad.warnings_of_no_case.push(" ".into());
    expect_refusal("blank warning", bad);
    assert!(
        accepted.is_empty(),
        "Printed malformed sources: {accepted:?}"
    );
}

#[test]
fn contradictory_outcomes_are_refused_without_recalculating() {
    let p = Project::new().unwrap();
    let id = solve(&p, &model(1.), "structural", 90.);
    let (run, rows, _) = evaluated(&p, &id, &pack(100.), 1.);
    let mut accepted = vec![];
    for (name, numeric, ratio, compared) in [
        ("condition with ratio", false, Ok(0.75), None),
        (
            "condition with numeric reason",
            false,
            Err(NoRatio::ZeroLimit),
            None,
        ),
        (
            "numeric with condition reason",
            true,
            Err(NoRatio::Condition),
            None,
        ),
        ("same units converted", true, Ok(0.9), Some(999.)),
        ("negative ratio", true, Ok(-0.5), None),
    ] {
        let mut bad = rows.clone();
        let answer = bad[0].result.as_mut().unwrap();
        if !numeric {
            answer.value = None;
            answer.limit = None
        }
        answer.ratio = ratio.map_err(|why| why.code().into());
        answer.value_in_limit_unit = compared;
        let key = keep(&p, &id, &run, &bad);
        if !matches!(
            recorded_pdf(&p, &id, kinds(), only(&key), &Available),
            Err(ProjectError::Refused(_))
        ) {
            accepted.push(name)
        }
    }
    assert!(
        accepted.is_empty(),
        "Printed contradictory records: {accepted:?}"
    );
}

#[test]
fn a_conversion_that_overflows_can_still_have_a_recorded_outcome() {
    let p = Project::new().unwrap();
    let id = solve(&p, &model(1.), "overflow", 1e308);
    let mut doc = pack(100.).document().clone();
    doc["check_definitions"].as_array_mut().unwrap().truncate(1);
    doc["value_slots"][0]["quantity_intent"]["unit_ref"] = "Pa".into();
    doc["value_slots"][0]["supplied_value"]["unit_ref"] = "Pa".into();
    let pack = swbpipe_rules::pack_file::Pack::draft(&doc).unwrap();
    let (run, rows, _) = evaluated(&p, &id, &pack, 1.);
    let answer = rows[0].result.as_ref().unwrap();
    assert!(answer.exceeds && answer.value_in_limit_unit.is_none());
    assert_eq!(answer.ratio, Err(NoRatio::NoOneNumber.code().into()));
    let key = keep(&p, &id, &run, &rows);
    let text = body(&report(&p, &id, only(&key)), &id);
    assert!(
        text.contains(&format!(
            "Outcome Exceeding | Ratio {}",
            NoRatio::NoOneNumber
        )),
        "{text}"
    );
    assert!(
        text.contains("Value compared in Pa, where no one number holds it"),
        "{text}"
    );
}

#[test]
fn an_existing_import_name_cannot_select_a_rule_run() {
    let p = Project::new().unwrap();
    let id = solve(&p, &model(1.), "import", 90.);
    let import = s::Entry::Import(s::Import {
        format: "invented".into(),
        file: "sample.txt".into(),
        sha256: "a".repeat(64),
        unread: vec![],
    });
    p.record_entry("imported", &import, None, None, &[], &Available)
        .unwrap();
    assert!(matches!(
        recorded_pdf(&p, &id, kinds(), only("imported"), &Available),
        Err(ProjectError::Refused(_))
    ));
}

#[test]
fn a_converted_value_rounded_to_the_limit_retains_the_recorded_decision() {
    let project = Project::new().unwrap();
    // Why: Rational conversion places 90 MPa below its nearest ksi number and 100 MPa above its nearest.
    for (name, mpa, ksi, expected) in [
        (
            "below",
            90.,
            13.05339639571883,
            "Within | Ratio just below 1",
        ),
        (
            "above",
            100.,
            14.50377377302092,
            "Exceeding | Ratio just above 1",
        ),
    ] {
        let id = solve(&project, &model(1.), name, mpa);
        let mut doc = pack(ksi).document().clone();
        doc["check_definitions"].as_array_mut().unwrap().truncate(1);
        doc["value_slots"][0]["quantity_intent"]["unit_ref"] = "ksi".into();
        doc["value_slots"][0]["supplied_value"]["unit_ref"] = "ksi".into();
        let checked = swbpipe_rules::pack_file::Pack::draft(&doc).unwrap();
        let (run, rows, _) = evaluated(&project, &id, &checked, 1.);
        let answer = rows[0].result.as_ref().unwrap();
        assert_eq!(answer.value_in_limit_unit, Some(ksi));
        assert_eq!(answer.limit.as_ref().unwrap().value, ksi);
        let key = keep(&project, &id, &run, &rows);
        let text = body(&report(&project, &id, only(&key)), &id);
        assert!(text.contains(expected), "{text}");
    }
}

#[test]
fn prepared_sections_hold_only_the_sources_they_are_printing() {
    use std::{collections::BTreeMap, sync::Mutex};
    use swbpipe_report::prepare_recorded_pdf;

    #[derive(Debug, Default)]
    struct Ledger {
        held: BTreeMap<String, u64>,
        peak: u64,
        limit: Option<u64>,
        calls: usize,
        cancel: Option<usize>,
        saw_results: bool,
        printed_page: bool,
    }
    impl Ledger {
        fn live(&self) -> u64 {
            self.held.values().sum()
        }
        fn has(&self, name: &str) -> bool {
            self.held.get(name).is_some_and(|n| *n > 0)
        }
    }
    #[derive(Default)]
    struct Pool(Arc<Mutex<Ledger>>);
    #[derive(Debug)]
    struct Grant(Arc<Mutex<Ledger>>, String, u64);
    impl Lease for Grant {
        fn shrink_to(&mut self, bytes: u64) {
            *self.0.lock().unwrap().held.get_mut(&self.1).unwrap() -= self.2 - bytes;
            self.2 = bytes;
        }
    }
    impl Drop for Grant {
        fn drop(&mut self) {
            self.shrink_to(0);
        }
    }
    impl Memory for Pool {
        fn reserve(&self, what: &str, bytes: u64) -> Result<Box<dyn Lease>, String> {
            let mut ledger = self.0.lock().unwrap();
            ledger.calls += 1;
            let total = ledger.live() + bytes;
            if ledger.cancel == Some(ledger.calls) || ledger.limit.is_some_and(|max| total > max) {
                return Err("Stopped".into());
            }
            match what {
                "reading results" => {
                    assert!(ledger.has("the history") && ledger.has("a model"));
                    ledger.saw_results = true;
                }
                "a run" | "evaluations of a run" => {
                    assert!(!ledger.has("the history") && !ledger.has("a model"));
                    assert!(!ledger.has("reading results"));
                    if what == "evaluations of a run" {
                        assert!(ledger.has("a run"));
                        assert!(!ledger.has(what));
                    }
                }
                "PDF output" if ledger.has("evaluations of a run") => {
                    assert!(ledger.has("a run"));
                    ledger.printed_page = true;
                }
                _ => {}
            }
            ledger.peak = ledger.peak.max(total);
            *ledger.held.entry(what.to_owned()).or_default() += bytes;
            Ok(Box::new(Grant(self.0.clone(), what.to_owned(), bytes)))
        }
    }

    let project = Project::new().unwrap();
    let id = solve(&project, &model(1.), "scoped", 90.);
    let (run, rows, _) = evaluated(&project, &id, &many_rules(), 1.);
    assert!(rows.len() > 128 && !rows.len().is_multiple_of(128));
    let key = keep(&project, &id, &run, &rows);
    let parts = RuleOutcomes {
        run: &key,
        input: true,
        cases: true,
        results: Some(Units::Stored),
        warnings: true,
    };
    // Why: Measure a repeat read. First use can also require store verification.
    let expected = report(&project, &id, parts);
    let pool = Pool::default();
    let prepare = || prepare_recorded_pdf(&project, &id, kinds(), parts, &pool);
    let first = prepare().unwrap();
    let (peak, held, calls) = {
        let ledger = pool.0.lock().unwrap();
        assert!(ledger.saw_results && ledger.printed_page);
        assert_eq!(
            ledger.live(),
            ledger.held["PDF output"] + ledger.held["PDF chunk directory"]
        );
        (ledger.peak, ledger.live(), ledger.calls)
    };
    pool.0.lock().unwrap().limit = Some(held + peak - 1);
    assert!(matches!(prepare(), Err(ProjectError::Memory { .. })));
    assert_eq!(pool.0.lock().unwrap().live(), held);
    assert!(first.chunks().flatten().eq(&expected));
    pool.0.lock().unwrap().limit = Some(held + peak);
    let replacement = prepare().unwrap();
    assert_eq!(pool.0.lock().unwrap().live(), held * 2);
    assert!(replacement.chunks().eq(first.chunks()));
    drop(replacement);
    drop(first);
    assert_eq!(pool.0.lock().unwrap().live(), 0);

    for stop in 1..=calls {
        *pool.0.lock().unwrap() = Ledger {
            cancel: Some(stop),
            ..Default::default()
        };
        assert!(
            matches!(prepare(), Err(ProjectError::Memory { reason, .. }) if reason == "Stopped")
        );
        assert_eq!(pool.0.lock().unwrap().live(), 0, "stopped at grant {stop}");
    }
}

fn rule_input(p: &Project, id: &Identity, name: &str, missing: bool) -> String {
    let mut doc = pack(100.).document().clone();
    let (input, check) = if missing { (3, 5) } else { (0, 0) };
    doc["required_inputs"][input]["input_id"] = name.into();
    doc["check_definitions"][check]["required_input_refs"][0]["ref_id"] = name.into();
    doc["formula_declarations"][check]["input_refs"][0]["ref_id"] = name.into();
    doc["formula_declarations"][check]["declaration_payload"]["expression_ast"]["variable_id"] =
        name.into();
    let checks = doc["check_definitions"].as_array_mut().unwrap();
    checks.swap(0, check);
    checks.truncate(1);
    let pack = swbpipe_rules::pack_file::Pack::draft(&doc).unwrap();
    let (run, rows, _) = evaluated(p, id, &pack, 1.);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].result.is_err(), missing);
    keep(p, id, &run, &rows)
}

#[test]
fn rule_input_and_unbound_reason_reuse_one_detail_line() {
    for missing in [false, true] {
        let p = Project::new().unwrap();
        let id = solve(&p, &model(1.), "spaces", 90.);
        let name = format!("start{}end", " ".repeat(64 * 1024));
        let key = rule_input(&p, &id, &name, missing);
        cell_memory::check(&p, &id, only(&key), "PDF detail", 253);
    }
}

#[test]
fn rule_input_and_reference_keep_distinct_quotes_through_hard_breaks() {
    for missing in [false, true] {
        let p = Project::new().unwrap();
        let id = solve(&p, &model(1.), "escaped", 90.);
        let name = format!("{}\"~\\(Δ){}", "a".repeat(117), "é".repeat(132));
        let key = rule_input(&p, &id, &name, missing);
        let text = body(&report(&p, &id, only(&key)), &id).replace("~+ ", "");
        let raw = format!("{}\"~~\\(~{{0394}}){}", "a".repeat(117), "é".repeat(132));
        let expected = if missing {
            format!(
                "Reason {raw}: required rule-check input is not supplied Warnings HOT: SEE_PIPE"
            )
        } else {
            let quoted = raw.replace('"', "\"\"");
            format!("Inputs {raw}: 90 MPa Result 1 | ID \"normal\" | Input \"{quoted}\" | 90 MPa")
        };
        assert!(text.ends_with(&expected), "{text}");
    }
}

#[test]
fn rule_inputs_reserve_before_join_and_release_after_interruption() {
    use std::sync::atomic::AtomicU64;
    use swbpipe_report::prepare_recorded_pdf;

    #[derive(Debug)]
    struct Inputs(Arc<AtomicU64>);
    impl Lease for Inputs {
        fn shrink_to(&mut self, bytes: u64) {
            assert!(bytes > 0 && bytes < self.0.swap(bytes, Ordering::SeqCst));
        }
    }
    impl Drop for Inputs {
        fn drop(&mut self) {
            self.0.store(0, Ordering::SeqCst);
        }
    }
    #[derive(Default)]
    struct Budget {
        held: Arc<AtomicU64>,
        limit: u64,
        stop: bool,
    }
    impl Memory for Budget {
        fn reserve(&self, what: &str, bytes: u64) -> Result<Box<dyn Lease>, String> {
            if what == "PDF rule inputs" {
                assert!(bytes > 0);
                if bytes > self.limit {
                    return Err("Short".into());
                }
                assert_eq!(self.held.swap(bytes, Ordering::SeqCst), 0);
                return Ok(Box::new(Inputs(self.held.clone())));
            }
            let held = self.held.load(Ordering::SeqCst);
            if self.stop && what == "PDF output" && held > 0 {
                assert!(held < self.limit);
                return Err("Interrupted".into());
            }
            Available.reserve(what, bytes)
        }
    }

    let p = Project::new().unwrap();
    let id = solve(&p, &model(1.), "entered", 90.);
    let mut budget = Budget::default();
    let empty = rule_input(&p, &id, "missing", true);
    prepare_recorded_pdf(&p, &id, kinds(), only(&empty), &budget).unwrap();

    // Why: A finite number small enough to need 324 decimal places fits in eight stored bytes.
    let (run, mut rows, _) = evaluated(&p, &id, &pack(100.), 1.);
    rows.truncate(1);
    rows[0].entered = (0..512)
        .map(|i| s::Entered {
            input_id: format!("slot-{i}"),
            read: Quantity {
                value: f64::from_bits(1),
                unit: "mm".into(),
            },
        })
        .collect();
    let key = keep(&p, &id, &run, &rows);
    let prepare = |memory: &dyn Memory| prepare_recorded_pdf(&p, &id, kinds(), only(&key), memory);
    let previous = prepare(&Available).unwrap();
    let (denied, peak) = cell_memory::peak_during(|| prepare(&budget));
    let Err(ProjectError::Memory { what, bytes, .. }) = denied else {
        panic!("Missing input reservation")
    };
    assert_eq!(what, "PDF rule inputs");
    // Why: Even a refusal after joining all the decimal strings would return the same error.
    assert!(peak < 512 * 324 * 2, "Denied after using {peak} bytes");
    assert!(bytes >= 512 * 324 * 2);
    budget.limit = bytes - 1;
    assert!(
        matches!(prepare(&budget), Err(ProjectError::Memory { bytes: n, reason, .. })
        if n == bytes && reason == "Short")
    );
    budget.limit = bytes;
    budget.stop = true;
    assert!(
        matches!(prepare(&budget), Err(ProjectError::Memory { reason, .. })
        if reason == "Interrupted")
    );
    assert_eq!(budget.held.load(Ordering::SeqCst), 0);
    budget.stop = false;
    assert!(prepare(&budget).unwrap().chunks().eq(previous.chunks()));
    assert_eq!(budget.held.load(Ordering::SeqCst), 0);
}

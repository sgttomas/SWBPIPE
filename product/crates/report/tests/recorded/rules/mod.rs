mod fixture;
use super::*;
use fixture::*;
use swbpipe_project_store as s;
use swbpipe_rules::{expression_evaluator::NoRatio, rule_check_runner as r};

const STRESS: &str = "element_local_axial_normal_stress";
const FORCE: &str = "support_reaction_force_magnitude_v2";

fn solve(project: &Project, model: &Model, name: &str, value: f64) -> Identity {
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
            reading(STRESS, "normal", "P1", value),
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

fn expected_rows(pe: &r::PackEvaluation, upper: f64, extra: f64) -> Vec<String> {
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
        let cells = pe.cells(i);
        let (raw, unit) = if i == 3 { (90., "ksi") } else { (value, "MPa") };
        let mut row = format!(
            r#"{i} Evaluation {i} | Pack "Blue limits" | Rule "{key}" | ID "{key}" Outcome {} | Ratio {} Case "HOT" | load_case "HOT" Place P1 Value {} MPa | Must be {} | Limit {} {unit} Recorded value {raw} MPa | Recorded limit {limit} {unit}"#,
            kind.words(),
            cells[1],
            cells[5],
            cells[7],
            cells[8]
        );
        if i == 3 {
            row.push_str(" | Compared as 13.05339639571883 ksi")
        }
        if i == 3 || i == 4 {
            row.push_str(&format!(" {}", cells[10]));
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
        let cells = pe.cells(i);
        let place = if i == 6 { " Place S1" } else { "" };
        let mut row = format!(
            r#"{i} Evaluation {i} | Pack "Blue limits" | Rule "{key}" | ID "{key}" Outcome {} | Ratio {} Case "HOT" | load_case "HOT"{place} Reason {} Warnings HOT: SEE_PIPE"#,
            kind.words(),
            cells[1],
            cells[11]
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
        let (run, rows, pe) = evaluated(&p, &id, source, extra);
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
            r#"0 Run {name} Pack "Blue limits" | ID "blue" | Version "v1" {origin} Pack SHA-256 {} Rule language "1.1.0" | Evaluated by SWBPIPE "invented-build" | Recorded "{}" Evaluations 7 | Library inputs 1 1 Library input "extra" | {extra} ksi Library "Blue library" | Version "v3" Saved file "extra.json" Library SHA-256 {content_sha256}"#,
            source.source().content_sha256(),
            head.recorded
        );
        expected.push((name, heading, expected_rows(&pe, upper, extra)));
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
        let cells = pe.cells(i);
        assert!(!cells[1].is_empty());
        if let Ok(r::Outcome {
            ratio: r::Ratio::Missing(why),
            ..
        }) = &row.result
        {
            assert_eq!(cells[1], why.to_string());
            reasons.insert(*why);
        }
        let expected = format!(
            r#"{i} Evaluation {i} | Pack "Blue limits" | Rule "{}" | ID "{}" Outcome {} | Ratio {} Case "HOT""#,
            row.rule, row.rule_id, cells[0], cells[1]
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
    let source = s::Source::Draft {
        name: "Grey".into(),
        version: "rev B".into(),
        content_sha256: "a".repeat(64),
        opened_from: Some(("source.json".into(), "b".repeat(64))),
    };
    run.library.push(s::LibraryInput {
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
        results: None,
        warnings: true,
    };
    let pdf = report(&p, &id, parts);
    let text = identified(&pdf, &id).join(" ");
    let mut rest = text.as_str();
    for word in [
        "Model input",
        "Cases and combinations",
        "Warnings",
        "Rule outcomes",
        "No version label",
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
    assert_eq!(text.matches("Recorded limit 100 MPa").count(), 2);
    assert_eq!(text.matches("Outcome Within | Ratio 0.900000").count(), 1);
}

//! What an outcome says where it has no ratio, where units were converted, and where a
//! value could not occur.

mod common;

use common::*;
use serde_json::{json, Value};
use swbpipe_rules::expression_evaluator::NoRatio;
use std::collections::BTreeMap;
use swbpipe_rules::rule_check_runner::{Amount, PackEvaluation, Ratio, Standing, COLUMNS};
use Standing::{Exceeding, Within};

fn amount(value: f64, unit: &str) -> Amount {
    Amount { value, unit: unit.into() }
}

fn judged(formula: Value, relation: Option<&'static str>, limit: Option<Value>) -> PackEvaluation {
    let model = model(vec![case("case", "A", "x")]);
    let rule = Rule { formula, reads: Vec::new(), relation, limit, ..stress_rule("rule", 0.0, &[On::Case("A")]) };
    run(&pack("Invented", Vec::new(), &[rule]), &model, &held(&model, &[]))
}

// Why: No other arm, so a reason added to the language must have its case here to compile.
fn example(reason: NoRatio) -> (Value, Option<&'static str>, Option<Value>, Standing) {
    let stress = |value, relation, limit, standing| (literal(value, "MPa", "stress"), Some(relation), Some(mpa(limit)), standing);
    match reason {
        NoRatio::Condition => {
            let one = || literal(1.0, "1", "dimensionless");
            (json!({"node": "compare", "operator": "equal", "left": one(), "right": one()}), None, None, Within)
        }
        NoRatio::TemperatureReading => {
            let limit = number(0.0, "degC", "temperature");
            (literal(20.0, "degC", "temperature"), Some("less_than"), Some(limit), Exceeding)
        }
        NoRatio::ZeroLimit => stress(5.0, "less_than", 0.0, Exceeding),
        NoRatio::NegativeLimit => stress(-50.0, "less_than", -10.0, Within),
        NoRatio::NegativeValueUpperLimit => stress(-500.0, "less_than", 100.0, Within),
        NoRatio::NegativeValueLowerLimit => stress(-5.0, "greater_than", 10.0, Exceeding),
        NoRatio::ZeroValueLowerLimit => stress(0.0, "greater_than", 10.0, Exceeding),
        NoRatio::NoOneNumber => stress(1.0e300, "less_than", 1.0e-10, Exceeding),
    }
}

#[test]
fn every_reason_for_no_ratio_is_given_in_its_words_beside_the_outcome() {
    for &reason in NoRatio::ALL {
        let (formula, relation, limit, standing) = example(reason);
        let run = judged(formula, relation, limit);
        let one = outcome(&run.evaluations[0]);
        assert_eq!((one.standing, one.ratio), (standing, Ratio::Missing(reason)));
        let kept = serde_json::to_value(one).unwrap();
        assert_eq!((kept.get("ratio"), kept["no_ratio"].is_string()), (None, true), "{kept}");
        let said = run.summary().statements();
        let words = format!("with no ratio: rule, Case A ({})", reason.words());
        assert!(said.iter().any(|line| line.ends_with(&words)), "{reason:?}: {said:?}");
        assert_eq!(reason.to_string(), format!("No ratio: {}", reason.words()));
    }
    let words: std::collections::BTreeSet<&str> = NoRatio::ALL.iter().map(|reason| reason.words()).collect();
    assert_eq!((words.len(), words.contains("")), (NoRatio::ALL.len(), false));
    let formed = judged(literal(50.0, "MPa", "stress"), Some("less_than"), Some(mpa(100.0)));
    let kept = serde_json::to_value(outcome(&formed.evaluations[0])).unwrap();
    assert_eq!((&kept["ratio"], kept.get("no_ratio")), (&json!(0.5), None));
}

#[test]
fn recorded_ratio_reasons_round_trip_through_the_table_and_csv() {
    let mut codes = std::collections::BTreeSet::new();
    let csv = |run: &PackEvaluation| {
        let mut bytes = Vec::new();
        run.write_csv(&[], &[0], &mut bytes).unwrap();
        bytes
    };
    for &reason in NoRatio::ALL {
        let (formula, relation, limit, _) = example(reason);
        let run = judged(formula, relation, limit);
        let one = outcome(&run.evaluations[0]);
        let Ratio::Missing(why) = one.ratio else { panic!("{reason:?}") };
        let code = why.code();
        assert!(codes.insert(code), "{code}");
        let stored = serde_json::to_value(one).unwrap();
        let raw = stored["no_ratio"].as_str().unwrap();
        assert_eq!(code.as_bytes(), raw.as_bytes());
        let decoded = NoRatio::from_code(raw).unwrap();
        assert_eq!(decoded, reason);
        let mut replay = run.clone();
        replay.evaluations[0].result.as_mut().unwrap().ratio = Ratio::Missing(decoded);
        assert_eq!(replay.cells(0), run.cells(0));
        assert_eq!(csv(&replay), csv(&run));
    }
}

#[test]
fn only_exact_unquoted_ratio_codes_are_readable() {
    for bad in ["", "unknown", "no_outcome", "CONDITION", "LIMIT_NOT_POSITIVE", "limit_not_positive"] {
        assert_eq!(NoRatio::from_code(bad), None, "{bad:?}");
    }
    for &reason in NoRatio::ALL {
        let code = reason.code();
        for bad in [
            code.to_uppercase(), format!(" {code}"), format!("{code}\n"), format!("{code}\0"),
            serde_json::to_string(&reason).unwrap(), reason.words().into(), reason.to_string(),
        ] {
            assert_eq!(NoRatio::from_code(&bad), None, "{bad:?}");
        }
    }
}

#[test]
fn a_value_and_limit_in_two_units_are_both_given_with_the_number_they_were_compared_by() {
    // Why: 1 psi is 4.4482216152605 N on 0.0254 m x 0.0254 m. Worked out apart, to 60 digits.
    let ksi = |value| number(value, "ksi", "stress");
    let run = judged(literal(200.0, "MPa", "stress"), Some("less_than"), Some(ksi(30.0)));
    let one = outcome(&run.evaluations[0]);
    assert_eq!((one.value.as_ref(), one.limit.as_ref()), (Some(&amount(200.0, "MPa")), Some(&amount(30.0, "ksi"))));
    assert_eq!((one.compared_in_another_unit(), one.value_in_limit_unit), (true, Some(29.007_547_546_041_84)));
    assert_eq!((one.standing, one.ratio), (Within, Ratio::Formed(0.966_918_251_534_728_1)));
    assert!(!run.evaluations[0].inputs_converted);

    let same = judged(literal(200.0, "MPa", "stress"), Some("less_than"), Some(mpa(300.0)));
    let same = outcome(&same.evaluations[0]);
    assert_eq!((same.compared_in_another_unit(), same.value_in_limit_unit), (false, None));

    // Why: 10^308 MPa is 10^314 Pa, which binary64 cannot hold. The order is still exact.
    let run = judged(literal(1.0e308, "MPa", "stress"), Some("less_than"), Some(number(1.0, "Pa", "stress")));
    let beyond = outcome(&run.evaluations[0]);
    assert_eq!((beyond.standing, beyond.compared_in_another_unit(), beyond.value_in_limit_unit), (Exceeding, true, None));
}

#[test]
fn what_an_evaluation_read_is_given_as_it_was_solved_or_entered() {
    let given = |id: &str, value: f64, unit: &str| {
        let mut given = number(value, unit, "stress");
        given["input_id"] = json!(id);
        given["source_kind"] = json!("owner_design_basis");
        given
    };
    let wall = model_input("wall", "length", json!({"record_ref": "S", "field": "wall_thickness"}));
    let model = model(vec![case("case", "A", "x"), record("section", "S", &[("wall_thickness", size(4.0, "mm"))])]);
    let results = held(&model, &[stress("A", "pipe", 100.0)]);
    let evaluated = |unit: &str, value: f64| {
        let sum = binary("add", read("stress"), read("extra"));
        let formula = binary("divide", binary("multiply", sum, read("wall")), literal(4.0, "mm", "length"));
        let rule = Rule { formula, reads: vec!["stress", "extra", "wall"], ..stress_rule("rule", 200.0, &[On::Case("A")]) };
        run(&pack("Invented", vec![of_every_pipe(), given("extra", value, unit), wall.clone()], &[rule]), &model, &results)
    };
    // Why: 100 MPa and 10 ksi are 168.94757293168362 MPa, worked out apart.
    for (unit, value, total, converted) in [("ksi", 10.0, 168.947_572_931_683_62, true), ("MPa", 50.0, 150.0, false)] {
        let run = evaluated(unit, value);
        let one = &run.evaluations[0];
        assert_eq!(outcome(one).value, Some(amount(total, "MPa")));
        assert_eq!(one.inputs_converted, converted, "{unit}");
        assert_eq!(one.readings.iter().map(|read| (read.input_id.as_str(), read.row_id.as_str(), &read.read)).collect::<Vec<_>>(),
            [("stress", "row-0", &amount(100.0, "MPa"))]);
        let entered: Vec<_> = one.entered.iter().map(|entered| (entered.input_id.as_str(), entered.read.clone())).collect();
        assert_eq!(entered, [("extra", amount(value, unit)), ("wall", amount(4.0, "mm"))]);
        assert_eq!((run.rules.len(), run.rules[0].id.as_str(), run.rules[0].relation), (1, "rule", Some("less_than_or_equal")));
    }
}

fn combined(id: &str, method: &str) -> open_pipe_stress_canonical_json::model::Record {
    record("combination", id, &[("name", word(id)), ("category", word("x")), ("method", word(method))])
}

#[test]
fn a_value_that_could_not_occur_has_no_outcome_and_is_said_first() {
    let model = model(vec![
        case("case", "A", "x"), combined("sum", "algebraic"), combined("absolute", "absolute"), combined("srss", "srss"),
    ]);
    let on = |basis, kind, value| Found { kind, basis, ..stress("A", "pipe", value) };
    let evaluated = |kind: &'static str, value: f64| {
        let every = result_input("stress", json!({"result_kind": kind, "record_kind": "pipe", "locations": ["i"], "component": "total"}));
        let found = [("load_case", "A"), ("combination", "sum"), ("combination", "absolute"), ("combination", "srss")]
            .map(|basis| on(basis, kind, value));
        run(&pack("Invented", vec![every], &[stress_rule("rule", 10.0, &[On::Category("x")])]), &model, &held(&model, &found))
    };
    let magnitude = "invented_magnitude";
    for (kind, value, wrong) in [
        (magnitude, -5.0, [true; 4]),
        ("invented_stress", -5.0, [false, false, true, true]),
        (magnitude, 5.0, [false; 4]),
        (magnitude, 0.0, [false; 4]),
        (magnitude, -0.0, [false; 4]),
    ] {
        let run = evaluated(kind, value);
        for (one, wrong) in run.evaluations.iter().zip(wrong) {
            assert_eq!(one.readings[0].read, amount(value, "MPa"), "the number is still given");
            if wrong {
                assert_eq!(reasons(one), [("RULE_VALUE_IMPOSSIBLE", "stress")], "{kind} {value} on {:?}", one.case);
            } else {
                assert_eq!(outcome(one).standing, Within, "{kind} {value} on {:?}", one.case);
            }
        }
        let said = run.summary().statements();
        let count = wrong.iter().filter(|wrong| **wrong).count();
        let first = format!("Without an outcome because a value looks wrong, {count}: ");
        assert_eq!(said[0].starts_with(&first), count > 0, "{said:?}");
        assert_eq!((run.summary().without_an_outcome, run.summary().not_evaluated.len()), (count, 0));
        assert!(count == 0 || !run.summary().governing);
    }
    let run = evaluated(magnitude, -5.0);
    let message = &run.evaluations[0].result.as_ref().unwrap_err()[0].message;
    assert_eq!(message, "the value looks wrong: Invented stress is -5 MPa on Case A at pipe at i, and can never be negative there");
}

fn row(run: &PackEvaluation, at: usize) -> BTreeMap<&'static str, String> {
    COLUMNS.iter().map(|(key, _)| *key).zip(run.cells(at)).collect()
}

fn pressed(value: f64, unit: &'static str) -> PackEvaluation {
    let model = model(vec![case("case", "A", "x")]);
    let results = held(&model, &[Found { kind: "invented_magnitude", ..stress("A", "pipe", value) }]);
    let mut limit = mpa(300.0);
    if unit != "MPa" {
        limit = number(30.0, unit, "stress");
    }
    let every = result_input("stress", json!({"result_kind": "invented_magnitude", "entity_ref": "pipe", "location": "i", "component": "total"}));
    let rule = Rule { limit: Some(limit), ..stress_rule("rule", 0.0, &[On::Case("A")]) };
    run(&pack("Invented", vec![every], &[rule]), &model, &results)
}

#[test]
fn a_row_of_the_table_says_what_was_compared_and_never_leaves_the_place_of_the_ratio_blank() {
    let texts = |row: &BTreeMap<&str, String>, keys: &[&str]| keys.iter().map(|key| row[key].clone()).collect::<Vec<_>>();
    let compared = ["outcome", "ratio", "value", "unit", "relation", "limit", "limit_unit", "conversion", "reason"];

    // Why: 200 MPa is 29.007547546 ksi, and 29.007547546 / 30 is 0.96691825.
    let two_units = row(&pressed(200.0, "ksi"), 0);
    let want = ["Within", "0.966918", "200.000", "MPa", "less than or equal to", "30.0000", "ksi", "Value compared as 29.0075 ksi", ""];
    assert_eq!(texts(&two_units, &compared), want);
    assert_eq!(texts(&two_units, &["rule", "case", "place", "inputs"]), ["rule", "Case A", "pipe at i", "stress: 200 MPa"]);

    let one_unit = row(&pressed(450.0, "MPa"), 0);
    let want = ["Exceeding", "1.50000", "450.000", "MPa", "less than or equal to", "300.000", "MPa", "", ""];
    assert_eq!(texts(&one_unit, &compared), want);

    let wrong = row(&pressed(-5.0, "MPa"), 0);
    assert_eq!(texts(&wrong, &["outcome", "ratio", "value", "limit"]), ["Value looks wrong", "No ratio: no outcome", "", ""]);
    let named = "stress: the value looks wrong: Invented stress is -5 MPa on Case A at pipe at i, and can never be negative there";
    assert_eq!((wrong["reason"].as_str(), wrong["inputs"].as_str()), (named, "stress: -5 MPa"));

    let beyond = judged(literal(1.0e308, "MPa", "stress"), Some("less_than"), Some(number(1.0, "Pa", "stress")));
    assert_eq!(row(&beyond, 0)["conversion"], "Value compared in Pa, where no one number holds it");
    for &reason in NoRatio::ALL {
        let (formula, relation, limit, standing) = example(reason);
        let row = row(&judged(formula, relation, limit), 0);
        assert_eq!((row["ratio"].clone(), row["outcome"].clone()), (reason.to_string(), format!("{standing:?}")));
    }
}

#[test]
fn the_file_holds_the_rows_of_the_table_in_its_order() {
    let model = model(vec![case("case", "A", "x")]);
    let found = [stress("A", "pipe", 50.0)];
    let rules = [stress_rule("=wide, \"so to say\"", 100.0, &[On::Case("A")]), stress_rule("narrow", 10.0, &[On::Case("A")])];
    let run = run(&pack("Invented", vec![of_every_pipe()], &rules), &model, &held(&model, &found));
    let order = run.worst_first();
    assert_eq!(order, [1, 0]);
    let mut file = Vec::new();
    assert_eq!(run.write_csv(&[("Rule pack", "Invented".into())], &order, &mut file).unwrap(), 2);
    let text = String::from_utf8(file).unwrap();
    let quoted = |cells: &[String]| cells.iter().map(|cell| format!("\"{}\"", cell.replace('"', "\"\""))).collect::<Vec<_>>().join(",");
    let lines: Vec<&str> = text.trim_start_matches('\u{feff}').trim_end().split("\r\n").collect();
    assert_eq!(lines[0], "\"Rule pack\",\"Invented\"");
    assert!(lines[1].starts_with("\"Summary\",\"Governing ratio: 5 (exceeding), narrow, Case A"), "{text}");
    assert_eq!(lines[lines.len() - 3], quoted(&COLUMNS.map(|(_, heading)| heading.to_string())));
    assert_eq!(lines[lines.len() - 2..], order.iter().map(|&at| quoted(&run.cells(at))).collect::<Vec<_>>());
    assert_eq!(row(&run, 0)["rule"], "'=wide, \"so to say\"", "no spreadsheet takes a name for a formula");
}

#[test]
fn the_same_inputs_give_the_same_evaluations_in_the_same_order() {
    let names: Vec<String> = (0..12).map(|at| format!("pipe {at}")).collect();
    let mut records = vec![case("case", "A", "x"), case("case", "B", "x")];
    records.extend(names.iter().map(|name| record("pipe", name, &[])));
    let model = model(records);
    let found: Vec<Found> = names[..9].iter().map(|name| stress("A", String::leak(name.clone()), 50.0)).collect();
    let missing = ["one", "two", "three"].map(|id| {
        let mut input = number(1.0, "MPa", "stress");
        input["input_id"] = json!(id);
        input["source_kind"] = json!("owner_design_basis");
        input.as_object_mut().unwrap().remove("supplied_value");
        input
    });
    let sum = ["one", "two", "three"].iter().fold(read("stress"), |sum, id| binary("add", sum, read(id)));
    let rule = Rule { formula: sum, reads: vec!["stress", "three", "one", "two"], ..stress_rule("sum", 100.0, &[On::Category("x")]) };
    let plain = stress_rule("plain", 100.0, &[On::Category("x")]);
    let pack = pack("Invented", [vec![of_every_pipe()], missing.to_vec()].concat(), &[rule, plain]);
    let results = held(&model, &found);
    let first = run(&pack, &model, &results);
    assert!(first.evaluations.iter().any(|one| one.result.as_ref().is_err_and(|reasons| reasons.len() > 2)));
    for _ in 0..20 {
        assert_eq!(run(&pack, &model, &results), first);
    }
}

#[test]
fn the_summary_names_every_displayed_tie_and_keeps_the_numerical_maximum() {
    let model = model(vec![case("case", "A", "x")]);
    let check = |id, value| Rule {
        formula: literal(value, "MPa", "stress"), reads: Vec::new(),
        ..stress_rule(id, 100., &[On::Case("A")])
    };
    let rules = [
        check("near", 123.45661), check("greatest", 123.45679), check("apart", 123.45649),
    ];
    let report = run(&pack("Invented", Vec::new(), &rules), &model, &held(&model, &[]));
    let summary = report.summary();
    assert_eq!(summary.greatest.as_ref().unwrap().ratio, 1.2345679);
    assert_eq!(summary.statements()[0], "Governing ratio: 1.23457 (exceeding), near, Case A; greatest, Case A");
    assert_eq!([0, 1, 2].map(|i| row(&report, i)["ratio"].clone()), ["1.23457", "1.23457", "1.23456"]);
    let strict = Rule { relation: Some("less_than"), ..check("strict", 100.) };
    let rules = [check("above", 100.0001), check("below", 99.99999), check("on", 100.), strict];
    let report = run(&pack("Invented", Vec::new(), &rules), &model, &held(&model, &[]));
    let numbers = [0, 1, 2, 3].map(|i| outcome(&report.evaluations[i]).ratio.number().unwrap());
    assert_eq!(numbers.map(swbpipe_results::reader::rounded), ["1.00000", "1.00000", "1.00000", "1.00000"]);
    assert_eq!([0, 1, 2, 3].map(|i| row(&report, i)["ratio"].clone()), ["just above 1", "just below 1", "1", "1"]);
    assert_eq!([0, 1, 2, 3].map(|i| row(&report, i)["outcome"].clone()), ["Exceeding", "Within", "Within", "Exceeding"]);
    assert_eq!(report.summary().greatest.unwrap().ratio, 1.000001);
    let inside = run(&pack("Invented", Vec::new(), &rules[1..3]), &model, &held(&model, &[]));
    assert_eq!(inside.summary().greatest.unwrap().ratio, 1.);
    assert_eq!(inside.summary().statements()[0], "Governing ratio: 1 (within), on, Case A");
    assert_eq!(report.summary().statements()[0], "Governing ratio: just above 1 (exceeding), above, Case A");
    let equal = run(&pack("Invented", Vec::new(), &rules[2..]), &model, &held(&model, &[]));
    assert_eq!(equal.summary().statements()[0], "Governing ratio: 1 (exceeding), strict, Case A");
}

#[test]
fn a_ratio_near_one_keeps_its_direction_after_conversion_and_inversion() {
    // Why: One inch is exactly 25.4 mm. The tiny terms are below half a binary64 spacing at one.
    let inch = || number(1., "in", "length");
    let mm = |n| literal(n, "mm", "length");
    for (relation, above, below, equal) in [
        ("less_than_or_equal", "just above 1", "just below 1", Within),
        ("greater_than", "just below 1", "just above 1", Exceeding),
    ] {
        for (tiny, expected) in [(1e-17, above), (-1e-17, below), (0., "1")] {
            let run = judged(binary("add", mm(25.4), mm(tiny)), Some(relation), Some(inch()));
            let result = outcome(&run.evaluations[0]);
            let standing = match expected { "1" => equal, "just above 1" => Exceeding, _ => Within };
            assert_eq!(result.standing, standing);
            let number = match expected { "1" => 1., "just above 1" => 1f64.next_up(), _ => 1f64.next_down() };
            assert_eq!(result.ratio, Ratio::Formed(number));
            assert_eq!(row(&run, 0)["ratio"], expected);
            assert!(run.summary().statements()[0].starts_with(&format!("Governing ratio: {expected} (")));
            let mut csv = Vec::new();
            run.write_csv(&[], &[0], &mut csv).unwrap();
            let text = String::from_utf8(csv).unwrap();
            assert!(text.lines().last().unwrap().starts_with(&format!("\"{standing:?}\",\"{expected}\",")));
        }
    }
}

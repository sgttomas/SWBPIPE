//! What an outcome says where it has no ratio, where units were converted, and where a
//! value could not occur.

mod common;

use common::*;
use serde_json::{json, Value};
use swbpipe_rules::expression_evaluator::NoRatio;
use swbpipe_rules::rule_check_runner::{Amount, PackEvaluation, Ratio, Standing};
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
        assert_eq!(run.relations.get("rule"), Some(&"less_than_or_equal"));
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

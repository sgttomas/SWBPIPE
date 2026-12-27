//! A value too large for binary64 withholds its own evaluation, and the run carries on.

mod common;

use common::*;
use serde_json::json;
use swbpipe_rules::expression_evaluator::NoRatio;
use swbpipe_rules::rule_check_runner::Ratio;
use swbpipe_rules::rule_check_runner::Standing::{Exceeding, Within};

#[test]
fn an_overflowing_rule_has_no_outcome_and_the_next_rule_still_has_one() {
    let model = model(vec![case("case", "A", "x")]);
    let ratio = binary("divide", read("stress"), literal(1.0e-308, "MPa", "stress"));
    let quotient = Rule { formula: ratio, limit: Some(number(1.0, "1", "dimensionless")), ..stress_rule("quotient", 1.0, &[On::Case("A")]) };
    let rules = [quotient, stress_rule("plain", 1.0e-308, &[On::Case("A")])];
    let run = run(&pack("Invented", vec![of_every_pipe()], &rules), &model, &held(&model, &[stress("A", "pipe", 1.0e308)]));
    assert_eq!(reasons(&run.evaluations[0]), [("NonFiniteInput", "divide (expression)")]);
    let plain = outcome(&run.evaluations[1]);
    // Why: 10^616 is no binary64 number, so the outcome stands without a ratio.
    assert_eq!((plain.standing, plain.ratio), (Exceeding, Ratio::Missing(NoRatio::NoOneNumber)));
    let named = run.summary().exceeding_without_a_ratio[0].names().collect::<Vec<_>>();
    assert_eq!(named, ["plain, Case A, pipe at i"]);
}

#[test]
fn an_overflowing_table_argument_is_refused_where_it_arises() {
    let model = model(vec![case("case", "A", "x")]);
    let results = held(&model, &[stress("A", "pipe", 1.0e10)]);
    for (node, mode) in [("interpolate", None), ("lookup", Some("step")), ("lookup", Some("exact"))] {
        let mut formula = json!({
            "node": node, "argument": binary("multiply", read("stress"), literal(1.0e300, "1", "dimensionless")),
            "table": {
                "table_id": "invented", "rows": [{"argument": 1.0, "result": 1.0}, {"argument": 2.0, "result": 2.0}],
                "argument_dimension": "stress", "argument_unit_ref": "MPa",
                "result_dimension": "stress", "result_unit_ref": "MPa"
            }
        });
        if let Some(mode) = mode {
            formula["mode"] = json!(mode);
        }
        let rule = Rule { formula, ..stress_rule("table", 100.0, &[On::Case("A")]) };
        let run = run(&pack("Invented", vec![of_every_pipe()], &[rule]), &model, &results);
        assert_eq!(reasons(&run.evaluations[0]), [("NonFiniteInput", "multiply (expression.argument)")]);
    }
}

#[test]
fn an_input_no_expression_reads_changes_no_outcome() {
    let model = model(vec![case("case", "A", "x")]);
    let mut spare = number(1.7e308, "MPa", "stress");
    spare["input_id"] = json!("spare");
    spare["source_kind"] = json!("user_supplied_rule_value");
    let mut pack = pack("Invented", vec![of_every_pipe(), spare], &[stress_rule("rule", 100.0, &[On::Case("A")])]);
    pack["check_definitions"][0]["required_input_refs"].as_array_mut().unwrap().push(json!({"ref_id": "spare", "ref_type": "required_input"}));
    let run = run(&pack, &model, &held(&model, &[stress("A", "pipe", 50.0)]));
    assert_eq!(outcome(&run.evaluations[0]).standing, Within);
}

//! The relation gives the outcome, on each side of the limit and at it.

mod common;

use common::*;
use serde_json::json;
use swbpipe_rules::expression_evaluator::NoRatio;
use swbpipe_rules::rule_check_runner::{Ratio, Standing, RELATIONS};
use Standing::{Exceeding, Within};

fn against(relation: Option<&'static str>, value: f64, limit: f64) -> swbpipe_rules::rule_check_runner::Evaluation {
    let model = model(vec![case("case", "A", "x")]);
    let rule = Rule { relation, ..stress_rule("rule", limit, &[On::Case("A")]) };
    let pack = pack("Invented", vec![of_every_pipe()], &[rule]);
    run(&pack, &model, &held(&model, &[stress("A", "pipe", value)])).evaluations.remove(0)
}

#[test]
fn every_relation_reads_within_or_exceeding_as_it_says() {
    // Why: The four of the scope, by name, so that one lost from the language is missed here.
    let expected = [
        ("less_than", [Within, Exceeding, Exceeding]),
        ("less_than_or_equal", [Within, Within, Exceeding]),
        ("greater_than", [Exceeding, Exceeding, Within]),
        ("greater_than_or_equal", [Exceeding, Within, Within]),
    ];
    assert_eq!(RELATIONS.map(|(name, _)| name), expected.map(|(name, _)| name));
    for (relation, standings) in expected {
        for (value, standing) in [99.5, 100.0, 100.5].into_iter().zip(standings) {
            assert_eq!(outcome(&against(Some(relation), value, 100.0)).standing, standing, "{relation} {value}");
        }
        // Why: One step of binary64 either side of a limit is still beside it.
        let next = [100.0_f64.next_down(), 100.0_f64.next_up()].map(|value| outcome(&against(Some(relation), value, 100.0)).standing);
        assert_eq!(next, [standings[0], standings[2]], "{relation}");
    }
}

#[test]
fn a_rule_without_a_relation_of_the_language_has_no_outcome() {
    for relation in [None, Some("equal"), Some("not_equal"), Some("LESS_THAN"), Some("")] {
        let evaluation = against(relation, 99.0, 100.0);
        assert_eq!(reasons(&evaluation), [("RULE_RELATION_MISSING", "acceptability_relation")]);
    }
}

#[test]
fn a_condition_reads_within_where_it_holds() {
    let model = model(vec![case("case", "A", "x")]);
    let condition = json!({"node": "compare", "operator": "less_than", "left": read("stress"), "right": literal(100.0, "MPa", "stress")});
    let rule = Rule { formula: condition, relation: None, limit: None, ..stress_rule("rule", 0.0, &[On::Case("A")]) };
    let pack = pack("Invented", vec![of_every_pipe()], &[rule]);
    for (value, standing) in [(99.0, Within), (100.0, Exceeding)] {
        let run = run(&pack, &model, &held(&model, &[stress("A", "pipe", value)]));
        let outcome = outcome(&run.evaluations[0]);
        assert_eq!((outcome.standing, outcome.ratio, &outcome.value), (standing, Ratio::Missing(NoRatio::Condition), &None));
    }
}

#[test]
fn a_value_and_its_limit_may_be_in_different_units() {
    // Why: 1 psi is 4.4482216152605 N on 0.0254 m x 0.0254 m, 6894.757293168361 Pa.
    let model = model(vec![case("case", "A", "x")]);
    for (limit, unit, standing) in [(14_503.0, "psi", Exceeding), (14_504.0, "psi", Within), (0.1, "GPa", Within)] {
        let rule = Rule { limit: Some(number(limit, unit, "stress")), ..stress_rule("rule", 0.0, &[On::Case("A")]) };
        let pack = pack("Invented", vec![of_every_pipe()], &[rule]);
        let run = run(&pack, &model, &held(&model, &[stress("A", "pipe", 100.0)]));
        let outcome = outcome(&run.evaluations[0]);
        assert_eq!(outcome.standing, standing, "{limit} {unit}");
        assert_eq!(outcome.ratio.number().unwrap() > 1.0, standing == Exceeding);
    }
    let rule = Rule { limit: Some(number(100.0, "mm", "length")), ..stress_rule("rule", 0.0, &[On::Case("A")]) };
    let pack = pack("Invented", vec![of_every_pipe()], &[rule]);
    let run = run(&pack, &model, &held(&model, &[stress("A", "pipe", 1.0)]));
    assert_eq!(reasons(&run.evaluations[0]), [("UnitMismatch", "rule")]);
}

//! What several evaluations come to. No evaluation without an outcome is left out or counted.

mod common;

use common::*;
use serde_json::{json, Value};
use swbpipe_rules::expression_evaluator::FindingCode;
use swbpipe_rules::rule_check_runner::{PackEvaluation, Standing, Summary};
use Standing::{Exceeding, Within};

struct Planted {
    rule: Rule,
    standing: Option<Standing>,
    ratio: Option<f64>,
}

fn plain(id: &'static str, value: f64, relation: &'static str, limit: f64) -> Planted {
    let rule = Rule {
        formula: literal(value, "MPa", "stress"),
        reads: Vec::new(),
        relation: Some(relation),
        limit: Some(mpa(limit)),
        ..stress_rule(id, 0.0, &[On::Case("A")])
    };
    let (upper, strict) = (relation.starts_with("less"), !relation.ends_with("equal"));
    let past = if upper { value > limit } else { value < limit };
    let standing = if past || (strict && value == limit) { Exceeding } else { Within };
    // Why: Worked out from the scope's own words, apart from the evaluator.
    let formed = limit > 0.0 && (value > 0.0 || (upper && value == 0.0));
    let ratio = formed.then(|| if upper { value / limit } else { limit / value });
    Planted { rule, standing: Some(standing), ratio }
}

fn condition(id: &'static str, holds: bool) -> Planted {
    let one = || literal(1.0, "1", "dimensionless");
    let formula = json!({"node": "compare", "operator": if holds { "equal" } else { "not_equal" }, "left": one(), "right": one()});
    let rule = Rule { formula, relation: None, limit: None, ..plain(id, 1.0, "less_than", 1.0).rule };
    Planted { rule, standing: Some(if holds { Within } else { Exceeding }), ratio: None }
}

fn withheld(id: &'static str, rule: Rule) -> Planted {
    Planted { rule: Rule { id, ..rule }, standing: None, ratio: None }
}

fn evaluated(planted: &[&Planted]) -> PackEvaluation {
    let model = model(vec![case("case", "A", "x")]);
    let rules: Vec<Rule> = planted.iter().map(|one| one.rule.clone()).collect();
    run(&pack("My invented pack", vec![at_each_place()], &rules), &model, &held(&model, &[]))
}

// Why: Counts, names and ratios are worked out here from what was planted, not by the evaluator.
fn holds(name: &str, planted: &[&Planted]) -> Summary {
    let run = evaluated(planted);
    let summary = run.summary();
    let label = |one: &&&Planted| format!("{}, Case A", one.rule.id);
    let named = |keep: &dyn Fn(&Planted) -> bool| -> Vec<String> {
        planted.iter().filter(|one| keep(one)).map(|one| label(&one)).collect()
    };
    let standing = |one: &Planted| one.standing;
    assert_eq!(run.evaluations.len(), planted.len(), "{name}");
    for (evaluation, one) in run.evaluations.iter().zip(planted) {
        let outcome = evaluation.result.as_ref().ok();
        assert_eq!(outcome.map(|outcome| outcome.standing), one.standing, "{name}: {:?}", evaluation.result);
        assert_eq!(outcome.and_then(|outcome| outcome.ratio), one.ratio, "{name}");
    }
    let without = named(&|one| one.standing.is_none());
    let exceeding = named(&|one| standing(one) == Some(Exceeding) && one.ratio.is_none());
    let within = named(&|one| standing(one) == Some(Within) && one.ratio.is_none());
    assert_eq!(summary.without_an_outcome, without, "{name}");
    assert_eq!(summary.exceeding_without_a_ratio, exceeding, "{name}");
    assert_eq!(summary.within_without_a_ratio, within, "{name}");
    assert_eq!(summary.within, planted.iter().filter(|one| standing(one) == Some(Within)).count(), "{name}");
    assert_eq!(summary.exceeding, planted.iter().filter(|one| standing(one) == Some(Exceeding)).count(), "{name}");
    let greatest = planted.iter().filter_map(|one| one.ratio).fold(None, |held: Option<f64>, ratio| {
        Some(held.map_or(ratio, |held| held.max(ratio)))
    });
    assert_eq!(summary.greatest.as_ref().map(|greatest| greatest.ratio), greatest, "{name}");
    let governs = greatest.is_some() && without.is_empty() && exceeding.is_empty();
    assert_eq!(summary.governing, governs, "{name}");

    let said = summary.statements();
    assert_eq!(said.iter().any(|line| line.to_lowercase().contains("governing")), governs, "{name}: {said:?}");
    for label in without.iter().chain(&exceeding).chain(&within) {
        assert!(said.iter().any(|line| line.contains(label.as_str())), "{name}: {label} is not named in {said:?}");
    }
    if let Some(first) = exceeding.first() {
        assert!(said[0].starts_with("Exceeding") && said[0].contains(first.as_str()), "{name}: {said:?}");
    }
    summary
}

fn in_each_position(name: &str, one: &Planted) -> Vec<Summary> {
    let others = [("half", 50.0), ("most", 90.0), ("more", 70.0)]
        .map(|(id, value)| plain(id, value, "less_than_or_equal", 100.0));
    (0..=3).map(|position| {
        let mut all: Vec<&Planted> = others.iter().collect();
        all.insert(position, one);
        holds(&format!("{name}, place {position}"), &all)
    }).collect()
}

// Why: No other arm, so a reason added to the language must be named here to compile.
fn withholds(code: FindingCode) -> Result<Value, &'static str> {
    let n = |value| literal(value, "1", "dimensionless");
    let one = || n(1.0);
    let root = |value: f64| json!({"node": "root", "degree": 2, "operand": n(value)});
    let table = |mode: Option<&str>, rows: Value, argument: f64| {
        let mut node = json!({
            "node": if mode.is_some() { "lookup" } else { "interpolate" }, "argument": n(argument),
            "table": {
                "table_id": "invented", "rows": rows,
                "argument_dimension": "dimensionless", "argument_unit_ref": "1",
                "result_dimension": "stress", "result_unit_ref": "MPa"
            }
        });
        if let Some(mode) = mode {
            node["mode"] = json!(mode);
        }
        node
    };
    let rows = || json!([{"argument": 1.0, "result": 1.0}, {"argument": 2.0, "result": 2.0}]);
    Ok(match code {
        FindingCode::UnsafeConstruct => json!({"node": "unsafe_host_access", "request": "invented"}),
        FindingCode::UnsupportedExpressionForm => json!({"node": "unsupported_form", "form_id": "invented"}),
        FindingCode::MissingVariable => read("nowhere"),
        FindingCode::InvalidReference => return Err("the codec refuses an empty name"),
        FindingCode::MissingRequiredValue => return Err("a missing value is withheld before the expression is worked out"),
        FindingCode::DuplicateBinding => return Err("the runner binds each input once"),
        FindingCode::StatusBoundaryViolation => return Err("the runner states no approval"),
        FindingCode::UnsupportedGrammarVersion => return Err("a pack declares one version for all its rules"),
        FindingCode::UnitMetadataMissing => return Err("the codec refuses a number without a unit"),
        FindingCode::NonFiniteInput => binary("multiply", n(1.0e300), n(1.0e300)),
        FindingCode::ResultTooSmall => binary("multiply", n(1.0e-300), n(1.0e-300)),
        FindingCode::OrderNotEstablished => {
            let sum = || binary("add", root(2.0), root(3.0));
            json!({"node": "compare", "operator": "equal", "left": sum(), "right": sum()})
        }
        FindingCode::ExpressionTooLarge => (0..70).fold(one(), |inner, _| json!({"node": "unary", "operator": "negate", "operand": inner})),
        FindingCode::OutsideDomain => root(-1.0),
        FindingCode::DivisionByZero => binary("divide", one(), n(0.0)),
        FindingCode::UnitMismatch => binary("add", literal(1.0, "MPa", "stress"), literal(1.0, "invented_unit", "stress")),
        FindingCode::DimensionMismatch => binary("add", literal(1.0, "MPa", "stress"), literal(1.0, "mm", "length")),
        FindingCode::TypeMismatch => json!({"node": "unary", "operator": "not", "operand": one()}),
        FindingCode::TableMalformed => table(None, json!([]), 1.0),
        FindingCode::TableOutOfRange => table(None, rows(), 3.0),
        FindingCode::TableKeyNotFound => table(Some("exact"), rows(), 1.5),
    })
}

const REASONS: [FindingCode; 21] = [
    FindingCode::UnsafeConstruct,
    FindingCode::UnsupportedExpressionForm,
    FindingCode::MissingVariable,
    FindingCode::DuplicateBinding,
    FindingCode::InvalidReference,
    FindingCode::MissingRequiredValue,
    FindingCode::NonFiniteInput,
    FindingCode::ResultTooSmall,
    FindingCode::OrderNotEstablished,
    FindingCode::ExpressionTooLarge,
    FindingCode::OutsideDomain,
    FindingCode::DivisionByZero,
    FindingCode::UnitMetadataMissing,
    FindingCode::UnitMismatch,
    FindingCode::DimensionMismatch,
    FindingCode::TypeMismatch,
    FindingCode::StatusBoundaryViolation,
    FindingCode::UnsupportedGrammarVersion,
    FindingCode::TableMalformed,
    FindingCode::TableOutOfRange,
    FindingCode::TableKeyNotFound,
];

#[test]
fn an_evaluation_without_an_outcome_is_named_and_never_counted_as_within() {
    let mut met = 0;
    for code in REASONS {
        let Ok(formula) = withholds(code) else { continue };
        let one = withheld("doubtful", Rule { formula, ..plain("", 1.0, "less_than", 1.0).rule });
        let run = evaluated(&[&one]);
        assert!(reasons(&run.evaluations[0]).iter().any(|(found, _)| *found == format!("{code:?}")), "{code:?}: {run:?}");
        in_each_position(&format!("{code:?}"), &one);
        met += 1;
    }
    assert_eq!(met, 15);
    // Why: The same rule with its value would have the greatest ratio, then the least.
    for (value, greatest) in [(95.0, 0.95), (10.0, 0.9)] {
        let given = plain("doubtful", value, "less_than_or_equal", 100.0);
        for summary in in_each_position("given", &given) {
            assert_eq!((summary.governing, summary.greatest.unwrap().ratio), (true, greatest));
        }
        let missing = withheld("doubtful", Rule { formula: read("stress"), reads: vec!["stress"], ..given.rule });
        for summary in in_each_position("missing", &missing) {
            assert_eq!((summary.governing, summary.greatest.unwrap().ratio), (false, 0.9));
        }
    }
}

#[test]
fn a_ratio_is_formed_only_where_it_means_something_and_never_decides() {
    for (name, value, relation, limit, standing) in [
        ("lower -100, -50", -50.0, "greater_than_or_equal", -100.0, Within),
        ("upper -10, -50", -50.0, "less_than_or_equal", -10.0, Within),
        ("upper 100, -500", -500.0, "less_than_or_equal", 100.0, Within),
        ("lower 10, 0", 0.0, "greater_than_or_equal", 10.0, Exceeding),
        ("upper 0, 0", 0.0, "less_than_or_equal", 0.0, Within),
        ("upper 0, 5", 5.0, "less_than_or_equal", 0.0, Exceeding),
        ("lower 10, -5", -5.0, "greater_than", 10.0, Exceeding),
    ] {
        let one = plain("signed", value, relation, limit);
        assert_eq!((one.standing, one.ratio), (Some(standing), None), "{name}");
        for summary in in_each_position(name, &one) {
            assert_eq!(summary.governing, standing == Within, "{name}");
        }
    }
    for (name, value, relation, limit, ratio) in [
        ("upper 100, 0", 0.0, "less_than", 100.0, 0.0),
        ("lower 10, 40", 40.0, "greater_than", 10.0, 0.25),
        ("lower 10, 5", 5.0, "greater_than", 10.0, 2.0),
    ] {
        let one = plain("signed", value, relation, limit);
        assert_eq!(one.ratio, Some(ratio), "{name}");
        in_each_position(name, &one);
    }
    in_each_position("a condition that holds", &condition("condition", true));
    for summary in in_each_position("a condition that exceeds", &condition("condition", false)) {
        assert_eq!((summary.greatest.unwrap().ratio, summary.governing), (0.9, false));
    }
}

#[test]
fn at_a_ratio_of_one_a_strict_rule_exceeds_and_is_the_one_shown() {
    for (strict, inclusive) in [("less_than", "less_than_or_equal"), ("greater_than", "greater_than_or_equal")] {
        let strict = plain("strict", 100.0, strict, 100.0);
        let inclusive = plain("inclusive", 100.0, inclusive, 100.0);
        assert_eq!((strict.standing, strict.ratio), (Some(Exceeding), Some(1.0)));
        assert_eq!((inclusive.standing, inclusive.ratio), (Some(Within), Some(1.0)));
        let low = plain("low", 50.0, "less_than", 100.0);
        for order in [[&strict, &inclusive, &low], [&inclusive, &strict, &low], [&inclusive, &low, &strict]] {
            let greatest = holds("at one", &order).greatest.unwrap();
            assert_eq!((greatest.evaluation.as_str(), greatest.standing), ("strict, Case A", Exceeding));
        }
    }
}

#[test]
fn a_rule_that_chose_no_case_is_named() {
    let model = model(vec![case("case", "A", "x")]);
    let rules = [stress_rule("rule", 100.0, &[On::Case("A")]), stress_rule("idle", 100.0, &[On::Category("y")])];
    let pack = pack("My invented pack", vec![at_each_place()], &rules);
    let summary = run(&pack, &model, &held(&model, &[stress("A", "pipe", 50.0)])).summary();
    assert_eq!((summary.rules_without_a_case.as_slice(), summary.governing), (["idle".to_string()].as_slice(), false));
    assert!(summary.statements().iter().any(|line| line.contains("idle")));
}

#[test]
fn outcomes_are_those_of_the_persons_pack_by_its_name_and_say_nothing_more() {
    let model = model(vec![case("case", "A", "x")]);
    let results = held(&model, &[stress("A", "pipe", 90.0)]);
    for (name, limit, standing) in [("First pack", 100.0, Within), ("Second pack", 80.0, Exceeding)] {
        let rules = [stress_rule("limit", limit, &[On::Case("A")]), stress_rule("gone", limit, &[On::Case("B")])];
        let run = run(&pack(name, vec![at_each_place()], &rules), &model, &results);
        assert_eq!(run.rule_pack, name);
        assert_eq!(outcome(&run.evaluations[0]).standing, standing);
        assert_eq!(reasons(&run.evaluations[1]), [("RULE_REQUIRED_LOAD_CASE_MISSING", "B")]);
        let summary = run.summary();
        assert!(summary.statements().iter().any(|line| line.starts_with(name)));
        let text = format!("{}{}{:?}", serde_json::to_string(&run).unwrap(), serde_json::to_string(&summary).unwrap(), summary.statements());
        let text = text.to_lowercase();
        for word in ["pass", "fail", "complian", "complies", "satisf", "accept", "checked"] {
            assert!(!text.contains(word), "{word} in {text}");
        }
        assert!(text.contains(if standing == Within { "\"within\"" } else { "\"exceeding\"" }));
    }
}

//! What several evaluations come to. No evaluation without an outcome is left out or counted.

mod common;

use common::*;
use serde_json::{json, Value};
use swbpipe_rules::expression_evaluator::FindingCode;
use swbpipe_rules::rule_check_runner::{Group, PackEvaluation, Standing, Summary};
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
    run(&pack("My invented pack", vec![of_every_pipe()], &rules), &model, &held(&model, &[]))
}

// Why: Counts, names and ratios are worked out here from what was planted, not by the evaluator.
fn holds(name: &str, planted: &[&Planted]) -> Summary {
    holds_of(name, planted, &evaluated(planted))
}

fn holds_of(name: &str, planted: &[&Planted], run: &PackEvaluation) -> Summary {
    let summary = run.summary();
    let label = |one: &&Planted| {
        let place = if one.rule.reads.contains(&"stress") { ", pipe at i" } else { "" };
        format!("{}, Case A{place}", one.rule.id)
    };
    let named = |keep: &dyn Fn(&Planted) -> bool| -> Vec<String> {
        planted.iter().filter(|one| keep(one)).map(label).collect()
    };
    let standing = |one: &Planted| one.standing;
    assert_eq!(run.evaluations.len(), planted.len(), "{name}");
    for (evaluation, one) in run.evaluations.iter().zip(planted) {
        let outcome = evaluation.result.as_ref().ok();
        assert_eq!(outcome.map(|outcome| outcome.standing), one.standing, "{name}: {:?}", evaluation.result);
        assert_eq!(outcome.and_then(|outcome| outcome.ratio.number()), one.ratio, "{name}");
    }
    let without = named(&|one| one.standing.is_none());
    let exceeding = named(&|one| standing(one) == Some(Exceeding) && one.ratio.is_none());
    let within = named(&|one| standing(one) == Some(Within) && one.ratio.is_none());
    let all = |groups: &[Group]| groups.iter().flat_map(|group| group.names().collect::<Vec<_>>()).collect::<Vec<_>>();
    assert_eq!(all(&summary.not_evaluated), without, "{name}");
    assert_eq!(summary.without_an_outcome, without.len(), "{name}");
    assert_eq!(all(&summary.exceeding_without_a_ratio), exceeding, "{name}");
    assert_eq!(all(&summary.within_without_a_ratio), within, "{name}");
    assert_eq!(summary.within, planted.iter().filter(|one| standing(one) == Some(Within)).count(), "{name}");
    assert_eq!(summary.exceeding, planted.iter().filter(|one| standing(one) == Some(Exceeding)).count(), "{name}");
    let greatest = planted.iter().filter_map(|one| one.ratio).fold(None, |held: Option<f64>, ratio| {
        Some(held.map_or(ratio, |held| held.max(ratio)))
    });
    assert_eq!(summary.greatest.as_ref().map(|greatest| greatest.ratio), greatest, "{name}");
    let tied = |one: &Planted| greatest.is_some() && one.ratio == greatest;
    let exceeds = planted.iter().any(|one| tied(one) && standing(one) == Some(Exceeding));
    let leading = named(&|one| tied(one) && (standing(one) == Some(Exceeding)) == exceeds);
    let shown = summary.greatest.as_ref().map_or(Vec::new(), |greatest| all(&greatest.evaluations));
    assert_eq!(shown, leading, "{name}");
    let governs = greatest.is_some() && without.is_empty() && exceeding.is_empty();
    assert_eq!(summary.governing, governs, "{name}");

    let said = summary.statements();
    assert_eq!(said.iter().any(|line| line.to_lowercase().contains("governing")), governs, "{name}: {said:?}");
    for label in without.iter().chain(&exceeding).chain(&within) {
        assert!(said.iter().any(|line| line.contains(label.as_str())), "{name}: {label} is not named in {said:?}");
    }
    let count = format!("My invented pack: {} within, {} exceeding", summary.within, summary.exceeding);
    assert_eq!(said.last(), Some(&count), "{name}");
    let count = format!("Without an outcome, {}: ", without.len());
    assert_eq!(said.iter().any(|line| line.starts_with(&count)), !without.is_empty(), "{name}: {said:?}");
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

// Why: A value the pack itself holds needs no result or model.
fn given() -> Value {
    let mut given = number(1.0, "1", "dimensionless");
    given["input_id"] = json!("given");
    given["source_kind"] = json!("owner_design_basis");
    given
}

// Why: Such a reason affects every rule of a pack, or none.
struct WholePack;

// Why: No other arm, so a reason added to the language must be named here to compile.
fn withholds(code: FindingCode) -> Result<Value, WholePack> {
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
        FindingCode::InvalidReference => read(""),
        FindingCode::MissingRequiredValue | FindingCode::DuplicateBinding => one(),
        FindingCode::StatusBoundaryViolation | FindingCode::UnsupportedGrammarVersion => return Err(WholePack),
        FindingCode::UnitMetadataMissing => literal(1.0, "", "stress"),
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

// Why: The expression of the doubtful rule can name other values than the rule does.
fn run_naming(planted: &[&Planted], formula_reads: Option<Value>) -> PackEvaluation {
    let model = model(vec![case("case", "A", "x")]);
    let rules: Vec<Rule> = planted.iter().map(|one| one.rule.clone()).collect();
    let mut pack = pack("My invented pack", vec![given()], &rules);
    if let Some(reads) = formula_reads {
        let position = rules.iter().position(|rule| rule.id == "doubtful").unwrap();
        pack["formula_declarations"][position]["input_refs"] = reads;
    }
    run(&pack, &model, &held(&model, &[]))
}

#[test]
fn an_evaluation_without_an_outcome_is_named_and_never_counted_as_within() {
    let others = [("half", 50.0), ("most", 90.0), ("more", 70.0)]
        .map(|(id, value)| plain(id, value, "less_than_or_equal", 100.0));
    // Why: With its value the same rule would have the greatest ratio, then the least.
    for (limit, greatest) in [(100.0, 0.95), (950.0, 0.9)] {
        let complete = plain("doubtful", 95.0, "less_than_or_equal", limit);
        for summary in in_each_position("complete", &complete) {
            assert_eq!((summary.governing, summary.greatest.unwrap().ratio), (true, greatest));
        }
        let absent = withheld("doubtful", Rule { formula: read("stress"), reads: vec!["stress"], ..complete.rule.clone() });
        for summary in in_each_position("absent", &absent) {
            assert_eq!((summary.governing, summary.greatest.unwrap().ratio), (false, 0.9));
        }
        for code in REASONS {
            let Ok(formula) = withholds(code) else { continue };
            let extra = match code {
                FindingCode::MissingRequiredValue => Some(json!([{"ref_id": "given", "ref_type": "required_input"}, {"ref_id": "spare", "ref_type": "required_input"}])),
                FindingCode::DuplicateBinding => Some(json!([{"ref_id": "given", "ref_type": "required_input"}, {"ref_id": "given", "ref_type": "required_input"}])),
                _ => None,
            };
            let reads = extra.iter().map(|_| "given").collect();
            let one = withheld("doubtful", Rule { formula, reads, ..complete.rule.clone() });
            for position in 0..=3 {
                let mut all: Vec<&Planted> = others.iter().collect();
                all.insert(position, &one);
                let run = run_naming(&all, extra.clone());
                let found = reasons(&run.evaluations[position]);
                assert!(found.iter().any(|(found, _)| *found == format!("{code:?}")), "{code:?}: {found:?}");
                holds_of(&format!("{code:?}, limit {limit}, place {position}"), &all, &run);
            }
        }
    }
}

#[test]
fn a_reason_that_affects_the_whole_pack_names_every_evaluation() {
    let rules = [plain("one", 50.0, "less_than", 100.0), plain("two", 90.0, "less_than", 100.0)].map(|one| one.rule);
    let model = model(vec![case("case", "A", "x")]);
    let mut pack = pack("My invented pack", Vec::new(), &rules);
    pack["grammar_version"] = json!("9.0.0");
    let run = run(&pack, &model, &held(&model, &[]));
    for evaluation in &run.evaluations {
        assert_eq!(reasons(evaluation)[0].0, "UnsupportedGrammarVersion");
    }
    let summary = run.summary();
    assert_eq!((summary.within, summary.exceeding, summary.without_an_outcome), (0, 0, 2));
    assert_eq!((summary.greatest.is_none(), summary.governing), (true, false));
    assert_eq!(summary.statements()[0], "Without an outcome, 2: one, Case A (UnsupportedGrammarVersion); two, Case A (UnsupportedGrammarVersion)");
}

// Why: IF-12 hands the language no statement of approval, so no pack can bring this about.
#[test]
fn a_statement_of_approval_withholds_the_value_in_the_language_itself() {
    use swbpipe_rules::expression_evaluator::{evaluate, AnalysisStatus, EvaluationInput, Expression, Quantity, GRAMMAR_VERSION};
    let input = |statuses| EvaluationInput {
        expression: Expression::Literal(Quantity::new(1.0, swbpipe_rules::expression_evaluator::Dimension::Stress, "MPa").unwrap()),
        bindings: Vec::new(),
        required_variable_ids: Vec::new(),
        statuses,
        declared_grammar_version: GRAMMAR_VERSION.to_string(),
    };
    assert!(evaluate(&input(Vec::new())).value.is_some());
    let refused = evaluate(&input(vec![AnalysisStatus::HumanApprovedForProject]));
    assert!(refused.value.is_none());
    assert_eq!(refused.findings[0].code, FindingCode::StatusBoundaryViolation);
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
            let shown = greatest.evaluations.iter().flat_map(|group| group.names().collect::<Vec<_>>()).collect::<Vec<_>>();
            assert_eq!((shown, greatest.standing), (vec!["strict, Case A".to_string()], Exceeding));
        }
    }
}

#[test]
fn a_rule_that_chose_no_case_is_named() {
    let model = model(vec![case("case", "A", "x")]);
    let rules = [stress_rule("rule", 100.0, &[On::Case("A")]), stress_rule("idle", 100.0, &[On::Category("y")])];
    let pack = pack("My invented pack", vec![of_every_pipe()], &rules);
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
        let run = run(&pack(name, vec![of_every_pipe()], &rules), &model, &results);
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

#[test]
fn a_pipe_without_a_result_is_named_wherever_it_stands_and_a_long_list_is_counted() {
    let ids: Vec<&'static str> = (0..1_000).map(|index| &*format!("P{index}").leak()).collect();
    let mut records: Vec<_> = ids.iter().map(|id| record("pipe", id, &[])).collect();
    records.push(case("case", "A", "x"));
    let model = model(records);
    let pack = pack("My invented pack", vec![of_every_pipe()], &[stress_rule("rule", 100.0, &[On::Case("A")])]);
    let all: Vec<&'static str> = ids.iter().copied().chain(["pipe"]).collect();
    let value = |id: &str| if id == "P7" { 90.0 } else { 50.0 };
    let summary = |found: Vec<Found>| run(&pack, &model, &held(&model, &found)).summary();
    let whole = summary(all.iter().map(|id| stress("A", id, value(id))).collect());
    assert_eq!((whole.governing, whole.within, whole.greatest.as_ref().unwrap().ratio), (true, 1_001, 0.9));

    // Why: P7 has the greatest ratio. The others are the first, one between and the last.
    for gone in ["P0", "P7", "P500", "pipe"] {
        let removed = all.iter().filter(|id| **id != gone).map(|id| stress("A", id, value(id))).collect();
        let emptied = all.iter().map(|id| Found { value: (*id != gone).then(|| value(id)), ..stress("A", id, 0.0) }).collect();
        for found in [removed, emptied] {
            let summary = summary(found);
            assert_eq!((summary.governing, summary.within, summary.without_an_outcome), (false, 1_000, 1), "{gone}");
            assert_eq!(summary.greatest.as_ref().unwrap().ratio, if gone == "P7" { 0.5 } else { 0.9 });
            assert_eq!(summary.not_evaluated[0].names().collect::<Vec<_>>(), [format!("rule, Case A, {gone} at i")]);
            let line = format!("Without an outcome, 1: rule, Case A, at 1 of 1001 places: {gone} at i (RULE_SOLVER_RESULT_ROW_MISSING)");
            assert!(summary.statements().contains(&line), "{:?}", summary.statements());
        }
    }

    let few = summary(ids[..4].iter().map(|id| stress("A", id, 50.0)).collect());
    assert_eq!((few.not_evaluated.len(), few.not_evaluated[0].names().count()), (1, 997));
    let line = "Without an outcome, 997: rule, Case A, at 997 of 1001 places: P4 at i, P5 at i, P6 at i, 994 more (RULE_SOLVER_RESULT_ROW_MISSING)";
    assert!(few.statements().contains(&line.to_string()), "{:?}", few.statements());
}

#[test]
fn the_worst_come_first_and_every_evaluation_once() {
    let missing = withheld("missing", Rule { formula: read("nowhere"), ..plain("missing", 1.0, "less_than", 1.0).rule });
    let planted = [
        plain("half", 50.0, "less_than", 100.0),
        missing,
        plain("negative", -5.0, "less_than", 100.0),
        plain("double", 200.0, "less_than", 100.0),
        condition("fails", false),
        plain("most", 90.0, "less_than", 100.0),
        plain("triple", 300.0, "less_than", 100.0),
    ];
    let run = evaluated(&planted.iter().collect::<Vec<_>>());
    let order: Vec<&str> = run.worst_first().into_iter().map(|at| run.evaluations[at].rule_id.as_str()).collect();
    assert_eq!(order, ["fails", "triple", "double", "most", "half", "negative", "missing"]);
}

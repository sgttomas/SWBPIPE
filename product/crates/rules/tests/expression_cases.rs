//! Invented expressions, each against the value and unit its own arithmetic gives.
//!
//! The arithmetic stands beside each case. It is done by hand, or with exact
//! fractions where a US customary unit is involved, and never by the evaluator.

use std::collections::BTreeSet;

use swbpipe_rules::expression_evaluator::{
    check_expression_types, evaluate, AggregateFunction, BinaryOperator, BindingSource,
    ComparisonOperator, Dimension, EvaluationInput, EvaluationResult, EvaluationValue, Expression,
    FindingCode, LogicalOperator, LookupMode, Quantity, TableRow, TypeEnv, UnaryOperator,
    VariableBinding, DEEPEST_PART, GRAMMAR_VERSION, MOST_PARTS,
};
use swbpipe_rules::rule_pack_document::{decode_expression, encode_expression};
use ComparisonOperator::{Equal, GreaterThan, GreaterThanOrEqual, LessThan, LessThanOrEqual, NotEqual};
use Dimension::{
    Area, Dimensionless, Force, Length, Moment, SectionModulus, Stress, Temperature,
    TemperatureInterval, Volume,
};

fn q(value: f64, unit: &str, dimension: Dimension) -> Expression {
    Expression::Literal(Quantity::new(value, dimension, unit).unwrap())
}

fn n(value: f64) -> Expression {
    q(value, "1", Dimensionless)
}

fn var(id: &str) -> Expression {
    Expression::VariableRef(id.to_string())
}

fn binary(operator: BinaryOperator, left: Expression, right: Expression) -> Expression {
    Expression::Binary { operator, left: Box::new(left), right: Box::new(right) }
}

fn add(left: Expression, right: Expression) -> Expression {
    binary(BinaryOperator::Add, left, right)
}

fn sub(left: Expression, right: Expression) -> Expression {
    binary(BinaryOperator::Subtract, left, right)
}

fn mul(left: Expression, right: Expression) -> Expression {
    binary(BinaryOperator::Multiply, left, right)
}

fn div(left: Expression, right: Expression) -> Expression {
    binary(BinaryOperator::Divide, left, right)
}

fn pow(base: Expression, exponent: Expression) -> Expression {
    Expression::Power { base: Box::new(base), exponent: Box::new(exponent) }
}

fn root(degree: u32, operand: Expression) -> Expression {
    Expression::Root { degree, operand: Box::new(operand) }
}

fn unary(operator: UnaryOperator, operand: Expression) -> Expression {
    Expression::Unary { operator, operand: Box::new(operand) }
}

fn compare(operator: ComparisonOperator, left: Expression, right: Expression) -> Expression {
    Expression::Compare { operator, left: Box::new(left), right: Box::new(right) }
}

fn logical(operator: LogicalOperator, left: Expression, right: Expression) -> Expression {
    Expression::Logical { operator, left: Box::new(left), right: Box::new(right) }
}

fn when(condition: Expression, then_branch: Expression, else_branch: Expression) -> Expression {
    Expression::Select {
        condition: Box::new(condition),
        then_branch: Box::new(then_branch),
        else_branch: Box::new(else_branch),
    }
}

fn least(operands: Vec<Expression>) -> Expression {
    Expression::Aggregate { function: AggregateFunction::Min, operands }
}

fn greatest(operands: Vec<Expression>) -> Expression {
    Expression::Aggregate { function: AggregateFunction::Max, operands }
}

fn table(node: &str, mode: Option<&str>, argument: Expression) -> Expression {
    let mut node = serde_json::json!({
        "node": node,
        "table": {
            "table_id": "invented_limits",
            "argument_dimension": "temperature", "argument_unit_ref": "degC",
            "result_dimension": "stress", "result_unit_ref": "MPa",
            "rows": [
                {"argument": 20.0, "result": 140.0},
                {"argument": 50.0, "result": 125.0},
                {"argument": 150.0, "result": 100.0}
            ]
        },
        "argument": encode_expression(&argument)
    });
    if let Some(mode) = mode {
        node["mode"] = mode.into();
    }
    decode_expression(&node).unwrap()
}

fn interpolate(argument: Expression) -> Expression {
    table("interpolate", None, argument)
}

fn step(argument: Expression) -> Expression {
    table("lookup", Some("step"), argument)
}

fn exact(argument: Expression) -> Expression {
    table("lookup", Some("exact"), argument)
}

fn input(expression: &Expression, bindings: Vec<VariableBinding>) -> EvaluationInput {
    EvaluationInput {
        expression: expression.clone(),
        bindings,
        required_variable_ids: Vec::new(),
        statuses: Vec::new(),
        declared_grammar_version: GRAMMAR_VERSION.to_string(),
    }
}

fn run_with(expression: &Expression, bindings: Vec<VariableBinding>) -> EvaluationResult {
    let result = evaluate(&input(expression, bindings));
    assert_eq!(result.value.is_some(), result.findings.is_empty(), "{result:?}");
    if result.findings.iter().any(|finding| finding.code == FindingCode::ExpressionTooLarge) {
        return result;
    }
    assert_eq!(decode_expression(&encode_expression(expression)).unwrap(), *expression);
    result
}

fn run(expression: &Expression) -> EvaluationResult {
    run_with(expression, Vec::new())
}

fn number_and_unit(expression: &Expression) -> (f64, String) {
    match run(expression) {
        EvaluationResult { value: Some(EvaluationValue::Quantity(measure)), .. } => {
            (measure.value(), measure.unit().to_string())
        }
        other => panic!("{other:?}"),
    }
}

fn truth(expression: &Expression) -> bool {
    match run(expression) {
        EvaluationResult { value: Some(EvaluationValue::Boolean(value)), .. } => value,
        other => panic!("{other:?}"),
    }
}

// Why: No other arm, so a function added to the language must be named here to compile.
fn functions(expression: &Expression, used: &mut BTreeSet<&'static str>) {
    let mut each = |parts: &[&Expression]| parts.iter().for_each(|part| functions(part, used));
    let name = match expression {
        Expression::Literal(_) => "quantity",
        Expression::VariableRef(_) => "value read",
        Expression::Unary { operator, operand } => {
            each(&[operand]);
            match operator {
                UnaryOperator::Negate => "negation",
                UnaryOperator::Abs => "size",
                UnaryOperator::Not => "not",
            }
        }
        Expression::Binary { operator, left, right } => {
            each(&[left, right]);
            match operator {
                BinaryOperator::Add => "addition",
                BinaryOperator::Subtract => "subtraction",
                BinaryOperator::Multiply => "multiplication",
                BinaryOperator::Divide => "division",
            }
        }
        Expression::Power { base, exponent } => {
            each(&[base, exponent]);
            "power"
        }
        Expression::Root { operand, .. } => {
            each(&[operand]);
            "root"
        }
        Expression::Compare { operator, left, right } => {
            each(&[left, right]);
            match operator {
                LessThan => "less than",
                LessThanOrEqual => "less than or equal",
                GreaterThan => "greater than",
                GreaterThanOrEqual => "greater than or equal",
                Equal => "equal",
                NotEqual => "not equal",
            }
        }
        Expression::Logical { operator, left, right } => {
            each(&[left, right]);
            match operator {
                LogicalOperator::And => "and",
                LogicalOperator::Or => "or",
            }
        }
        Expression::Select { condition, then_branch, else_branch } => {
            each(&[condition, then_branch, else_branch]);
            "condition"
        }
        Expression::Aggregate { function, operands } => {
            each(&operands.iter().collect::<Vec<_>>());
            match function {
                AggregateFunction::Min => "minimum",
                AggregateFunction::Max => "maximum",
            }
        }
        Expression::Interpolate { argument, .. } => {
            each(&[argument]);
            "interpolation"
        }
        Expression::Lookup { mode, argument, .. } => {
            each(&[argument]);
            match mode {
                LookupMode::Exact => "exact table lookup",
                LookupMode::Step => "step table lookup",
            }
        }
        Expression::UnsupportedForm { .. } | Expression::UnsafeHostAccess { .. } => "refusal",
    };
    used.insert(name);
}

const FUNCTIONS: [&str; 25] = [
    "quantity", "value read", "negation", "size", "not", "addition", "subtraction",
    "multiplication", "division", "power", "root", "less than", "less than or equal",
    "greater than", "greater than or equal", "equal", "not equal", "and", "or", "condition",
    "minimum", "maximum", "interpolation", "exact table lookup", "step table lookup",
];

struct Case {
    name: &'static str,
    expression: Expression,
    gives: (f64, &'static str),
}

fn case(name: &'static str, expression: Expression, value: f64, unit: &'static str) -> Case {
    Case { name, expression, gives: (value, unit) }
}

fn mpa(value: f64) -> Expression {
    q(value, "MPa", Stress)
}

fn length(value: f64, unit: &str) -> Expression {
    q(value, unit, Length)
}

fn celsius(value: f64) -> Expression {
    q(value, "degC", Temperature)
}

fn cases() -> Vec<Case> {
    let smaller = |a: f64, b: f64| compare(LessThan, q(a, "mm", Length), q(b, "mm", Length));
    let combined = root(2, add(pow(mpa(30.0), n(2.0)), mul(n(4.0), pow(mpa(20.0), n(2.0)))));
    vec![
        case("90 + 14.5", add(mpa(90.0), mpa(14.5)), 104.5, "MPa"),
        case("3 - 0.5", sub(q(3.0, "m", Length), q(500.0, "mm", Length)), 2.5, "m"),
        case("250 x 4", mul(q(250.0, "N", Force), q(4.0, "m", Length)), 1000.0, "N*m"),
        case("12 / 0.375", div(q(12.0, "kN", Force), q(0.375, "mm^2", Area)), 32.0, "kN/mm^2"),
        case("1 / (1/4)", div(mpa(1.0), mpa(4.0)), 0.25, "ratio"),
        case("lbf in / in^3", div(q(600.0, "lbf*in", Moment), q(4.0, "in^3", SectionModulus)), 150.0, "lbf/in^2"),
        case("2 x 2 x 2", pow(q(2.0, "in", Length), n(3.0)), 8.0, "in^3"),
        case("4 x 2", pow(n(4.0), n(1.5)), 8.0, "ratio"),
        // Why: The next four are the fraction 77/200, a longer decimal, and two far from 1, to 60 digits.
        case("1.25^0.385", pow(n(1.25), n(0.385)), 1.089_708_541_380_239_6, "ratio"),
        case("900.5^2.333", pow(n(900.5), n(2.333)), 7_812_868.454_175_45, "ratio"),
        case("(1 + 2e-16)^(1e15)", pow(n(1.000_000_000_000_000_2), n(1.0e15)), 1.221_402_758_160_169_9, "ratio"),
        case("7^-0.123456789", pow(n(7.0), n(-0.123_456_789)), 0.786_442_381_389_512_7, "ratio"),
        case("1 / (0.5 x 0.5)", pow(q(0.5, "m", Length), unary(UnaryOperator::Negate, n(2.0))), 4.0, "1/m^2"),
        case("square root of 4", pow(mpa(4.0), n(0.5)), 2.0, "MPa^(1/2)"),
        case("-2 x -2 x -2", pow(mpa(-2.0), n(3.0)), -8.0, "MPa^3"),
        case("square root of 900 + 4 x 400", combined, 50.0, "MPa"),
        case("3 x 3 x 3 = 27", root(3, q(27.0, "m^3", Volume)), 3.0, "m"),
        case("odd root of a negative", root(3, q(-8.0, "in^3", Volume)), -2.0, "in"),
        case("2^5 = 32", root(5, n(32.0)), 2.0, "ratio"),
        case("square root of 9 lengths", root(2, q(9.0, "m", Length)), 3.0, "m^(1/2)"),
        case(
            "two square roots of a length give the length: 3 x 2",
            mul(root(2, q(9.0, "m", Length)), root(2, q(4.0, "m", Length))),
            6.0,
            "m",
        ),
        case("condition holds", when(smaller(5.0, 10.0), mpa(1.5), mpa(2.5)), 1.5, "MPa"),
        case("condition does not hold", when(smaller(15.0, 10.0), mpa(1.5), mpa(2.5)), 2.5, "MPa"),
        case("least first", least(vec![mpa(3.0), mpa(8.0), mpa(5.0)]), 3.0, "MPa"),
        case("least last", least(vec![mpa(8.0), mpa(5.0), mpa(3.0)]), 3.0, "MPa"),
        case("greatest first", greatest(vec![mpa(8.0), mpa(5.0), mpa(3.0)]), 8.0, "MPa"),
        case("greatest last", greatest(vec![mpa(3.0), mpa(5.0), mpa(8.0)]), 8.0, "MPa"),
        case("125 - 25 x 30/100", interpolate(celsius(80.0)), 117.5, "MPa"),
        case("140 - 15 x 15/30", interpolate(celsius(35.0)), 132.5, "MPa"),
        case("at a table point", interpolate(celsius(50.0)), 125.0, "MPa"),
        case("the point below 80", step(celsius(80.0)), 125.0, "MPa"),
        case("step at a point", step(celsius(150.0)), 100.0, "MPa"),
        case("exact at a point", exact(celsius(20.0)), 140.0, "MPa"),
        case("- 7", unary(UnaryOperator::Negate, mpa(7.0)), -7.0, "MPa"),
        case("size of -7", unary(UnaryOperator::Abs, mpa(-7.0)), 7.0, "MPa"),
        case("150 - 20 is a difference", sub(celsius(150.0), celsius(20.0)), 130.0, "degC"),
        case(
            "20 degC and 90 degF of difference is 20 + 50",
            add(celsius(20.0), q(90.0, "degF", TemperatureInterval)),
            70.0,
            "degC",
        ),
    ]
}

#[test]
fn every_function_gives_the_value_and_unit_of_its_arithmetic() {
    let mut used = BTreeSet::new();
    for case in cases() {
        functions(&case.expression, &mut used);
        let (value, unit) = number_and_unit(&case.expression);
        assert_eq!((value, unit.as_str()), case.gives, "{}", case.name);
    }

    let relations = [
        (LessThan, [true, false, false]),
        (LessThanOrEqual, [true, true, false]),
        (GreaterThan, [false, false, true]),
        (GreaterThanOrEqual, [false, true, true]),
        (Equal, [false, true, false]),
        (NotEqual, [true, false, true]),
    ];
    for (relation, holds) in relations {
        for (value, holds) in [99.5, 100.0, 100.5].into_iter().zip(holds) {
            let expression = compare(relation, mpa(value), mpa(100.0));
            functions(&expression, &mut used);
            assert_eq!(truth(&expression), holds, "{value} {relation:?} 100");
        }
    }

    let [yes, no] = [true, false].map(|yes| compare(LessThan, n(1.0), n(if yes { 2.0 } else { 0.0 })));
    for (a, b, both, either) in [
        (&yes, &yes, true, true),
        (&yes, &no, false, true),
        (&no, &yes, false, true),
        (&no, &no, false, false),
    ] {
        for (operator, holds) in [(LogicalOperator::And, both), (LogicalOperator::Or, either)] {
            let expression = logical(operator, a.clone(), b.clone());
            functions(&expression, &mut used);
            assert_eq!(truth(&expression), holds, "{expression:?}");
        }
        let expression = unary(UnaryOperator::Not, a.clone());
        functions(&expression, &mut used);
        assert_eq!(truth(&expression), !truth(a));
    }

    let read = add(var("result"), mpa(1.0));
    functions(&read, &mut used);
    let bound = |value| {
        VariableBinding::new(
            "result",
            BindingSource::SolverResultField,
            Quantity::new(value, Stress, "MPa").unwrap(),
        )
    };
    let Some(EvaluationValue::Quantity(sum)) = run_with(&read, vec![bound(41.0)]).value else {
        panic!("a value read gives a sum");
    };
    assert_eq!(sum.value(), 42.0);

    for name in FUNCTIONS {
        assert!(used.contains(name), "no case for {name}");
    }
}

// Why: From 1 in = 25.4 mm, 1 lbf = 4.4482216152605 N and degF = degC x 9/5 + 32.
#[test]
fn units_of_either_system_give_the_same_quantity() {
    let inch_limit = |value: f64, exact: Expression| compare(LessThanOrEqual, exact, q(value, "mm", Length));
    let sums = [length(152.4, "mm"), length(6.0, "in")].map(|other| add(length(0.3, "mm"), other));
    for sum in sums {
        assert!(truth(&inch_limit(152.7, sum.clone())));
        assert!(!truth(&inch_limit(152.6999, sum)));
    }
    for side in [length(76.2, "mm"), length(3.0, "in")] {
        let cube = pow(side, n(3.0));
        assert!(truth(&compare(LessThanOrEqual, cube.clone(), q(442_450.728, "mm^3", Volume))));
        assert!(truth(&compare(Equal, root(3, cube), q(3.0, "in", Length))));
    }

    let ksi = |value| q(value, "ksi", Stress);
    let inch = |value| q(value, "in", Length);
    let mm = |value| q(value, "mm", Length);
    let hypotenuse = |a: Expression, b: Expression| root(2, add(pow(a, n(2.0)), pow(b, n(2.0))));
    // Why: 1 ksi = 4448.2216152605 / 645.16 MPa = 6.894757293168361336722...
    let three = 3.0 * 6.894_757_293_168_361;
    let pairs = [
        ("12.7 + 12.7", add(mm(12.7), mm(12.7)), add(mm(12.7), inch(0.5)), mm(1.0), 25.4),
        ("50.8^3", pow(mm(50.8), n(3.0)), pow(inch(2.0), n(3.0)), q(1.0, "mm^3", SectionModulus), 131_096.512),
        ("5 ksi", hypotenuse(ksi(3.0), mpa(4.0 * 6.894_757_293_168_361)), hypotenuse(ksi(3.0), ksi(4.0)), mpa(1.0), 34.473_786_465_841_807),
        ("square root of 645.16", root(2, q(645.16, "mm^2", Area)), root(2, q(1.0, "in^2", Area)), mm(1.0), 25.4),
        ("greatest", greatest(vec![mpa(three), mpa(20.0)]), greatest(vec![ksi(3.0), mpa(20.0)]), mpa(1.0), 20.684_271_879_505_084),
        ("least", least(vec![mm(304.8), mm(300.0)]), least(vec![q(1.0, "ft", Length), mm(300.0)]), mm(1.0), 300.0),
        ("interpolated", interpolate(celsius(80.0)), interpolate(q(176.0, "degF", Temperature)), mpa(1.0), 117.5),
        ("stepped", step(celsius(80.0)), step(q(176.0, "degF", Temperature)), mpa(1.0), 125.0),
        ("looked up", exact(celsius(50.0)), exact(q(122.0, "degF", Temperature)), mpa(1.0), 125.0),
        ("at the end", interpolate(celsius(150.0)), interpolate(q(302.0, "degF", Temperature)), mpa(1.0), 100.0),
    ];
    for (name, si, us, unit, value) in pairs {
        for expression in [si, us] {
            let (number, one) = number_and_unit(&div(expression.clone(), unit.clone()));
            assert_eq!(number, value, "{name}");
            assert_eq!(one, "ratio", "{name}");
            // Why: Holding the result itself to a limit fails on a wrong unit that cancels above.
            for (limit, holds) in [(value * 1.001, true), (value * 0.999, false)] {
                let limit = mul(n(limit), unit.clone());
                assert_eq!(truth(&compare(LessThanOrEqual, expression.clone(), limit)), holds, "{name}");
            }
        }
    }
}

fn refused(expression: &Expression, bindings: Vec<VariableBinding>, code: FindingCode, path: &str) {
    let result = run_with(expression, bindings);
    assert_eq!(result.value, None);
    let found: Vec<_> = result.findings.iter().map(|f| (f.code, f.path.as_str())).collect();
    assert_eq!(found, [(code, path)], "{result:?}");
    assert!(!result.findings[0].message.is_empty() && !result.findings[0].subject_id.is_empty());
}

#[test]
fn an_expression_without_a_value_says_why_and_where() {
    use FindingCode::{
        DimensionMismatch, DivisionByZero, MissingRequiredValue, MissingVariable, NonFiniteInput,
        OrderNotEstablished, OutsideDomain, ResultTooSmall, TableKeyNotFound, TableOutOfRange, TypeMismatch,
        UnitMismatch, UnsupportedExpressionForm,
    };
    let metre = || q(1.0, "m", Length);
    let tiny = f64::MIN_POSITIVE;
    let rows = [
        ("a length added to a stress", add(metre(), mpa(1.0)), DimensionMismatch, "expression"),
        ("in a deeper place", mul(n(2.0), greatest(vec![mpa(1.0), add(metre(), mpa(1.0))])), DimensionMismatch, "expression.right.operands[1]"),
        ("a length compared with a stress", compare(LessThan, metre(), mpa(1.0)), DimensionMismatch, "expression"),
        ("a length unit on a stress", q(1.0, "mm", Stress), DimensionMismatch, "expression"),
        ("a unit no catalogue holds", add(q(1.0, "Mpa", Stress), mpa(1.0)), UnitMismatch, "expression"),
        ("units that cannot cancel", div(q(1.0, "Mpa", Stress), mpa(1.0)), UnitMismatch, "expression"),
        ("a zero divisor", div(mpa(1.0), sub(metre(), q(1000.0, "mm", Length))), DivisionByZero, "expression"),
        ("zero over zero", div(n(0.0), n(0.0)), DivisionByZero, "expression"),
        ("zero to a negative power", pow(n(0.0), n(-1.0)), DivisionByZero, "expression"),
        ("zero to the power zero", pow(n(0.0), n(0.0)), OutsideDomain, "expression"),
        ("a negative to a fraction", pow(n(-8.0), n(1.5)), OutsideDomain, "expression"),
        ("the square root of a negative", add(n(1.0), root(2, n(-1.0))), OutsideDomain, "expression.right"),
        ("an even root of a negative", root(4, mpa(-1.0)), OutsideDomain, "expression"),
        ("a root of degree 65", root(65, n(2.0)), UnsupportedExpressionForm, "expression"),
        ("an exponent with a unit", pow(n(2.0), metre()), DimensionMismatch, "expression"),
        ("an exponent that is computed", pow(mpa(2.0), add(n(1.0), n(1.0))), UnsupportedExpressionForm, "expression"),
        ("an exponent that is no small fraction", pow(mpa(2.0), n(0.3333)), UnsupportedExpressionForm, "expression"),
        ("a unit's power beyond 64", pow(mpa(2.0), n(65.0)), UnsupportedExpressionForm, "expression"),
        ("twice a temperature", mul(n(2.0), celsius(20.0)), UnsupportedExpressionForm, "expression"),
        ("two temperatures added", add(celsius(20.0), celsius(20.0)), UnsupportedExpressionForm, "expression"),
        ("a temperature against a difference", compare(LessThan, celsius(20.0), q(1.0, "degC", TemperatureInterval)), DimensionMismatch, "expression"),
        ("below the table", interpolate(celsius(19.5)), TableOutOfRange, "expression"),
        ("above the table", step(celsius(150.5)), TableOutOfRange, "expression"),
        ("above the table in degF", interpolate(q(302.5, "degF", Temperature)), TableOutOfRange, "expression"),
        ("between exact keys", exact(celsius(80.0)), TableKeyNotFound, "expression"),
        ("no condition", when(n(1.0), n(1.0), n(1.0)), TypeMismatch, "expression"),
        ("beyond the largest number", mul(n(f64::MAX), n(2.0)), NonFiniteInput, "expression"),
        ("beyond it by a power", pow(n(1.0e200), n(2.0)), NonFiniteInput, "expression"),
        ("beyond it by a conversion", add(q(1.0, "Pa", Stress), q(1.0e300, "GPa", Stress)), NonFiniteInput, "expression"),
        ("below the smallest", mul(n(tiny), n(0.5)), ResultTooSmall, "expression"),
        ("below it by a power", pow(n(1.0e-200), n(2.0)), ResultTooSmall, "expression"),
        ("below it by a quotient", div(n(5.0e-324), n(f64::MAX)), ResultTooSmall, "expression"),
        ("below it by a difference", sub(q(5.0e-324, "m", Length), q(0.0, "mm", Length)), ResultTooSmall, "expression"),
        ("a sum of roots less itself", sub(add(root(2, n(2.0)), n(1.0)), add(root(2, n(2.0)), n(1.0))), OrderNotEstablished, "expression"),
        ("a value never supplied", add(mpa(1.0), var("absent")), MissingVariable, "expression.right"),
    ];
    for (name, expression, code, path) in rows {
        println!("{name}");
        refused(&expression, Vec::new(), code, path);
    }
    for degree in [serde_json::json!(1), serde_json::json!(2.5), serde_json::json!(-2)] {
        let node = serde_json::json!({
            "node": "root", "degree": degree, "operand": encode_expression(&n(1.0))
        });
        assert!(decode_expression(&node).unwrap_err().message.contains("degree"));
    }
    let absent = VariableBinding::missing("absent", BindingSource::UserSuppliedValue);
    refused(&add(mpa(1.0), var("absent")), vec![absent], MissingRequiredValue, "expression.right");
}

fn too_large(expression: &Expression) -> String {
    let result = run_with(expression, Vec::new());
    let [finding] = result.findings.as_slice() else { panic!("{result:?}") };
    assert_eq!(finding.code, FindingCode::ExpressionTooLarge, "{result:?}");
    assert!(finding.path.starts_with("expression"));
    finding.message.clone()
}

fn balanced(join: fn(Expression, Expression) -> Expression, mut parts: Vec<Expression>) -> Expression {
    while parts.len() > 1 {
        let mut rest = parts.into_iter();
        parts = Vec::new();
        while let Some(first) = rest.next() {
            parts.push(match rest.next() {
                Some(second) => join(first, second),
                None => first,
            });
        }
    }
    parts.remove(0)
}

fn numbers(count: u32) -> Vec<Expression> {
    (0..count).map(|i| n(1.0 + f64::from(i) * 1.234_567_890_1e-7)).collect()
}

fn nested(count: usize, start: Expression, around: fn(Expression) -> Expression) -> Expression {
    (0..count).fold(start, |inner, _| around(inner))
}

fn rows(count: u32) -> Expression {
    let mut table = interpolate(q(5.0, "degC", Temperature));
    if let Expression::Interpolate { table, .. } = &mut table {
        let row = |i| TableRow { argument: f64::from(i), result: 1.0 };
        table.rows = (0..count).map(row).collect();
    }
    table
}

#[test]
fn an_expression_beyond_the_limits_is_refused_before_or_while_it_is_worked_out() {
    // Why: 4,999 joins of 5,000 numbers are 9,999 parts, and one row of a table counts as one.
    assert_eq!(number_and_unit(&balanced(add, vec![n(0.5); 5_000])).0, 2_500.0);
    assert!(too_large(&balanced(add, vec![n(0.5); 5_001])).contains("10000 parts"));
    assert_eq!(number_and_unit(&rows(MOST_PARTS as u32 - 2)).0, 1.0);
    assert!(too_large(&rows(MOST_PARTS as u32 - 1)).contains("10000 parts"));
    let negated = |part| unary(UnaryOperator::Negate, part);
    assert_eq!(number_and_unit(&nested(DEEPEST_PART - 1, n(1.0), negated)).0, -1.0);
    assert!(too_large(&nested(DEEPEST_PART, n(1.0), negated)).contains("64 deep"));
    assert!(too_large(&nested(1_000, n(1.0), negated)).contains("64 deep"));

    for (name, costly) in [
        ("a long product", balanced(mul, numbers(5_000))),
        ("a long sum of quotients", balanced(add, numbers(2_500).into_iter().map(|x| div(n(1.0), x)).collect())),
        ("many roots", balanced(add, numbers(3_000).into_iter().map(|x| root(64, x)).collect())),
        ("many long powers", balanced(mul, numbers(2_000).into_iter().map(|x| pow(x, n(1.000_000_012_3))).collect())),
    ] {
        println!("{name}");
        assert!(too_large(&costly).contains("steps"));
    }
    // Why: 2 to the 62nd is about 4.6e18, so this is e to the -461.17, worked out apart in 80 digits.
    let squared = |start| nested(62, n(start), |part| pow(part, n(2.0)));
    assert_eq!(number_and_unit(&squared(0.999_999_999_999_999_9)).0, 5.2121990490476245e-201);
    assert_eq!(run(&squared(1.234_567_890_123_456_7)).findings[0].code, FindingCode::NonFiniteInput);
    // Why: 1,517 is 37 x 41. As one long root it took more steps than an evaluation may.
    assert_eq!(number_and_unit(&root(41, root(37, n(2.0)))).0, 1.0004570241008446);
    // Why: The two last are one number that two sums of roots cannot show, so there is no greatest.
    let last = || add(n(20_000.0), root(2, n(2.0)));
    let search = |count| (1..count).map(|i| n(f64::from(i))).chain([last(), last()]).collect::<Vec<_>>();
    refused(&greatest(search(2_000)), Vec::new(), FindingCode::OrderNotEstablished, "expression");
    let mut most = vec![n(1.0e-300); 9_980];
    most.extend([last(), last()]);
    refused(&greatest(most), Vec::new(), FindingCode::OrderNotEstablished, "expression");
    // Why: 42 long comparisons leave enough steps to order the root, but not to round it as well.
    let long = || root(61, root(59, pow(n(1.234_567_890_123_456_7), n(300.0))));
    let guard = || compare(LessThan, long(), add(root(2, n(2.0)), root(2, n(3.0))));
    let guards = balanced(|a, b| logical(LogicalOperator::And, a, b), (0..42).map(|_| guard()).collect());
    let costly = when(guards, long(), n(1.0));
    assert!(truth(&compare(GreaterThan, costly.clone(), n(0.0))));
    assert!(too_large(&costly).contains("steps"));
    for large in [1_000.0, 2_147_483_648.0, 1.0e300] {
        refused(&pow(n(900.5), n(large)), Vec::new(), FindingCode::NonFiniteInput, "expression");
        refused(&pow(n(900.5), n(-large)), Vec::new(), FindingCode::ResultTooSmall, "expression");
        assert_eq!(number_and_unit(&pow(n(1.0), n(large))).0, 1.0);
    }
    let check = check_expression_types(&nested(1_000, n(1.0), negated), &TypeEnv::new());
    assert_eq!(check.findings[0].code, FindingCode::ExpressionTooLarge);
    let text = format!("{}1{}", "[".repeat(200), "]".repeat(200));
    assert!(serde_json::from_str::<serde_json::Value>(&text).is_err(), "the reader itself stops at 128");
}

#[test]
fn a_number_too_long_to_keep_exactly_is_ordered_rightly_or_not_at_all() {
    // Why: 1.2345678901234567 has 54 bits over 10^16, so its powers pass 16,384 bits near the 306th.
    let x = 1.234_567_890_123_456_7;
    let long = |power: f64| {
        let part = |power| pow(n(x), n(power));
        mul(part(power - 200.0), mul(part(100.0), part(100.0)))
    };
    let mut withheld = Vec::new();
    for power in 296..=316 {
        let power = f64::from(power);
        let back = div(long(power), long(power - 1.0));
        for (limit, order) in [(x, Equal), (x.next_up(), LessThan), (x.next_down(), GreaterThan)] {
            let result = run(&compare(order, back.clone(), n(limit)));
            match result.value {
                Some(value) => assert_eq!(value, EvaluationValue::Boolean(true), "{power} {order:?}"),
                None => {
                    assert_eq!(order, Equal, "only equal values may stay open at {power}");
                    assert_eq!(result.findings[0].code, FindingCode::OrderNotEstablished);
                    withheld.push(power);
                }
            }
        }
        // Why: The value given out is right on both sides of the switch.
        assert_eq!(number_and_unit(&back).0, x);
    }
    assert!(!withheld.is_empty() && withheld.len() < 21, "both sides of the switch: {withheld:?}");
}

#[test]
fn a_power_whose_ends_drift_apart_is_refused_at_once() {
    // Why: 1 + 10^-60 is nearer to 1 than an enclosure can tell, so only one of its ends grows.
    for exponent in [1.0e61, 1.0e63, 1.0e66, 1.0e80, 1.0e300] {
        for start in [add(n(1.0), n(1.0e-60)), sub(n(1.0), n(1.0e-60))] {
            for exponent in [exponent, -exponent] {
                refused(&pow(start.clone(), n(exponent)), Vec::new(), FindingCode::OrderNotEstablished, "expression");
            }
        }
    }
}

#[test]
fn units_far_apart_in_power_still_add_and_compare() {
    // Why: The one is (m/ft)^40 and the other (ft/m)^40, and m^80 is past the largest power.
    let own = || q(1.0, "invented", Force);
    let to_40 = |unit| pow(length(1.0, unit), n(40.0));
    let left = div(mul(to_40("m"), own()), to_40("ft"));
    let right = div(mul(to_40("ft"), mul(n(1.0e41), own())), to_40("m"));
    // Why: 1 + 10^41 x 0.3048^80, worked out with exact fractions.
    assert_eq!(number_and_unit(&add(left.clone(), right.clone())).0, 1.5262559430641396);
    assert!(truth(&compare(GreaterThan, left, right)));
}

#[test]
fn a_value_that_could_be_either_of_two_numbers_is_not_given() {
    let near = || mul(n(1.0e-60), root(2, n(2.0)));
    let sum = || add(root(2, n(2.0)), root(2, n(3.0)));
    let half_step = || add(n(1.5), pow(n(2.0), n(-53.0)));
    for open in [
        div(add(sum(), n(1.0e-60)), sum()),
        pow(n(2.0), n(1.0e-308)),
        add(n(1.0), near()),
        sub(n(1.0), near()),
        // Why: This lies just above the middle of 1.5 and the number after it.
        add(half_step(), near()),
    ] {
        refused(&open, Vec::new(), FindingCode::OrderNotEstablished, "expression");
    }
    // Why: What stands between is not given out, so a sum that uses it keeps its value.
    assert_eq!(number_and_unit(&add(n(2.0), add(n(1.0), near()))).0, 3.0);
    assert_eq!(number_and_unit(&add(half_step(), n(1.0e-60))).0, 1.5_f64.next_up());
    assert_eq!(number_and_unit(&sub(half_step(), near())).0, 1.5);
}

#[test]
fn the_least_and_greatest_are_operands_whose_order_is_known() {
    // Why: Each of the three is the same length, but a sum of irrational roots shows that to no end.
    let sum = |a: f64, b: f64, unit: &str| add(root(2, length(a, unit)), root(2, length(b, unit)));
    let same = [sum(0.3048, 0.6096, "m"), sum(304.8, 609.6, "mm"), sum(1.0, 2.0, "ft")];
    let small = root(2, length(1.0, "in"));
    let large = root(2, length(40.0, "ft"));
    for order in [[0, 1, 2], [1, 2, 0], [2, 1, 0]] {
        let three = || order.map(|index| same[index].clone()).to_vec();
        for either in [least(three()), greatest(three())] {
            refused(&either, Vec::new(), FindingCode::OrderNotEstablished, "expression");
        }
        for place in 0..=3 {
            let mut with = three();
            with.insert(place, small.clone());
            assert_eq!(number_and_unit(&least(with)), (1.0, "in^(1/2)".to_string()));
            let mut with = three();
            with.insert(place, large.clone());
            assert_eq!(number_and_unit(&greatest(with)), (40.0_f64.sqrt(), "ft^(1/2)".to_string()));
        }
    }
    assert_eq!(number_and_unit(&least(vec![same[2].clone()])).0, 1.0 + 2.0_f64.sqrt());
}

#[test]
fn a_root_of_one_or_of_a_root_stays_exact() {
    let second = |degree, value| root(degree, q(value, "s", Dimension::Time));
    assert!(truth(&compare(Equal, mul(root(9, n(2.0)), root(8, n(1.0))), root(9, n(2.0)))));
    assert!(truth(&compare(
        Equal,
        mul(root(9, length(1.0, "m")), second(8, 1.0)),
        mul(root(9, length(1_000.0, "mm")), second(8, 1.0)),
    )));
    // Why: 2^(1/9) x 2^(1/8) is 2^(17/72), and the 64th root of a 64th root is the 4,096th.
    let product = mul(root(9, n(2.0)), root(8, n(2.0)));
    assert!(truth(&compare(Equal, product, root(8, root(9, pow(n(2.0), n(17.0)))))));
    let deep = root(64, root(64, n(3.0)));
    assert!(truth(&compare(Equal, pow(pow(deep, n(64.0)), n(64.0)), n(3.0))));
    assert_eq!(number_and_unit(&root(6, n(64.0))).0, 2.0);
    assert!(truth(&compare(Equal, root(6, n(8.0)), root(2, n(2.0)))));
}

#[test]
fn an_exponent_that_is_no_number_is_refused() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut quantity = Quantity::new(1.0, Dimensionless, "1").unwrap();
        quantity.value = value;
        let odd = || Expression::Literal(quantity.clone());
        for (exponent, place) in [(odd(), ""), (unary(UnaryOperator::Negate, odd()), ".operand")] {
            for base in [n(2.0), length(2.0, "m")] {
                // Why: JSON holds no such number, so this skips the trip through the codec.
                let power = pow(base, exponent.clone());
                let result = evaluate(&input(&power, Vec::new()));
                let path = format!("expression.exponent{place}");
                assert_eq!(result.value, None);
                assert_eq!((result.findings[0].code, &result.findings[0].path), (FindingCode::NonFiniteInput, &path));
                let check = check_expression_types(&power, &TypeEnv::new());
                assert_eq!((check.findings[0].code, &check.findings[0].path), (FindingCode::NonFiniteInput, &path));
            }
        }
    }
}

#[test]
fn the_deepest_expression_fits_a_small_stack() {
    let join = |part: fn(Expression) -> Expression| nested(DEEPEST_PART - 1, n(1.0), part);
    // Why: The condition in the innermost one takes a level more.
    let choose = |part: fn(Expression) -> Expression| nested(DEEPEST_PART - 2, n(1.0), part);
    let deepest = [
        join(|part| add(n(1.0), part)),
        choose(|part| when(compare(Equal, n(1.0), n(1.0)), part, n(1.0))),
        choose(|part| when(compare(Equal, n(1.0), n(2.0)), part, div(n(1.0), n(1.0)))),
        join(|part| pow(part, n(1.0))),
        join(|part| least(vec![part, n(2.0)])),
        nested(DEEPEST_PART - 1, q(68.0, "degF", Temperature), |part| {
            decode_expression(&serde_json::json!({
                "node": "interpolate",
                "table": {
                    "table_id": "invented_line",
                    "argument_dimension": "temperature", "argument_unit_ref": "degC",
                    "result_dimension": "temperature", "result_unit_ref": "degF",
                    "rows": [{"argument": 0.0, "result": 32.0}, {"argument": 100.0, "result": 212.0}]
                },
                "argument": encode_expression(&part)
            }))
            .unwrap()
        }),
    ];
    // Why: A thread has 2 MB unless told otherwise. Half of that must do, in a debug build too.
    for expression in deepest {
        let input = input(&expression, Vec::new());
        let small = std::thread::Builder::new().stack_size(1 << 20);
        let both = move || (evaluate(&input), check_expression_types(&input.expression, &TypeEnv::new()));
        let (result, check) = small.spawn(both).unwrap().join().unwrap();
        assert!(result.value.is_some() && check.findings.is_empty(), "{result:?} {check:?}");
    }
}

fn between(rows: [(f64, f64); 2], argument: Expression) -> Expression {
    decode_expression(&serde_json::json!({
        "node": "interpolate",
        "table": {
            "table_id": "invented_ends",
            "argument_dimension": "length", "argument_unit_ref": "m",
            "result_dimension": "stress", "result_unit_ref": "MPa",
            "rows": rows.map(|(argument, result)| serde_json::json!({"argument": argument, "result": result}))
        },
        "argument": encode_expression(&argument)
    }))
    .unwrap()
}

#[test]
fn interpolation_keeps_arguments_that_binary64_cannot_place() {
    // Why: 1000.0000000000001 mm is halfway between the two lengths, so 10 + 100/2.
    let close = between([(1.0, 10.0), (1.000_000_000_000_000_2, 110.0)], length(1_000.000_000_000_000_1, "mm"));
    assert_eq!(number_and_unit(&close), (60.0, "MPa".to_string()));
    // Why: The share is 1e-400, beyond binary64, and the rise is 1e200.
    let far = between([(0.0, 1.0e-300), (1.0e200, 1.0e200)], length(1.0e-200, "m"));
    assert_eq!(number_and_unit(&far).0, 1.0e-200);
}

#[test]
fn a_unit_whose_powers_outgrow_the_evaluator_is_refused() {
    let names = ["m", "ft", "mm", "in", "Pa", "MPa", "GPa", "psi", "ksi", "N", "kN", "lbf"];
    let degrees = [61, 59, 53, 47, 43, 41, 37, 31, 29, 23, 19, 17];
    let product = names.into_iter().zip(degrees).map(|(unit, degree)| {
        let dimension = match unit {
            "m" | "ft" | "mm" | "in" => Length,
            "N" | "kN" | "lbf" => Force,
            _ => Stress,
        };
        root(degree, pow(q(1.0, unit, dimension), n(64.0)))
    });
    let product = add(n(1.0), product.reduce(mul).unwrap());
    refused(&product, Vec::new(), FindingCode::UnsupportedExpressionForm, "expression.right");
}

#[test]
fn the_ends_of_binary64_still_give_their_values() {
    for (expression, value) in [
        (add(n(f64::MAX), n(0.0)), f64::MAX),
        (mul(n(f64::MAX), n(0.5)), f64::MAX / 2.0),
        (mul(n(f64::MIN_POSITIVE), n(1.0)), f64::MIN_POSITIVE),
        (mul(n(0.0), n(5.0e-324)), 0.0),
        (pow(n(f64::MAX), n(1.0)), f64::MAX),
        (root(2, n(f64::MIN_POSITIVE)), 2.0_f64.powi(-511)),
        (pow(n(2.0), n(1023.0)), 2.0_f64.powi(1023)),
    ] {
        assert_eq!(number_and_unit(&expression).0, value, "{expression:?}");
    }
    assert!(truth(&compare(GreaterThan, q(1.0e305, "GPa", Stress), q(1.0, "Pa", Stress))));
    assert!(truth(&compare(LessThan, q(1.0e-305, "Pa", Stress), q(1.0, "GPa", Stress))));
}

#[test]
fn a_condition_guards_the_branch_not_taken() {
    let zero = || compare(Equal, var("x"), n(0.0));
    let x = |value| {
        vec![VariableBinding::new(
            "x",
            BindingSource::UserSuppliedValue,
            Quantity::new(value, Dimensionless, "1").unwrap(),
        )]
    };
    let guarded = when(zero(), n(0.0), div(n(1.0), var("x")));
    for (value, gives) in [(0.0, 0.0), (4.0, 0.25)] {
        let Some(EvaluationValue::Quantity(measure)) = run_with(&guarded, x(value)).value else {
            panic!("a guarded division has a value at {value}");
        };
        assert_eq!(measure.value(), gives);
    }
    let unguarded = when(zero(), div(n(1.0), var("x")), n(0.0));
    refused(&unguarded, x(0.0), FindingCode::DivisionByZero, "expression.then");
    let behind = |other| when(zero(), n(0.0), add(div(n(1.0), var("x")), other));
    refused(&behind(var("absent")), x(0.0), FindingCode::MissingVariable, "expression.else.right");
    refused(&behind(mpa(1.0)), x(0.0), FindingCode::DimensionMismatch, "expression.else");
    let kinds = when(zero(), n(0.0), div(mpa(1.0), var("x")));
    refused(&kinds, x(0.0), FindingCode::DimensionMismatch, "expression");

    // Why: Which operand comes first must not change the reason or the values read.
    let unset = || {
        let mut bindings = x(0.0);
        bindings.push(VariableBinding::missing("unset", BindingSource::UserSuppliedValue));
        bindings
    };
    let ahead = when(zero(), n(0.0), add(var("unset"), div(n(1.0), var("x"))));
    refused(&ahead, unset(), FindingCode::MissingRequiredValue, "expression.else.left");
    refused(&behind(var("unset")), unset(), FindingCode::MissingRequiredValue, "expression.else.right");
    let read = |other| {
        let mut bindings = x(0.0);
        bindings.push(VariableBinding { variable_id: "y".to_string(), ..x(2.0).remove(0) });
        run_with(&when(compare(Equal, n(1.0), n(1.0)), n(1.0), other), bindings).source_variable_ids
    };
    assert_eq!(read(add(var("y"), div(n(1.0), var("x")))), ["x", "y"]);
    assert_eq!(read(add(div(n(1.0), var("x")), var("y"))), ["x", "y"]);

    let odd = |then_branch, else_branch| when(length(5.0, "m"), then_branch, else_branch);
    for wrong in [odd(n(1.0), div(n(1.0), n(0.0))), odd(div(n(1.0), n(0.0)), n(1.0))] {
        refused(&wrong, Vec::new(), FindingCode::TypeMismatch, "expression");
    }
}

#[test]
fn what_can_be_refused_without_values_is_found_without_them() {
    for (expression, code) in [
        (add(q(1.0, "m", Length), mpa(1.0)), FindingCode::DimensionMismatch),
        (pow(mpa(2.0), var("x")), FindingCode::UnsupportedExpressionForm),
        (mul(n(2.0), celsius(20.0)), FindingCode::UnsupportedExpressionForm),
        (div(q(1.0, "Mpa", Stress), mpa(1.0)), FindingCode::UnitMismatch),
    ] {
        let mut env = TypeEnv::new();
        env.insert_typed("x", Dimensionless, "1");
        let check = check_expression_types(&expression, &env);
        assert_eq!(check.findings.iter().map(|f| f.code).collect::<Vec<_>>(), [code]);
    }
    let sound = root(2, add(pow(mpa(1.0), n(2.0)), pow(q(1.0, "ksi", Stress), n(2.0))));
    assert!(!check_expression_types(&sound, &TypeEnv::new()).is_blocked());
}

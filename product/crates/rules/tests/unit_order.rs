//! The order of quantities in different units, against whole-number arithmetic on the
//! definitions of the units.
//!
//! Where one unit is p/q of another, q k of the first is exactly p k of the second.
//! Both are whole numbers that binary64 and its shortest decimal hold.

use std::cmp::Ordering;

use open_pipe_stress_units::{catalog_definitions, Dimension};
use swbpipe_rules::expression_evaluator::{
    evaluate, AggregateFunction, BinaryOperator, ComparisonOperator, EvaluationInput,
    EvaluationValue, Expression, Measure, Quantity, Unit, GRAMMAR_VERSION,
};

type Fraction = (u128, u128);

const INCH: Fraction = (127, 5_000);
const FOOT: Fraction = (381, 1_250);
const POUND: Fraction = (45_359_237, 100_000_000);
const POUND_FORCE: Fraction = (8_896_443_230_521, 2_000_000_000_000);
const MILLI: Fraction = (1, 1_000);
const KILO: Fraction = (1_000, 1);

fn common(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn times(a: Fraction, b: Fraction) -> Fraction {
    let (top, bottom) = (common(a.0, b.1), common(b.0, a.1));
    ((a.0 / top) * (b.0 / bottom), (a.1 / bottom) * (b.1 / top))
}

fn over(a: Fraction, b: Fraction) -> Fraction {
    times(a, (b.1, b.0))
}

fn power(a: Fraction, times_over: u32) -> Fraction {
    (0..times_over).fold((1, 1), |product, _| times(product, a))
}

// Why: Written from the inch, foot, pound and standard gravity. A degree is no fraction of a radian.
fn definition(symbol: &str) -> Option<Fraction> {
    Some(match symbol {
        "1" | "m" | "kg" | "s" | "K" | "degC" | "rad" | "N" | "Pa" | "Hz" | "N*m" | "N/m" | "m^2"
        | "m^3" | "m^4" | "m^3/m" | "kg/m" | "kg/m^3" | "m/s" | "m/s^2" | "s^2" | "1/K" | "1/degC"
        | "N*m/rad" | "W/(m*K)" | "J/(kg*K)" | "rad/s" | "rad/m" | "m/rad" | "kg*m/rad"
        | "kg*m^2/rad^2" => (1, 1),
        "mm" | "mm/rad" => MILLI,
        "mm^2" => power(MILLI, 2),
        "mm^3" => power(MILLI, 3),
        "mm^4" => power(MILLI, 4),
        "in" | "in/rad" => INCH,
        "in^2" => power(INCH, 2),
        "in^3" => power(INCH, 3),
        "in^4" => power(INCH, 4),
        "ft" => FOOT,
        "rad/mm" => KILO,
        "rad/in" => over((1, 1), INCH),
        "lb" => POUND,
        "lb/ft" => over(POUND, FOOT),
        "lb/in^3" => over(POUND, power(INCH, 3)),
        "lb*in/rad" => times(POUND, INCH),
        "lb*ft/rad" => times(POUND, FOOT),
        "lb*in^2/rad^2" => times(POUND, power(INCH, 2)),
        "lb*ft^2/rad^2" => times(POUND, power(FOOT, 2)),
        "degF" | "degR" => (5, 9),
        "1/degF" => (9, 5),
        "kN" | "kN*m" | "kN/m" | "kPa" | "N/mm" => KILO,
        "MPa" | "kN/mm" => (1_000_000, 1),
        "GPa" => (1_000_000_000, 1),
        "bar" => (100_000, 1),
        "lbf" => POUND_FORCE,
        "lbf*in" => times(POUND_FORCE, INCH),
        "lbf*ft" => times(POUND_FORCE, FOOT),
        "lbf/in" => over(POUND_FORCE, INCH),
        "lbf/ft" => over(POUND_FORCE, FOOT),
        "psi" => over(POUND_FORCE, power(INCH, 2)),
        "ksi" => times(KILO, over(POUND_FORCE, power(INCH, 2))),
        "deg" => return None,
        other => panic!("{other} has no definition here"),
    })
}

fn measure(value: f64, symbol: &str, dimension: Dimension) -> Measure {
    Measure::new(value, Unit::entered(symbol, dimension).unwrap())
}

fn quantity(value: f64, symbol: &str, dimension: Dimension) -> Expression {
    Expression::Literal(Quantity::new(value, dimension, symbol).unwrap())
}

fn value(expression: Expression) -> EvaluationValue {
    let result = evaluate(&EvaluationInput {
        expression,
        bindings: Vec::new(),
        required_variable_ids: Vec::new(),
        statuses: Vec::new(),
        declared_grammar_version: GRAMMAR_VERSION.to_string(),
    });
    result.value.unwrap_or_else(|| panic!("{:?}", result.findings))
}

fn number(operator: BinaryOperator, left: &Expression, right: &Expression) -> f64 {
    let (left, right) = (Box::new(left.clone()), Box::new(right.clone()));
    match value(Expression::Binary { operator, left, right }) {
        EvaluationValue::Quantity(measure) => measure.value(),
        other => panic!("{other:?}"),
    }
}

fn holds(operator: ComparisonOperator, left: &Expression, right: &Expression) -> bool {
    let (left, right) = (Box::new(left.clone()), Box::new(right.clone()));
    value(Expression::Compare { operator, left, right }) == EvaluationValue::Boolean(true)
}

fn agrees(left: &Expression, right: &Expression, order: Ordering) {
    use ComparisonOperator::{
        Equal, GreaterThan, GreaterThanOrEqual, LessThan, LessThanOrEqual, NotEqual,
    };
    for (operator, expected) in [
        (LessThan, order.is_lt()),
        (LessThanOrEqual, order.is_le()),
        (GreaterThan, order.is_gt()),
        (GreaterThanOrEqual, order.is_ge()),
        (Equal, order.is_eq()),
        (NotEqual, order.is_ne()),
    ] {
        assert_eq!(holds(operator, left, right), expected, "{left:?} {operator:?} {right:?}");
    }
    let ratio = number(BinaryOperator::Divide, left, right);
    assert_eq!(ratio.partial_cmp(&1.0), Some(order), "{ratio} for {left:?} over {right:?}");
    let difference = number(BinaryOperator::Subtract, left, right);
    assert_eq!(difference.partial_cmp(&0.0), Some(order), "{difference} for {left:?} less {right:?}");
}

#[test]
fn every_pair_of_catalogue_units_is_ordered_by_its_definitions() {
    let units: Vec<_> = catalog_definitions().collect();
    let mut pairs = 0;
    for a in &units {
        for b in &units {
            let own = Unit::entered(a.symbol, a.dimension).unwrap();
            assert_eq!(own.to_string().replace("ratio", "1"), a.symbol.replace("m^3/m", "m^2"));
            let scales = a.dimension == Dimension::Temperature;
            if scales || !Unit::entered(b.symbol, b.dimension).unwrap().converts_to(&own) {
                continue;
            }
            let (Some(first), Some(second)) = (definition(a.symbol), definition(b.symbol)) else {
                continue;
            };
            pairs += 1;
            let mut tried = 0;
            let (p, q) = over(first, second);
            for k in [1, 3, 7, 1_000] {
                let (x, y) = ((q * k) as f64, (p * k) as f64);
                if format!("{x}") != (q * k).to_string() || format!("{y}") != (p * k).to_string() {
                    continue;
                }
                tried += 1;
                let left = measure(x, a.symbol, a.dimension);
                let right = |value| measure(value, b.symbol, b.dimension);
                assert_eq!(left.stated_in(right(1.0).unit()).unwrap().value(), y, "{x} {} in {}", a.symbol, b.symbol);
                if k > 3 {
                    assert_eq!(left.order(&right(y)), Some(Ordering::Equal));
                    assert_eq!(left.order(&right(y.next_up())), Some(Ordering::Less));
                    assert_eq!(left.order(&right(y.next_down())), Some(Ordering::Greater));
                    continue;
                }
                let left = quantity(x, a.symbol, a.dimension);
                for (y, order) in [
                    (y, Ordering::Equal),
                    (y.next_up(), Ordering::Less),
                    (y.next_down(), Ordering::Greater),
                ] {
                    agrees(&left, &quantity(y, b.symbol, b.dimension), order);
                }
            }
            assert!(tried > 0, "{} against {}", a.symbol, b.symbol);
        }
    }
    assert!(pairs > 200, "{pairs} pairs");
}

#[test]
fn a_decimal_a_person_writes_is_the_number_it_says() {
    let ft_in = |ft: f64, inch: f64, order| {
        agrees(&quantity(ft, "ft", Dimension::Length), &quantity(inch, "in", Dimension::Length), order);
    };
    ft_in(39.99, 479.88, Ordering::Equal);
    ft_in(39.99, 479.880_000_000_000_1, Ordering::Less);
    ft_in(0.1, 1.2, Ordering::Equal);
    let limit = quantity(1.0e12, "kN", Dimension::Force);
    agrees(&quantity(1_000_000_000_000_001.0, "N", Dimension::Force), &limit, Ordering::Greater);
    agrees(&quantity(1.0e15, "N", Dimension::Force), &limit, Ordering::Equal);
    agrees(&quantity(999_999_999_999_999.0, "N", Dimension::Force), &limit, Ordering::Less);
}

#[test]
fn of_two_shortest_decimals_the_even_one_is_the_number() {
    // Why: This number is ...088.25. The product writes ...088.2, and ...088.3 gives another result.
    let own = measure(1_138_009_281_083_088.2, "kg*m^2/rad^2", Dimension::RotationalGeneralizedMass);
    let unit = Unit::entered("lb*in^2/rad^2", Dimension::RotationalGeneralizedMass).unwrap();
    assert_eq!(own.stated_in(&unit).unwrap().value().to_bits(), 0x43ca_fbd9_5f54_dbaf);
}

#[test]
fn a_computed_value_at_its_limit_reads_the_same_in_every_unit() {
    let stress = |value, unit| quantity(value, unit, Dimension::Stress);
    // Why: In binary64 0.1 + 0.2 is 0.30000000000000004. The sum of the two decimals is 0.3.
    let above = 0.200_000_000_000_000_04;
    for (terms, order) in [([0.1, 0.2], Ordering::Equal), ([0.1, above], Ordering::Greater), ([0.1, 0.1], Ordering::Less)] {
        let [a, b] = terms.map(|term| Box::new(stress(term, "MPa")));
        let sum = Expression::Binary { operator: BinaryOperator::Add, left: a, right: b };
        for limit in [stress(0.3, "MPa"), stress(300.0, "kPa"), stress(3.0, "bar"), stress(0.0003, "GPa")] {
            agrees(&sum, &limit, order);
        }
    }
    // Why: A result of a solve is the number the product writes for it, in any unit.
    for limit in [stress(0.3, "MPa"), stress(300.0, "kPa")] {
        agrees(&stress(0.1 + 0.2, "MPa"), &limit, Ordering::Greater);
    }
}

#[test]
fn temperatures_on_different_scales_are_ordered_from_absolute_zero() {
    let reading = |value: f64, unit: &str| quantity(value, unit, Dimension::Temperature);
    for (value, unit, celsius) in [
        (212.0, "degF", 100.0_f64),
        (-40.0, "degF", -40.0),
        (99.95, "degF", 37.75),
        (-459.67, "degF", -273.15),
        (0.0, "K", -273.15),
        (293.15, "K", 20.0),
        (671.67, "degR", 100.0),
    ] {
        for (celsius, order) in [
            (celsius, Ordering::Equal),
            (celsius.next_up(), Ordering::Less),
            (celsius.next_down(), Ordering::Greater),
        ] {
            let (own, other) = (reading(value, unit), reading(celsius, "degC"));
            for (operator, expected) in [
                (ComparisonOperator::Equal, order.is_eq()),
                (ComparisonOperator::LessThan, order.is_lt()),
                (ComparisonOperator::GreaterThan, order.is_gt()),
            ] {
                assert_eq!(holds(operator, &own, &other), expected, "{value} {unit}, {celsius} degC");
            }
        }
    }
    let difference = |value, unit| quantity(value, unit, Dimension::TemperatureInterval);
    agrees(&difference(18.0, "degF"), &difference(10.0, "degC"), Ordering::Equal);
}

// Why: Pi is below 5706674932067741/1816491048114374 and above 428224593349304/136308121570117.
#[test]
fn degrees_and_radians_are_ordered_and_never_equal() {
    let angle = |value, unit| quantity(value, unit, Dimension::Angle);
    for (radians, degrees, order) in [
        (428_224_593_349_304.0, 24_535_461_882_621_060.0, Ordering::Less),
        (5_706_674_932_067_741.0, 326_968_388_660_587_320.0, Ordering::Greater),
        // Why: The binary64 number nearest pi is 3.141592653589793, which is less.
        (std::f64::consts::PI, 180.0, Ordering::Less),
        (std::f64::consts::PI.next_up(), 180.0, Ordering::Greater),
        (-std::f64::consts::PI, -180.0, Ordering::Greater),
    ] {
        let (own, other) = (angle(radians, "rad"), angle(degrees, "deg"));
        assert_eq!(holds(ComparisonOperator::LessThan, &own, &other), order.is_lt());
        assert_eq!(holds(ComparisonOperator::GreaterThan, &own, &other), order.is_gt());
        assert!(!holds(ComparisonOperator::Equal, &own, &other));
    }
    assert!(holds(ComparisonOperator::Equal, &angle(0.0, "deg"), &angle(0.0, "rad")));
}

#[test]
fn the_least_and_greatest_do_not_depend_on_the_order_of_operands() {
    let length = |value, unit| quantity(value, unit, Dimension::Length);
    let operands = [length(1.0, "ft"), length(12.0, "in"), length(304.8, "mm"), length(0.3, "m"), length(0.31, "m")];
    for start in 0..operands.len() {
        for step in 1..operands.len() {
            let turned: Vec<_> = (0..5).map(|i| operands[(start + i * step) % 5].clone()).collect();
            for (function, operands, expected) in [
                (AggregateFunction::Min, turned.clone(), (0.3, "m")),
                (AggregateFunction::Max, turned.clone(), (0.31, "m")),
                (AggregateFunction::Max, turned.into_iter().filter(|o| *o != length(0.31, "m")).collect(), (1.0, "ft")),
            ] {
                let EvaluationValue::Quantity(chosen) = value(Expression::Aggregate { function, operands }) else {
                    panic!("a length");
                };
                assert_eq!((chosen.value(), chosen.unit().to_string().as_str()), expected);
            }
        }
    }
}

#[test]
fn units_with_roots_keep_one_order_for_every_reading() {
    let root = |value, unit| Expression::Root {
        degree: 2,
        operand: Box::new(quantity(value, unit, Dimension::Length)),
    };
    // Why: Each is the square root of a length, so the lengths under the roots decide.
    for (own, other, order) in [
        (root(2.0, "m"), root(2_000.0, "mm"), Ordering::Equal),
        (root(2.0, "m"), root(2_000.000_000_000_000_5, "mm"), Ordering::Less),
        (root(1.0, "ft"), root(12.0, "in"), Ordering::Equal),
        (root(9.0, "ft"), root(107.9, "in"), Ordering::Greater),
        (root(0.0, "ft"), root(0.0, "in"), Ordering::Equal),
    ] {
        if order.is_eq() {
            assert!(holds(ComparisonOperator::Equal, &own, &other));
        } else {
            agrees(&own, &other, order);
        }
    }
    let EvaluationValue::Quantity(inches) = value(root(144.0, "in")) else { panic!("a root") };
    let EvaluationValue::Quantity(feet) = value(root(9.0, "ft")) else { panic!("a root") };
    // Why: 144 in is 12 ft, and the square root of 12 is 3.4641016151377545870...
    assert_eq!(inches.stated_in(feet.unit()).unwrap().value(), 3.464_101_615_137_754_6);
    assert!(inches.stated_in(&Unit::entered("MPa", Dimension::Stress).unwrap()).is_none());
}

#[test]
fn a_result_is_stated_only_where_binary64_holds_it() {
    let result = |expression| match value(expression) {
        EvaluationValue::Quantity(measure) => measure,
        other => panic!("{other:?}"),
    };
    let times = |left, right| {
        Expression::Binary { operator: BinaryOperator::Multiply, left: Box::new(left), right: Box::new(right) }
    };
    let stress = |size, unit| quantity(size, unit, Dimension::Stress);
    let unit = |symbol| Unit::entered(symbol, Dimension::Stress).unwrap();
    let cubed = result(times(times(stress(1.0, "GPa"), stress(1.0, "GPa")), stress(1.0, "GPa")));
    let small = times(times(stress(1.0e-305, "Pa"), stress(1.0, "Pa")), stress(1.0, "Pa"));
    // Why: In turn 10^314 Pa, 10^-314 GPa and 10^-332 GPa^3.
    assert_eq!(result(stress(1.0e305, "GPa")).stated_in(&unit("Pa")), None);
    assert_eq!(result(stress(1.0e-305, "Pa")).stated_in(&unit("GPa")), None);
    assert_eq!(result(small).stated_in(cubed.unit()), None);
    let held = result(stress(1.0e298, "GPa")).stated_in(&unit("Pa")).unwrap();
    assert_eq!(held.value(), 1.0e307);

    // Why: 274.15 K is known to 1 part in 10^18. Less 273.15 it is 1 degC, and no longer is.
    let number = |size| quantity(size, "1", Dimension::Dimensionless);
    let add = |left, right| {
        Expression::Binary { operator: BinaryOperator::Add, left: Box::new(left), right: Box::new(right) }
    };
    let near_one = Expression::Power {
        base: Box::new(add(number(1.0), number(1.0e-60))),
        exponent: Box::new(number(2.0_f64.powi(130))),
    };
    let kelvin = add(
        quantity(1.0, "K", Dimension::Temperature),
        times(near_one, quantity(273.15, "K", Dimension::TemperatureInterval)),
    );
    let kelvin = result(kelvin);
    assert_eq!(kelvin.value(), 274.15);
    assert_eq!(kelvin.stated_in(&Unit::entered("degC", Dimension::Temperature).unwrap()), None);
}

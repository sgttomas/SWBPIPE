//! The unit of a quantity in an expression, and arithmetic across units.

use std::cmp::{Ordering, Reverse};
use std::fmt;

use open_pipe_stress_units::{catalog_definitions, unit_by_symbol, Dimension, DimensionVector};

use super::exact::{note_conversion, Real, Refusal};

const NUMBER: [&str; 2] = ["ratio", "1"];

const LARGEST_POWER: i64 = 64;

struct Named(&'static str, (u128, u128), [i8; 5]);

const DEGREE: &str = "deg";

// Why: The one definition that is no fraction. Pi over 180 lies between these to 1 part in 10^73.
const PI_OVER_180: [(u128, u128); 2] = [
    (
        4_642_189_327_421_933_268_624_646_655_681_284_501,
        265_977_856_161_951_002_375_013_565_669_403_888_640,
    ),
    (
        1_255_516_760_185_636_619_252_863_181_818_249_258,
        71_935_811_466_575_687_926_784_039_934_860_506_605,
    ),
];

const FORCE: [i8; 5] = [1, 1, -2, 0, 0];
const STRESS: [i8; 5] = [-1, 1, -2, 0, 0];
const NAMED: &[Named] = &[
    Named("m", (1, 1), [1, 0, 0, 0, 0]),
    Named("mm", (1, 1_000), [1, 0, 0, 0, 0]),
    Named("in", (254, 10_000), [1, 0, 0, 0, 0]),
    Named("ft", (3_048, 10_000), [1, 0, 0, 0, 0]),
    Named("kg", (1, 1), [0, 1, 0, 0, 0]),
    Named("lb", (45_359_237, 100_000_000), [0, 1, 0, 0, 0]),
    Named("s", (1, 1), [0, 0, 1, 0, 0]),
    Named("Hz", (1, 1), [0, 0, -1, 0, 0]),
    Named("K", (1, 1), [0, 0, 0, 1, 0]),
    Named("degC", (1, 1), [0, 0, 0, 1, 0]),
    Named("degF", (5, 9), [0, 0, 0, 1, 0]),
    Named("degR", (5, 9), [0, 0, 0, 1, 0]),
    Named("rad", (1, 1), [0, 0, 0, 0, 1]),
    Named(DEGREE, (0, 1), [0, 0, 0, 0, 1]),
    Named("N", (1, 1), FORCE),
    Named("kN", (1_000, 1), FORCE),
    Named("lbf", (44_482_216_152_605, 10_000_000_000_000), FORCE),
    Named("Pa", (1, 1), STRESS),
    Named("kPa", (1_000, 1), STRESS),
    Named("MPa", (1_000_000, 1), STRESS),
    Named("GPa", (1_000_000_000, 1), STRESS),
    Named("bar", (100_000, 1), STRESS),
    Named("psi", (44_482_216_152_605, 6_451_600_000), STRESS),
    Named("ksi", (44_482_216_152_605, 6_451_600), STRESS),
    Named("W", (1, 1), [2, 1, -3, 0, 0]),
    Named("J", (1, 1), [2, 1, -2, 0, 0]),
];

const SCALE_ZERO: [(&str, (u128, u128)); 2] = [("degC", (27_315, 100)), ("degF", (45_967, 180))];

/// An exact whole or fractional power, in lowest terms with a positive denominator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Power {
    numerator: i32,
    denominator: i32,
}

impl Power {
    pub(super) const LARGEST: i64 = LARGEST_POWER;
    const ONE: Self = Self { numerator: 1, denominator: 1 };
    const ZERO: Self = Self { numerator: 0, denominator: 1 };

    /// `None` when the denominator is not positive or the power is larger than a unit may have.
    pub fn new(numerator: i64, denominator: i64) -> Option<Self> {
        if denominator <= 0 {
            return None;
        }
        let divisor = i64::try_from(common(numerator.unsigned_abs(), denominator.unsigned_abs())).ok()?;
        let (numerator, denominator) = (numerator / divisor, denominator / divisor);
        (numerator.abs() <= LARGEST_POWER && denominator <= LARGEST_POWER)
            .then_some(Self { numerator: numerator as i32, denominator: denominator as i32 })
    }

    fn plus(self, other: Self) -> Option<Self> {
        let [a, b, c, d] =
            [self.numerator, self.denominator, other.numerator, other.denominator].map(i64::from);
        Self::new(a * d + c * b, b * d)
    }

    fn times(self, other: Self) -> Option<Self> {
        let [a, b, c, d] =
            [self.numerator, self.denominator, other.numerator, other.denominator].map(i64::from);
        Self::new(a * c, b * d)
    }
}

fn common(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

#[derive(Debug, Clone, PartialEq)]
struct Part {
    symbol: String,
    vector: [i8; 5],
    // Why: The factor is SI units in one of this unit. The catalogue does not hold a unit without one.
    factor: Option<(u128, u128)>,
    power: Power,
}

/// Named units, each to a power. A plain number has none.
#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    parts: Vec<Part>,
    absolute: bool,
}

/// Why an entered unit cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitRefusal {
    /// The entry names no dimension or no unit.
    Unresolved,
    /// The catalogue has this symbol for another kind of quantity.
    OtherDimension,
}

impl Unit {
    /// The unit of a plain number.
    pub fn number() -> Self {
        Self { parts: Vec::new(), absolute: false }
    }

    /// The unit written beside a value of the stated dimension. A unit the catalogue
    /// does not hold keeps its own name and combines only with itself.
    pub fn entered(symbol: &str, dimension: Dimension) -> Result<Self, UnitRefusal> {
        let symbol = symbol.trim();
        let vector = dimension.vector();
        if vector.unresolved || symbol.is_empty() {
            return Err(UnitRefusal::Unresolved);
        }
        if vector == DimensionVector::ZERO && NUMBER.contains(&symbol) {
            return Ok(Self::number());
        }
        let known = unit_by_symbol(symbol, dimension).ok().map(|id| id.definition().symbol).or_else(|| {
            catalog_definitions()
                .find(|unit| unit.symbol == symbol && unit.dimension.vector() == vector)
                .map(|unit| unit.symbol)
        });
        let mut unit = match known.and_then(Self::catalogued) {
            Some(unit) => unit,
            None if NUMBER.contains(&symbol)
                || catalog_definitions().any(|unit| unit.symbol == symbol) =>
            {
                return Err(UnitRefusal::OtherDimension);
            }
            None => Self::of(vec![Part {
                symbol: symbol.to_string(),
                vector: [vector.length, vector.mass, vector.time, vector.temperature, vector.angle],
                factor: None,
                power: Power::ONE,
            }])
            .ok_or(UnitRefusal::Unresolved)?,
        };
        unit.absolute = dimension == Dimension::Temperature;
        Ok(unit)
    }

    fn catalogued(symbol: &str) -> Option<Self> {
        let (above, below) = symbol.split_once('/').unwrap_or((symbol, ""));
        let below = below.trim_matches(['(', ')']);
        let mut unit = Self::number();
        for (side, sign) in [(above, 1), (below, -1)] {
            for word in side.split('*').filter(|word| !word.is_empty() && *word != NUMBER[1]) {
                let (name, power) = word.split_once('^').unwrap_or((word, "1"));
                let Named(symbol, factor, vector) = NAMED.iter().find(|named| named.0 == name)?;
                let part = Part {
                    symbol: symbol.to_string(),
                    vector: *vector,
                    factor: Some(*factor),
                    power: Power::new(power.parse::<i64>().ok()? * sign, 1)?,
                };
                unit = unit.times(&Self::of(vec![part])?, false)?;
            }
        }
        Some(unit)
    }

    /// Whether this is the unit of a plain number.
    pub fn is_number(&self) -> bool {
        self.parts.is_empty()
    }

    /// Whether this is a reading on a temperature scale and no difference.
    pub fn is_absolute_temperature(&self) -> bool {
        self.absolute
    }

    pub(super) fn difference(&self) -> Self {
        Self { parts: self.parts.clone(), absolute: false }
    }

    /// Whether both measure the same kind of quantity.
    pub fn same_dimension(&self, other: &Self) -> bool {
        self.absolute == other.absolute && self.powers_match(other)
    }

    pub(super) fn powers_match(&self, other: &Self) -> bool {
        self.dimension().is_some() && self.dimension() == other.dimension()
    }

    /// Whether a value in one can be stated in the other.
    pub fn converts_to(&self, other: &Self) -> bool {
        let unknown = |unit: &Self| -> Vec<Part> {
            unit.parts.iter().filter(|part| part.factor.is_none()).cloned().collect()
        };
        self.same_dimension(other) && unknown(self) == unknown(other)
    }

    /// Whether the catalogue holds every part.
    pub fn is_in_catalog(&self) -> bool {
        self.unknown_symbol().is_none()
    }

    pub(super) fn unknown_symbol(&self) -> Option<&str> {
        self.parts.iter().find(|part| part.factor.is_none()).map(|part| part.symbol.as_str())
    }

    pub(super) fn times(&self, other: &Self, inverse: bool) -> Option<Self> {
        let sign = Power { numerator: if inverse { -1 } else { 1 }, denominator: 1 };
        let mut parts = self.parts.clone();
        for part in &other.parts {
            let power = part.power.times(sign)?;
            match parts.iter_mut().find(|own| own.symbol == part.symbol && own.vector == part.vector) {
                Some(own) => own.power = own.power.plus(power)?,
                None => parts.push(Part { power, ..part.clone() }),
            }
        }
        Self::of(parts)
    }

    pub(super) fn raised(&self, power: Power) -> Option<Self> {
        let parts = self
            .parts
            .iter()
            .map(|part| Some(Part { power: part.power.times(power)?, ..part.clone() }))
            .collect::<Option<Vec<_>>>()?;
        Self::of(parts)
    }

    // Why: `None` when the powers of its parts no longer add up in 64 bits.
    fn of(mut parts: Vec<Part>) -> Option<Self> {
        parts.retain(|part| part.power != Power::ZERO);
        // Why: a force or mass comes before a length, as the catalogue writes lbf*in.
        parts.sort_by(|a, b| {
            let order = |part: &Part| Reverse(part.factor.map(|_| (part.vector[1], part.vector[0])));
            order(a).cmp(&order(b)).then_with(|| (&a.symbol, a.vector).cmp(&(&b.symbol, b.vector)))
        });
        let unit = Self { parts, absolute: false };
        unit.dimension().is_some().then_some(unit)
    }

    fn dimension(&self) -> Option<[(i64, i64); 5]> {
        let mut total = [(0_i64, 1_i64); 5];
        for part in &self.parts {
            for (sum, own) in total.iter_mut().zip(part.vector) {
                let (a, b) = (i64::from(own) * i64::from(part.power.numerator), i64::from(part.power.denominator));
                let top = sum.0.checked_mul(b)?.checked_add(a.checked_mul(sum.1)?)?;
                let bottom = sum.1.checked_mul(b)?;
                let divisor = common(top.unsigned_abs(), bottom.unsigned_abs()) as i64;
                *sum = (top / divisor, bottom / divisor);
            }
        }
        Some(total)
    }

    fn factor(&self) -> Option<Real> {
        self.factor_to(&Self::number())
    }

    // Why: Taken over the quotient, so that a unit both hold cancels, pi and unknown units too.
    fn factor_to(&self, other: &Self) -> Option<Real> {
        // Why: Two units within the largest power can lie further apart than that.
        let mut between: Vec<(&Part, i64, i64)> = Vec::new();
        for (unit, sign) in [(self, 1), (other, -1)] {
            for part in &unit.parts {
                let (a, b) = (sign * i64::from(part.power.numerator), i64::from(part.power.denominator));
                match between.iter_mut().find(|own| own.0.symbol == part.symbol && own.0.vector == part.vector) {
                    Some(own) => (own.1, own.2) = (own.1 * b + a * own.2, own.2 * b),
                    None => between.push((part, a, b)),
                }
            }
        }
        between.into_iter().filter(|own| own.1 != 0).try_fold(Real::fraction(1, 1), |total, (part, a, b)| {
            let (top, bottom) = part.factor?;
            let one = if part.symbol == DEGREE {
                Real::between(PI_OVER_180[0], PI_OVER_180[1])
            } else {
                Real::fraction(top, bottom)
            };
            let shared = common(a.unsigned_abs(), b.unsigned_abs()) as i64;
            let power = one.raised((a / shared) as i32)?.rooted((b / shared) as u32);
            Some(total.times(&power))
        })
    }

    // Why: Two quantities are ordered in one of their units, the same whichever comes first.
    pub(super) fn comes_before(&self, other: &Self) -> bool {
        let names = |unit: &Self| -> Vec<(String, i32, i32)> {
            let name = |part: &Part| (part.symbol.clone(), part.power.numerator, part.power.denominator);
            unit.parts.iter().map(name).collect()
        };
        self.parts != other.parts && names(self) < names(other)
    }

    fn zero(&self) -> Real {
        let scale = self.absolute.then(|| self.parts.first()).flatten().and_then(|part| {
            SCALE_ZERO.iter().find(|(symbol, _)| *symbol == part.symbol && part.factor.is_some())
        });
        scale.map_or(Real::fraction(0, 1), |(_, (top, bottom))| Real::fraction(*top, *bottom))
    }
}

impl fmt::Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let side = |above: bool| -> Vec<String> {
            self.parts
                .iter()
                .filter(|part| (part.power.numerator > 0) == above)
                .map(|part| match (part.power.numerator.abs(), part.power.denominator) {
                    (1, 1) => part.symbol.clone(),
                    (power, 1) => format!("{}^{power}", part.symbol),
                    (power, root) => format!("{}^({power}/{root})", part.symbol),
                })
                .collect()
        };
        let (above, below) = (side(true), side(false));
        let top = match (above.is_empty(), below.is_empty()) {
            (true, true) => return f.write_str(NUMBER[0]),
            (true, false) => NUMBER[1].to_string(),
            (false, _) => above.join("*"),
        };
        match below.as_slice() {
            [] => f.write_str(&top),
            [one] => write!(f, "{top}/{one}"),
            many => write!(f, "{top}/({})", many.join("*")),
        }
    }
}

/// A computed quantity in the unit its arithmetic gives.
///
/// An entered value stands for the shortest decimal that gives it in binary64, and
/// a unit for its definition. Arithmetic keeps the exact quantity, or encloses it
/// where it is no fraction and no root of one. Only the value given out is rounded.
#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    number: Real,
    unit: Unit,
}

impl Measure {
    /// A finite value as entered, in its unit.
    pub fn new(value: f64, unit: Unit) -> Self {
        Self { number: Real::written(value), unit }
    }

    pub(super) fn of(number: Real, unit: Unit) -> Self {
        Self { number, unit }
    }

    /// The value in the measure's own unit, rounded to the nearest binary64 number. A
    /// plain number just above or below 1 is given as the binary64 number next to 1, so
    /// that a ratio reads as 1 only when it is 1.
    pub fn value(&self) -> f64 {
        let near = self.number.nearest();
        match self.number.order(&Real::fraction(1, 1)) {
            Some(Ordering::Less) if near == 1.0 && self.unit.is_number() => near.next_down(),
            Some(Ordering::Greater) if near == 1.0 && self.unit.is_number() => near.next_up(),
            _ => near,
        }
    }

    /// The unit the arithmetic gives.
    pub fn unit(&self) -> &Unit {
        &self.unit
    }

    pub(super) fn number(&self) -> &Real {
        &self.number
    }

    /// The same quantity in another unit, or `None` when the units do not convert or
    /// binary64 has no one number for it there, since it is too large, too small or
    /// enclosed between two numbers.
    pub fn stated_in(&self, unit: &Unit) -> Option<Self> {
        if self.unit == *unit {
            return Some(self.clone());
        }
        self.converted(unit)?.in_range().ok().filter(Self::settles)
    }

    pub(super) fn settles(&self) -> bool {
        self.number.settles(self.unit.is_number())
    }

    pub(super) fn converted(&self, unit: &Unit) -> Option<Self> {
        if !self.unit.converts_to(unit) {
            return None;
        }
        if self.unit == *unit {
            return Some(self.clone());
        }
        note_conversion();
        let factor = self.unit.difference().factor_to(&unit.difference())?;
        let number = if self.unit.absolute {
            let kelvin = self.number.times(&self.unit.factor()?).plus(&self.unit.zero());
            kelvin.plus(&unit.zero().negated()).times(&unit.factor()?.reciprocal()?)
        } else {
            self.number.times(&factor)
        };
        Some(Self { number, unit: unit.clone() })
    }

    /// Orders two quantities, or gives `None` when their units do not convert or
    /// they are enclosed too near each other to tell.
    pub fn order(&self, other: &Self) -> Option<Ordering> {
        if other.unit.comes_before(&self.unit) {
            return other.order(self).map(Ordering::reverse);
        }
        self.number.order(&other.converted(&self.unit)?.number)
    }

    // Why: A unit whose dimensions cancel, such as mm/in, leaves a plain number.
    pub(super) fn settled(self) -> Self {
        self.converted(&Unit::number()).unwrap_or(self)
    }

    pub(super) fn in_range(self) -> Result<Self, Refusal> {
        Ok(Self { number: self.number.in_range()?, unit: self.unit })
    }
}

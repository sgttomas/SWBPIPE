//! The unit of a quantity in an expression, and arithmetic across units.

use std::cmp::{Ordering, Reverse};
use std::fmt;

use open_pipe_stress_units::{catalog_definitions, unit_by_symbol, Dimension, DimensionVector};

use super::exact::Exact;

const NUMBER: [&str; 2] = ["ratio", "1"];

const LARGEST_POWER: i64 = 64;

struct Named(&'static str, (u128, u128), [i8; 5]);

// Why: The one definition that is no fraction. This convergent of pi over 180 is right to 1 part in 10^73.
const DEGREE: &str = "deg";

// Why: Pi's error grows to 1 part in 10^69 at the largest power, so an order this far apart is certain.
const RESOLVED_DIGITS: i32 = 60;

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
    Named(
        DEGREE,
        (
            1_255_516_760_185_636_619_252_863_181_818_249_258,
            71_935_811_466_575_687_926_784_039_934_860_506_605,
        ),
        [0, 0, 0, 0, 1],
    ),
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

    /// The fraction a binary64 number holds exactly, for halves down to sixty-fourths.
    pub fn exact(value: f64) -> Option<Self> {
        let scaled = value * 64.0;
        (scaled.fract() == 0.0 && value.abs() <= LARGEST_POWER as f64)
            .then(|| Self::new(scaled as i64, 64))?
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
            }]),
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
                unit = unit.times(&Self::of(vec![part]), false)?;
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

    pub(super) fn differs_from(&self, other: &Self) -> bool {
        self.parts != other.parts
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
        Some(Self::of(parts))
    }

    pub(super) fn raised(&self, power: Power) -> Option<Self> {
        let parts = self
            .parts
            .iter()
            .map(|part| Some(Part { power: part.power.times(power)?, ..part.clone() }))
            .collect::<Option<Vec<_>>>()?;
        Some(Self::of(parts))
    }

    fn of(mut parts: Vec<Part>) -> Self {
        parts.retain(|part| part.power != Power::ZERO);
        // Why: a force or mass comes before a length, as the catalogue writes lbf*in.
        parts.sort_by(|a, b| {
            let order = |part: &Part| Reverse(part.factor.map(|_| (part.vector[1], part.vector[0])));
            order(a).cmp(&order(b)).then_with(|| (&a.symbol, a.vector).cmp(&(&b.symbol, b.vector)))
        });
        Self { parts, absolute: false }
    }

    fn dimension(&self) -> Option<[(i64, i64); 5]> {
        let mut total = [(0, 1); 5];
        for part in &self.parts {
            for (sum, own) in total.iter_mut().zip(part.vector) {
                let (a, b) = (i64::from(own) * i64::from(part.power.numerator), i64::from(part.power.denominator));
                let (top, bottom) = (sum.0 * b + a * sum.1, sum.1.checked_mul(b)?);
                let divisor = common(top.unsigned_abs(), bottom.unsigned_abs()) as i64;
                *sum = (top / divisor, bottom / divisor);
            }
        }
        Some(total)
    }

    fn degree(&self, other: &Self) -> Result<i32, RangeRefusal> {
        let mut degree = 1_i64;
        for part in self.parts.iter().chain(&other.parts) {
            let own = i64::from(part.power.denominator);
            degree = degree / common(degree.unsigned_abs(), own.unsigned_abs()) as i64 * own;
            if degree > LARGEST_POWER {
                return Err(RangeRefusal::Unresolved);
            }
        }
        Ok(degree as i32)
    }

    fn definition(&self, degree: i32) -> Exact {
        self.parts.iter().fold(Exact::fraction(1, 1), |total, part| {
            let (top, bottom) = part.factor.unwrap_or((1, 1));
            let power = part.power.numerator * (degree / part.power.denominator);
            total.times(&Exact::fraction(top, bottom).raised(power))
        })
    }

    fn zero(&self) -> Exact {
        let scale = self.absolute.then(|| self.parts.first()).flatten().and_then(|part| {
            SCALE_ZERO.iter().find(|(symbol, _)| *symbol == part.symbol && part.factor.is_some())
        });
        scale.map_or(Exact::fraction(0, 1), |(_, (top, bottom))| Exact::fraction(*top, *bottom))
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

/// Why arithmetic gives no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeRefusal {
    /// Larger than binary64 holds.
    TooLarge,
    /// Not zero, but below the smallest binary64 number of full precision.
    TooSmall,
    /// The order of the two quantities is not established.
    Unresolved,
}

pub(super) fn in_range(value: f64, zero: bool) -> Result<f64, RangeRefusal> {
    if !value.is_finite() {
        Err(RangeRefusal::TooLarge)
    } else if !zero && !value.is_normal() {
        Err(RangeRefusal::TooSmall)
    } else {
        Ok(value)
    }
}

fn nearest(exact: &Exact) -> Result<f64, RangeRefusal> {
    in_range(exact.nearest(), exact.is_zero())
}

/// A computed value in the unit its arithmetic gives.
///
/// A value stands for the shortest decimal that gives it in binary64, and a unit
/// for its definition. Arithmetic across units is exact on those and rounds once,
/// so 39.99 ft is 479.88 in and nothing is equal that is not the same quantity.
#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    pub value: f64,
    pub unit: Unit,
}

impl Measure {
    fn si(&self) -> Exact {
        Exact::written(self.value).times(&self.unit.definition(1)).plus(&self.unit.zero())
    }

    fn from_si(si: &Exact, unit: &Unit) -> Result<f64, RangeRefusal> {
        nearest(&si.plus(&unit.zero().negated()).times(&unit.definition(1).reciprocal()))
    }

    /// States the value in a unit it converts to.
    pub fn stated_in(&self, unit: &Unit) -> Result<f64, RangeRefusal> {
        if !self.unit.differs_from(unit) {
            return Ok(self.value);
        }
        let degree = self.unit.degree(unit)?;
        if degree == 1 {
            return Self::from_si(&self.si(), unit);
        }
        let between = self.unit.definition(degree).times(&unit.definition(degree).reciprocal());
        let factor = super::real_root(nearest(&between)?, degree.unsigned_abs());
        in_range(self.value * factor, self.value == 0.0)
    }

    /// Orders two quantities that convert to each other. Units with roots are ordered
    /// by a whole power of both quantities, which keeps the order of positive ones.
    pub fn order(&self, other: &Self) -> Result<Ordering, RangeRefusal> {
        let plain = self.value.partial_cmp(&other.value).unwrap_or(Ordering::Equal);
        if !self.unit.differs_from(&other.unit) {
            return Ok(plain);
        }
        let degree = self.unit.degree(&other.unit)?;
        if degree == 1 {
            return self.resolved(&self.si(), other, &other.si());
        }
        if self.value == 0.0 || other.value == 0.0 || (self.value < 0.0) != (other.value < 0.0) {
            return Ok(plain);
        }
        let raised = |own: &Self| {
            Exact::written(own.value.abs()).raised(degree).times(&own.unit.definition(degree))
        };
        let order = self.resolved(&raised(self), other, &raised(other))?;
        Ok(if self.value < 0.0 { order.reverse() } else { order })
    }

    // Why: Pi makes such quantities unequal unless both are zero, so a near tie is refused.
    fn resolved(&self, own: &Exact, other: &Self, its: &Exact) -> Result<Ordering, RangeRefusal> {
        let order = own.order(its);
        let degrees = |unit: &Unit| {
            unit.parts.iter().find(|part| part.symbol == DEGREE && part.factor.is_some())
                .map(|part| part.power)
        };
        if degrees(&self.unit) == degrees(&other.unit) || own.is_zero() && its.is_zero() {
            return Ok(order);
        }
        let apart = own.plus(&its.clone().negated()).size().times(&Exact::fraction(10, 1).raised(RESOLVED_DIGITS));
        if apart.order(&own.clone().size()).is_gt() { Ok(order) } else { Err(RangeRefusal::Unresolved) }
    }

    pub(super) fn combined(
        &self,
        other: &Self,
        subtract: bool,
        unit: &Unit,
    ) -> Result<f64, RangeRefusal> {
        let sign = if subtract { -1.0 } else { 1.0 };
        if !self.unit.differs_from(&other.unit) {
            return in_range(self.value + sign * other.value, true);
        }
        if subtract && self.unit.absolute == other.unit.absolute && self.order(other)?.is_eq() {
            return Ok(0.0);
        }
        if self.unit.degree(&other.unit)? == 1 {
            let second = if subtract { other.si().negated() } else { other.si() };
            return Self::from_si(&self.si().plus(&second), unit);
        }
        in_range(self.stated_in(unit)? + sign * other.stated_in(unit)?, true)
    }

    pub(super) fn ratio(&self, other: &Self) -> Result<f64, RangeRefusal> {
        let order = self.order(other)?;
        let near = if order.is_eq() {
            1.0
        } else if self.unit.degree(&other.unit)? == 1 {
            nearest(&self.si().times(&other.si().reciprocal()))?
        } else {
            in_range(self.value / other.stated_in(&self.unit)?, self.value == 0.0)?
        };
        let above = order.is_gt() == (other.value > 0.0);
        Ok(match (near == 1.0 && order.is_ne(), above) {
            (true, true) => 1.0_f64.next_up(),
            (true, false) => 1.0_f64.next_down(),
            (false, _) => near,
        })
    }

    pub(super) fn settled(self) -> Result<Self, RangeRefusal> {
        let number = Unit::number();
        if self.unit.is_number() || !self.unit.converts_to(&number) {
            return Ok(self);
        }
        Ok(Self { value: self.stated_in(&number)?, unit: number })
    }
}

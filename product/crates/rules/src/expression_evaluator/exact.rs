//! Exact arithmetic on the numbers a person writes and the definitions of units.

use std::cell::Cell;
use std::cmp::Ordering;

use open_pipe_stress_canonical_json::ecma_number_to_string;

// Why: Fractions stay exact up to this size. A longer one is enclosed, never cut off.
const LONGEST: i64 = 1 << 14;

// Why: Ends keep 192 bits, 57 digits. An angle in degrees and one in radians differ by 6.3e-40 or more.
const KEPT: i64 = 192;

// Why: A root of a root of degree 64 still counts as one root. Work grows with the largest prime.
const HIGHEST_DEGREE: u32 = 64 * 64;
const LARGEST_ROOT: u32 = 64;

// Why: Counted, not timed, so that an expression is refused alike on every machine.
thread_local!(static WORK: Cell<u64> = const { Cell::new(0) });
thread_local!(static CONVERTED: Cell<bool> = const { Cell::new(false) });

pub(super) fn begin_work() {
    WORK.set(0);
    CONVERTED.set(false);
}

pub(super) fn note_conversion() {
    CONVERTED.set(true);
}

pub(super) fn conversion_made() -> bool {
    CONVERTED.get()
}

pub(super) fn work_done() -> u64 {
    WORK.get()
}

// Why: Making and copying the numbers costs about as much as 16 products, and 4 a piece.
fn count_work(rows: usize, columns: usize, pieces: usize) {
    let work = 16 + (rows * columns + 4 * pieces) as u64;
    WORK.set(WORK.get().saturating_add(work));
}

// Why: Two factors that make 8 or less are taken together. 1,517 is 37 x 41, never one long root.
fn small_factors(degree: u32) -> impl Iterator<Item = u32> {
    let mut left = degree;
    std::iter::from_fn(move || {
        if left == 1 {
            return None;
        }
        let small = (2..=8).rev().find(|small| left % small == 0);
        let next = || (9..).take_while(|prime| prime * prime <= left).find(|prime| left % prime == 0);
        let factor = small.or_else(next).unwrap_or(left);
        left /= factor;
        Some(factor)
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Natural(Vec<u32>);

impl Natural {
    fn new(mut value: u128) -> Self {
        let mut limbs = Vec::new();
        while value != 0 {
            limbs.push(value as u32);
            value >>= 32;
        }
        Self(limbs)
    }

    fn trimmed(mut limbs: Vec<u32>) -> Self {
        while limbs.last() == Some(&0) {
            limbs.pop();
        }
        Self(limbs)
    }

    fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    fn bits(&self) -> i64 {
        self.0.last().map_or(0, |last| {
            32 * self.0.len() as i64 - i64::from(last.leading_zeros())
        })
    }

    fn times(&self, other: &Self) -> Self {
        count_work(self.0.len(), other.0.len(), self.0.len() + other.0.len());
        let mut limbs = vec![0_u32; self.0.len() + other.0.len()];
        for (i, a) in self.0.iter().enumerate() {
            let mut carry = 0_u64;
            for (j, b) in other.0.iter().enumerate() {
                let sum = u64::from(*a) * u64::from(*b) + u64::from(limbs[i + j]) + carry;
                limbs[i + j] = sum as u32;
                carry = sum >> 32;
            }
            limbs[i + other.0.len()] = carry as u32;
        }
        Self::trimmed(limbs)
    }

    fn plus(&self, other: &Self) -> Self {
        let mut limbs = Vec::with_capacity(self.0.len().max(other.0.len()) + 1);
        let mut carry = 0_u64;
        for i in 0..=self.0.len().max(other.0.len()) {
            let limb = |of: &Self| u64::from(of.0.get(i).copied().unwrap_or(0));
            let sum = limb(self) + limb(other) + carry;
            limbs.push(sum as u32);
            carry = sum >> 32;
        }
        Self::trimmed(limbs)
    }

    // Why: The caller has checked that the other number is no larger.
    fn minus(&self, other: &Self) -> Self {
        let mut limbs = Vec::with_capacity(self.0.len());
        let mut borrow = 0_i64;
        for (i, limb) in self.0.iter().enumerate() {
            let taken = i64::from(other.0.get(i).copied().unwrap_or(0));
            let rest = i64::from(*limb) - taken - borrow;
            borrow = i64::from(rest < 0);
            limbs.push(rest as u32);
        }
        Self::trimmed(limbs)
    }

    fn shifted(&self, bits: i64) -> Self {
        let mut limbs = vec![0; (bits / 32) as usize];
        let mut carry = 0_u64;
        for limb in &self.0 {
            let wide = (u64::from(*limb) << (bits % 32)) | carry;
            limbs.push(wide as u32);
            carry = wide >> 32;
        }
        limbs.push(carry as u32);
        Self::trimmed(limbs)
    }

    // Why: Long division by limbs. The divisor's top bit is set, so each guess is at most 2 high.
    fn divided(&self, other: &Self) -> (Self, Self) {
        if self.order(other).is_lt() {
            return (Self(Vec::new()), self.clone());
        }
        count_work(self.0.len() - other.0.len() + 1, other.0.len(), 2 * self.0.len());
        let shift = i64::from(other.0[other.0.len() - 1].leading_zeros());
        let (mut rest, divisor) = (self.shifted(shift).0, other.shifted(shift).0);
        rest.resize(rest.len().max(self.0.len()) + 1, 0);
        let size = divisor.len();
        let top = u64::from(divisor[size - 1]);
        let mut quotient = vec![0_u32; rest.len() - size];
        for place in (0..quotient.len()).rev() {
            let high = u64::from(rest[place + size]) << 32 | u64::from(rest[place + size - 1]);
            let mut guess = (high / top).min(u64::from(u32::MAX));
            let (mut carry, mut borrow) = (0_u64, 0_i64);
            for (limb, part) in rest[place..=place + size].iter_mut().zip(divisor.iter().chain([&0])) {
                let product = guess * u64::from(*part) + carry;
                carry = product >> 32;
                let left = i64::from(*limb) - i64::from(product as u32) - borrow;
                borrow = i64::from(left < 0);
                *limb = left as u32;
            }
            while borrow > 0 {
                guess -= 1;
                let mut carry = 0_u64;
                for (limb, part) in rest[place..=place + size].iter_mut().zip(divisor.iter().chain([&0])) {
                    let sum = u64::from(*limb) + u64::from(*part) + carry;
                    *limb = sum as u32;
                    carry = sum >> 32;
                }
                borrow -= carry as i64;
            }
            quotient[place] = guess as u32;
        }
        let rest = Self::trimmed(rest).shifted(32 - shift);
        (Self::trimmed(quotient), Self::trimmed(rest.0.into_iter().skip(1).collect()))
    }

    fn common(&self, other: &Self) -> Self {
        let (mut a, mut b) = (self.clone(), other.clone());
        while !b.is_zero() {
            (a, b) = (b.clone(), a.divided(&b).1);
        }
        a
    }

    fn raised(&self, mut power: u32) -> Self {
        let (mut result, mut square) = (Self::new(1), self.clone());
        while power > 0 {
            if power % 2 == 1 {
                result = result.times(&square);
            }
            power /= 2;
            if power > 0 {
                square = square.times(&square);
            }
        }
        result
    }

    // Why: Newton's method falls to the whole root from any start above it.
    fn whole_root(&self, degree: u32) -> Self {
        if self.is_zero() || degree == 1 {
            return self.clone();
        }
        let kept = self.0.len().min(3);
        let top = self.0.iter().rev().take(kept).fold(0.0, |sum, limb| sum * 4_294_967_296.0 + f64::from(*limb));
        let bits = (top.log2() + 32.0 * (self.0.len() - kept) as f64) / f64::from(degree);
        let above = (bits.floor() - 52.0).max(0.0);
        let start = 2_f64.powf(bits - above) * (1.0 + 1.0e-9) + 1.0;
        let mut root = Self::new(start as u128).shifted(above as i64);
        loop {
            let share = self.divided(&root.raised(degree - 1)).0;
            let sum = root.times(&Self::new(u128::from(degree - 1))).plus(&share);
            let next = sum.divided(&Self::new(u128::from(degree))).0;
            if next.order(&root).is_ge() {
                return root;
            }
            root = next;
        }
    }

    fn order(&self, other: &Self) -> Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }
}

#[derive(Debug, Clone)]
pub(super) struct Exact {
    negative: bool,
    numerator: Natural,
    denominator: Natural,
}

impl Exact {
    pub(super) fn fraction(numerator: u128, denominator: u128) -> Self {
        Self {
            negative: false,
            numerator: Natural::new(numerator),
            denominator: Natural::new(denominator),
        }
    }

    // Why: The shortest decimal is the number a person wrote and reads. 39.99 is 3999/100.
    fn written(value: f64) -> Self {
        let text = ecma_number_to_string(value.abs());
        let (digits, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        let places = digits.split_once('.').map_or(0, |(_, places)| places.len() as i32);
        let digits = digits.bytes().filter(u8::is_ascii_digit).fold(0_u128, |sum, digit| {
            sum * 10 + u128::from(digit - b'0')
        });
        let power = exponent.parse::<i32>().unwrap_or_default() - places;
        let ten = Natural::new(10).raised(power.unsigned_abs());
        let (numerator, denominator) = if power < 0 {
            (Natural::new(digits), ten)
        } else {
            (Natural::new(digits).times(&ten), Natural::new(1))
        };
        Self { negative: value < 0.0, numerator, denominator }
    }

    fn bits(&self) -> i64 {
        self.numerator.bits().max(self.denominator.bits())
    }

    fn is_zero(&self) -> bool {
        self.numerator.is_zero()
    }

    fn reduced(self) -> Self {
        let common = self.numerator.common(&self.denominator);
        Self {
            numerator: self.numerator.divided(&common).0,
            denominator: self.denominator.divided(&common).0,
            ..self
        }
    }

    fn times(&self, other: &Self) -> Self {
        Self {
            negative: self.negative != other.negative,
            numerator: self.numerator.times(&other.numerator),
            denominator: self.denominator.times(&other.denominator),
        }
    }

    fn reciprocal(self) -> Self {
        Self { numerator: self.denominator, denominator: self.numerator, ..self }
    }

    fn raised(&self, power: u32) -> Self {
        Self {
            negative: self.negative && power % 2 == 1,
            numerator: self.numerator.raised(power),
            denominator: self.denominator.raised(power),
        }
    }

    fn whole_root(&self, degree: u32) -> Option<Self> {
        let root = |of: &Natural| Some(of.whole_root(degree)).filter(|root| root.raised(degree) == *of);
        let (denominator, numerator) = (root(&self.denominator)?, root(&self.numerator)?);
        Some(Self { negative: self.negative, numerator, denominator })
    }

    fn negated(mut self) -> Self {
        self.negative = !self.negative;
        self
    }

    fn plus(&self, other: &Self) -> Self {
        let left = self.numerator.times(&other.denominator);
        let right = other.numerator.times(&self.denominator);
        let (negative, numerator) = if self.negative == other.negative {
            (self.negative, left.plus(&right))
        } else if left.order(&right).is_lt() {
            (other.negative, right.minus(&left))
        } else {
            (self.negative, left.minus(&right))
        };
        Self { negative, numerator, denominator: self.denominator.times(&other.denominator) }
    }

    fn sign(&self) -> Ordering {
        match (self.is_zero(), self.negative) {
            (true, _) => Ordering::Equal,
            (false, true) => Ordering::Less,
            (false, false) => Ordering::Greater,
        }
    }

    fn order(&self, other: &Self) -> Ordering {
        self.plus(&other.clone().negated()).sign()
    }

    // Why: Scaled by 2 to the power, the whole part and whether anything is left over.
    fn scaled_whole(&self, power: i64) -> (Natural, bool) {
        let (top, bottom) = if power < 0 {
            (self.numerator.clone(), self.denominator.shifted(-power))
        } else {
            (self.numerator.shifted(power), self.denominator.clone())
        };
        let (whole, rest) = top.divided(&bottom);
        (whole, !rest.is_zero())
    }

    fn over_two(negative: bool, whole: Natural, power: i64) -> Self {
        let one = Natural::new(1);
        if power < 0 {
            Self { negative, numerator: whole.shifted(-power), denominator: one }
        } else {
            Self { negative, numerator: whole, denominator: one.shifted(power) }
        }
    }

    fn outward(&self, up: bool) -> Self {
        if self.bits() <= 2 * KEPT || self.is_zero() {
            return self.clone();
        }
        let power = KEPT + self.denominator.bits() - self.numerator.bits();
        let (whole, more) = self.scaled_whole(power);
        let away = more && up != self.negative;
        let whole = if away { whole.plus(&Natural::new(1)) } else { whole };
        Self::over_two(self.negative, whole, power)
    }

    fn root_ends(&self, degree: u32) -> (Self, Self) {
        if self.is_zero() {
            return (self.clone(), self.clone());
        }
        let size = (self.numerator.bits() - self.denominator.bits()) / i64::from(degree);
        let power = (KEPT - size).max(0);
        let (whole, _) = self.scaled_whole(power * i64::from(degree));
        let near = whole.whole_root(degree);
        let far = near.plus(&Natural::new(1));
        let end = |whole| Self::over_two(self.negative, whole, power);
        if self.negative { (end(far), end(near)) } else { (end(near), end(far)) }
    }

    // Why: Only results of full precision are rounded correctly. Callers refuse smaller ones.
    fn nearest(&self) -> f64 {
        if self.is_zero() {
            return 0.0;
        }
        // Why: the quotient then has 64 or 65 bits, so its last bit can hold the remainder.
        let shift = 64 + self.denominator.bits() - self.numerator.bits();
        let (whole, more) = self.scaled_whole(shift);
        let quotient = whole.0.iter().rev().fold(0_u128, |sum, limb| sum << 32 | u128::from(*limb));
        let half = (-shift / 2) as i32;
        let other = (-shift) as i32 - half;
        let value = (quotient | u128::from(more)) as f64 * 2_f64.powi(half) * 2_f64.powi(other);
        if self.negative { -value } else { value }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refusal {
    TooLarge,
    TooSmall,
    Unresolved,
}

// Why: A root keeps what stands under it, so roots multiply, divide and compare exactly.
#[derive(Debug, Clone)]
pub(super) enum Real {
    Root(Exact, u32),
    Between(Exact, Exact),
}

impl PartialEq for Real {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Between(low, high), Self::Between(its_low, its_high)) => {
                low.order(its_low).is_eq() && high.order(its_high).is_eq()
            }
            _ => self.order(other) == Some(Ordering::Equal),
        }
    }
}

impl Real {
    pub(super) fn written(value: f64) -> Self {
        Self::Root(Exact::written(value), 1)
    }

    pub(super) fn fraction(numerator: u128, denominator: u128) -> Self {
        Self::Root(Exact::fraction(numerator, denominator), 1)
    }

    pub(super) fn between(low: (u128, u128), high: (u128, u128)) -> Self {
        Self::Between(Exact::fraction(low.0, low.1), Exact::fraction(high.0, high.1))
    }

    fn root(under: Exact, degree: u32) -> Self {
        // Why: Any root of 0 or 1 is that number itself, and must not lengthen what it meets.
        if under.is_zero() || under.numerator == under.denominator {
            return Self::Root(under, 1);
        }
        let under = if under.bits() > LONGEST { under.reduced() } else { under };
        if under.bits() > LONGEST {
            let around = Self::Between(under.outward(false), under.outward(true));
            return around.enclosed_root(degree).tightened();
        }
        Self::Root(under, degree)
    }

    // Why: The root of 2500 is 50. Finding that out costs too much to do before it matters.
    fn plain(&self) -> Self {
        let Self::Root(under, degree @ 2..) = self else {
            return self.clone();
        };
        let (mut under, mut degree, mut left) = (under.clone().reduced(), *degree, *degree);
        for prime in 2.. {
            let mut whole = true;
            while left % prime == 0 {
                left /= prime;
                let root = if whole { under.whole_root(prime) } else { None };
                whole = root.is_some();
                if let Some(root) = root {
                    (under, degree) = (root, degree / prime);
                }
            }
            if left == 1 {
                break;
            }
        }
        Self::Root(under, degree)
    }

    fn enclosed(low: Exact, high: Exact) -> Self {
        if low.order(&high).is_eq() {
            let low = if low.bits() > LONGEST { low.reduced() } else { low };
            if low.bits() <= LONGEST {
                return Self::Root(low, 1);
            }
            return Self::Between(low.outward(false), low.outward(true));
        }
        Self::Between(low.outward(false), high.outward(true))
    }

    fn ends(&self) -> (Exact, Exact) {
        match self {
            Self::Root(value, 1) => (value.clone(), value.clone()),
            Self::Root(under, degree) => {
                let under = Self::Between(under.clone(), under.clone());
                match under.enclosed_root(*degree) {
                    Self::Root(value, _) => (value.clone(), value),
                    Self::Between(low, high) => (low, high),
                }
            }
            Self::Between(low, high) => (low.clone(), high.clone()),
        }
    }

    // Why: Both under one root, unless the powers that takes would grow too long.
    fn under_one_root(&self, other: &Self) -> Option<(Exact, Exact, u32)> {
        let (Self::Root(a, m), Self::Root(b, n)) = (self, other) else {
            return None;
        };
        let (mut x, mut y) = (*m, *n);
        while y != 0 {
            (x, y) = (y, x % y);
        }
        let (p, q) = (n / x, m / x);
        if a.bits() * i64::from(p) > LONGEST || b.bits() * i64::from(q) > LONGEST {
            return None;
        }
        let sized = |of: &Exact, power| Exact { negative: of.negative, ..of.raised(power) };
        Some((sized(a, p), sized(b, q), m.checked_mul(p)?))
    }

    pub(super) fn sign(&self) -> Option<Ordering> {
        match self {
            Self::Root(value, _) => Some(value.sign()),
            Self::Between(low, high) => (low.sign() == high.sign()).then(|| low.sign()),
        }
    }

    pub(super) fn order(&self, other: &Self) -> Option<Ordering> {
        if let Some((a, b, _)) = self.under_one_root(other) {
            return Some(a.order(&b));
        }
        let ((low, high), (its_low, its_high)) = (self.ends(), other.ends());
        if high.order(&its_low).is_lt() {
            Some(Ordering::Less)
        } else if low.order(&its_high).is_gt() {
            Some(Ordering::Greater)
        } else {
            None
        }
    }

    pub(super) fn negated(self) -> Self {
        match self {
            Self::Root(value, degree) => Self::Root(value.negated(), degree),
            Self::Between(low, high) => Self::Between(high.negated(), low.negated()),
        }
    }

    pub(super) fn plus(&self, other: &Self) -> Self {
        if let (Self::Root(a, 1), Self::Root(b, 1)) = (&self.plain(), &other.plain()) {
            return Self::root(a.plus(b), 1);
        }
        if self.order(&other.clone().negated()) == Some(Ordering::Equal) {
            return Self::fraction(0, 1);
        }
        let ((low, high), (its_low, its_high)) = (self.ends(), other.ends());
        Self::enclosed(low.plus(&its_low), high.plus(&its_high))
    }

    pub(super) fn times(&self, other: &Self) -> Self {
        if let Some((a, b, degree)) = self.under_one_root(other).filter(|own| own.2 <= HIGHEST_DEGREE) {
            return Self::root(a.times(&b), degree);
        }
        let ((low, high), (its_low, its_high)) = (self.ends(), other.ends());
        if [&low, &its_low].iter().all(|end| end.sign().is_gt()) {
            return Self::enclosed(low.times(&its_low), high.times(&its_high));
        }
        let mut products = [&low, &high].map(|a| [a.times(&its_low), a.times(&its_high)]).concat();
        products.sort_by(Exact::order);
        Self::enclosed(products[0].clone(), products[3].clone())
    }

    pub(super) fn reciprocal(self) -> Option<Self> {
        if self.sign()?.is_eq() {
            return None;
        }
        Some(match self {
            Self::Root(value, degree) => Self::Root(value.reciprocal(), degree),
            Self::Between(low, high) => Self::enclosed(high.reciprocal(), low.reciprocal()),
        })
    }

    pub(super) fn rooted(&self, degree: u32) -> Self {
        match self {
            Self::Root(under, own) if own.checked_mul(degree).is_some_and(|all| all <= HIGHEST_DEGREE) => {
                Self::root(under.clone(), own * degree)
            }
            _ => self.enclosed_root(degree),
        }
    }

    fn enclosed_root(&self, degree: u32) -> Self {
        let (mut low, mut high) = self.ends();
        // Why: An 8th root of an 8th root is a 64th root, on numbers an eighth as long.
        for degree in small_factors(degree) {
            let (first, after) = low.root_ends(degree);
            let last = if low.order(&high).is_eq() { after } else { high.root_ends(degree).1 };
            (low, high) = (first.outward(false), last.outward(true));
        }
        Self::enclosed(low, high)
    }

    pub(super) fn raised(&self, power: i32) -> Option<Self> {
        let size = power.unsigned_abs();
        let raised = match self {
            Self::Root(under, degree) => {
                (under.bits().checked_mul(i64::from(size))? <= LONGEST).then_some(())?;
                let signed = Exact { negative: under.negative && size % 2 == 1, ..under.raised(size) };
                Self::root(signed, if size == 0 { 1 } else { *degree })
            }
            Self::Between(..) => {
                let mut raised = Self::fraction(1, 1);
                for place in (0..32 - size.leading_zeros()).rev() {
                    raised = raised.times(&raised);
                    if size >> place & 1 == 1 {
                        raised = raised.times(self);
                    }
                    raised.within_reach().ok()?;
                }
                raised
            }
        };
        if power < 0 { raised.reciprocal() } else { Some(raised) }
    }

    pub(super) fn odd(&self) -> bool {
        matches!(self.plain(), Self::Root(value, 1)
            if value.clone().reduced().numerator.0.first().is_some_and(|limb| limb % 2 == 1))
    }

    pub(super) fn to_power(&self, exponent: &Self) -> Result<Self, Refusal> {
        if let Some((top, bottom)) = exponent.small_fraction(i64::from(i32::MAX)) {
            if let Some(power) = self.fraction_power(top as i32, bottom as u32) {
                return Ok(power);
            }
        }
        if self.order(&Self::fraction(1, 1)) == Some(Ordering::Equal) {
            return Ok(self.clone());
        }
        let (low, high) = exponent.ends();
        let a = self.enclosed_power(&low)?;
        if low.order(&high).is_eq() {
            return Ok(a);
        }
        let b = self.enclosed_power(&high)?;
        Ok(a.either(&b, false).hull(&a.either(&b, true)))
    }

    // Why: 0.385 is 77/200, and a 200th root is a 50th root of a 4th root.
    fn fraction_power(&self, top: i32, bottom: u32) -> Option<Self> {
        // Why: A bottom with a larger prime would need one long root. The binary way is shorter.
        if small_factors(bottom).any(|degree| degree > LARGEST_ROOT) {
            return None;
        }
        // Why: Keeping x^77 for x^0.385 costs thirty times what enclosing it does.
        if bottom <= LARGEST_ROOT {
            if let Some(raised) = self.raised(top) {
                return Some(raised.rooted(bottom));
            }
        }
        let root = self.enclosed_root(bottom);
        root.tightened().raised(top)
    }

    fn hull(&self, other: &Self) -> Self {
        Self::Between(self.ends().0, other.ends().1)
    }

    // Why: The exponent in binary. Each place above the point squares, each below takes a root.
    fn enclosed_power(&self, exponent: &Exact) -> Result<Self, Refusal> {
        if exponent.is_zero() {
            return Ok(Self::fraction(1, 1));
        }
        let (places, more) = exponent.scaled_whole(KEPT);
        let digit = |place: i64| places.0.get((place / 32) as usize).is_some_and(|limb| limb >> (place % 32) & 1 == 1);
        let one = Self::fraction(1, 1);
        let mut power = one.clone();
        for place in (KEPT..places.bits()).rev() {
            power = power.times(&power).tightened();
            if digit(place) {
                power = power.times(self).tightened();
            }
            // Why: Squaring moves away from 1 on one side only, so nothing brings this back.
            power.within_reach().map_err(|beyond| match (beyond, exponent.negative) {
                (Refusal::TooLarge, true) => Refusal::TooSmall,
                (Refusal::TooSmall, true) => Refusal::TooLarge,
                (other, _) => other,
            })?;
        }
        let mut root = self.clone();
        let last = if more { Some(0) } else { (0..KEPT).find(|place| digit(*place)) };
        for place in (last.unwrap_or(KEPT)..KEPT).rev() {
            root = root.enclosed_root(2);
            if digit(place) {
                power = power.times(&root).tightened();
            }
        }
        if more {
            power = power.times(&one.either(&root, false).hull(&one.either(&root, true)));
        }
        if exponent.negative { power.reciprocal().ok_or(Refusal::Unresolved) } else { Ok(power) }
    }

    fn tightened(self) -> Self {
        let (low, high) = self.ends();
        Self::Between(low.outward(false), high.outward(true))
    }

    fn within_reach(&self) -> Result<(), Refusal> {
        let (low, high) = self.ends();
        let size = |end: &Exact| end.numerator.bits() - end.denominator.bits();
        match (size(&low), size(&high)) {
            (2_000.., _) => Err(Refusal::TooLarge),
            (_, ..=-2_000) => Err(Refusal::TooSmall),
            // Why: Ends this far apart say nothing, and squaring them on would never stop growing.
            (..=-2_000, _) | (_, 2_000..) => Err(Refusal::Unresolved),
            _ => Ok(()),
        }
    }

    pub(super) fn nearest(&self) -> f64 {
        self.plain().ends().0.nearest()
    }

    // Why: Both ends must give one number, and a plain one must not be 1 unless it is known to be.
    pub(super) fn settles(&self, plain: bool) -> bool {
        let own = self.plain();
        if let Self::Root(_, 1) = own {
            return true;
        }
        let (low, high) = own.ends();
        let near = low.nearest();
        near == high.nearest() && (!plain || near != 1.0 || own.order(&Self::fraction(1, 1)).is_some())
    }

    // Why: Ends this close give a value right to 1 part in 10^18. Wider ones give none.
    fn is_close(&self) -> bool {
        let Self::Between(low, high) = self else {
            return true;
        };
        let width = high.plus(&low.clone().negated()).times(&Exact::fraction(1 << 60, 1));
        let size = |end: &Exact| Exact { negative: false, ..end.clone() };
        low.sign() == high.sign() && width.order(&size(low)).is_le() && width.order(&size(high)).is_le()
    }

    pub(super) fn in_range(self) -> Result<Self, Refusal> {
        if !self.is_close() {
            return Err(Refusal::Unresolved);
        }
        let (value, degree) = match &self {
            Self::Root(value, degree) => (value, i64::from(*degree)),
            Self::Between(low, _) => (low, 1),
        };
        if value.is_zero() || (value.numerator.bits() - value.denominator.bits()).abs() < 1_000 * degree {
            return Ok(self);
        }
        let near = self.nearest();
        if !near.is_finite() {
            Err(Refusal::TooLarge)
        } else if !near.is_normal() {
            Err(Refusal::TooSmall)
        } else {
            Ok(self)
        }
    }

    pub(super) fn whole(&self) -> bool {
        match &self.plain() {
            Self::Root(value, 1) => value.clone().reduced().denominator == Natural::new(1),
            _ => false,
        }
    }

    fn either(&self, other: &Self, greatest: bool) -> Self {
        let ((low, high), (its_low, its_high)) = (self.ends(), other.ends());
        let pick = |a: Exact, b: Exact| if a.order(&b).is_gt() == greatest { a } else { b };
        Self::Between(pick(low, its_low), pick(high, its_high))
    }

    pub(super) fn small_fraction(&self, largest: i64) -> Option<(i64, i64)> {
        let Self::Root(value, 1) = self.plain() else {
            return None;
        };
        let value = value.reduced();
        let part = |of: &Natural| {
            let small = of.0.first().copied().map_or(0, i64::from);
            (of.0.len() <= 1 && small <= largest).then_some(small)
        };
        let (top, bottom) = (part(&value.numerator)?, part(&value.denominator)?);
        Some((if value.negative { -top } else { top }, bottom))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn division_gives_back_what_it_divided() {
        let limbs = [0, 1, 2, 0x7fff_ffff, 0x8000_0000, 0xffff_fffe, 0xffff_ffff];
        let mut numbers = Vec::new();
        for a in limbs {
            for b in limbs {
                for c in limbs {
                    numbers.push(Natural::trimmed(vec![a, b, c]));
                    numbers.push(Natural::trimmed(vec![c, 0, b, a, u32::MAX]));
                }
            }
        }
        for dividend in &numbers {
            for divisor in numbers.iter().filter(|number| !number.is_zero()) {
                let (quotient, rest) = dividend.divided(divisor);
                assert!(rest.order(divisor).is_lt());
                assert_eq!(quotient.times(divisor).plus(&rest), *dividend);
            }
        }
    }

    #[test]
    fn a_whole_root_is_the_largest_that_fits() {
        for degree in [2, 3, 7, 64] {
            for number in [1, 2, 63, 1 << 40, u128::MAX] {
                let number = Natural::new(number).raised(5);
                let root = number.whole_root(degree);
                assert!(root.raised(degree).order(&number).is_le());
                assert!(root.plus(&Natural::new(1)).raised(degree).order(&number).is_gt());
            }
        }
    }
}

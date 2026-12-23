//! Exact arithmetic on the numbers a person writes and the definitions of units.

use std::cmp::Ordering;

use open_pipe_stress_canonical_json::ecma_number_to_string;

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

    fn shifted(&self, bits: usize) -> Self {
        let mut limbs = vec![0; bits / 32];
        let small = bits % 32;
        let mut carry = 0_u64;
        for limb in &self.0 {
            let wide = (u64::from(*limb) << small) | carry;
            limbs.push(wide as u32);
            carry = wide >> 32;
        }
        limbs.push(carry as u32);
        Self::trimmed(limbs)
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
    pub(super) fn written(value: f64) -> Self {
        let text = ecma_number_to_string(value.abs());
        let (digits, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        let places = digits.split_once('.').map_or(0, |(_, places)| places.len() as i32);
        let digits = digits.bytes().filter(u8::is_ascii_digit).fold(0_u128, |sum, digit| {
            sum * 10 + u128::from(digit - b'0')
        });
        let power = exponent.parse::<i32>().unwrap_or_default() - places;
        let mut written = Self::fraction(digits, 1).times(&Self::fraction(10, 1).raised(power));
        written.negative = value < 0.0;
        written
    }

    pub(super) fn times(&self, other: &Self) -> Self {
        Self {
            negative: self.negative != other.negative,
            numerator: self.numerator.times(&other.numerator),
            denominator: self.denominator.times(&other.denominator),
        }
    }

    pub(super) fn reciprocal(self) -> Self {
        Self { numerator: self.denominator, denominator: self.numerator, ..self }
    }

    pub(super) fn raised(&self, power: i32) -> Self {
        let (mut result, mut square) = (Self::fraction(1, 1), self.clone());
        let mut left = power.unsigned_abs();
        while left > 0 {
            if left % 2 == 1 {
                result = result.times(&square);
            }
            square = square.times(&square);
            left /= 2;
        }
        if power < 0 { result.reciprocal() } else { result }
    }

    pub(super) fn negated(mut self) -> Self {
        self.negative = !self.negative;
        self
    }

    pub(super) fn size(mut self) -> Self {
        self.negative = false;
        self
    }

    pub(super) fn plus(&self, other: &Self) -> Self {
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

    pub(super) fn is_zero(&self) -> bool {
        self.numerator.is_zero()
    }

    pub(super) fn order(&self, other: &Self) -> Ordering {
        let difference = self.plus(&other.clone().negated());
        match (difference.is_zero(), difference.negative) {
            (true, _) => Ordering::Equal,
            (false, true) => Ordering::Less,
            (false, false) => Ordering::Greater,
        }
    }

    // Why: Only results of full precision are rounded correctly. Callers refuse smaller ones.
    pub(super) fn nearest(&self) -> f64 {
        if self.is_zero() {
            return 0.0;
        }
        // Why: the quotient then has 64 or 65 bits, so its last bit can hold the remainder.
        let shift = 64 + self.denominator.bits() - self.numerator.bits();
        let size = shift.unsigned_abs() as usize;
        let (mut rest, divisor) = if shift < 0 {
            (self.numerator.clone(), self.denominator.shifted(size))
        } else {
            (self.numerator.shifted(size), self.denominator.clone())
        };
        let mut quotient = 0_u128;
        for bit in (0..=65).rev() {
            let part = divisor.shifted(bit);
            if !rest.order(&part).is_lt() {
                rest = rest.minus(&part);
                quotient |= 1 << bit;
            }
        }
        quotient |= u128::from(!rest.is_zero());
        let half = (-shift / 2) as i32;
        let other = (-shift) as i32 - half;
        let value = quotient as f64 * 2_f64.powi(half) * 2_f64.powi(other);
        if self.negative { -value } else { value }
    }
}

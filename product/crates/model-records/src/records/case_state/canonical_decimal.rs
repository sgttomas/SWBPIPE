//! Exact decimal identities of authored temperatures. These use the same
//! closest shortest digits and ties-to-even rule as the model itself.

use open_pipe_stress_units::UnitId;

/// D of the integer form: every admitted kelvin value is N / D.
pub const KELVIN_DENOMINATOR: i128 = 9 * 10i128.pow(24);

/// ±`digits`·10^`exponent`, with `digits` not divisible by 10; zero is `0`·10^0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanonicalDecimal {
    pub negative: bool,
    pub digits: u64,
    pub exponent: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanonicalError {
    NonFinite,
    /// Outside |v| <= 10^6 with e >= -24.
    RangeUnsupported,
}

/// Recover the significant digits and their exponent before applying an
/// affine conversion. A comparison of rounded kelvin values can conflate
/// distinct inputs.
pub fn canonical_decimal(value: f64) -> Result<CanonicalDecimal, CanonicalError> {
    if !value.is_finite() {
        return Err(CanonicalError::NonFinite);
    }
    if value.abs() > 1e6 {
        return Err(CanonicalError::RangeUnsupported);
    }
    if value == 0.0 {
        return Ok(CanonicalDecimal { negative: false, digits: 0, exponent: 0 });
    }
    let mut buffer = ryu::Buffer::new();
    let (digits, leading) = crate::shortest_digits(buffer.format_finite(value.abs()));
    let exponent = leading + 1 - digits.len() as i32;
    if exponent < -24 {
        return Err(CanonicalError::RangeUnsupported);
    }
    Ok(CanonicalDecimal {
        negative: value.is_sign_negative(),
        digits: digits.parse().expect("finite binary64 has at most 17 significant digits"),
        exponent,
    })
}

/// N of the exact kelvin value N / `KELVIN_DENOMINATOR` of a canonical decimal
/// in an absolute-temperature unit's exact affine definition; `None` for a unit
/// without one.
pub fn kelvin_numerator(decimal: CanonicalDecimal, unit: UnitId) -> Option<i128> {
    // M = m·10^(e+24); the domain keeps e + 24 >= 0 and |M| <= 10^30.
    let magnitude = decimal.digits as i128 * 10i128.pow((decimal.exponent + 24) as u32);
    let m = if decimal.negative {
        -magnitude
    } else {
        magnitude
    };
    let offset = 10i128.pow(22);
    match unit {
        UnitId::Kelvin => Some(9 * m),
        UnitId::DegreeCelsius => Some(9 * (m + 27315 * offset)),
        UnitId::DegreeFahrenheit => Some(5 * (m + 45967 * offset)),
        UnitId::DegreeRankine => Some(5 * m),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (negative, digits, exponent) of a decimal text, trailing zeros stripped.
    fn parse(text: &str) -> CanonicalDecimal {
        let (negative, text) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (mantissa, exponent) = text.split_once('e').unwrap_or((text, "0"));
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let mut digits: u64 = format!("{whole}{fraction}").parse().unwrap();
        let mut exponent = exponent.parse::<i32>().unwrap() - fraction.len() as i32;
        if digits == 0 {
            return CanonicalDecimal {
                negative: false,
                digits: 0,
                exponent: 0,
            };
        }
        while digits % 10 == 0 {
            digits /= 10;
            exponent += 1;
        }
        CanonicalDecimal {
            negative,
            digits,
            exponent,
        }
    }

    #[test]
    fn w17_ties_and_the_power_of_two_lower_end_take_the_canonical_decimal() {
        // Rust's `{:e}` prints ...813e-3, ...1563e-3 and ...7313e-8 for the first three.
        for (bits, canonical) in [
            (0x3f80010000000000u64, "0.007814407348632812"),
            (0x3f50640000000000, "0.0010004043579101562"),
            (0x3e60000000000000, "2.9802322387695312e-08"),
            // 2^-24: B = 2^52, so the lower half gap is half the upper.
            (0x3e70000000000000, "5.960464477539063e-08"),
        ] {
            let value = f64::from_bits(bits);
            assert_eq!(
                canonical_decimal(value),
                Ok(parse(canonical)),
                "{bits:016x}"
            );
            assert_eq!(
                canonical_decimal(-value),
                Ok(CanonicalDecimal {
                    negative: true,
                    ..parse(canonical)
                })
            );
        }
    }

    #[test]
    fn the_domain_is_refused_by_name_at_both_edges() {
        let range = Err(CanonicalError::RangeUnsupported);
        let above = f64::from_bits(1e6f64.to_bits() + 1);
        assert_eq!(canonical_decimal(1e6), Ok(parse("1e6")));
        assert_eq!(canonical_decimal(-1e6), Ok(parse("-1e6")));
        assert_eq!(canonical_decimal(above), range);
        assert_eq!(canonical_decimal(-above), range);
        assert_eq!(canonical_decimal(2f64.powi(20)), range);
        assert_eq!(canonical_decimal(1e300), range);
        // e = -24 is inside; e = -25 is outside, at any magnitude.
        assert_eq!(canonical_decimal(1e-24), Ok(parse("1e-24")));
        assert_eq!(canonical_decimal(9.99e-22), Ok(parse("9.99e-22")));
        assert_eq!(canonical_decimal(1e-25), range);
        assert_eq!(canonical_decimal(1.5e-24), range);
        assert_eq!(
            canonical_decimal(1.23456789012345e-10),
            Ok(parse("1.23456789012345e-10"))
        );
        assert_eq!(canonical_decimal(1.234567890123456e-10), range);
        assert_eq!(canonical_decimal(2f64.powi(-80)), range);
        assert_eq!(canonical_decimal(f64::MIN_POSITIVE), range);
        assert_eq!(canonical_decimal(f64::NAN), Err(CanonicalError::NonFinite));
        assert_eq!(
            canonical_decimal(f64::INFINITY),
            Err(CanonicalError::NonFinite)
        );
        assert_eq!(canonical_decimal(-0.0), Ok(parse("0")));
    }

    #[test]
    fn integer_form_follows_each_unit_affine_definition() {
        let n = |text: &str, unit| kelvin_numerator(parse(text), unit).unwrap();
        let d = KELVIN_DENOMINATOR;
        assert_eq!(n("293.15", UnitId::Kelvin), 29315 * d / 100);
        assert_eq!(n("20", UnitId::DegreeCelsius), 29315 * d / 100);
        assert_eq!(n("527.67", UnitId::DegreeRankine), 29315 * d / 100);
        assert_eq!(n("68", UnitId::DegreeFahrenheit), 29315 * d / 100);
        assert_eq!(n("1e-24", UnitId::Kelvin), 9);
        assert_eq!(
            n("-1e6", UnitId::DegreeFahrenheit),
            5 * (-10i128.pow(30) + 45967 * 10i128.pow(22))
        );
        assert_eq!(kelvin_numerator(parse("1"), UnitId::Meter), None);
    }

    /// §1.5.1's rounding step at its named rows: exact zero is +0.0, the width
    /// regression (N = 9, shifted numerator 9·2^132, above `i128`), a ratio whose
    /// first quotient reaches 2^53, and the round-up that carries into the next
    /// binade.
    /// Python `repr` of tie binaries and random binary64 values in the domain,
    /// written by `tools/fixtures/temperature_canonical_decimal_corpus.py`.
    #[test]
    fn corpus_matches_python_repr() {
        let corpus = include_str!(
            "../../../tests/fixtures/temperature_identity/canonical_decimal_repr_corpus.txt"
        );
        let mut rows = 0;
        for line in corpus.lines().filter(|line| !line.starts_with('#')) {
            let (bits, repr) = line.split_once(' ').unwrap();
            let value = f64::from_bits(u64::from_str_radix(bits, 16).unwrap());
            assert_eq!(canonical_decimal(value), Ok(parse(repr)), "{bits} {repr}");
            rows += 1;
        }
        assert!(rows >= 4000, "{rows}");
    }
}

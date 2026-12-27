//! A declaration describes a case. A combination can change what a sign means.
use super::{frame::Field, stored::Cells, Combination, Declaration, Negative};
use std::borrow::Cow;

fn derived(basis: &str, kind: &Declaration) -> bool {
    matches!(basis, "combination" | "envelope")
        && !matches!(kind.combine, Combination::Separate | Combination::State)
}

// Why: The inventory knows only the basis and kind. The drawing checks the same
// statement against it and reads the individual conventions from the entries.
pub(super) fn group<'a>(basis: &str, kind: &'a Declaration) -> Cow<'a, str> {
    if !derived(basis, kind) {
        return Cow::Borrowed(&kind.sign);
    }
    if kind.negative == Negative::Never {
        return Cow::Owned(format!(
            "{} Do not infer a simultaneous load or shape.",
            kind.sign
        ));
    }
    Cow::Owned(format!(
        "Check each row. Unsigned values have no direction. Different sources can govern different components. The following applies only to signed values. {}",
        kind.sign
    ))
}

#[derive(Clone, Copy, PartialEq)]
enum Operation {
    AbsoluteSum,
    Srss,
    Linear,
    Difference,
    Envelope,
}

fn operation(basis: &str, method: &str, sign: &str) -> Option<Operation> {
    use Operation::*;
    let stated = match method {
        "explicit_user_absolute_sum" => Some(AbsoluteSum),
        "explicit_user_srss" => Some(Srss),
        "explicit_user_linear_combination" => Some(Linear),
        "explicit_user_result_state_subtraction" => Some(Difference),
        "explicit_user_range_envelope" => Some(Envelope),
        _ => None,
    };
    // Why: Stress rows keep their recovery and section basis. The producer's
    // sign convention still identifies the operation on those rows.
    let recorded = if sign.starts_with("unsigned value: the absolute sum") {
        Some(AbsoluteSum)
    } else if sign.starts_with("unsigned value: the square root of the sum of squares") {
        Some(Srss)
    } else if sign.starts_with("positive value follows explicit user linear combination") {
        Some(Linear)
    } else if sign.starts_with("positive value follows explicit user result-state subtraction") {
        Some(Difference)
    } else if sign.starts_with("value is the ") && sign.contains(" mode-selected source result") {
        Some(Envelope)
    } else {
        None
    };
    let method = match (stated, recorded) {
        (Some(a), Some(b)) if a != b => return None,
        (Some(Linear | Difference), None) => return None,
        _ => stated.or(recorded),
    };
    if basis == "envelope" {
        return method.is_none_or(|op| op == Envelope).then_some(Envelope);
    }
    method
}

fn envelope(sign: &str, kind: &Declaration) -> String {
    let selection = match sign
        .strip_prefix("value is the ")
        .and_then(|s| s.split_once(" mode-selected source result"))
    {
        Some(("max", _)) => "Maximum",
        Some(("min", _)) => "Minimum",
        Some(("max_abs", _)) => "Largest absolute value",
        Some(("min_abs", _)) => "Smallest absolute value",
        _ => {
            let sense = if kind.negative == Negative::Never {
                kind.sign.as_str()
            } else {
                "Do not infer a direction."
            };
            return format!("Envelope. The selection method is unclear. {sense} Do not infer a simultaneous load or shape.");
        }
    };
    format!(
        "Envelope. {selection} for this row, keeping the source sign. Different sources can govern each row. Do not infer a simultaneous load or shape. {}",
        kind.sign
    )
}

pub(super) fn reading<'a>(
    kind: &'a Declaration,
    row: impl Cells<'a>,
) -> Result<Cow<'a, str>, String> {
    use Operation::*;
    let basis = row.text(Field::BasisType)?;
    if !derived(basis, kind) {
        return Ok(Cow::Borrowed(&kind.sign));
    }
    let sign = row.text(Field::Sign)?;
    let description = match operation(basis, row.text(Field::Method)?, sign) {
        Some(AbsoluteSum) => return Ok(Cow::Borrowed("Absolute sum. Unsigned value with no direction. The components do not establish a simultaneous load or displaced shape.")),
        Some(Srss) => return Ok(Cow::Borrowed("Square root of the sum of squares (SRSS). Unsigned value with no direction. The components do not establish a simultaneous load or displaced shape.")),
        Some(Envelope) => return Ok(Cow::Owned(envelope(sign,kind))),
        Some(Difference) if sign.contains("at the operating support status") =>
            "Operating minus sustained difference with supports held at operating status. The held reactions may be inadmissible. This does not establish equilibrium.",
        Some(Difference) if sign.contains("operating minus sustained") =>
            "Operating minus sustained difference using each solution's own support states. This does not establish equilibrium.",
        Some(Difference) => "Difference (minuend minus subtrahend). This does not establish equilibrium.",
        Some(Linear) if sign.contains("a solved state plus derived differences or bounds") =>
            "Linear combination of a solved state with differences or bounds. This does not establish equilibrium.",
        Some(Linear) => "Linear combination of factored values.",
        None if kind.negative == Negative::Never => return Ok(Cow::Owned(format!(
            "{} The operation is unstated or unclear. Do not infer a simultaneous load or shape.", kind.sign
        ))),
        None => return Ok(Cow::Borrowed("The combination's sign convention is unclear. Do not infer direction or a simultaneous load or shape.")),
    };
    if kind.negative == Negative::Never {
        return Ok(Cow::Owned(format!("{description} {}", kind.sign)));
    }
    // Why: A sum with an SRSS operand can carry the same outer convention
    // as a sum of cases. Source links alone cannot establish their methods.
    Ok(Cow::Owned(format!(
        "{description} Unsigned inputs cannot establish a direction or a simultaneous load or shape. This convention applies to signed inputs only. {}",
        kind.sign
    )))
}

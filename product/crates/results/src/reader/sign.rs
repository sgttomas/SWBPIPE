//! A declaration describes a case. A combination can change what a sign means.
use super::{frame::Field, stored::Cells, Combination, Declaration, Negative, Section};
use std::borrow::Cow;
use std::cmp::Ordering;

fn derived(basis: Option<&str>, kind: &Declaration) -> bool {
    !matches!(basis, None | Some("load_case"))
        && !matches!(kind.combine, Combination::Separate | Combination::State)
}

// Why: The drawing and inventory must agree without the inventory reading individual rows.
pub(super) fn group<'a>(basis: Option<&str>, kind: &'a Declaration) -> Cow<'a, str> {
    if !derived(basis, kind) {
        return Cow::Borrowed(&kind.sign);
    }
    if !matches!(basis, Some("combination" | "envelope")) {
        return Cow::Borrowed(UNCLEAR);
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

const UNCLEAR: &str =
    "The sign convention is unclear. Do not infer direction or a simultaneous load or shape.";

#[derive(Clone, Copy, PartialEq)]
enum Operation {
    AbsoluteSum,
    Srss,
    Linear,
    Difference,
    Envelope,
}

fn operation(basis: &str, method: &str, sign: &str, section: Section) -> Option<Operation> {
    use Operation::*;
    let stated = match method {
        "explicit_user_absolute_sum" => Some(AbsoluteSum),
        "explicit_user_srss" => Some(Srss),
        "explicit_user_linear_combination" => Some(Linear),
        "explicit_user_result_state_subtraction" => Some(Difference),
        "explicit_user_range_envelope" => Some(Envelope),
        _ if section != Section::NotApplicable
            && matches!(
                method.split_once("; section_basis="),
                Some((recovery, "nominal_section" | "mill_section" | "reduced_section"))
                    if !recovery.trim().is_empty() && !recovery.starts_with("explicit_user_")
            ) =>
        {
            None
        }
        _ => return None,
    };
    // Why: Stress rows can retain the recovery and section basis while their sign states the operation.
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

// Why: The stored sort allowance cannot cover a copy of every displayed statement.
#[derive(Clone, Copy, Debug)]
pub(super) struct Statement<'a>([&'a str; 3]);

impl Statement<'_> {
    pub(super) fn text(self) -> String {
        self.0.concat()
    }

    pub(super) fn compare(&self, other: &Self) -> Ordering {
        if self.0 == other.0 {
            return Ordering::Equal;
        }
        // Why: Different splits of the same statement must compare equal.
        let bytes = |parts: Self| parts.0.into_iter().flat_map(str::bytes);
        bytes(*self).cmp(bytes(*other))
    }
}

fn envelope<'a>(sign: &str, kind: &'a Declaration) -> Statement<'a> {
    let selection = match sign
        .strip_prefix("value is the ")
        .and_then(|s| s.split_once(" mode-selected source result"))
    {
        Some(("max", _)) => "Envelope. Maximum",
        Some(("min", _)) => "Envelope. Minimum",
        Some(("max_abs", _)) => "Envelope. Largest absolute value",
        Some(("min_abs", _)) => "Envelope. Smallest absolute value",
        _ => {
            let sense = if kind.negative == Negative::Never {
                kind.sign.as_str()
            } else {
                "Do not infer a direction."
            };
            return Statement([
                "Envelope. The selection method is unclear. ",
                sense,
                " Do not infer a simultaneous load or shape.",
            ]);
        }
    };
    // Why: Source links name candidates without identifying the winner or its sign convention.
    let meaning = if kind.negative == Negative::Never {
        " selected independently for this row. Different sources can govern each row. Do not infer a simultaneous load or shape. "
    } else {
        " for this row, keeping the source sign. Different sources can govern each row. An unsigned source has no direction. Do not infer a simultaneous load or shape. This convention applies only to signed sources. "
    };
    Statement([selection, meaning, &kind.sign])
}

pub(super) fn reading<'a, 'r>(
    kind: &'a Declaration,
    row: impl Cells<'r>,
) -> Result<Statement<'a>, String> {
    use Operation::*;
    let basis = row.optional_text(Field::BasisType)?;
    let convention = &kind.sign;
    if !derived(basis, kind) {
        return Ok(Statement([convention, "", ""]));
    }
    let Some(basis @ ("combination" | "envelope")) = basis else {
        return Ok(Statement([UNCLEAR, "", ""]));
    };
    let sign = row.text(Field::Sign)?;
    let method = row.text(Field::Method)?;
    if basis == "combination"
        && method == "held_status_operand"
        && sign.contains("held-status operand of ")
    {
        return Ok(Statement([
            "Held operand. The subtrahend loads were solved with supports held at the minuend's final status. ",
            convention, ""
        ]));
    }
    let op = operation(basis, method, sign, kind.section);
    let description = match op {
        Some(AbsoluteSum) => "Absolute sum.",
        Some(Srss) => "Square root of the sum of squares (SRSS).",
        Some(Envelope) => return Ok(envelope(sign,kind)),
        Some(Difference) if sign.contains("at the operating support status") =>
            "Operating minus sustained difference with supports held at operating status. The held reactions may be inadmissible. This does not establish equilibrium.",
        Some(Difference) if sign.contains("operating minus sustained") =>
            "Operating minus sustained difference using each solution's own support states. This does not establish equilibrium.",
        Some(Difference) => "Difference (minuend minus subtrahend). This does not establish equilibrium.",
        Some(Linear) if sign.contains("a solved state plus derived differences or bounds") =>
            "Linear combination of a solved state with differences or bounds. This does not establish equilibrium.",
        Some(Linear) => "Linear combination of factored values.",
        None if basis == "envelope" => return Ok(envelope("",kind)),
        None if kind.negative == Negative::Never => return Ok(Statement([
            convention, " The operation is unstated or unclear. Do not infer a simultaneous load or shape.", ""
        ])),
        None => return Ok(Statement([UNCLEAR, "", ""])),
    };
    if matches!(op, Some(AbsoluteSum | Srss)) {
        let (sense, detail) = if kind.combine == Combination::Magnitude {
            (" The value is the norm of the combined components. Unsigned value with no direction. The components do not establish a simultaneous load or displaced shape. ", convention.as_str())
        } else {
            (" Unsigned value with no direction. The components do not establish a simultaneous load or displaced shape.", "")
        };
        return Ok(Statement([description, sense, detail]));
    }
    // Why: The outer operation cannot distinguish load cases from SRSS or envelope inputs.
    macro_rules! input_limits {
        () => {
            " Unsigned inputs have no direction. Different sources can govern different components. In either case, do not infer a simultaneous load or displaced shape. "
        };
    }
    let meaning = if kind.combine == Combination::Magnitude {
        concat!(" The value is the norm of the combined components.", input_limits!())
    } else if kind.negative == Negative::Never {
        input_limits!()
    } else {
        concat!(input_limits!(), "This convention applies only to signed inputs. ")
    };
    Ok(Statement([description, meaning, convention]))
}

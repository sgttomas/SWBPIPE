//! The discrimination check of R1's value controls (T3 D1 §4.10; plan §8): each
//! frozen control value through the exact predicate against its case's reference row,
//! from the case files alone (no solve). Moved unchanged from the kernel lane's
//! `lane.rs` when the lane left the build with the retained-precision route (R-1).
use crate::cases::{Case, ControlKind};
use crate::compare::ControlTally;
use crate::exact::{self, Exact};
use std::collections::BTreeMap;

/// The discrimination check of a case's value controls, against its reference
/// rows (plan §8). Outcome controls are decided by `run_case`.
pub fn value_controls(case: &Case) -> ControlTally {
    let rows: BTreeMap<&str, &crate::cases::Row> =
        case.rows.iter().map(|r| (r.key.as_str(), r)).collect();
    let mut t = ControlTally::default();
    for c in &case.controls {
        let ControlKind::Value(values) = &c.kind else {
            continue;
        };
        let fails = values.iter().any(|(key, v)| {
            let row = rows
                .get(key.as_str())
                .unwrap_or_else(|| panic!("{}: control {} names {key}", case.id, c.id));
            let exp = Exact::parse_decimal(&row.expected).unwrap();
            let scale = Exact::parse_decimal(case.scale_of(row)).unwrap();
            // A control's value (a magnitude too) is compared as a value.
            let obs = Exact::parse_decimal(v).unwrap();
            !exact::predicate(&obs, &exp, &scale)
        });
        let name = format!("{}:{}", case.id, c.id);
        match (c.discriminates, fails) {
            (true, true) => t.discriminated += 1,
            (true, false) => t.undiscriminated.push(name),
            (false, false) => t.non_discriminating += 1,
            (false, true) => {
                t.non_discriminating += 1;
                t.unexpectedly_failing.push(name);
            }
        }
    }
    t
}

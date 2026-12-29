//! Compare actions in model axes after the copy's motion. A missing action cannot cover one.
use super::super::{
    creation::{normalized, Range},
    explicit_weight,
    motion::{measured, Point, AXIS_ROUNDOFF},
    weight::unit,
    Model, Record,
};
use crate::editor::{component, support};
use crate::geometry_operations::{add, cross, dot, scale, sub};
use open_pipe_stress_units::Dimension;
use std::collections::BTreeMap;

fn parallel(a: Point, b: Point) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() <= AXIS_ROUNDOFF)
}

fn product(a: f64, b: f64) -> Option<f64> {
    let value = a * b;
    (value.is_finite() && (value != 0. || a == 0. || b == 0.)).then_some(value)
}

fn action(row: &Record) -> Option<[Point; 2]> {
    let vector = |group: &str, dim| {
        let mut v = [0.; 3];
        for (n, axis) in v.iter_mut().zip(["x", "y", "z"]) {
            let key = format!("{group}_{axis}");
            if row.entered(&key).is_some() {
                *n = normalized(row, &key, dim, Range::Signed).ok()?;
            }
        }
        Some(v)
    };
    let force = vector("force", Dimension::Force)?;
    let moment = vector("moment", Dimension::Moment)?;
    component::vector(row, "eccentricity", false).ok()?;
    let arm = vector("eccentricity", Dimension::Length)?;
    // Why: Missing a nonzero term in the cross product can reverse or cancel the nodal moment.
    for i in 0..3 {
        product(arm[i], force[(i + 1) % 3])?;
        product(arm[i], force[(i + 2) % 3])?;
    }
    let total = add(moment, cross(arm, force));
    total
        .iter()
        .all(|x| x.is_finite())
        .then_some([force, total])
}

pub(super) fn same_action(kept: &Record, copy: &Record) -> bool {
    if kept.kind != copy.kind
        || explicit_weight(kept) != explicit_weight(copy)
        || [kept, copy].iter().any(|r| r.text("axes") != Some("model"))
    {
        return false;
    }
    let Some((held, required)) = action(kept).zip(action(copy)) else {
        return false;
    };
    let mut acts = false;
    for (here, incoming) in held.into_iter().zip(required) {
        if let Some(v) = unit(incoming) {
            acts = true;
            if !unit(here).is_some_and(|w| parallel(v, w)) {
                return false;
            }
        }
    }
    acts
}

struct Axis {
    rotational: bool,
    vector: Point,
    both: bool,
    stiffness: Option<f64>,
}

impl Axis {
    fn covers(&self, other: &Self) -> bool {
        if self.rotational != other.rotational || (!self.both && other.both) {
            return false;
        }
        if let Some(k) = self.stiffness {
            if !other.stiffness.is_some_and(|needed| k >= needed) {
                return false;
            }
        }
        parallel(self.vector, other.vector)
            || (self.both && parallel(self.vector, other.vector.map(|v| -v)))
    }

    fn held_by(&self, held: &[Axis]) -> bool {
        if held.iter().any(|axis| axis.covers(self)) {
            return true;
        }
        // Why: One rigid guide can hold a whole plane. Its named axes are orthogonal.
        let mut residual = self.vector;
        for axis in held
            .iter()
            .filter(|a| a.both && a.stiffness.is_none() && self.rotational == a.rotational)
        {
            residual = sub(residual, scale(axis.vector, dot(axis.vector, residual)));
        }
        parallel(residual, [0.; 3])
    }
}

fn axes(row: &Record) -> Option<Vec<Axis>> {
    let mut axes = Vec::new();
    let family = row.text("family")?;
    let sense = row.text("sense");
    let both = sense.is_none() || sense == Some("both");
    // Why: A rest names the reaction's sign, a gap the displacement that closes it.
    let reverse = (sense == Some("negative")) ^ (family == "gap");
    let directed = measured(row, "direction", Dimension::Dimensionless)
        .ok()?
        .and_then(|v| unit(v.vector));
    let stiffness = |key: &str, dim| normalized(row, key, dim, Range::Positive).ok();
    let restraints = row.list("restraints")?;
    let spring = matches!(
        family,
        "linear_spring" | "spring_hanger" | "variable_spring_hanger"
    );
    let mut add = |axis: Option<&str>, vector: Point| -> Option<()> {
        let rotational = axis.is_some_and(|key| key.starts_with('R'));
        let k = if rotational && row.quantity("rotational_stiffness").is_some() {
            Some(stiffness(
                "rotational_stiffness",
                Dimension::RotationalStiffness,
            )?)
        } else if family == "snubber" && row.text("snubber_response") == Some("elastic") {
            Some(stiffness("snubber_stiffness", Dimension::LinearStiffness)?)
        } else if spring {
            // Why: A spring's other listed restraints do not act as rigid stops.
            if rotational || (axis.is_some() && axis != row.text("stiffness_axis")) {
                return Some(());
            }
            Some(stiffness("spring_stiffness", Dimension::LinearStiffness)?)
        } else {
            None
        };
        axes.push(Axis {
            rotational,
            vector: if reverse { vector.map(|v| -v) } else { vector },
            both,
            stiffness: k,
        });
        Some(())
    };
    if let Some(v) = directed {
        add(None, v)?;
    }
    let extra = row.text("stiffness_axis").filter(|_| spring);
    for axis in restraints
        .iter()
        .map(String::as_str)
        .chain(extra.filter(|s| !restraints.iter().any(|a| a == s)))
    {
        if directed.is_some() && axis.starts_with('U') {
            continue;
        }
        let vector = match axis {
            "UX" | "RX" => [1., 0., 0.],
            "UY" | "RY" => [0., 1., 0.],
            "UZ" | "RZ" => [0., 0., 1.],
            _ => return None,
        };
        add(Some(axis), vector)?;
    }
    (!axes.is_empty()).then_some(axes)
}

pub(super) fn bearing(model: &Model, shoe: &Record, normal: &Record) -> bool {
    let translation = |row: &Record| match row.list("restraints")? {
        [axis] if axis.starts_with('U') && !support::direction(row).ok()? => Some(axis.clone()),
        _ => None,
    };
    shoe.text("node") == normal.text("node")
        && shoe.text("normal_support") == Some(&normal.id)
        && translation(shoe)
            .zip(translation(normal))
            .is_some_and(|(a, b)| a != b)
        && support::check(model, shoe).is_ok()
        && support::check(model, normal).is_ok()
}

fn friction(model: &Model, row: &Record) -> Option<(Option<String>, f64)> {
    let coefficient = normalized(
        row,
        "friction_coefficient",
        Dimension::Dimensionless,
        Range::Nonnegative,
    )
    .ok()?;
    if let Some(id) = row.text("normal_support") {
        return bearing(model, row, model.get(id)?).then(|| (Some(id.into()), coefficient));
    }
    let force = normalized(row, "reference_load", Dimension::Force, Range::Nonnegative).ok()?;
    Some((None, product(coefficient, force)?))
}

type Settings<'a> = BTreeMap<&'a str, (&'a str, Option<&'a super::Datum>)>;

fn choices<'a>(model: &'a Model, row: &Record) -> Option<Settings<'a>> {
    let mut result = BTreeMap::new();
    for choice in model
        .records()
        .records
        .iter()
        .filter(|r| r.kind == "support_choice" && r.text("support") == Some(&row.id))
    {
        let case = choice.text("case")?;
        let state = choice.text("behaviour")?;
        let friction = choice.entered("friction_override");
        if state != "as_designed" || friction.is_some() {
            result.insert(case, (state, friction));
        }
    }
    Some(result)
}

fn comparable(model: &Model, row: &Record) -> Option<f64> {
    match row.text("family")? {
        "constant_effort_support" | "undefined" => return None,
        "spring_hanger" | "variable_spring_hanger" => {
            support::direction(row).ok()?;
            row.spring_hanger_axis().ok()?;
        }
        "gap" if row.text("sense") == Some("both") => return None,
        _ => support::check(model, row).ok()?,
    }
    if row.quantity("gap").is_some() {
        normalized(row, "gap", Dimension::Length, Range::Nonnegative).ok()
    } else {
        Some(0.)
    }
}

pub(super) fn covers(model: &Model, kept: &Record, copy: &Record) -> bool {
    for family in ["friction", "snubber"] {
        if (kept.text("family") == Some(family)) != (copy.text("family") == Some(family)) {
            return false;
        }
    }
    // Why: Unanswered drafts cannot prove coverage, and need not prevent an unrelated repeat.
    if !comparable(model, kept)
        .zip(comparable(model, copy))
        .is_some_and(|(a, b)| a <= b)
        || !choices(model, kept)
            .zip(choices(model, copy))
            .is_some_and(|(a, b)| a == b)
    {
        return false;
    }
    if copy.text("family") == Some("friction")
        && !friction(model, kept)
            .zip(friction(model, copy))
            .is_some_and(|((a, k), (b, needed))| a == b && k >= needed)
    {
        return false;
    }
    axes(kept)
        .zip(axes(copy))
        .is_some_and(|(held, required)| required.iter().all(|need| need.held_by(&held)))
}

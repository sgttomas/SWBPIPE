//! Compare directions in model axes after the copy's motion. A missing action cannot cover one.
use super::super::{
    creation::{normalized, Range},
    explicit_weight,
    motion::{measured, Point, AXIS_ROUNDOFF},
    weight::unit,
    Record,
};
use open_pipe_stress_units::Dimension;

fn parallel(a: Point, b: Point) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() <= AXIS_ROUNDOFF)
}

fn direction(row: &Record, key: &str, dim: Dimension) -> Result<Option<Point>, String> {
    Ok(measured(row, key, dim)?.and_then(|v| unit(v.vector)))
}

pub(super) fn same_action(kept: &Record, copy: &Record) -> Result<bool, String> {
    if kept.kind != copy.kind
        || explicit_weight(kept) != explicit_weight(copy)
        || [kept, copy].iter().any(|r| r.text("axes") != Some("model"))
    {
        return Ok(false);
    }
    let mut acts = false;
    for (group, dim) in [("force", Dimension::Force), ("moment", Dimension::Moment)] {
        if let Some(v) = direction(copy, group, dim)? {
            acts = true;
            if !direction(kept, group, dim)?.is_some_and(|w| parallel(v, w)) {
                return Ok(false);
            }
        }
    }
    Ok(acts)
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
}

fn axes(row: &Record) -> Result<Vec<Axis>, String> {
    let mut axes = Vec::new();
    let Some(family) = row.text("family").filter(|family| *family != "undefined") else {
        return Ok(axes);
    };
    let sense = row.text("sense");
    if sense.is_none() && matches!(family, "gap" | "rest") {
        return Ok(axes);
    }
    let both = sense.is_none() || sense == Some("both");
    // Why: A rest names the reaction's sign, a gap the displacement that closes it.
    let reverse = (sense == Some("negative")) ^ (family == "gap");
    // Why: A partial or zero vector on an unfinished support does not establish coverage.
    if crate::editor::support::direction(row).is_err() {
        return Ok(axes);
    }
    let directed = direction(row, "direction", Dimension::Dimensionless)?;
    let stiffness = |key: &str, dim| normalized(row, key, dim, Range::Positive).map(Some);
    let restraints = row.list("restraints").unwrap_or_default();
    let mut add = |axis: Option<&str>, vector: Point| -> Result<(), String> {
        let rotational = axis.is_some_and(|key| key.starts_with('R'));
        let k = if rotational && row.quantity("rotational_stiffness").is_some() {
            stiffness("rotational_stiffness", Dimension::RotationalStiffness)?
        } else if family == "snubber" && row.text("snubber_response") != Some("rigid") {
            stiffness("snubber_stiffness", Dimension::LinearStiffness)?
        } else if !rotational
            && (axis.is_none() || axis == row.text("stiffness_axis"))
            && matches!(
                family,
                "linear_spring" | "spring_hanger" | "variable_spring_hanger"
            )
        {
            stiffness("spring_stiffness", Dimension::LinearStiffness)?
        } else {
            None
        };
        axes.push(Axis {
            rotational,
            vector: if reverse { vector.map(|v| -v) } else { vector },
            both,
            stiffness: k,
        });
        Ok(())
    };
    if let Some(v) = directed {
        add(None, v)?;
    }
    let spring = row.text("stiffness_axis");
    for axis in restraints
        .iter()
        .map(String::as_str)
        .chain(spring.filter(|s| !restraints.iter().any(|a| a == s)))
    {
        if directed.is_some() && axis.starts_with('U') {
            continue;
        }
        let vector = match axis {
            "UX" | "RX" => [1., 0., 0.],
            "UY" | "RY" => [0., 1., 0.],
            "UZ" | "RZ" => [0., 0., 1.],
            _ => return Err(format!("Unknown support axis {axis}")),
        };
        add(Some(axis), vector)?;
    }
    Ok(axes)
}

pub(super) fn covers(kept: &Record, copy: &Record) -> Result<bool, String> {
    if (kept.text("family") == Some("friction")) != (copy.text("family") == Some("friction")) {
        return Ok(false);
    }
    let gap = |row: &Record| {
        if row.quantity("gap").is_some() {
            normalized(row, "gap", Dimension::Length, Range::Nonnegative)
        } else {
            Ok(0.)
        }
    };
    if gap(kept)? > gap(copy)? {
        return Ok(false);
    }
    let required = axes(copy)?;
    let held = axes(kept)?;
    Ok(!required.is_empty()
        && required
            .iter()
            .all(|need| held.iter().any(|axis| axis.covers(need))))
}

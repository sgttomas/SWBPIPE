//! Typed component properties are checked where they are written. No modifier is inferred.
use super::creation::{check_quantity, missing, required, span, station, Range};
use crate::{bend_authoring::admissible_factor, is_rigid_family_kind};
use open_pipe_stress_canonical_json::model::{definition::MODEL, Model, Record};
use open_pipe_stress_units::{unit_by_symbol, Dimension};

pub(super) fn is_component(kind: &str) -> bool {
    kind != "pipe"
        && MODEL.types["element_ref"]
            .of
            .iter()
            .any(|member| member == kind)
}

pub(super) fn present(row: &Record, keys: &[&str]) -> Result<(), String> {
    for &key in keys {
        if row.entered(key).is_none() {
            return Err(missing(row, key));
        }
    }
    Ok(())
}

fn factor(row: &Record, key: &str) -> Result<(), String> {
    let q = row.quantity(key).ok_or_else(|| missing(row, key))?;
    if !admissible_factor(q.value) {
        return Err(format!("{}.{key} needs a positive finite factor", row.id));
    }
    Ok(())
}

fn lengths(row: &Record, keys: &[&str]) -> Result<(), String> {
    present(row, keys)?;
    for &key in keys {
        check_quantity(row, key, Dimension::Length, Range::Positive)?;
    }
    Ok(())
}

pub(super) fn vector(row: &Record, name: &str, needed: bool) -> Result<(), String> {
    let axes = ["x", "y", "z"].map(|suffix| format!("{name}_{suffix}"));
    if needed || axes.iter().any(|key| row.entered(key).is_some()) {
        for key in axes {
            if row.entered(&key).is_none() {
                return Err(missing(row, &key));
            }
            check_quantity(row, &key, Dimension::Length, Range::Signed)?;
        }
    }
    Ok(())
}

fn weight(row: &Record) -> Result<(), String> {
    let Some(weight) = row.quantity("component_weight") else {
        return vector(row, "centre_of_gravity", false);
    };
    let dim = if unit_by_symbol(&weight.unit, Dimension::Mass).is_ok() {
        Dimension::Mass
    } else {
        Dimension::Force
    };
    check_quantity(row, "component_weight", dim, Range::Positive)?;
    vector(row, "centre_of_gravity", true)
}

fn rigid(row: &Record) -> Result<(), String> {
    present(
        row,
        &[
            "geometry_source",
            "stiffness_behaviour_reference",
            "component_weight",
        ],
    )?;
    lengths(row, &["rigid_body_length", "end_a_size", "end_b_size"])?;
    if row.kind == "reducer" {
        vector(row, "eccentric_offset", false)?;
        if row.entered("outlet_wall_thickness").is_some()
            || row.entered("outlet_outside_diameter").is_some()
        {
            let length =
                |key| super::creation::normalized(row, key, Dimension::Length, Range::Positive);
            let diameter = length("outlet_outside_diameter")?;
            let wall = length("outlet_wall_thickness")?;
            if wall >= diameter / 2. {
                return Err(format!("{} has no positive outlet bore", row.id));
            }
        }
    }
    if row.entered("stiffness_scale").is_some() {
        factor(row, "stiffness_scale")?;
    }
    check_quantity(
        row,
        "linear_stiffness",
        Dimension::LinearStiffness,
        Range::Positive,
    )?;
    check_quantity(
        row,
        "rotational_stiffness",
        Dimension::RotationalStiffness,
        Range::Positive,
    )?;
    if [
        "stiffness_scale",
        "linear_stiffness",
        "rotational_stiffness",
    ]
    .iter()
    .any(|key| row.entered(key).is_some())
    {
        required(row, "modifier_source")?;
    }
    Ok(())
}

fn branch(row: &Record) -> Result<(), String> {
    let side = required(row, "branch_node")?;
    if [row.text("from_node"), row.text("to_node")].contains(&Some(side)) {
        return Err(format!("{} needs a distinct branch node", row.id));
    }
    present(
        row,
        &["geometry_source", "connection_type", "connection_angle"],
    )?;
    lengths(row, &["run_size", "header_size"])?;
    check_quantity(row, "connection_angle", Dimension::Angle, Range::Positive)?;
    check_quantity(
        row,
        "reinforcement_area",
        Dimension::Area,
        Range::Nonnegative,
    )?;
    if row.entered("flexibility_factor").is_some() {
        factor(row, "flexibility_factor")?;
        required(row, "modifier_source")?;
    }
    Ok(())
}

pub(super) fn radius_defined(row: &Record) -> bool {
    row.kind == "bend"
        && row.entered("angle").is_none()
        && ["radius", "local_y_x", "local_y_y", "local_y_z"]
            .iter()
            .all(|key| row.entered(key).is_some())
}

// Why: The arc is this insensitive to a chord near its diameter, so a wrong length still conflicts.
const CHORD_ROUNDOFF: f64 = 1e-12;

pub(super) fn included_angle(row: &Record, chord: f64) -> Result<f64, String> {
    let radius = super::creation::normalized(row, "radius", Dimension::Length, Range::Positive)?;
    let ratio = (chord / 2.) / radius;
    if radius_defined(row) && !(ratio > 0. && ratio < 1.) {
        return Err(format!(
            "{}.radius must define a minor arc shorter than a semicircle",
            row.id
        ));
    }
    // Why: Turning a half circle can round its chord a step beyond the diameter.
    if ratio > 1. && ratio <= 1. + CHORD_ROUNDOFF {
        return Ok(std::f64::consts::PI);
    }
    if ratio > 1. {
        return Err(format!("{} has a chord longer than its diameter", row.id));
    }
    Ok(2. * ratio.asin())
}

fn check_arc(row: &Record, chord: f64) -> Result<(), String> {
    let minor = included_angle(row, chord)?;
    // Why: The solver defines the minor arc from the chord, plane and radius without writing an angle.
    if row.entered("angle").is_none() {
        return Ok(());
    }
    let angle = super::creation::normalized(row, "angle", Dimension::Angle, Range::Positive)?;
    // Why: Both sweeps have the same chord. Compare their smaller included angle.
    let included = angle.min(std::f64::consts::TAU - angle);
    let scale = angle.max(minor).max(1.);
    if angle >= std::f64::consts::TAU
        || (included - minor).abs() > crate::bend_authoring::ANGLE_MATCH * scale
    {
        return Err(format!(
            "{}.angle conflicts with the chord and radius",
            row.id
        ));
    }
    Ok(())
}

fn bend(row: &Record) -> Result<(), String> {
    present(row, &["geometry_source", "radius", "modifier_source"])?;
    if !radius_defined(row) {
        present(row, &["angle"])?;
    }
    factor(row, "flexibility_in_plane")?;
    factor(row, "flexibility_out_of_plane")
}

pub(super) fn check_span(model: &Model, row: &Record) -> Result<(), String> {
    let oriented = ["local_y_x", "local_y_y", "local_y_z"]
        .iter()
        .any(|key| row.entered(key).is_some());
    let chord = span(model, row, oriented)?;
    if row.kind == "bend"
        && row.quantity("radius").is_some()
        && (row.quantity("angle").is_some() || radius_defined(row))
    {
        check_arc(row, chord)?;
    }
    Ok(())
}

fn common(model: &Model, row: &Record) -> Result<(), String> {
    check_span(model, row)?;
    super::creation::carried(model, row)?;
    vector(row, "offset", false)?;
    weight(row)
}

pub(super) fn marker_radius(model: &Model, row: &Record) -> Result<(), String> {
    present(row, &["geometry_source", "radius", "angle"])?;
    common(model, row)
}

pub(super) fn check(model: &Model, row: &Record) -> Result<(), String> {
    common(model, row)?;
    match row.kind.as_str() {
        "bend" => bend(row),
        "branch" | "tee" | "olet" => branch(row),
        "expansion_joint" => super::joint::check(model, row),
        kind if is_rigid_family_kind(kind) => rigid(row),
        _ => Err(format!("No component placement for {}", row.kind)),
    }
}

pub(super) fn intensification(model: &Model, row: &Record) -> Result<(), String> {
    let element = model.get(required(row, "element")?).unwrap();
    let place = required(row, "place")?;
    factor(row, "in_plane")?;
    factor(row, "out_of_plane")?;
    if place == "along" {
        station(model, element, row, "distance")?;
    } else if row.entered("distance").is_some() {
        return Err("Only an along-member intensification has a distance".into());
    }
    if ["header", "branch"].contains(&place)
        && !["tee", "branch", "olet"].contains(&element.kind.as_str())
    {
        return Err(format!("No {place} connection on {}", element.id));
    }
    Ok(())
}

//! Typed component properties are checked where they are written. No modifier is inferred.
use super::creation::{check_quantity, missing, required, span, station_limit, Range};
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

fn present(row: &Record, keys: &[&str]) -> Result<(), String> {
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

fn vector(row: &Record, name: &str, needed: bool) -> Result<(), String> {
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
    let weight = row.quantity("component_weight").unwrap();
    let dim = if unit_by_symbol(&weight.unit, Dimension::Mass).is_ok() {
        Dimension::Mass
    } else {
        Dimension::Force
    };
    check_quantity(row, "component_weight", dim, Range::Positive)?;
    vector(row, "centre_of_gravity", true)?;
    if row.kind == "reducer" {
        vector(row, "eccentric_offset", false)?;
        if row.entered("outlet_wall_thickness").is_some()
            || row.entered("outlet_outside_diameter").is_some()
        {
            lengths(row, &["outlet_outside_diameter", "outlet_wall_thickness"])?;
            let diameter = super::creation::length(row, "outlet_outside_diameter")?;
            let wall = super::creation::length(row, "outlet_wall_thickness")?;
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

fn bend(row: &Record) -> Result<(), String> {
    present(row, &["geometry_source", "angle", "modifier_source"])?;
    lengths(row, &["radius"])?;
    check_quantity(row, "angle", Dimension::Angle, Range::Positive)?;
    factor(row, "flexibility_in_plane")?;
    factor(row, "flexibility_out_of_plane")
}

fn connector(model: &Model, row: &Record) -> Result<(), String> {
    let replaced = required(row, "replaces_span")?;
    let pipe = model.get(replaced).unwrap();
    let ends = |r: &Record| {
        [
            r.text("from_node").map(String::from),
            r.text("to_node").map(String::from),
        ]
    };
    let joint = ends(row);
    let mut span = ends(pipe);
    if joint != span {
        span.reverse();
        if joint != span {
            return Err(format!("{} does not join the ends of {replaced}", row.id));
        }
    }
    if model
        .records()
        .records
        .iter()
        .any(|other| other.id != row.id && other.text("replaces_span") == Some(replaced))
    {
        return Err(format!("{replaced} is already replaced"));
    }
    present(
        row,
        &[
            "motion_basis",
            "hardware",
            "pressure_model",
            "source_reference",
        ],
    )?;
    if row.text("pressure_model") == Some("constant_effective_area_reference_v1") {
        present(row, &["effective_area", "thrust_basis"])?;
    }
    check_quantity(row, "effective_area", Dimension::Area, Range::Positive)?;
    check_quantity(row, "movement_limit", Dimension::Length, Range::Positive)?;
    for axis in ["axial", "lateral_y", "lateral_z"] {
        check_quantity(row, axis, Dimension::LinearStiffness, Range::Positive)?;
    }
    for axis in ["torsional", "angular_y", "angular_z"] {
        check_quantity(row, axis, Dimension::RotationalStiffness, Range::Positive)?;
    }
    if row.text("hardware") == Some("explicit_axial_rods_v1")
        && row.list("rods").unwrap_or_default().is_empty()
    {
        return Err(missing(row, "rods"));
    }
    for end in ["end_i_offset", "end_j_offset"] {
        vector(row, end, false)?;
    }
    Ok(())
}

pub(super) fn check(model: &Model, row: &Record) -> Result<(), String> {
    span(model, row, false)?;
    match row.kind.as_str() {
        "bend" => bend(row),
        "branch" | "tee" | "olet" => branch(row),
        "expansion_joint" => connector(model, row),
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
        let at = row
            .quantity("distance")
            .ok_or_else(|| missing(row, "distance"))?;
        check_quantity(row, "distance", Dimension::Length, Range::Nonnegative)?;
        if element.kind == "pipe" && at.value > station_limit(model, element, &at.unit)? {
            return Err(format!("{} is beyond the end of {}", row.id, element.id));
        }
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

//! The model can hold an unanswered support. Creating a restraint requires its acting data.
use super::creation::{check_quantity, inputs, missing, required, Range};
use crate::{boundary_association::variable_spring_hanger_admits_empty_restraints, rich_authoring};
use open_pipe_stress_canonical_json::model::{Model, Record};
use open_pipe_stress_units::Dimension;
use serde_json::to_value;

fn hanger(row: &Record, family: &str, axes: &[String]) -> Result<(), String> {
    let mut configuration = inputs(row, &["family", "restraints"]);
    let mut hardware = inputs(
        row,
        &[
            "hanger_type",
            "source_reference",
            "load_side_review_reference",
            "constant_load",
            "installed_load",
            "cold_load",
            "hot_load",
            "movement_limit",
        ],
    );
    if let Some(travel) = row.quantity("travel") {
        hardware["travel_range"] = to_value(travel).unwrap();
    }
    if family == "constant_effort_support" {
        row.constant_effort_load()?;
    } else {
        let dof = required(row, "stiffness_axis")?;
        row.spring_hanger_axis()?;
        let spring = row
            .quantity("spring_stiffness")
            .ok_or_else(|| missing(row, "spring_stiffness"))?;
        hardware["stiffness"]["dof"] = dof.into();
        hardware["stiffness"]["value"] = to_value(spring).unwrap();
    }
    configuration["hanger"] = hardware;
    if axes.is_empty() && !variable_spring_hanger_admits_empty_restraints(&configuration) {
        return Err(format!("{} requires a restraint", row.id));
    }
    rich_authoring::validate_support_hardware(configuration.as_object().unwrap())
        .map_err(|e| e.message)
}

pub(super) fn direction(row: &Record) -> Result<bool, String> {
    let components = ["direction_x", "direction_y", "direction_z"].map(|key| row.quantity(key));
    if components.iter().all(Option::is_none) {
        return Ok(false);
    }
    if components.iter().any(Option::is_none) || components.iter().flatten().all(|v| v.value == 0.)
    {
        return Err(format!("{} needs a complete nonzero direction", row.id));
    }
    Ok(true)
}

fn friction(model: &Model, row: &Record) -> Result<(), String> {
    if row.entered("friction_coefficient").is_none() {
        return Err(missing(row, "friction_coefficient"));
    }
    match (row.text("normal_support"), row.quantity("reference_load")) {
        (None, Some(_)) => Ok(()),
        (Some(id), None) => {
            let normal = model.get(id).unwrap();
            let family = required(normal, "family")?;
            if !["anchor", "guide", "line_stop", "rest"].contains(&family) {
                return Err(format!("{id} cannot supply the normal reaction"));
            }
            let translations = normal
                .list("restraints")
                .unwrap_or_default()
                .iter()
                .any(|v| v.starts_with('U'));
            if !translations && (family != "rest" || !direction(normal)?) {
                return Err(format!("{id} has no acting normal direction"));
            }
            Ok(())
        }
        _ => Err("Friction needs exactly one normal reaction value or source".into()),
    }
}

pub(super) fn check(model: &Model, row: &Record) -> Result<(), String> {
    required(row, "node")?;
    let family = required(row, "family")?;
    let axes = row
        .list("restraints")
        .ok_or_else(|| missing(row, "restraints"))?;
    let directed = direction(row)?;
    for (key, dimension) in [
        ("travel", Dimension::Length),
        ("movement_limit", Dimension::Length),
        ("spring_stiffness", Dimension::LinearStiffness),
        ("rotational_stiffness", Dimension::RotationalStiffness),
        ("snubber_stiffness", Dimension::LinearStiffness),
    ] {
        check_quantity(row, key, dimension, Range::Positive)?;
    }
    for (key, dimension) in [
        ("gap", Dimension::Length),
        ("friction_coefficient", Dimension::Dimensionless),
        ("reference_load", Dimension::Force),
    ] {
        check_quantity(row, key, dimension, Range::Nonnegative)?;
    }
    match family {
        "undefined" => return Err(format!("support[{}] needs a defined restraint", row.id)),
        "variable_spring_hanger" | "spring_hanger" | "constant_effort_support" => {
            return hanger(row, family, axes)
        }
        "linear_spring" => {
            if row.entered("rotational_stiffness").is_some()
                && !axes.iter().any(|v| v.starts_with('R'))
            {
                return Err(format!("{} needs an acting rotational restraint", row.id));
            }
            if row.entered("spring_stiffness").is_some() {
                if !directed {
                    required(row, "stiffness_axis")?;
                }
            } else if row.entered("rotational_stiffness").is_none() {
                return Err(missing(row, "spring_stiffness"));
            }
        }
        "rest" | "gap" => {
            required(row, "sense")?;
            if family == "gap" && row.entered("gap").is_none() {
                return Err(missing(row, "gap"));
            }
        }
        "friction" => friction(model, row)?,
        "snubber" => {
            let elastic = required(row, "snubber_response")? == "elastic";
            if elastic != row.entered("snubber_stiffness").is_some() {
                return Err("Specify stiffness only for an elastic snubber".into());
            }
        }
        _ => {}
    }
    if axes.is_empty() && (!directed || ["anchor", "guide", "line_stop"].contains(&family)) {
        return Err(format!(
            "Support {} needs an explicit restraint direction",
            row.id
        ));
    }
    Ok(())
}

//! Preserve each primitive action on its original member, node or support.
use super::creation::{check_quantity, required, station, Range};
use open_pipe_stress_canonical_json::model::{Model, Record};
use open_pipe_stress_units::Dimension;

pub(super) fn check(model: &Model, row: &Record) -> Result<(), String> {
    match row.kind.as_str() {
        "point_load" | "occasional_load" => point(model, row),
        "distributed_load" => distributed(model, row),
        "imposed_motion" => motion(row),
        "temperature_load" => thermal(row),
        _ => Ok(()),
    }
}

fn point(model: &Model, row: &Record) -> Result<(), String> {
    let axes = required(row, "axes")?;
    if row.text("node").is_none() {
        let id = required(row, "element")?;
        station(model, model.get(id).unwrap(), row, "distance")?;
    } else if axes != "model" {
        return Err("A local action needs a member".into());
    }
    super::component::vector(row, "eccentricity", false)?;
    components(
        row,
        &[("force", Dimension::Force), ("moment", Dimension::Moment)],
        "a force or moment",
    )
}

fn components(row: &Record, groups: &[(&str, Dimension)], label: &str) -> Result<(), String> {
    let mut present = false;
    for &(name, dimension) in groups {
        for axis in ["x", "y", "z"] {
            let key = if name.is_empty() {
                axis.into()
            } else {
                format!("{name}_{axis}")
            };
            present |= row.entered(&key).is_some();
            check_quantity(row, &key, dimension, Range::Signed)?;
        }
    }
    if !present {
        return Err(format!("Enter {label} for {}", row.id));
    }
    Ok(())
}

fn motion(row: &Record) -> Result<(), String> {
    required(row, "support")?;
    if required(row, "axes")? != "model" {
        return Err(format!("{} needs movement in model axes", row.id));
    }
    components(
        row,
        &[
            ("movement", Dimension::Length),
            ("rotation", Dimension::Angle),
        ],
        "a movement or rotation",
    )
}

fn thermal(row: &Record) -> Result<(), String> {
    if row.list("elements").unwrap_or_default().is_empty() {
        return Err(format!("{} needs at least one element", row.id));
    }
    match (row.quantity("temperature"), row.quantity("interval")) {
        (Some(_), None) => {
            check_quantity(row, "temperature", Dimension::Temperature, Range::Positive)
        }
        (None, Some(_)) => check_quantity(
            row,
            "interval",
            Dimension::TemperatureInterval,
            Range::Signed,
        ),
        _ => Err(format!(
            "{} needs either a temperature or a temperature interval",
            row.id
        )),
    }
}

fn distributed(model: &Model, row: &Record) -> Result<(), String> {
    let id = required(row, "element")?;
    required(row, "axes")?;
    let element = model.get(id).unwrap();
    match (row.quantity("start"), row.quantity("end")) {
        (None, None) => {}
        (Some(_), Some(_)) => {
            let start = station(model, element, row, "start")?;
            let end = station(model, element, row, "end")?;
            if start >= end {
                return Err(format!("{} needs a start before its end", row.id));
            }
        }
        _ => {
            return Err(format!(
                "Give both bounds of {} or use the full element",
                row.id
            ))
        }
    }
    components(
        row,
        &[("", Dimension::ForcePerLength)],
        "a distributed force",
    )
}

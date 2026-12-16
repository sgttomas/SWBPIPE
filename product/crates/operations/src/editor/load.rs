//! Preserve each primitive action on its original member, node or support.
use super::creation::{check_quantity, normalized, required, station, Range};
use crate::rich_authoring::{wind_bounds, wind_disjoint};
use open_pipe_stress_canonical_json::model::{Model, Record};
use open_pipe_stress_units::Dimension;
use std::collections::BTreeMap;

pub(super) fn check(model: &Model, row: &Record) -> Result<(), String> {
    match row.kind.as_str() {
        "point_load" | "occasional_load" => point(model, row),
        "distributed_load" => distributed(model, row),
        "imposed_motion" => motion(row),
        "temperature_load" => thermal(row),
        "weight_load" => weight(row),
        "wind_load" => wind(model, row),
        "wind_span" => check_exposure(model, row),
        "seismic_load" => seismic(row),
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

fn targets(row: &Record) -> Result<(), String> {
    if row.list("elements").unwrap_or_default().is_empty() {
        return Err(format!("{} needs at least one element", row.id));
    }
    Ok(())
}

fn thermal(row: &Record) -> Result<(), String> {
    targets(row)?;
    if row.entered("axes").is_some() {
        model_axes(row)?;
    }
    let (key, dimension, range) = match (row.quantity("temperature"), row.quantity("interval")) {
        (Some(_), None) => ("temperature", Dimension::Temperature, Range::Positive),
        (None, Some(_)) => ("interval", Dimension::TemperatureInterval, Range::Signed),
        _ => {
            return Err(format!(
                "{} needs either a temperature or a temperature interval",
                row.id
            ))
        }
    };
    normalized(row, key, dimension, range).map(drop)
}

fn distributed(model: &Model, row: &Record) -> Result<(), String> {
    let id = required(row, "element")?;
    required(row, "axes")?;
    let element = model.get(id).unwrap();
    interval(model, element, row)?;
    components(
        row,
        &[("", Dimension::ForcePerLength)],
        "a distributed force",
    )
}

pub(super) fn interval(model: &Model, element: &Record, row: &Record) -> Result<(), String> {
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
    Ok(())
}

fn gravity(row: &Record) -> Result<f64, String> {
    normalized(row, "gravity", Dimension::Acceleration, Range::Positive)
}

fn model_axes(row: &Record) -> Result<(), String> {
    if required(row, "axes")? != "model" {
        return Err(format!("{} needs model axes", row.id));
    }
    Ok(())
}

fn weight(row: &Record) -> Result<(), String> {
    targets(row)?;
    gravity(row)?;
    if row.list("parts").unwrap_or_default().is_empty() {
        return Err(format!("{} needs the parts that contribute weight", row.id));
    }
    if row.entered("axes").is_some() {
        model_axes(row)?;
    }
    if ["direction_x", "direction_y", "direction_z"]
        .iter()
        .any(|key| row.entered(key).is_some())
    {
        return Err(format!(
            "{} uses the opposite of project up for gravity",
            row.id
        ));
    }
    Ok(())
}

fn seismic(row: &Record) -> Result<(), String> {
    targets(row)?;
    model_axes(row)?;
    let any = |keys: [&str; 3]| keys.iter().any(|key| row.entered(key).is_some());
    let acceleration = any(["acceleration_x", "acceleration_y", "acceleration_z"]);
    let factors = any(["g_x", "g_y", "g_z"]);
    match (factors, row.entered("gravity")) {
        (false, None) => components(
            row,
            &[("acceleration", Dimension::Acceleration)],
            "an acceleration",
        ),
        (true, _) if !acceleration => {
            let g = gravity(row)?;
            for key in ["g_x", "g_y", "g_z"] {
                if let Some(factor) = row.quantity(key) {
                    let value = factor.value * g;
                    if !value.is_finite() || (value == 0. && factor.value != 0.) {
                        return Err(format!(
                            "{}.{key} cannot be represented as an acceleration",
                            row.id
                        ));
                    }
                }
            }
            Ok(())
        }
        _ => Err(format!(
            "{} needs accelerations or factors with an explicit gravity",
            row.id
        )),
    }
}

fn extent(span: &Record) -> Result<(&str, f64, f64), String> {
    let id = required(span, "element")?;
    let start = normalized(
        span,
        "start_fraction",
        Dimension::Dimensionless,
        Range::Signed,
    )?;
    let end = normalized(
        span,
        "end_fraction",
        Dimension::Dimensionless,
        Range::Signed,
    )?;
    wind_bounds(start, end).map_err(|e| format!("{}: {}", span.id, e.message))?;
    Ok((id, start, end))
}

fn check_exposure(model: &Model, span: &Record) -> Result<(), String> {
    extent(span)?;
    for load in model
        .records()
        .records
        .iter()
        .filter(|row| row.kind == "wind_load")
    {
        if load
            .list("spans")
            .is_some_and(|members| members.contains(&span.id))
        {
            exposure(model, load)?;
        }
    }
    Ok(())
}

fn exposure(model: &Model, load: &Record) -> Result<(), String> {
    let elements = load.list("elements");
    let spans = load.list("spans");
    if elements.is_none() && spans.is_none() {
        return Err(format!("{} needs an explicit wind exposure", load.id));
    }
    let mut bounds: BTreeMap<&str, Vec<(f64, f64)>> = BTreeMap::new();
    for span in spans.unwrap_or_default() {
        let (id, start, end) = extent(model.get(span).unwrap())?;
        if elements
            .unwrap_or_default()
            .iter()
            .any(|member| member == id)
        {
            return Err(format!("{id} has both whole and partial wind exposure"));
        }
        bounds.entry(id).or_default().push((start, end));
    }
    for pieces in bounds.values_mut() {
        wind_disjoint(pieces).map_err(|e| e.message)?;
    }
    Ok(())
}

fn wind(model: &Model, row: &Record) -> Result<(), String> {
    model_axes(row)?;
    exposure(model, row)?;
    normalized(row, "shape_factor", Dimension::Dimensionless, Range::Signed)?;
    if row.text("profile").is_none() {
        normalized(row, "uniform_pressure", Dimension::Pressure, Range::Signed)?;
    }
    let mut directed = false;
    for key in ["direction_x", "direction_y", "direction_z"] {
        directed |= normalized(row, key, Dimension::Dimensionless, Range::Signed)? != 0.;
    }
    if !directed {
        return Err(format!("{} needs a nonzero wind direction", row.id));
    }
    Ok(())
}

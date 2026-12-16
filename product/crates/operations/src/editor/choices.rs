//! Explicit project, case and per-element choices on the held model.
use super::{record, Values};
use crate::project_units_authoring::{serves_key, symbols, KEYS};
use open_pipe_stress_canonical_json::model::{Datum, Draft, Model, Quantity, Record};
use open_pipe_stress_canonical_json::records::{
    model_settings::{node_proximity_tolerance_m, NODE_PROXIMITY_TOLERANCE_PATH},
    Quantity as Length,
};
use open_pipe_stress_units::{unit_by_symbol, Dimension};

pub(super) fn owner(key: &str) -> Result<&'static str, String> {
    match key {
        "up"
        | "gravity"
        | "near_node_distance"
        | "short_element_length"
        | "shear_model"
        | "pressure_treatment"
        | "moment_reference" => Ok("project"),
        "pressure_elongation" => Ok("case"),
        _ => Err(format!("Unknown setting {key}")),
    }
}

pub(super) fn target<'a>(
    data: &'a mut Draft,
    id: &str,
    kind: &str,
) -> Result<&'a mut Record, String> {
    record(data, id)
        .filter(|row| row.kind == kind)
        .ok_or_else(|| format!("Unknown {kind} {id}"))
}

fn one(values: &Values) -> Result<(&str, &Datum), String> {
    if values.len() != 1 {
        return Err("Give exactly one setting".into());
    }
    let (key, value) = values.first_key_value().unwrap();
    Ok((key, value))
}

pub(super) fn setting(values: &Values) -> Result<&'static str, String> {
    let (key, value) = one(values)?;
    match (key, value) {
        ("near_node_distance" | "short_element_length", Datum::Quantity(q)) => {
            let length = Length {
                value: q.value,
                unit: q.unit.clone(),
            };
            node_proximity_tolerance_m(&length)
                .map_err(|error| error.message.replace(NODE_PROXIMITY_TOLERANCE_PATH, key))?;
        }
        ("gravity", Datum::Quantity(q)) => gravity(q)?,
        _ => {}
    }
    owner(key)
}

pub(super) fn display_unit(values: &Values) -> Result<(), String> {
    let (field, entry) = one(values)?;
    let key = field
        .strip_prefix("display_")
        .filter(|k| KEYS.contains(k))
        .ok_or_else(|| format!("Unknown display unit {field}"))?;
    let Datum::Text(symbol) = entry else {
        return Err("Supply a unit symbol".into());
    };
    if !symbols(symbol)
        .iter()
        .any(|item| serves_key(key, item.dimension.as_str()))
    {
        return Err(format!("Choose a catalog symbol for {key}"));
    }
    Ok(())
}

fn gravity(q: &Quantity) -> Result<(), String> {
    if unit_by_symbol(&q.unit, Dimension::Acceleration).is_err() {
        return Err(format!(
            "Unknown gravitational acceleration unit {}",
            q.unit
        ));
    }
    if q.value <= 0. {
        return Err("Specify a positive gravitational acceleration".into());
    }
    Ok(())
}

pub(super) fn weight_field(basis: &str, acceleration: &Quantity) -> Result<&'static str, String> {
    gravity(acceleration)?;
    match basis {
        "imported" => Ok("imported_weight"),
        "from_section" => Ok("section_weight"),
        "entered" => Ok("entered_weight"),
        _ => Err(format!("Unknown bare weight source {basis}")),
    }
}

pub(super) fn weight_choice(
    row: &Record,
    field: &str,
    basis: &str,
    acceleration: &Quantity,
) -> Result<Values, String> {
    let source = super::creation::weight_dimension(row, field)?.as_str();
    Ok(Values::from([
        ("bare_basis".into(), Datum::Text(basis.into())),
        ("conversion_basis".into(), Datum::Text(source.into())),
        (
            "conversion_gravity".into(),
            Datum::Quantity(acceleration.clone()),
        ),
    ]))
}

pub(super) fn pressure_choice(before: &Model, after: &Model) -> Result<(), String> {
    if after
        .records()
        .project
        .entered("pressure_treatment")
        .is_some()
    {
        return Ok(());
    }
    let cleared = before
        .records()
        .project
        .entered("pressure_treatment")
        .is_some();
    let active = Some(&Datum::Flag(true));
    for case in &after.records().records {
        if case.entered("hydrostatic") == active {
            let was = before
                .get(&case.id)
                .and_then(|row| row.entered("hydrostatic"));
            if cleared {
                return Err(format!(
                    "Clear hydrostatic test `{}` before removing its pressure treatment",
                    case.id
                ));
            }
            if was != active {
                return Err(crate::condition_set_authoring::pressure_free_test_message(
                    &case.id,
                ));
            }
        }
        if case.entered("pressure_elongation") == active {
            let was = before
                .get(&case.id)
                .and_then(|row| row.entered("pressure_elongation"));
            if cleared || was != active {
                return Err(format!(
                    "Case {} requires a pressure treatment for pressure elongation",
                    case.id
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn affected_by_up(before: &Model, after: &Model) -> Vec<String> {
    if before.records().project.text("up") == after.records().project.text("up") {
        return Vec::new();
    }
    after
        .records()
        .records
        .iter()
        .filter(|r| {
            r.kind == "weight_load" || (r.kind == "wind_load" && r.entered("profile").is_some())
        })
        .map(|row| row.id.clone())
        .collect()
}

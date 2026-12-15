//! Creation checks after resolving the candidate's typed fields and references.
use crate::geometry_operations::convert;
use crate::pipe_reconnect::{kernel_span, OrientationFault};
use crate::{pressure_authoring, rich_authoring};
use open_pipe_stress_canonical_json::model::{Model, Quantity, Record};
use open_pipe_stress_units::Dimension;
use serde_json::{to_value, Value};

fn missing(row: &Record, name: &str) -> String {
    format!("Missing {}.{}", row.id, name)
}

fn required<'a>(row: &'a Record, name: &str) -> Result<&'a str, String> {
    row.text(name).ok_or_else(|| missing(row, name))
}

fn length(row: &Record, name: &str) -> Result<f64, String> {
    let q = row.quantity(name).ok_or_else(|| missing(row, name))?;
    convert(q.value, &q.unit, "m", Dimension::Length).map_err(|e| e.message)
}

pub(super) fn position(node: &Record) -> Result<[f64; 3], String> {
    Ok([length(node, "x")?, length(node, "y")?, length(node, "z")?])
}

fn inputs(row: &Record, keys: &[&str]) -> Value {
    keys.iter()
        .filter_map(|&key| {
            row.entered(key)
                .map(|v| (key.to_owned(), to_value(v).unwrap()))
        })
        .collect()
}

fn section(row: &Record) -> Result<(), String> {
    let diameter = length(row, "outside_diameter")?;
    let wall = length(row, "wall_thickness")?;
    if wall >= diameter / 2.0 {
        return Err("Wall thickness must be less than the outside radius".into());
    }
    let mut values = inputs(
        row,
        &[
            "outside_diameter",
            "wall_thickness",
            "corrosion_allowance",
            "mill_tolerance",
        ],
    );
    if let Some(tolerance) = row.quantity("mill_tolerance") {
        if tolerance.unit == "1" {
            values["mill_tolerance"] = to_value(Quantity {
                value: wall * tolerance.value,
                unit: "m".into(),
            })
            .unwrap();
        }
    }
    rich_authoring::validate_pipe_section_inputs(&values)
        .map(drop)
        .map_err(|e| e.message)
}

fn material(row: &Record) -> Result<(), String> {
    let values = inputs(
        row,
        &[
            "constitutive_basis",
            "elastic_modulus",
            "poisson_ratio",
            "shear_modulus",
        ],
    );
    pressure_authoring::validate_moduli(&values).map_err(|e| e.message)
}

pub(super) fn span(model: &Model, row: &Record, oriented: bool) -> Result<f64, String> {
    let referent = |name: &str| required(row, name).map(|id| model.get(id).unwrap());
    let from = position(referent("from_node")?)?;
    let to = position(referent("to_node")?)?;
    let axis = |key: &str| {
        row.quantity(key)
            .map(|q| q.value)
            .ok_or_else(|| missing(row, key))
    };
    let y = if oriented {
        Some([axis("local_y_x")?, axis("local_y_y")?, axis("local_y_z")?])
    } else {
        None
    };
    kernel_span(from, to, "m", y).map_err(|fault| match fault {
        OrientationFault::Chord(detail) => format!("Cannot connect {}: the chord {detail}", row.id),
        OrientationFault::Orientation(error) => {
            format!("Invalid local y reference on {}: {error:?}", row.id)
        }
    })
}

pub(super) fn pipe(model: &Model, row: &Record) -> Result<(), String> {
    span(model, row, true)?;
    let id = required(row, "section")?;
    section(model.get(id).unwrap())?;
    required(row, "material")?;
    Ok(())
}

fn support(row: &Record) -> Result<(), String> {
    required(row, "node")?;
    let family = required(row, "family")?;
    let restraints = row
        .list("restraints")
        .ok_or_else(|| missing(row, "restraints"))?;
    if restraints.is_empty() && ["anchor", "guide", "line_stop"].contains(&family) {
        return Err(format!("Support {} needs an explicit restraint", row.id));
    }
    Ok(())
}

fn point(model: &Model, row: &Record) -> Result<(), String> {
    required(row, "axes")?;
    if row.text("node").is_none() {
        let id = required(row, "element")?;
        let distance = length(row, "distance")?;
        if distance < 0.0 {
            return Err("The station precedes the start of the element".into());
        }
        let element = model.get(id).unwrap();
        if element.kind == "pipe" && distance > span(model, element, false)? {
            return Err(format!("The station is beyond the end of {id}"));
        }
    }
    if ![
        "force_x", "force_y", "force_z", "moment_x", "moment_y", "moment_z",
    ]
    .iter()
    .any(|key| row.entered(key).is_some())
    {
        return Err(format!("Enter a force or moment for {}", row.id));
    }
    Ok(())
}

pub(super) fn check(model: &Model, row: &Record) -> Result<(), String> {
    match row.kind.as_str() {
        "node" => position(row).map(drop),
        "pipe" => pipe(model, row),
        "section" => section(row),
        "material" => material(row),
        "support" => support(row),
        "point_load" => point(model, row),
        "case" if row.list("loads").is_some_and(|loads| !loads.is_empty()) => {
            Err("Create an empty case before assigning its loads".into())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{source, write_fields, Values};
    use open_pipe_stress_canonical_json::model::{Author, Datum};

    #[test]
    fn coordinates_must_convert_to_metres_before_the_kernel_sees_them() {
        let mut row = Record {
            id: "node".into(),
            kind: "node".into(),
            source: source(Author::Person),
            fields: Default::default(),
            kept: Vec::new(),
        };
        let input = |unit: &str| {
            Values::from([(
                "x".into(),
                Datum::Quantity(Quantity {
                    value: 250.,
                    unit: unit.into(),
                }),
            )])
        };
        write_fields(&mut row, &input("Pa"), Author::Person);
        assert!(length(&row, "x").unwrap_err().contains("conversion"));
        write_fields(&mut row, &input("mm"), Author::Person);
        assert_eq!(length(&row, "x").unwrap(), 0.25);
    }
}

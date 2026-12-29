//! Creation checks after resolving the candidate's typed fields and references.
use crate::geometry_operations::convert;
use crate::pipe_reconnect::{kernel_span, OrientationFault};
use crate::{pressure_authoring, rich_authoring};
use open_pipe_stress_canonical_json::model::{Model, Quantity, Record};
use open_pipe_stress_units::Dimension;
use serde_json::{to_value, Value};

pub(super) fn missing(row: &Record, name: &str) -> String {
    format!("Missing {}.{}", row.id, name)
}

pub(super) fn required<'a>(row: &'a Record, name: &str) -> Result<&'a str, String> {
    row.text(name).ok_or_else(|| missing(row, name))
}

fn length(row: &Record, name: &str) -> Result<f64, String> {
    let q = row.quantity(name).ok_or_else(|| missing(row, name))?;
    let metres = convert(q.value, &q.unit, "m", Dimension::Length).map_err(|e| e.message)?;
    if metres == 0.0 && q.value != 0.0 {
        return Err(format!("{}.{name} underflows in metres", row.id));
    }
    Ok(metres)
}

pub(super) fn position(node: &Record) -> Result<[f64; 3], String> {
    Ok([length(node, "x")?, length(node, "y")?, length(node, "z")?])
}

pub(super) fn inputs(row: &Record, keys: &[&str]) -> Value {
    keys.iter()
        .filter_map(|&key| {
            row.entered(key)
                .map(|v| (key.to_owned(), to_value(v).unwrap()))
        })
        .collect()
}

pub(super) enum Range {
    Positive,
    Nonnegative,
    Signed,
}

pub(super) fn check_quantity(
    row: &Record,
    key: &str,
    dimension: Dimension,
    range: Range,
) -> Result<(), String> {
    if row.entered(key).is_some() {
        normalized(row, key, dimension, range)?;
    }
    Ok(())
}

pub(super) fn normalized(
    row: &Record,
    key: &str,
    dimension: Dimension,
    range: Range,
) -> Result<f64, String> {
    let q = row.quantity(key).ok_or_else(|| missing(row, key))?;
    let raw = to_value(q).unwrap();
    let result = match range {
        Range::Positive => rich_authoring::quantity(&raw, dimension, true),
        Range::Nonnegative => rich_authoring::nonnegative(&raw, dimension),
        Range::Signed => rich_authoring::quantity(&raw, dimension, false).map_err(|mut error| {
            error.message = "The signed component must be finite after unit conversion".into();
            error
        }),
    };
    let normalized = result.map_err(|e| format!("{}.{key}: {}", row.id, e.message))?;
    if normalized == 0. && q.value != 0. {
        return Err(format!("{}.{key} underflows in the solver basis", row.id));
    }
    Ok(normalized)
}

pub(super) fn section(row: &Record) -> Result<(), String> {
    let diameter = length(row, "outside_diameter")?;
    let wall = length(row, "wall_thickness")?;
    if wall >= diameter / 2.0 {
        return Err("Wall thickness must be less than the outside radius".into());
    }
    for (key, dimension) in [
        ("area", Dimension::Area),
        ("second_moment_y", Dimension::SecondMomentArea),
        ("second_moment_z", Dimension::SecondMomentArea),
        ("torsion_constant", Dimension::SecondMomentArea),
        ("modulus_y", Dimension::SectionModulus),
        ("modulus_z", Dimension::SectionModulus),
    ] {
        check_quantity(row, key, dimension, Range::Positive)?;
    }
    check_quantity(
        row,
        "corrosion_allowance",
        Dimension::Length,
        Range::Nonnegative,
    )?;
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
            let value = wall * tolerance.value;
            if value == 0. && tolerance.value != 0. {
                return Err(format!("{}.mill_tolerance underflows in metres", row.id));
            }
            values["mill_tolerance"] = to_value(Quantity {
                value,
                unit: "m".into(),
            })
            .unwrap();
        } else {
            check_quantity(row, "mill_tolerance", Dimension::Length, Range::Nonnegative)?;
        }
    }
    rich_authoring::validate_pipe_section_inputs(&values)
        .map(drop)
        .map_err(|e| e.message)
}

pub(super) fn material(row: &Record) -> Result<(), String> {
    check_quantity(row, "density", Dimension::Density, Range::Positive)?;
    check_quantity(
        row,
        "expansion_coefficient",
        Dimension::ThermalExpansionCoefficient,
        Range::Signed,
    )?;
    let other = if row.entered("constitutive_basis").is_some() {
        "poisson_ratio"
    } else {
        "shear_modulus"
    };
    for key in ["elastic_modulus", other] {
        if row.entered(key).is_none() {
            return Err(missing(row, key));
        }
    }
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

pub(super) fn weight_dimension(row: &Record, field: &str) -> Result<Dimension, String> {
    let q = row.quantity(field).ok_or_else(|| missing(row, field))?;
    if q.value < 0. {
        return Err(format!("Negative bare weight on {}.{field}", row.id));
    }
    let basis = if open_pipe_stress_units::unit_by_symbol(&q.unit, Dimension::MassPerLength).is_ok()
    {
        Dimension::MassPerLength
    } else {
        Dimension::ForcePerLength
    };
    check_quantity(row, field, basis, Range::Nonnegative)?;
    Ok(basis)
}

pub(super) fn pipe(model: &Model, row: &Record) -> Result<(), String> {
    span(model, row, true)?;
    for key in ["section", "material"] {
        required(row, key)?;
    }
    carried(model, row)
}

pub(super) fn carried(model: &Model, row: &Record) -> Result<(), String> {
    check_quantity(
        row,
        "installation_temperature",
        Dimension::Temperature,
        Range::Positive,
    )?;
    for link in ["section", "outlet_section", "branch_section"] {
        if let Some(id) = row.text(link) {
            section(model.get(id).unwrap())?;
        }
    }
    if let Some(id) = row.text("material") {
        material(model.get(id).unwrap())?;
    }
    if row.entered("entered_weight").is_some() {
        weight_dimension(row, "entered_weight")?;
    }
    check_quantity(
        row,
        "added_weight",
        Dimension::ForcePerLength,
        Range::Signed,
    )?;
    for layer in ["insulation", "lining", "coating"] {
        check_quantity(
            row,
            &format!("{layer}_thickness"),
            Dimension::Length,
            Range::Nonnegative,
        )?;
        check_quantity(
            row,
            &format!("{layer}_density"),
            Dimension::Density,
            Range::Nonnegative,
        )?;
    }
    Ok(())
}

pub(super) fn separation(a: &Quantity, b: &Quantity, unit: &str) -> Result<f64, String> {
    let measure = |value, source: &str| {
        convert(value, source, unit, Dimension::Length).map_err(|e| e.message)
    };
    if a.unit == b.unit {
        return measure(b.value - a.value, &a.unit);
    }
    Ok(measure(b.value, &b.unit)? - measure(a.value, &a.unit)?)
}

fn station_limit(model: &Model, pipe: &Record, unit: &str) -> Result<f64, String> {
    span(model, pipe, false)?;
    // Why: Converting coordinates before taking a norm can move the endpoint by a rounding step.
    let endpoint = |key| model.get(pipe.text(key).unwrap()).unwrap();
    distance(endpoint("from_node"), endpoint("to_node"), unit)
}

pub(super) fn distance(from: &Record, to: &Record, unit: &str) -> Result<f64, String> {
    ["x", "y", "z"]
        .into_iter()
        .try_fold(0.0_f64, |length, axis| {
            let a = from.quantity(axis).unwrap();
            let b = to.quantity(axis).unwrap();
            separation(a, b, unit).map(|delta| length.hypot(delta))
        })
}

pub(super) fn chord(from: &Record, to: &Record) -> Result<f64, String> {
    kernel_span(position(from)?, position(to)?, "m", None).map_err(|fault| match fault {
        OrientationFault::Chord(detail) => format!("The chord {detail}"),
        OrientationFault::Orientation(error) => format!("{error:?}"),
    })
}

// Why: The chord matters only for a bend that does not state its angle.
pub(super) fn arc(
    bend: &Record,
    chord: impl FnOnce() -> Result<f64, String>,
    unit: &str,
) -> Result<Option<f64>, String> {
    let stated = bend.quantity("angle").is_some();
    let Some(radius) = bend
        .quantity("radius")
        .filter(|_| stated || super::component::radius_defined(bend))
    else {
        return Ok(None);
    };
    let radius =
        convert(radius.value, &radius.unit, unit, Dimension::Length).map_err(|e| e.message)?;
    let angle = if stated {
        normalized(bend, "angle", Dimension::Angle, Range::Positive)?
    } else {
        super::component::included_angle(bend, chord()?)?
    };
    let arc = radius * angle;
    if !arc.is_finite() || arc <= 0. {
        return Err(format!("{} has no usable arc length in {unit}", bend.id));
    }
    Ok(Some(arc))
}

pub(super) fn station(
    model: &Model,
    element: &Record,
    row: &Record,
    key: &str,
) -> Result<f64, String> {
    let distance = length(row, key)?;
    if distance < 0.0 {
        return Err(format!(
            "{}.{} precedes the start of {}",
            row.id, key, element.id
        ));
    }
    let at = row.quantity(key).unwrap();
    let limit = match element.kind.as_str() {
        "pipe" => Some(station_limit(model, element, &at.unit)?),
        "bend" => arc(element, || span(model, element, true), &at.unit)?,
        _ => None,
    };
    if limit.is_some_and(|end| at.value > end) {
        return Err(format!(
            "{}.{} is beyond the end of {}",
            row.id, key, element.id
        ));
    }
    Ok(distance)
}

pub(super) fn assignment(row: &Record) -> Result<(), String> {
    let owner = if row.kind == "operating_values" {
        "condition"
    } else {
        "case"
    };
    required(row, owner)?;
    required(row, "element")?;
    check_quantity(row, "pressure", Dimension::Pressure, Range::Signed)?;
    check_quantity(row, "temperature", Dimension::Temperature, Range::Positive)?;
    check_quantity(
        row,
        "contents_density",
        Dimension::Density,
        Range::Nonnegative,
    )
}

pub(super) fn check(model: &Model, row: &Record) -> Result<(), String> {
    match row.kind.as_str() {
        "condition" | "material_basis" => required(row, "name").map(drop),
        "material_point" => super::inputs::material_point(row),
        "support_choice" if row.entered("friction_override").is_some() => {
            super::inputs::friction_override(model, row)
        }
        "support_choice" => super::inputs::support_choice(row),
        "pressure_region" => super::inputs::region(model, row),
        "end" => super::inputs::end(model, row),
        "envelope" if row.list("operands").is_none_or(<[String]>::is_empty) => {
            Err(missing(row, "operands"))
        }
        "operating_values" | "test_values" => assignment(row),
        "node" => position(row).map(drop),
        "pipe" => pipe(model, row),
        "joint_axes" | "tie_rod" => super::joint::input(model, row),
        "intensification" => super::component::intensification(model, row),
        "bend" => {
            super::component::present(row, &["angle"])?;
            super::component::check(model, row)
        }
        kind if super::component::is_component(kind) => super::component::check(model, row),
        "section" => section(row),
        "material" => material(row),
        "support" => super::support::check(model, row),
        "line" if row.list("elements").is_none() => Err(missing(row, "elements")),
        "rule_pack_ref" => {
            for key in ["name", "version", "checksum", "redistribution_status"] {
                required(row, key)?;
            }
            Ok(())
        }
        "combination" => required(row, "method").map(drop),
        "term" => {
            required(row, "combination")?;
            required(row, "operand").map(drop)
        }
        "case" if row.list("loads").is_some_and(|loads| !loads.is_empty()) => {
            Err("Create an empty case before assigning its loads".into())
        }
        "case" => {
            super::inputs::basis_temperature(row)?;
            super::inputs::case_regions(model, row)
        }
        _ => super::load::check(model, row),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{source, write_fields, Values};
    use open_pipe_stress_canonical_json::model::{Author, Datum};

    #[test]
    fn station_differences_keep_the_entered_scale_and_refuse_incompatible_lengths() {
        let a = Quantity {
            value: 1.,
            unit: "m".into(),
        };
        let b = Quantity {
            value: 3000.,
            unit: "mm".into(),
        };
        let other = Quantity {
            value: 5000.,
            unit: "mm".into(),
        };
        let bad = Quantity {
            value: 1.,
            unit: "N".into(),
        };
        assert_eq!(separation(&a, &b, "mm").unwrap(), 2000.);
        assert_eq!(separation(&b, &a, "mm").unwrap(), -2000.);
        assert_eq!(separation(&b, &other, "m").unwrap(), 2.);
        assert!(separation(&a, &bad, "m").is_err());
        assert!(separation(&bad, &b, "m").is_err());
        assert!(separation(&b, &other, "Pa").is_err());
    }

    #[test]
    fn a_station_requires_a_length_unit_even_on_a_valid_chord() {
        let by = Author::Person;
        let record = |kind: &str, id: &str| Record {
            id: id.into(),
            kind: kind.into(),
            source: source(by),
            fields: Default::default(),
            kept: Vec::new(),
        };
        let node = |id, x: f64| {
            let mut row = record("node", id);
            let point = [("x", x), ("y", 0.), ("z", 0.)].map(|(name, value)| {
                (
                    name.into(),
                    Datum::Quantity(Quantity {
                        value,
                        unit: "mm".into(),
                    }),
                )
            });
            write_fields(&mut row, &Values::from(point), by);
            row
        };
        let mut pipe = record("pipe", "p");
        let ends = Values::from([
            ("from_node".into(), Datum::Text("a".into())),
            ("to_node".into(), Datum::Text("b".into())),
        ]);
        write_fields(&mut pipe, &ends, by);
        let model = Model::from_records(open_pipe_stress_canonical_json::model::Draft {
            schema_version: "1.0.0".into(),
            project: record("project", "example"),
            records: vec![node("a", 100.), node("b", 2100.), pipe],
        })
        .unwrap();
        let span = model.get("p").unwrap();
        assert_eq!(station_limit(&model, span, "m").unwrap(), 2.);
        assert!(station_limit(&model, span, "N").is_err());
    }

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

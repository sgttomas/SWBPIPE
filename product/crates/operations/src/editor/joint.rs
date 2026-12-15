//! Use the existing connector constructor to check a joint and its referenced inputs.
use super::component::present;
use super::creation::{check_quantity, missing, normalized, position, required, Range};
use open_pipe_stress_canonical_json::model::{Datum, Model, Record};
use open_pipe_stress_frame_kernel::{
    connector::{ConnectorAttachment, ObjectiveConnector, ScaledWorkMatrix},
    tie_rod::TieRodInput,
    FrameNode, Matrix3,
};
use open_pipe_stress_units::Dimension;

const FRAMES: [&str; 3] = ["end_i_axes", "end_j_axes", "joint_axes"];

fn vector(row: &Record, name: &str, dim: Dimension) -> Result<[f64; 3], String> {
    let component = |axis| normalized(row, &format!("{name}_{axis}"), dim, Range::Signed);
    Ok([component("x")?, component("y")?, component("z")?])
}

fn axes(row: &Record) -> Result<Matrix3, String> {
    let axis = |name| -> Result<_, String> {
        let entry = |suffix| {
            normalized(
                row,
                &format!("{name}{suffix}"),
                Dimension::Dimensionless,
                Range::Signed,
            )
        };
        Ok([entry("x")?, entry("y")?, entry("z")?])
    };
    Ok([axis("x")?, axis("y")?, axis("z")?])
}

fn rod(row: &Record) -> Result<TieRodInput, String> {
    present(row, &["law", "source_reference"])?;
    Ok(TieRodInput {
        offset_i: vector(row, "offset_i", Dimension::Length)?,
        offset_j: vector(row, "offset_j", Dimension::Length)?,
        stiffness: normalized(
            row,
            "stiffness",
            Dimension::LinearStiffness,
            Range::Positive,
        )?,
        reference_extension: normalized(
            row,
            "reference_extension",
            Dimension::Length,
            Range::Signed,
        )?,
    })
}

pub(super) fn input(model: &Model, row: &Record) -> Result<(), String> {
    if row.kind == "joint_axes" {
        axes(row)?;
    } else {
        rod(row)?;
    }
    for joint in &model.records().records {
        if FRAMES.iter().any(|name| joint.text(name) == Some(&row.id))
            || joint
                .list("rods")
                .is_some_and(|rods| rods.contains(&row.id))
        {
            check(model, joint)?;
        }
    }
    Ok(())
}

fn stiffness(row: &Record) -> Result<ScaledWorkMatrix, String> {
    present(
        row,
        &[
            "stiffness_representation",
            "stiffness_source_reference",
            "stiffness_measurement_restraints",
            "stiffness_basis_transform_reference",
        ],
    )?;
    let scale = row
        .quantity("rotation_scale")
        .ok_or_else(|| missing(row, "rotation_scale"))?;
    if scale.value != 1. || scale.unit != "rad" {
        return Err(format!("{}.rotation_scale must be exactly 1 rad", row.id));
    }
    // Why: The kernel requires exactly 21 entries in this order. A fixed array checks the count at compile time.
    let term = |key| normalized(row, key, Dimension::Moment, Range::Signed);
    let upper_triangle = [
        term("work_tx_tx")?,
        term("work_tx_ty")?,
        term("work_tx_tz")?,
        term("work_tx_rx")?,
        term("work_tx_ry")?,
        term("work_tx_rz")?,
        term("work_ty_ty")?,
        term("work_ty_tz")?,
        term("work_ty_rx")?,
        term("work_ty_ry")?,
        term("work_ty_rz")?,
        term("work_tz_tz")?,
        term("work_tz_rx")?,
        term("work_tz_ry")?,
        term("work_tz_rz")?,
        term("work_rx_rx")?,
        term("work_rx_ry")?,
        term("work_rx_rz")?,
        term("work_ry_ry")?,
        term("work_ry_rz")?,
        term("work_rz_rz")?,
    ];
    let translation_scale =
        normalized(row, "translation_scale", Dimension::Length, Range::Positive)?;
    Ok(ScaledWorkMatrix {
        upper_triangle,
        translation_scale,
    })
}

fn basis(row: &Record) -> Result<(), String> {
    present(
        row,
        &[
            "motion_basis",
            "reference_state",
            "source_reference",
            "measurement_restraints",
            "basis_transform_reference",
            "validity_statement",
            "temperature_applicability",
            "calibration",
            "installed_geometry",
        ],
    )?;
    normalized(
        row,
        "installed_reference_temperature",
        Dimension::Temperature,
        Range::Positive,
    )?;
    if row.entered("includes_pressure_dependent_tangent") != Some(&Datum::Flag(false)) {
        return Err(format!(
            "{} needs a constant structural calibration without a pressure-dependent tangent",
            row.id
        ));
    }
    for key in [
        "axial",
        "lateral_y",
        "lateral_z",
        "torsional",
        "angular_y",
        "angular_z",
    ] {
        if row.entered(key).is_some() {
            return Err(format!(
                "{}.{} is a scalar rate and cannot accompany the work matrix",
                row.id, key
            ));
        }
    }
    check_quantity(row, "movement_limit", Dimension::Length, Range::Positive)?;
    let pressure_fields = [
        "effective_area",
        "thrust_basis",
        "pressure_thrust_reference",
    ];
    if required(row, "pressure_model")? == "unpressurized" {
        if pressure_fields.iter().any(|key| row.entered(key).is_some()) {
            return Err(format!(
                "{} is unpressurized but contains pressure thrust data",
                row.id
            ));
        }
    } else {
        present(row, &pressure_fields)?;
        check_quantity(row, "effective_area", Dimension::Area, Range::Positive)?;
    }
    Ok(())
}

fn hardware(model: &Model, row: &Record) -> Result<Vec<TieRodInput>, String> {
    match (required(row, "hardware")?, row.list("rods")) {
        ("untied", None) => Ok(Vec::new()),
        ("explicit_axial_rods_v1", Some(ids)) if !ids.is_empty() => {
            ids.iter().map(|id| rod(model.get(id).unwrap())).collect()
        }
        _ => Err(format!(
            "{} needs rods exactly when its hardware specifies axial rods",
            row.id
        )),
    }
}

fn topology(model: &Model, row: &Record) -> Result<(), String> {
    let id = required(row, "replaces_span")?;
    let pipe = model.get(id).unwrap();
    let mut span = [pipe.text("from_node"), pipe.text("to_node")];
    let ends = [row.text("from_node"), row.text("to_node")];
    if ends != span {
        span.reverse();
        if ends != span {
            return Err(format!("{} does not join the ends of {id}", row.id));
        }
    }
    if model
        .records()
        .records
        .iter()
        .any(|other| other.id != row.id && other.text("replaces_span") == Some(id))
    {
        return Err(format!("{id} is already replaced"));
    }
    Ok(())
}

pub(super) fn check(model: &Model, row: &Record) -> Result<(), String> {
    topology(model, row)?;
    basis(row)?;
    let linked = |name| required(row, name).map(|id| model.get(id).unwrap());
    let node = |name, index| -> Result<_, String> {
        Ok(FrameNode {
            index,
            coordinates: position(linked(name)?)?,
        })
    };
    let attachment = |frame, offset| -> Result<_, String> {
        Ok(ConnectorAttachment {
            node_axes: axes(linked(frame)?)?,
            offset_local: vector(row, offset, Dimension::Length)?,
        })
    };
    let [x, y, z] = vector(row, "reference_translation", Dimension::Length)?;
    let [rx, ry, rz] = vector(row, "reference_rotation", Dimension::Angle)?;
    let connector = ObjectiveConnector::new(
        node("from_node", 0)?,
        node("to_node", 1)?,
        attachment("end_i_axes", "end_i_offset")?,
        attachment("end_j_axes", "end_j_offset")?,
        axes(linked("joint_axes")?)?,
        stiffness(row)?,
        [x, y, z, rx, ry, rz],
    )
    .map_err(|error| format!("{}: {error}", row.id))?;
    let reference = connector
        .reference_load()
        .map_err(|error| format!("{} reference load: {error}", row.id))?;
    if row.text("reference_state") == Some("stress_free") && reference.is_some() {
        return Err(format!(
            "{} has a nonzero reference force in a stress-free state",
            row.id
        ));
    }
    let rods = hardware(model, row)?;
    connector
        .with_tie_rods(&rods)
        .map(drop)
        .map_err(|(i, error)| {
            let name = &row.list("rods").unwrap()[i];
            format!("{}.{}: {error}", row.id, name)
        })
}

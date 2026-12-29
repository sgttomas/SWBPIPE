//! Linked engineering inputs. The model has already checked reference kinds,
//! assignment uniqueness and units before these checks see the candidate.
use super::creation::{check_quantity, missing, normalized, required, Range};
use crate::pressure_authoring;
use open_pipe_stress_canonical_json::model::{
    definition::{Offer, MODEL},
    Datum, Model, Record,
};
use open_pipe_stress_units::Dimension;
use std::collections::BTreeSet;

pub(super) fn material_point(row: &Record) -> Result<(), String> {
    required(row, "material")?;
    if row.text("basis").is_none() && row.quantity("temperature").is_none() {
        return Err(format!("{} needs a temperature or material basis", row.id));
    }
    for (key, dimension) in [
        ("temperature", Dimension::Temperature),
        ("elastic_modulus", Dimension::Stress),
        ("shear_modulus", Dimension::Stress),
        ("density", Dimension::Density),
    ] {
        check_quantity(row, key, dimension, Range::Positive)?;
    }
    if let Some(ratio) = row.quantity("poisson_ratio") {
        pressure_authoring::validate_nu(&serde_json::to_value(ratio).unwrap())
            .map_err(|e| e.message)?;
    }
    check_quantity(
        row,
        "expansion_coefficient",
        Dimension::ThermalExpansionCoefficient,
        Range::Signed,
    )
}

pub(super) fn offers_behaviour(kind: &str, field: &str) -> bool {
    kind == "support_choice"
        && field == "behaviour"
        && MODEL.types[&MODEL.records[kind].fields[field]].offer == Some(Offer::AsDesigned)
}

// Why: The support may have changed since the offer was stored, even in this batch.
pub(super) fn behaviour_offer(model: &Model, row: &Record) -> Result<Datum, String> {
    let support = choice_support(row)?;
    match model.get(support).and_then(|s| s.text("family")) {
        Some(
            "linear_spring"
            | "spring_hanger"
            | "variable_spring_hanger"
            | "constant_effort_support",
        ) => Ok(Datum::Text("as_designed".into())),
        _ => Err(format!(
            "No spring or hanger behaviour offered for {support}"
        )),
    }
}

pub(super) fn choice_support(row: &Record) -> Result<&str, String> {
    required(row, "case")?;
    required(row, "support")
}

pub(super) fn support_choice(row: &Record) -> Result<(), String> {
    choice_support(row)?;
    // Why: IF-02 rejects an empty field, so a stored offer can stand alone until someone answers.
    row.fields
        .get("behaviour")
        .ok_or_else(|| missing(row, "behaviour"))
        .map(drop)
}

// Why: An override can be the only answer. Clearing it keeps the pair for later edits.
pub(super) fn friction_override(model: &Model, row: &Record) -> Result<(), String> {
    let support = choice_support(row)?;
    if model.get(support).and_then(|s| s.text("family")) != Some("friction") {
        return Err(format!(
            "{} needs a friction support, got {support}",
            row.id
        ));
    }
    Ok(())
}

fn terminal<'a>(row: &'a Record, members: &[String]) -> Result<&'a str, String> {
    let element = required(row, "element")?;
    if !members.iter().any(|id| id == element) {
        return Err(format!("End {} is outside the pressure region", row.id));
    }
    required(row, "kind")?;
    required(row, "node")
}

fn region_inputs<'a>(model: &Model, row: &'a Record) -> Result<&'a [String], String> {
    required(row, "pressure_basis")?;
    normalized(row, "pressure", Dimension::Pressure, Range::Signed)?;
    let members = row
        .list("members")
        .filter(|ids| !ids.is_empty())
        .ok_or_else(|| missing(row, "members"))?;
    let Some([a, b]) = row.list("terminals") else {
        return Err(format!("{} needs two ordered ends", row.id));
    };
    let first = terminal(model.get(a).unwrap(), members)?;
    let last = terminal(model.get(b).unwrap(), members)?;
    if first == last {
        return Err(format!("{} needs distinct terminal nodes", row.id));
    }
    Ok(members)
}

pub(super) fn basis_temperature(row: &Record) -> Result<(), String> {
    check_quantity(
        row,
        "modulus_basis_temperature",
        Dimension::Temperature,
        Range::Positive,
    )
}

pub(super) fn case_regions(model: &Model, row: &Record) -> Result<(), String> {
    let mut used = BTreeSet::new();
    for id in row.list("pressure_regions").unwrap_or_default() {
        for member in region_inputs(model, model.get(id).unwrap())? {
            if !used.insert(member) {
                return Err(format!(
                    "{member} occurs in two pressure regions of {}",
                    row.id
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn region(model: &Model, row: &Record) -> Result<(), String> {
    region_inputs(model, row)?;
    for case_row in &model.records().records {
        if case_row
            .list("pressure_regions")
            .is_some_and(|ids| ids.contains(&row.id))
        {
            case_regions(model, case_row)?;
        }
    }
    Ok(())
}

pub(super) fn end(model: &Model, row: &Record) -> Result<(), String> {
    required(row, "node")?;
    required(row, "element")?;
    required(row, "kind")?;
    for region in &model.records().records {
        if region
            .list("terminals")
            .is_some_and(|ids| ids.contains(&row.id))
        {
            region_inputs(model, region)?;
        }
    }
    Ok(())
}

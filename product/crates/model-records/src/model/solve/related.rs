//! Resolve records that refer back to a member or material independently of row order.
use super::{
    check_fields, identified, map, missing, required, value, BTreeMap, Model, Record, Value,
};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Related<'a> {
    pub points: BTreeMap<&'a str, Vec<Value>>,
    pub factors: BTreeMap<&'a str, &'a Record>,
    pub density_materials: BTreeSet<&'a str>,
    pub referenced_wind_profiles: BTreeSet<&'a str>,
    pub conditions: BTreeMap<&'a str, Vec<Value>>,
}

pub(super) fn unsupported(row: &Record) -> String {
    format!(
        "{}[{}] requires a separate solver mapping",
        row.kind, row.id
    )
}

impl<'a> Related<'a> {
    pub fn collect(model: &'a Model) -> Result<Self, String> {
        let mut index = Self::default();
        for row in &model.records().records {
            let reference = |name| row.text(name).ok_or_else(|| missing(row, name));
            match row.kind.as_str() {
                "wind_level" | "wind_load" => {
                    if let Some(profile) = row.text("profile") {
                        index.referenced_wind_profiles.insert(profile);
                    }
                }
                "material_point" => {
                    check_fields(
                        row,
                        &[
                            "material",
                            "temperature",
                            "elastic_modulus",
                            "poisson_ratio",
                            "expansion_coefficient",
                        ],
                    )?;
                    let mut point = map([
                        ("temperature", required(row, "temperature")?),
                        ("elastic_modulus", required(row, "elastic_modulus")?),
                        ("poisson_ratio", required(row, "poisson_ratio")?),
                    ]);
                    if let Some(alpha) = row.quantity("expansion_coefficient") {
                        point["thermal_expansion_coefficient"] = value(alpha);
                    }
                    index
                        .points
                        .entry(reference("material")?)
                        .or_default()
                        .push(identified(row, point));
                }
                "intensification" => {
                    let element = reference("element")?;
                    if model.get(element).unwrap().kind != "bend" {
                        return Err(unsupported(row));
                    }
                    if reference("place")? != "whole_bend" {
                        return Err(format!(
                            "intensification[{}].place is local. The solver currently needs a whole_bend pair for the entire arc of {element}, including both ends",
                            row.id
                        ));
                    }
                    // Why: The record validator has already excluded overlapping pairs.
                    index.factors.insert(element, row);
                }
                "operating_values" => {
                    check_fields(
                        row,
                        &[
                            "condition",
                            "element",
                            "contents_density",
                            "temperature",
                            "pressure",
                        ],
                    )?;
                    let mut condition = map([("key", required(row, "condition")?)]);
                    for field in ["contents_density", "temperature", "pressure"] {
                        if let Some(q) = row.quantity(field) {
                            condition[field] = value(q);
                        }
                    }
                    index
                        .conditions
                        .entry(reference("element")?)
                        .or_default()
                        .push(condition);
                }
                "pipe" | "bend" | "valve" | "flange"
                    if row.text("bare_basis") == Some("from_section") =>
                {
                    index.density_materials.insert(reference("material")?);
                }
                _ => {}
            }
        }
        Ok(index)
    }
}

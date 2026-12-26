//! Apply actual values from a library held by the native session.
use open_pipe_stress_units::Dimension;
use serde_json::Value;

const BEND: &[&str] = &["bend", "elbow"];
const BRANCH: &[&str] = &["branch", "tee", "branch_connection"];
const RIGID: &[&str] = &["reducer", "valve", "flange", "rigid", "specialty"];
const EXPANSION_JOINT: &[&str] = &["expansion_joint"];
const BEND_OR_BRANCH: &[&str] = &["bend", "elbow", "branch", "tee", "branch_connection"];
const WITH_MODIFIERS: &[&str] = &[
    "bend",
    "elbow",
    "branch",
    "tee",
    "branch_connection",
    "reducer",
    "valve",
    "flange",
    "rigid",
    "specialty",
];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// `{value, unit}` of a dimension; `positive` refuses zero and negatives.
    Quantity { dimension: Dimension, positive: bool },
    /// A dimensionless user value (unit `1` or `none`), positive.
    Ratio,
    /// Poisson's ratio: unit `1`, -1 < nu < 0.5 (`pressure_authoring::validate_nu`).
    Poisson,
    /// Non-blank text.
    Text,
    /// The exact constitutive basis token.
    Basis,
    /// The structured provenance object (judged by the document validator).
    Record,
    /// A member the apply may only remove ("replace all values").
    RemoveOnly,
}

struct Member {
    path: &'static str,
    kind: Kind,
    /// Component families the member belongs to; empty for every family.
    families: &'static [&'static str],
}

const fn q(dimension: Dimension, positive: bool) -> Kind {
    Kind::Quantity { dimension, positive }
}

const MATERIAL: &[Member] = &[
    Member { path: "label", kind: Kind::Text, families: &[] },
    Member { path: "elastic_modulus", kind: q(Dimension::Stress, true), families: &[] },
    Member { path: "shear_modulus", kind: q(Dimension::Stress, true), families: &[] },
    Member { path: "poisson_ratio", kind: Kind::Poisson, families: &[] },
    Member { path: "constitutive_basis", kind: Kind::Basis, families: &[] },
    Member { path: "thermal_expansion_coefficient", kind: q(Dimension::ThermalExpansionCoefficient, false), families: &[] },
    Member { path: "temperature_points", kind: Kind::RemoveOnly, families: &[] },
    Member { path: "expansion_laws", kind: Kind::RemoveOnly, families: &[] },
    Member { path: "provenance", kind: Kind::Text, families: &[] },
    Member { path: "provenance_record", kind: Kind::Record, families: &[] },
];

const SECTION: &[Member] = &[
    Member { path: "name", kind: Kind::Text, families: &[] },
    Member { path: "properties.outside_diameter", kind: q(Dimension::Length, true), families: &[] },
    Member { path: "properties.wall_thickness", kind: q(Dimension::Length, true), families: &[] },
    Member { path: "provenance", kind: Kind::Text, families: &[] },
    Member { path: "provenance_record", kind: Kind::Record, families: &[] },
];

const COMPONENT: &[Member] = &[
    Member { path: "label", kind: Kind::Text, families: &[] },
    Member { path: "provenance", kind: Kind::Text, families: &[] },
    Member { path: "provenance_record", kind: Kind::Record, families: &[] },
    Member { path: "geometry.bend_radius", kind: q(Dimension::Length, true), families: BEND },
    Member { path: "geometry.bend_angle", kind: q(Dimension::Angle, true), families: BEND },
    Member { path: "geometry.bend_geometry_source_reference", kind: Kind::Text, families: BEND },
    Member { path: "geometry.branch_run_size", kind: q(Dimension::Length, true), families: BRANCH },
    Member { path: "geometry.branch_header_size", kind: q(Dimension::Length, true), families: BRANCH },
    Member { path: "geometry.branch_connection_angle", kind: q(Dimension::Angle, true), families: BRANCH },
    Member { path: "geometry.branch_reinforcement_area", kind: q(Dimension::Area, true), families: BRANCH },
    Member { path: "geometry.branch_geometry_source_reference", kind: Kind::Text, families: BRANCH },
    Member { path: "geometry.rigid_body_length", kind: q(Dimension::Length, true), families: RIGID },
    Member { path: "geometry.end_a_size", kind: q(Dimension::Length, true), families: RIGID },
    Member { path: "geometry.end_b_size", kind: q(Dimension::Length, true), families: RIGID },
    Member { path: "geometry.weight", kind: q(Dimension::Force, true), families: RIGID },
    Member { path: "geometry.rigid_component_source_reference", kind: Kind::Text, families: RIGID },
    Member { path: "geometry.effective_area", kind: q(Dimension::Area, true), families: EXPANSION_JOINT },
    Member { path: "geometry.movement_limit", kind: q(Dimension::Length, true), families: EXPANSION_JOINT },
    Member { path: "geometry.expansion_joint_source_reference", kind: Kind::Text, families: EXPANSION_JOINT },
    Member { path: "modifiers.sif_user_value", kind: Kind::Ratio, families: BEND },
    Member { path: "modifiers.flexibility_factor_user_value", kind: Kind::Ratio, families: BEND_OR_BRANCH },
    Member { path: "modifiers.sif_in_plane_user_value", kind: Kind::Ratio, families: BEND },
    Member { path: "modifiers.sif_out_of_plane_user_value", kind: Kind::Ratio, families: BEND },
    Member { path: "modifiers.linear_stiffness_user_value", kind: q(Dimension::LinearStiffness, true), families: RIGID },
    Member { path: "modifiers.rotational_stiffness_user_value", kind: q(Dimension::RotationalStiffness, true), families: RIGID },
    Member { path: "modifiers.source_reference", kind: Kind::Text, families: WITH_MODIFIERS },
];

fn check_value(member: &Member, value: &Value) -> Result<(), String> {
    let path = member.path;
    match member.kind {
        Kind::Text => match value.as_str() {
            Some(text) if !text.trim().is_empty() => Ok(()),
            _ => Err(format!("`{path}` must be non-blank text.")),
        },
        Kind::Basis => (value.as_str() == Some("homogeneous_isotropic_E_nu_v1"))
            .then_some(())
            .ok_or_else(|| format!("`{path}` must be `homogeneous_isotropic_E_nu_v1`.")),
        Kind::Record => value
            .is_object()
            .then_some(())
            .ok_or_else(|| format!("`{path}` must be an object.")),
        Kind::RemoveOnly => Err(format!("`{path}` can only be removed by a library apply.")),
        Kind::Poisson => crate::pressure_authoring::validate_nu(value).map_err(|error| format!("`{path}`: {}", error.message)),
        Kind::Ratio | Kind::Quantity { .. } => {
            let record = value
                .as_object()
                .filter(|record| record.len() == 2 && record.contains_key("value") && record.contains_key("unit"))
                .ok_or_else(|| format!("`{path}` must be a quantity with exactly value and unit."))?;
            let number = record
                .get("value")
                .and_then(Value::as_f64)
                .filter(|number| number.is_finite())
                .ok_or_else(|| format!("`{path}` value must be a finite number."))?;
            let unit = record
                .get("unit")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("`{path}` unit must be text."))?;
            let (dimension, positive) = match member.kind {
                Kind::Quantity { dimension, positive } => (dimension, positive),
                _ => (Dimension::Dimensionless, true),
            };
            let unit_ok = if member.kind == Kind::Ratio {
                matches!(unit, "1" | "none") || crate::unit_symbol_matches_dimension(unit, dimension)
            } else {
                crate::unit_symbol_matches_dimension(unit, dimension)
            };
            if !unit_ok {
                return Err(format!(
                    "`{path}` unit `{unit}` is not an accepted DEC-018 {} unit; nothing is converted.",
                    dimension.as_str()
                ));
            }
            if positive && number <= 0.0 {
                return Err(format!("`{path}` must be positive."));
            }
            Ok(())
        }
    }
}

/// True when the change writes any user-entered modifier member (k, a SIF,
/// a stiffness scaling or stiffness, or the modifier source; RT-E1 M2-D1).
#[cfg(test)]
pub(crate) fn writes_modifiers(intent: &Value) -> bool {
    intent
        .pointer("/change/after")
        .and_then(Value::as_str)
        .and_then(|after| serde_json::from_str::<Value>(after).ok())
        .and_then(|after| after.as_object().map(|o| o.keys().any(|k| k.starts_with("modifiers."))))
        .unwrap_or(false)
}

// Why: D-7 retains this historical predicate for comparison until the library move.
#[cfg(test)]
pub(crate) fn writes_flexibility(intent: &Value) -> bool {
    intent
        .pointer("/change/after")
        .and_then(Value::as_str)
        .and_then(|after| serde_json::from_str::<Value>(after).ok())
        .is_some_and(|after| after.get("modifiers.flexibility_factor_user_value").is_some())
}

/// The isotropic shear modulus a library insert derives from E and ν (W-17
/// §2.3a), in Pa, bit for bit the value the exact route derives for the same
/// inputs:
///
/// - E is normalized to Pa by `open_pipe_stress_units::convert_for_dimension`
///   with the stress dimension and canonical unit, as the solver's
///   `normalize_quantity` does (identity for Pa, so no rounding then);
/// - G = E_Pa / (2 × (1 + ν)), evaluated in that order in binary64:
///   one rounding for 1 + ν, an exact doubling, one rounding for the quotient.
///   `IsotropicENu::new` (`product_physics/src/pressure_exact.rs`, called from
///   `pressure_material.rs`) evaluates the same order through its dyadic
///   `Scaled` type, whose add and divide round exactly as binary64 does for
///   normal values.
///
/// The value is stored in Pa (not E's entered unit): converting it back to
/// the entered unit and again to Pa on the pressure-free route could change
/// its last bit.
pub fn derived_shear_modulus_pa(elastic_modulus: f64, unit: &str, poisson_ratio: f64) -> Result<f64, String> {
    use open_pipe_stress_units::{canonical_unit, convert_for_dimension, unit_by_symbol};
    let from = unit_by_symbol(unit, Dimension::Stress).map_err(|error| error.to_string())?;
    let to = canonical_unit(Dimension::Stress).ok_or("no canonical stress unit")?;
    let e_pa = convert_for_dimension(elastic_modulus, Dimension::Stress, from, to).map_err(|error| error.to_string())?;
    if !e_pa.is_finite() || e_pa <= 0.0 || !poisson_ratio.is_finite() || poisson_ratio <= -1.0 || poisson_ratio >= 0.5 {
        return Err("E/ν requires finite E > 0 and -1 < ν < 0.5".into());
    }
    let g = e_pa / (2.0 * (1.0 + poisson_ratio));
    if !g.is_finite() || g <= 0.0 || !g.is_normal() {
        return Err("E/ν gives no representable positive G".into());
    }
    Ok(g)
}

pub(crate) mod native {
    use super::{check_value, Member, COMPONENT, MATERIAL, SECTION};
    use crate::editor::{parse, RecordProvider, Sources, Values};
    use open_pipe_stress_canonical_json::document_validator::is_file_name;
    use open_pipe_stress_canonical_json::model::{definition::MODEL, Origin};
    use serde::{Deserialize, Serialize};
    use std::collections::BTreeMap;

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Row {
        kind: String,
        values: Values,
    }

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        version: String,
        records: BTreeMap<String, Row>,
    }

    pub(crate) struct Library {
        file: String,
        digest: String,
        data: Input,
    }

    fn property(kind: &str, key: &str) -> Option<&'static Member> {
        const SCALE: Member = Member {
            path: "modifiers.stiffness_scaling_user_value",
            kind: super::Kind::Ratio,
            families: super::RIGID,
        };
        let (members, path) = match kind {
            "material" => (
                MATERIAL,
                match key {
                    "name" => "label",
                    "expansion_coefficient" => "thermal_expansion_coefficient",
                    other => other,
                },
            ),
            "section" => (
                SECTION,
                match key {
                    "outside_diameter" => "properties.outside_diameter",
                    "wall_thickness" => "properties.wall_thickness",
                    other => other,
                },
            ),
            "intensification" => (
                COMPONENT,
                match key {
                    "in_plane" => "modifiers.sif_in_plane_user_value",
                    "out_of_plane" => "modifiers.sif_out_of_plane_user_value",
                    _ => return None,
                },
            ),
            family if super::WITH_MODIFIERS.contains(&family) || family == "expansion_joint" => (
                COMPONENT,
                match key {
                    "name" => "label",
                    "radius" => "geometry.bend_radius",
                    "angle" => "geometry.bend_angle",
                    "geometry_source" => {
                        return COMPONENT.iter().find(|member| {
                            member.families.contains(&family)
                                && member.path.ends_with("_source_reference")
                        })
                    }
                    "flexibility_in_plane" | "flexibility_out_of_plane" | "flexibility_factor" => {
                        "modifiers.flexibility_factor_user_value"
                    }
                    "modifier_source" => "modifiers.source_reference",
                    "run_size" => "geometry.branch_run_size",
                    "header_size" => "geometry.branch_header_size",
                    "connection_angle" => "geometry.branch_connection_angle",
                    "reinforcement_area" => "geometry.branch_reinforcement_area",
                    "rigid_body_length" => "geometry.rigid_body_length",
                    "end_a_size" => "geometry.end_a_size",
                    "end_b_size" => "geometry.end_b_size",
                    "stiffness_scale" if super::RIGID.contains(&family) => return Some(&SCALE),
                    "component_weight" => "geometry.weight",
                    "linear_stiffness" => "modifiers.linear_stiffness_user_value",
                    "rotational_stiffness" => "modifiers.rotational_stiffness_user_value",
                    "effective_area" => "geometry.effective_area",
                    "movement_limit" => "geometry.movement_limit",
                    _ => return None,
                },
            ),
            _ => return None,
        };
        members.iter().find(|member| {
            member.path == path
                && (member.families.is_empty()
                    || member.families.contains(&kind)
                    || kind == "intensification")
        })
    }

    fn admissible(row: &Row) -> Result<(), String> {
        let kind = MODEL
            .records
            .get(&row.kind)
            .ok_or_else(|| format!("Unknown library record type {}", row.kind))?;
        if row.values.is_empty() {
            return Err("An applied record must hold values".into());
        }
        for (field, value) in &row.values {
            let member = property(&row.kind, field)
                .ok_or_else(|| format!("A library cannot set {}.{field}", row.kind))?;
            let domain = kind
                .fields
                .get(field)
                .ok_or_else(|| format!("Unknown library field {field}"))?;
            if !MODEL.types[domain].accepts_literal(value) {
                return Err(format!("Invalid library value for {field}"));
            }
            let raw = serde_json::to_value(value).unwrap();
            if field == "component_weight"
                && open_pipe_stress_units::unit_by_symbol(
                    raw["unit"].as_str().unwrap(),
                    super::Dimension::Mass,
                )
                .is_ok()
            {
                let mass = Member {
                    kind: super::q(super::Dimension::Mass, true),
                    ..*member
                };
                check_value(&mass, &raw)?;
            } else {
                check_value(member, &raw)?;
            }
        }
        let inside = row.values.contains_key("flexibility_in_plane");
        let outside = row.values.contains_key("flexibility_out_of_plane");
        if inside != outside {
            return Err("Choose both bend flexibility factors together".into());
        }
        if (inside
            || [
                "flexibility_factor",
                "linear_stiffness",
                "rotational_stiffness",
                "stiffness_scale",
            ]
            .iter()
            .any(|key| row.values.contains_key(*key)))
            && !row.values.contains_key("modifier_source")
        {
            return Err("Supply the source of the selected modifiers".into());
        }
        if row.kind == "intensification" && row.values.len() != 2 {
            return Err("Choose both intensification factors together".into());
        }
        Ok(())
    }

    impl Library {
        pub(crate) fn read(file: &str, bytes: &[u8]) -> Result<Self, String> {
            let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
            let data: Input = parse(text)?;
            if !is_file_name(file) {
                return Err("Name the library file without its folder".into());
            }
            if data.version.trim().is_empty() || data.records.is_empty() {
                return Err("Supply the library's version and records".into());
            }
            for (id, row) in &data.records {
                if id.trim().is_empty() || id.trim() != id {
                    return Err("Each library record needs an unpadded identity".into());
                }
                admissible(row).map_err(|reason| format!("{file} {id}: {reason}"))?;
            }
            Ok(Self {
                file: file.into(),
                digest: crate::sha256_hex(text),
                data,
            })
        }
    }

    impl Sources {
        // Why: The editor gets the host's bytes without letting a call choose a file.
        pub fn add_library(&mut self, key: &str, file: &str, bytes: &[u8]) -> Result<(), String> {
            self.add_provider(key, Library::read(file, bytes)?)
        }
    }

    impl RecordProvider for Library {
        fn select(&self, kind: &str, entry: &str) -> Result<(Values, Origin), String> {
            let row = self
                .data
                .records
                .get(entry)
                .ok_or_else(|| format!("No library record {entry}"))?;
            if row.kind != kind {
                return Err(format!("Cannot apply a {} record to {kind}", row.kind));
            }
            Ok((
                row.values.clone(),
                Origin::Library {
                    file: self.file.clone(),
                    version: self.data.version.clone(),
                    content_sha256: self.digest.clone(),
                    record: entry.into(),
                },
            ))
        }
    }
}


#[cfg(test)]
mod earlier_fields {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_earlier_library_predicates_still_identify_the_restricted_inputs() {
        let k=json!({"change":{"after":json!({"modifiers.flexibility_factor_user_value":1.3}).to_string()}});
        assert!(writes_flexibility(&k));
        assert!(writes_modifiers(&k));
        let pair=json!({"change":{"after":json!({"modifiers.sif_in_plane_user_value":1.1,"modifiers.sif_out_of_plane_user_value":1.2}).to_string()}});
        assert!(!writes_flexibility(&pair));
        assert!(writes_modifiers(&pair));
        assert!(!writes_modifiers(&json!({})));
    }
}

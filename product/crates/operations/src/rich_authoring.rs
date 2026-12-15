//! Entered quantities, section geometry, hanger inputs and wind coverage.
use open_pipe_stress_units::{canonical_unit, convert_for_dimension, unit_by_symbol, Dimension};
use serde_json::{Map, Value};
use std::collections::HashSet;
#[derive(Debug, Clone)]
pub(crate) struct RichError {
    #[cfg(test)]
    pub code: &'static str,
    pub message: String,
}

type Result<T> = std::result::Result<T, RichError>;
fn err(message: impl Into<String>) -> RichError {
    RichError {
        #[cfg(test)]
        code: "OP-RICH-PAYLOAD-INVALID",
        message: message.into(),
    }
}
fn object<'a>(v: &'a Value, keys: &[&str]) -> Result<&'a Map<String, Value>> {
    let o = v.as_object().ok_or_else(|| err("Expected a JSON object"))?;
    if let Some(k) = o.keys().find(|k| !keys.contains(&k.as_str())) {
        return Err(err(format!("Unknown field {k}")));
    }
    Ok(o)
}
fn text<'a>(v: Option<&'a Value>, name: &str) -> Result<&'a str> {
    v.and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| err(format!("{name} must be a nonempty string")))
}
fn optional_text(o: &Map<String, Value>, keys: &[&str]) -> Result<()> {
    for k in keys {
        if let Some(v) = o.get(*k) {
            text(Some(v), k)?;
        }
    }
    Ok(())
}
fn enum_text<'a>(v: Option<&'a Value>, name: &str, choices: &[&str]) -> Result<&'a str> {
    let s = text(v, name)?;
    if !choices.contains(&s) {
        return Err(err(format!("Unsupported {name}: {s}")));
    }
    Ok(s)
}
pub(crate) fn quantity(v: &Value, dim: Dimension, positive: bool) -> Result<f64> {
    let o = object(v, &["value", "unit"])?;
    let n = o
        .get("value")
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite())
        .ok_or_else(|| err("Quantity requires a finite value"))?;
    let unit = text(o.get("unit"), "quantity.unit")?;
    // Dimensionless model quantities also use the established `none` alias.
    let normalized = if dim == Dimension::Dimensionless && unit == "none" {
        n
    } else {
        let from = unit_by_symbol(unit, dim).map_err(|e| err(e.to_string()))?;
        let to = canonical_unit(dim).ok_or_else(|| err("No canonical unit"))?;
        convert_for_dimension(n, dim, from, to).map_err(|e| err(e.to_string()))?
    };
    if !normalized.is_finite() || (positive && normalized <= 0.0) {
        return Err(err("Quantity must be finite and positive"));
    }
    Ok(normalized)
}
pub(crate) fn nonnegative(v: &Value, dim: Dimension) -> Result<f64> {
    let n = quantity(v, dim, false)?;
    if n < 0.0 {
        return Err(err("Quantity must be nonnegative"));
    }
    Ok(n)
}

/// Check explicit inline source inputs without normalizing their stored JSON.
/// The return value marks an incomplete insulation pair, which remains
/// authorable but cannot supply insulation mass until both inputs are present.
pub(crate) fn validate_pipe_section_inputs(section: &Value) -> Result<bool> {
    let record = object(
        section,
        &[
            "outside_diameter",
            "wall_thickness",
            "material_density",
            "mill_tolerance",
            "corrosion_allowance",
            "contents_density",
            "insulation_thickness",
            "insulation_density",
        ],
    )?;
    quantity(&section["outside_diameter"], Dimension::Length, true)?;
    let wall = quantity(&section["wall_thickness"], Dimension::Length, true)?;
    for (key, dimension, positive) in [
        ("material_density", Dimension::Density, true),
        ("mill_tolerance", Dimension::Length, false),
        ("corrosion_allowance", Dimension::Length, false),
        ("contents_density", Dimension::Density, false),
        ("insulation_thickness", Dimension::Length, false),
        ("insulation_density", Dimension::Density, false),
    ] {
        if let Some(value) = record.get(key).filter(|v| key == "corrosion_allowance" || !v.is_null()) {
            let normalized = if positive {
                quantity(value, dimension, true)
            } else {
                nonnegative(value, dimension)
            }
            .map_err(|error| err(format!("section.{key}: {}", error.message)))?;
            if key == "mill_tolerance" && wall - normalized <= 0.0 {
                return Err(err("Mill tolerance must leave a positive effective wall"));
            }
        }
    }
    if let Some(allowance) = record.get("corrosion_allowance") {
        let allowance = nonnegative(allowance, Dimension::Length)?;
        let mill = match record.get("mill_tolerance").filter(|value| !value.is_null()) {
            Some(value) => nonnegative(value, Dimension::Length)?,
            None => 0.0,
        };
        if mill + allowance >= wall {
            return Err(err("Mill tolerance plus corrosion allowance must leave a positive wall"));
        }
    }
    Ok(record
        .get("insulation_thickness")
        .is_some_and(|v| !v.is_null())
        != record
            .get("insulation_density")
            .is_some_and(|v| !v.is_null()))
}

fn dof(v: Option<&Value>) -> Result<&str> {
    enum_text(
        v,
        "DOF",
        &[
            "UX", "Ux", "ux", "UY", "Uy", "uy", "UZ", "Uz", "uz", "RX", "Rx", "rx", "RY", "Ry",
            "ry", "RZ", "Rz", "rz",
        ],
    )
}
fn stiffness_identity(v: &Value) -> Result<(String, f64)> {
    let o = object(v, &["dof", "value"])?;
    let d = dof(o.get("dof"))?.to_ascii_uppercase();
    let value = quantity(
        o.get("value")
            .ok_or_else(|| err("Missing stiffness value"))?,
        if d.starts_with('U') {
            Dimension::LinearStiffness
        } else {
            Dimension::RotationalStiffness
        },
        true,
    )?;
    Ok((d, value))
}
fn stiffness(v: &Value) -> Result<()> {
    stiffness_identity(v).map(|_| ())
}
const SUPPORT_FAMILIES: &[&str] = &[
    "anchor",
    "guide",
    "line_stop",
    "vertical_support",
    "spring",
    "variable_spring_hanger",
    "spring_hanger",
    "constant_effort_support",
    "nonlinear",
];

pub(crate) fn validate_support_hardware(o: &Map<String, Value>) -> Result<()> {
    let restraints = o
        .get("restraints")
        .and_then(Value::as_array)
        .ok_or_else(|| err("Support requires restraints array"))?;
    let mut seen = HashSet::new();
    for v in restraints {
        let d = dof(Some(v))?.to_ascii_uppercase();
        if !seen.insert(d) {
            return Err(err("Duplicate restraint DOF"));
        }
    }
    optional_text(o, &["provenance"])?;
    if let Some(family) = o.get("family").filter(|value| !value.is_null()) {
        enum_text(Some(family), "family", SUPPORT_FAMILIES)?;
    }
    let top_stiffness = o.get("stiffness").map(stiffness_identity).transpose()?;
    let hanger_type = o
        .get("hanger")
        .and_then(|h| h.get("hanger_type"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| o.get("family").and_then(Value::as_str).map(str::trim));
    if let Some(h) = o.get("hanger") {
        let h = object(
            h,
            &[
                "hanger_type",
                "stiffness",
                "installed_load",
                "cold_load",
                "hot_load",
                "constant_load",
                "travel_range",
                "movement_limit",
                "manufacturer_reference",
                "source_reference",
                "load_side_review_reference",
                "mechanics_consumption",
            ],
        )?;
        optional_text(
            h,
            &[
                "hanger_type",
                "manufacturer_reference",
                "source_reference",
                "load_side_review_reference",
                "mechanics_consumption",
            ],
        )?;
        if let Some(t) = h.get("hanger_type") {
            enum_text(
                Some(t),
                "hanger_type",
                &[
                    "variable_spring_hanger",
                    "spring_hanger",
                    "constant_effort_support",
                ],
            )?;
        }
        let hanger_stiffness = h.get("stiffness").map(stiffness_identity).transpose()?;
        if let (Some(top), Some(hanger)) = (&top_stiffness, &hanger_stiffness) {
            if top != hanger {
                return Err(err("Support stiffness and hanger stiffness must have the same DOF and exactly equal normalized value; correct the conflicting definitions."));
            }
        }
        for k in ["installed_load", "cold_load", "hot_load", "constant_load"] {
            if let Some(v) = h.get(k) {
                quantity(v, Dimension::Force, false)?;
            }
        }
        for k in ["travel_range", "movement_limit"] {
            if let Some(v) = h.get(k) {
                quantity(v, Dimension::Length, false)?;
            }
        }
        if matches!(
            hanger_type,
            Some("variable_spring_hanger" | "spring_hanger" | "constant_effort_support")
        ) {
            text(h.get("hanger_type"), "hanger.hanger_type")?;
            text(h.get("source_reference"), "hanger.source_reference")?;
            let travel = h
                .get("travel_range")
                .map(|q| quantity(q, Dimension::Length, false))
                .transpose()?;
            let movement = h
                .get("movement_limit")
                .map(|q| quantity(q, Dimension::Length, false))
                .transpose()?;
            if !travel.is_some_and(|q| q > 0.0) && !movement.is_some_and(|q| q > 0.0) {
                return Err(err(
                    "Hanger requires positive travel_range or movement_limit",
                ));
            }
            if hanger_type == Some("constant_effort_support") {
                quantity(
                    h.get("constant_load")
                        .ok_or_else(|| err("Missing constant_load"))?,
                    Dimension::Force,
                    true,
                )?;
            } else {
                stiffness(
                    o.get("stiffness")
                        .or_else(|| h.get("stiffness"))
                        .ok_or_else(|| err("Variable hanger requires stiffness"))?,
                )?;
                for k in ["installed_load", "cold_load", "hot_load"] {
                    quantity(
                        h.get(k).ok_or_else(|| err(format!("Missing hanger {k}")))?,
                        Dimension::Force,
                        true,
                    )?;
                }
            }
        }
    } else if matches!(
        hanger_type,
        Some("variable_spring_hanger" | "spring_hanger" | "constant_effort_support")
    ) {
        return Err(err("Named hanger family requires hanger object"));
    }
    if o.get("family").and_then(Value::as_str) == Some("spring") && o.get("nonlinear").is_none() {
        stiffness(
            o.get("stiffness")
                .or_else(|| o.get("hanger").and_then(|h| h.get("stiffness")))
                .ok_or_else(|| err("Spring family requires explicit stiffness and DOF"))?,
        )?;
    }
    Ok(())
}

pub(crate) fn wind_bounds(start: f64, end: f64) -> Result<()> {
    if start < 0.0 || start >= end || end > 1.0 {
        return Err(err("Wind extent requires 0 <= start < end <= 1"));
    }
    Ok(())
}

pub(crate) fn wind_disjoint(list: &mut [(f64, f64)]) -> Result<()> {
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
    if list.windows(2).any(|w| w[1].0 < w[0].1) {
        return Err(err("Wind extents overlap on the same pipe"));
    }
    Ok(())
}

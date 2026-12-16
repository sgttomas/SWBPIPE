//! Validated, atomic rich-authoring replacements. No physics is computed here.
use open_pipe_stress_units::{canonical_unit, convert_for_dimension, unit_by_symbol, Dimension};
use serde_json::{json, Map, Value};
use open_pipe_stress_product_physics::{PreviewModel, self_weight::{inspect_applied_self_weight, AppliedSelfWeightState}};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone)]
pub(crate) struct RichError {
    pub code: &'static str,
    pub message: String,
}
#[derive(Debug, Clone)]
pub(crate) struct RichEdit {
    /// Entity-relative paths. None removes an optional configuration member.
    pub writes: Vec<(Vec<String>, Option<Value>)>,
    pub current_display: String,
    pub warnings: Vec<String>,
}
type Result<T> = std::result::Result<T, RichError>;
fn err(message: impl Into<String>) -> RichError {
    RichError {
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

fn entity<'a>(model: &'a Value, collection: &str, id: &str) -> Result<&'a Value> {
    let list = model
        .get(collection)
        .and_then(Value::as_array)
        .ok_or_else(|| err(format!("Missing {collection} collection")))?;
    let mut matches = list
        .iter()
        .filter(|v| v.get("id").and_then(Value::as_str) == Some(id));
    let value = matches
        .next()
        .ok_or_else(|| err(format!("Unknown {collection} reference {id}")))?;
    if matches.next().is_some() {
        return Err(err(format!("Ambiguous {collection} reference {id}")));
    }
    Ok(value)
}
const CONFIG: &[&str] = &[
    "family",
    "restraints",
    "stiffness",
    "hanger",
    "nonlinear",
    "provenance",
];
fn projection(value: &Value, keys: &[&str]) -> Value {
    Value::Object(
        keys.iter()
            .filter_map(|k| value.get(*k).map(|v| ((*k).to_string(), v.clone())))
            .collect(),
    )
}
fn exposure(wind: &Value) -> Value {
    json!({"exposed_pipe_refs":wind.get("exposed_pipe_refs").cloned().unwrap_or(json!([])),"exposed_spans":wind.get("exposed_spans").cloned().unwrap_or(json!([]))})
}
/// None means this module does not own the requested field. Caller must gate the
/// operation kind: update_support, set_field, update_load respectively.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve(
    model: &Value,
    object_type: &str,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
) -> Result<Option<RichEdit>> {
    if object_type == "Load" && field_path == "generated_self_weight" {
        return generated_self_weight(model, target_ref, before, after, unit, dimension).map(Some);
    }
    let collection = match (object_type, field_path) {
        ("Support", "configuration") => "supports",
        ("Material", "temperature_points") => "materials",
        ("Load", "equivalent_static.wind.exposure") => "load_cases",
        _ => return Ok(None),
    };
    if unit != "none" || dimension != "dimensionless" {
        return Err(err("Rich replacement envelope requires unit none and dimension dimensionless; quantities carry individual units"));
    }
    let current = entity(model, collection, target_ref)?;
    let current_display = match collection {
        "supports" => crate::canonical_json(&projection(current, CONFIG)),
        "materials" => current
            .get("temperature_points")
            .map(crate::canonical_json)
            .unwrap_or_else(|| "not_present".into()),
        _ => crate::canonical_json(&exposure(
            current
                .pointer("/equivalent_static/wind")
                .ok_or_else(|| err("Wind configuration must exist before exposure authoring"))?,
        )),
    };
    if before != current_display {
        return Err(RichError {
            code: "OP-BEFORE-VALUE-MISMATCH",
            message: "Rich replacement before value is stale; refresh the configuration".into(),
        });
    }
    let mut after: Value =
        serde_json::from_str(after).map_err(|e| err(format!("Invalid replacement JSON: {e}")))?;
    // A semantic no-op keeps original numeric representations and entered units.
    let no_op = crate::canonical_json(&after) == current_display;
    if no_op {
        after = match collection {
            "supports" => projection(current, CONFIG),
            "materials" => current["temperature_points"].clone(),
            _ => exposure(current.pointer("/equivalent_static/wind").unwrap()),
        };
    }
    let mut warnings = Vec::new();
    let writes = match collection {
        "supports" => {
            object(&after, CONFIG)?;
            let mut prospective = current.clone();
            let o = prospective
                .as_object_mut()
                .ok_or_else(|| err("Support must be an object"))?;
            for key in CONFIG {
                if let Some(v) = after.get(*key) {
                    o.insert((*key).into(), v.clone());
                } else {
                    o.remove(*key);
                }
            }
            validate_support_configuration(model, &prospective)?;
            // The same empty-list rule as create_support and the direct restraint
            // replacement: only a support that admits it may be left with no restraint, so
            // removing the nonlinear member or hanger of such a support takes a restraint.
            if !no_op
                && prospective["restraints"].as_array().is_some_and(Vec::is_empty)
                && !crate::support_admits_empty_restraints(&prospective)
            {
                return Err(RichError {
                    code: "OP-RESTRAINT-SET-EMPTY",
                    message: "Replacement configuration leaves the support with no restraint, nonlinear DOF or variable spring hanger DOF; removing a support entirely is a delete operation.".into(),
                });
            }
            let prospective_id = prospective["id"].clone();
            let mut candidate = model.clone();
            let supports = candidate["supports"]
                .as_array_mut()
                .ok_or_else(|| err("Missing supports"))?;
            *supports
                .iter_mut()
                .find(|s| s["id"] == prospective_id)
                .ok_or_else(|| err("Support missing"))? = prospective;
            // Recheck derived reaction consumers against the prospective source.
            for support in candidate["supports"].as_array().unwrap() {
                if support
                    .pointer("/nonlinear/normal_reaction_source/support_ref")
                    .and_then(Value::as_str)
                    == Some(target_ref)
                {
                    validate_nonlinear(&candidate, &support["nonlinear"])?;
                }
            }
            CONFIG
                .iter()
                .map(|key| (vec![(*key).into()], after.get(*key).cloned()))
                .collect()
        }
        "materials" => {
            validate_temperature_points(model, current, &after, &mut warnings)?;
            crate::load_state_authoring::refuse_point_orphans(model, current, &after)?;
            vec![(vec!["temperature_points".into()], Some(after))]
        }
        _ => {
            validate_exposure(model, &after, &mut warnings)?;
            vec![
                (
                    vec![
                        "equivalent_static".into(),
                        "wind".into(),
                        "exposed_pipe_refs".into(),
                    ],
                    Some(after["exposed_pipe_refs"].clone()),
                ),
                (
                    vec![
                        "equivalent_static".into(),
                        "wind".into(),
                        "exposed_spans".into(),
                    ],
                    Some(after["exposed_spans"].clone()),
                ),
            ]
        }
    };
    Ok(Some(RichEdit {
        writes: if no_op { Vec::new() } else { writes },
        current_display,
        warnings,
    }))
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
/// Validates top-level rich fields of a full support without mutating it. Legacy
/// properties remain owned by the existing support authoring implementation.
pub(crate) fn validate_support_configuration(model: &Value, support: &Value) -> Result<()> {
    let o = support
        .as_object()
        .ok_or_else(|| err("Support must be an object"))?;
    entity(model, "nodes", text(o.get("node"), "support.node")?)?;
    validate_support_hardware(o)?;
    if let Some(v) = o.get("nonlinear") {
        validate_nonlinear(model, v)?;
    }
    Ok(())
}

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
fn validate_nonlinear(model: &Value, v: &Value) -> Result<()> {
    let o = object(
        v,
        &[
            "behavior",
            "dof",
            "initial_state",
            "active_when",
            "contact_when",
            "closes_when",
            "gap",
            "friction_coefficient",
            "normal_reaction",
            "normal_reaction_source",
        ],
    )?;
    let behavior = enum_text(
        o.get("behavior"),
        "nonlinear.behavior",
        &[
            "one_way", "one-way", "oneway", "gap", "lift_off", "lift-off", "liftoff", "friction",
        ],
    )?;
    dof(o.get("dof"))?;
    enum_text(
        o.get("initial_state"),
        "initial_state",
        &[
            "active", "ACTIVE", "inactive", "INACTIVE", "sticking", "STICKING", "sliding",
            "SLIDING",
        ],
    )?;
    for k in ["active_when", "contact_when"] {
        if o.contains_key(k)
            || (k == "active_when" && matches!(behavior, "one_way" | "one-way" | "oneway"))
            || (k == "contact_when" && matches!(behavior, "lift_off" | "lift-off" | "liftoff"))
        {
            enum_text(
                o.get(k),
                k,
                &[
                    "positive_reaction",
                    "positive",
                    "POSITIVE_REACTION",
                    "POSITIVE",
                    "negative_reaction",
                    "negative",
                    "NEGATIVE_REACTION",
                    "NEGATIVE",
                ],
            )?;
        }
    }
    if o.contains_key("closes_when") || behavior == "gap" {
        enum_text(
            o.get("closes_when"),
            "closes_when",
            &[
                "positive_displacement",
                "positive",
                "POSITIVE_DISPLACEMENT",
                "POSITIVE",
                "negative_displacement",
                "negative",
                "NEGATIVE_DISPLACEMENT",
                "NEGATIVE",
            ],
        )?;
    }
    for (key, dim, required) in [
        ("gap", Dimension::Length, behavior == "gap"),
        (
            "friction_coefficient",
            Dimension::Dimensionless,
            behavior == "friction",
        ),
        ("normal_reaction", Dimension::Force, false),
    ] {
        if let Some(v) = o.get(key) {
            nonnegative(v, dim)?;
        } else if required {
            return Err(err(format!("Missing nonlinear {key}")));
        }
    }
    if behavior == "friction"
        && (o.contains_key("normal_reaction") == o.contains_key("normal_reaction_source"))
    {
        return Err(err(
            "Friction requires exactly one normal reaction value or source",
        ));
    }
    if let Some(source) = o.get("normal_reaction_source") {
        let s = object(source, &["support_ref", "dof"])?;
        let target = entity(
            model,
            "supports",
            text(s.get("support_ref"), "support_ref")?,
        )?;
        // DEL-04-04 REQ-012: a translational DOF the source rigidly restrains,
        // or a one-way or lift-off support's own translational DOF.
        let bearing = target.get("nonlinear").filter(|n| !n.is_null());
        if let (None, Some(kind)) = (bearing, non_rigid_source_kind(target)) {
            return Err(err(format!(
                "Friction normal source must rigidly restrain the DOF (an anchor, guide, line stop or vertical support) or be a one-way or lift-off support; this source is a {kind}, which acts through its stiffness or its load"
            )));
        }
        if let Some(n) = bearing {
            let kind = n.get("behavior").and_then(Value::as_str).unwrap_or("");
            if !matches!(
                kind,
                "one_way" | "one-way" | "oneway" | "lift_off" | "lift-off" | "liftoff"
            ) {
                return Err(err(
                    "Friction normal source must be a linear support or a one-way or lift-off support",
                ));
            }
        }
        let d = dof(s.get("dof"))?.to_ascii_uppercase();
        if !d.starts_with('U') {
            return Err(err("Friction normal source DOF must be translational"));
        }
        if let Some(n) = bearing {
            if !n
                .get("dof")
                .and_then(Value::as_str)
                .is_some_and(|own| own.eq_ignore_ascii_case(&d))
            {
                return Err(err(
                    "Friction normal source DOF must be the one-way or lift-off support's own DOF",
                ));
            }
        } else if !target
            .get("restraints")
            .and_then(Value::as_array)
            .is_some_and(|a| {
                a.iter()
                    .any(|v| v.as_str().is_some_and(|v| v.eq_ignore_ascii_case(&d)))
            })
        {
            return Err(err("Friction normal source DOF must be restrained"));
        }
        entity(model, "nodes", text(target.get("node"), "source.node")?)?;
    }
    Ok(())
}
/// The applier's copy of the solve's friction-normal source rule
/// (`core/product_physics` `non_rigid_source_kind`, DEL-04-04): the kind of a
/// support with no nonlinear member that acts through the stiffness or the
/// loads, read as the solve reads it (the hanger type, trimmed and non-empty,
/// before the trimmed family; the family `spring` and `snubber` as entered).
fn non_rigid_source_kind(support: &Value) -> Option<&'static str> {
    let family = support.get("family").and_then(Value::as_str);
    let hanger_type = support
        .pointer("/hanger/hanger_type")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .or_else(|| family.map(str::trim));
    match (hanger_type, family) {
        (Some("constant_effort_support"), _) => Some("constant-effort support"),
        (Some("spring_hanger"), _) => Some("spring hanger"),
        (Some("variable_spring_hanger"), _) => Some("variable spring hanger"),
        (_, Some("spring")) => Some("spring"),
        (_, Some("snubber")) => Some("snubber"),
        _ => None,
    }
}
fn validate_temperature_points(
    model: &Value,
    material: &Value,
    points: &Value,
    warnings: &mut Vec<String>,
) -> Result<()> {
    // Model 0.4.0 requires the exact pressure contract and carries the same
    // E/nu point basis (review B F9). Its thermal definitions live in the
    // load/reference state (expansion laws or explicit interval states), so a
    // point's `thermal_expansion_coefficient` is not an interpolation input.
    let load_state = open_pipe_stress_product_physics::carries_load_reference_state(model);
    let exact_profile = crate::is_exact_pressure_document(model);
    let modulus_pair_field = if exact_profile {
        "poisson_ratio"
    } else {
        "shear_modulus"
    };
    let point_thermal_field = if load_state && exact_profile {
        None
    } else {
        Some("thermal_expansion_coefficient")
    };
    let points = points
        .as_array()
        .ok_or_else(|| err("temperature_points must be an array"))?;
    let mut ids = HashSet::new();
    let mut temperatures = Vec::new();
    for p in points {
        let o = object(
            p,
            &[
                "id",
                "temperature",
                "elastic_modulus",
                "shear_modulus",
                "poisson_ratio",
                "thermal_expansion_coefficient",
                "provenance",
            ],
        )?;
        if !ids.insert(text(o.get("id"), "point.id")?) {
            return Err(err("Duplicate material temperature point id"));
        }
        optional_text(o, &["provenance"])?;
        if let Some(nu) = o.get("poisson_ratio") { crate::pressure_authoring::validate_nu(nu)?; }
        for (key, dim, positive) in [
            ("temperature", Dimension::Temperature, false),
            ("elastic_modulus", Dimension::Stress, true),
            ("shear_modulus", Dimension::Stress, true),
            (
                "thermal_expansion_coefficient",
                Dimension::ThermalExpansionCoefficient,
                false,
            ),
        ] {
            if let Some(v) = o.get(key) {
                let q = quantity(v, dim, positive)?;
                if key == "temperature" {
                    temperatures.push((q, p));
                }
            }
        }
        if ["temperature", "elastic_modulus", modulus_pair_field]
            .into_iter()
            .chain(point_thermal_field)
            .any(|k| !o.contains_key(k))
        {
            warnings.push(format!(
                "Temperature point {} is incomplete for interpolation",
                p["id"]
            ));
        }
    }
    temperatures.sort_by(|a, b| a.0.total_cmp(&b.0));
    if temperatures.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(err("Duplicate normalized material temperatures"));
    }
    let used = model
        .get("pipe_segments")
        .and_then(Value::as_array)
        .is_some_and(|pipes| {
            pipes
                .iter()
                .any(|p| p.get("material") == material.get("id"))
        });
    if !used {
        return Ok(());
    }
    for case in model
        .get("load_cases")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let exact = case.get("modulus_basis_ref").filter(|v| !v.is_null());
        let temp = case
            .get("modulus_basis_temperature")
            .filter(|v| !v.is_null());
        if exact.is_some() && temp.is_some() {
            return Err(err("Load case declares conflicting modulus bases"));
        }
        if let Some(id) = exact {
            let id = text(Some(id), "modulus_basis_ref")?;
            let p = points
                .iter()
                .find(|p| p["id"].as_str() == Some(id))
                .ok_or_else(|| err(format!("Selected modulus basis {id} cannot be deleted")))?;
            for k in ["elastic_modulus", modulus_pair_field] {
                if p.get(k).is_none() {
                    return Err(err(format!("Selected point {id} requires {k}")));
                }
            }
        }
        if let Some(t) = temp {
            let t = quantity(t, Dimension::Temperature, false)?;
            let bracket=temperatures.windows(2).find(|w|w[0].0<t && t<w[1].0).ok_or_else(||err("Selected solve temperature requires a strict adjacent bracket; no extrapolation"))?;
            let thermal_required = !exact_profile || case["primitive_loads"].as_array().is_some_and(|loads| loads.iter().any(|load| {
                load["category"] == "thermal" && model["pipe_segments"].as_array().is_some_and(|pipes| pipes.iter().any(|pipe| pipe["id"] == load["target"]["pipe"] && pipe["material"] == material["id"]))
            }));
            let mut required_fields = vec!["elastic_modulus", modulus_pair_field];
            if thermal_required { required_fields.push("thermal_expansion_coefficient"); }
            for (_, p) in bracket {
                for k in &required_fields {
                    if p.get(*k).is_none() {
                        return Err(err(format!("Interpolation point requires {k}")));
                    }
                }
            }
        }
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

fn validate_exposure(model: &Value, v: &Value, warnings: &mut Vec<String>) -> Result<()> {
    let o = object(v, &["exposed_pipe_refs", "exposed_spans"])?;
    let refs = o
        .get("exposed_pipe_refs")
        .and_then(Value::as_array)
        .ok_or_else(|| err("exposed_pipe_refs must be an array"))?;
    let spans = o
        .get("exposed_spans")
        .and_then(Value::as_array)
        .ok_or_else(|| err("exposed_spans must be an array"))?;
    let mut whole = HashSet::new();
    for r in refs {
        let r = text(Some(r), "pipe_ref")?;
        entity(model, "pipe_segments", r)?;
        if !whole.insert(r) {
            return Err(err("Duplicate whole wind exposure"));
        }
    }
    let mut extents: BTreeMap<&str, Vec<(f64, f64)>> = BTreeMap::new();
    for span in spans {
        let o = object(span, &["pipe_ref", "start_fraction", "end_fraction"])?;
        let r = text(o.get("pipe_ref"), "pipe_ref")?;
        entity(model, "pipe_segments", r)?;
        if whole.contains(r) {
            return Err(err("Pipe cannot have both whole and partial wind exposure"));
        }
        let start = quantity(
            o.get("start_fraction")
                .ok_or_else(|| err("Missing start_fraction"))?,
            Dimension::Dimensionless,
            false,
        )?;
        let end = quantity(
            o.get("end_fraction")
                .ok_or_else(|| err("Missing end_fraction"))?,
            Dimension::Dimensionless,
            false,
        )?;
        wind_bounds(start, end)?;
        extents.entry(r).or_default().push((start, end));
    }
    for list in extents.values_mut() {
        wind_disjoint(list)?;
    }
    if refs.is_empty() && spans.is_empty() {
        warnings.push("Wind exposure is empty; wind generation is not solve-ready".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn q(n: f64, u: &str) -> Value {
        json!({"value":n,"unit":u})
    }
    fn model() -> Value {
        json!({"nodes":[{"id":"n"}],"supports":[{"id":"s","node":"n","label":"keep","restraints":["UY"],"provenance":"entered"},{"id":"f","node":"n","restraints":[],"nonlinear":{"behavior":"friction","dof":"UX","initial_state":"sticking","friction_coefficient":{"value":0.2,"unit":"1"},"normal_reaction_source":{"support_ref":"s","dof":"UY"}}}],"materials":[{"id":"m"}],"pipe_segments":[{"id":"p","material":"m"}],"load_cases":[{"id":"l","equivalent_static":{"wind":{"pressure":{"value":1,"unit":"Pa"},"exposed_pipe_refs":[],"exposed_spans":[]}}}]})
    }
    fn edit(m: &Value, ty: &str, id: &str, path: &str, after: &Value) -> Result<RichEdit> {
        let before = match ty {
            "Support" => crate::canonical_json(&projection(entity(m, "supports", id)?, CONFIG)),
            "Material" => entity(m, "materials", id)?
                .get("temperature_points")
                .map(crate::canonical_json)
                .unwrap_or_else(|| "not_present".into()),
            _ => crate::canonical_json(&exposure(&m["load_cases"][0]["equivalent_static"]["wind"])),
        };
        resolve(
            m,
            ty,
            id,
            path,
            &before,
            &crate::canonical_json(after),
            "none",
            "dimensionless",
        )
        .map(|e| e.unwrap())
    }
    fn point(id: &str, t: f64) -> Value {
        json!({"id":id,"temperature":q(t,"K"),"elastic_modulus":q(200.0,"MPa"),"shear_modulus":q(80.0,"MPa"),"thermal_expansion_coefficient":q(-0.00001,"1/K")})
    }
    fn span(a: f64, b: f64) -> Value {
        json!({"pipe_ref":"p","start_fraction":q(a,"none"),"end_fraction":q(b,"1")})
    }
    #[test]
    fn stale_before_and_bad_envelope_fail_without_mutating_input() {
        let m = model();
        let original = m.clone();
        assert_eq!(
            resolve(
                &m,
                "Material",
                "m",
                "temperature_points",
                "[]",
                "[]",
                "none",
                "dimensionless"
            )
            .unwrap_err()
            .code,
            "OP-BEFORE-VALUE-MISMATCH"
        );
        assert!(resolve(
            &m,
            "Material",
            "m",
            "temperature_points",
            "not_present",
            "[]",
            "K",
            "temperature"
        )
        .is_err());
        assert_eq!(m, original);
        assert!(
            resolve(&m, "Node", "n", "label", "a", "b", "none", "dimensionless")
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn support_projection_preserves_identity_and_rejects_dependent_reaction_breakage() {
        let m = model();
        let p = projection(&m["supports"][0], CONFIG);
        let e = edit(&m, "Support", "s", "configuration", &p).unwrap();
        assert_eq!(e.current_display, crate::canonical_json(&p));
        assert!(!e
            .writes
            .iter()
            .any(|(path, _)| ["id", "node", "label"].contains(&path[0].as_str())));
        let mut bad = p.clone();
        bad["restraints"] = json!(["UX"]);
        assert!(edit(&m, "Support", "s", "configuration", &bad)
            .unwrap_err()
            .message
            .contains("restrained"));
        bad = p.clone();
        bad["nonlinear"] = json!({"behavior":"gap","dof":"UY","initial_state":"inactive","closes_when":"positive_displacement","gap":q(0.0,"mm")});
        assert!(edit(&m, "Support", "s", "configuration", &bad)
            .unwrap_err()
            .message
            .contains("linear support"));
        bad = p;
        bad["id"] = json!("overwrite");
        assert!(edit(&m, "Support", "s", "configuration", &bad).is_err());
    }
    #[test]
    fn a_one_way_or_lift_off_support_is_a_normal_source_on_its_own_translational_dof() {
        // DEL-04-04 REQ-012: the same set the model build admits.
        let mut m = model();
        let source = |behavior: &str, dof: &str| {
            let mut n = json!({"behavior": behavior, "dof": dof, "initial_state": "active"});
            match behavior {
                "one_way" => n["active_when"] = json!("positive_reaction"),
                "lift_off" => n["contact_when"] = json!("positive_reaction"),
                "gap" => {
                    n["closes_when"] = json!("negative_displacement");
                    n["gap"] = q(1.0, "mm");
                }
                _ => {
                    n["friction_coefficient"] = q(0.2, "1");
                    n["normal_reaction"] = q(1.0, "N");
                }
            }
            json!({"id": "s", "node": "n", "label": "keep", "restraints": [], "nonlinear": n, "provenance": "entered"})
        };
        let friction = m["supports"][1].clone();
        for (behavior, dof, at, admitted) in [
            ("one_way", "UZ", "UZ", None),
            ("lift_off", "uz", "UZ", None),
            ("one_way", "UZ", "UY", Some("own DOF")),
            ("one_way", "RZ", "RZ", Some("translational")),
            ("gap", "UZ", "UZ", Some("a linear support or a one-way or lift-off support")),
            ("friction", "UZ", "UZ", Some("a linear support or a one-way or lift-off support")),
        ] {
            m["supports"][0] = source(behavior, dof);
            let mut f = friction.clone();
            f["nonlinear"]["normal_reaction_source"] = json!({"support_ref": "s", "dof": at});
            let found = validate_support_configuration(&m, &f);
            match admitted {
                None => assert!(found.is_ok(), "{behavior} {dof}/{at}: {:?}", found.err().map(|e| e.message)),
                Some(text) => assert!(found.unwrap_err().message.contains(text), "{behavior} {dof}/{at}"),
            }
        }
    }
    /// The applier's copy of the solve's source rule admits and refuses each kind of
    /// the table the solve's test reads (`core/product_physics/tests/support_law_gate.rs`
    /// `a_friction_normal_is_drawn_only_from_a_rigid_or_bearing_source`), and a rigid
    /// source reconfigured as a spring is refused while a friction normal names it.
    #[test]
    fn a_friction_normal_source_rigidly_restrains_or_bears_as_the_solve_rules() {
        let table: Value = serde_json::from_str(include_str!("../../../../fixtures/model_document/friction_normal_source_kinds.json")).unwrap();
        let mut m = model();
        let mut friction = m["supports"][1].clone();
        for entry in table["kinds"].as_array().unwrap() {
            let kind = entry["kind"].as_str().unwrap();
            let mut source = entry["record"].clone();
            source["id"] = json!("s");
            source["node"] = json!("n");
            source["provenance"] = json!("entered");
            m["supports"][0] = source;
            friction["nonlinear"]["normal_reaction_source"] = json!({"support_ref": "s", "dof": entry["source_dof"]});
            let found = validate_support_configuration(&m, &friction);
            if entry["admitted"] == true {
                assert!(found.is_ok(), "{kind}: {:?}", found.err().map(|e| e.message));
            } else {
                let message = found.unwrap_err().message;
                if entry["record"].get("nonlinear").is_none() {
                    assert!(message.contains(&format!("this source is a {kind}, which acts through its stiffness or its load")), "{kind}: {message}");
                } else {
                    assert!(message.contains("a linear support or a one-way or lift-off support"), "{kind}: {message}");
                }
            }
        }
        let m = model();
        let mut spring = projection(&m["supports"][0], CONFIG);
        spring["family"] = json!("spring");
        spring["stiffness"] = json!({"dof": "UY", "value": q(150000.0, "N/m")});
        let message = edit(&m, "Support", "s", "configuration", &spring).unwrap_err().message;
        assert!(message.contains("this source is a spring"), "{message}");
    }
    #[test]
    fn variable_hanger_requires_explicit_loads_travel_and_correct_stiffness_units() {
        let m = model();
        let mut s = json!({"id":"new","node":"n","restraints":["UY"],"family":"variable_spring_hanger","hanger":{"hanger_type":"variable_spring_hanger","source_reference":"user","stiffness":{"dof":"UY","value":q(20.0,"N/m")},"installed_load":q(10.0,"N"),"cold_load":q(11.0,"N"),"hot_load":q(12.0,"N"),"movement_limit":q(1.0,"in")}});
        validate_support_configuration(&m, &s).unwrap();
        let original = s.clone();
        s["hanger"].as_object_mut().unwrap().remove("cold_load");
        assert!(validate_support_configuration(&m, &s).is_err());
        s = original.clone();
        s["hanger"]["stiffness"]["value"] = q(1.0, "N");
        assert!(validate_support_configuration(&m, &s).is_err());
        s = original.clone();
        s["hanger"]["hanger_type"] = json!("invented");
        assert!(validate_support_configuration(&m, &s).is_err());
        s = original;
        s["hanger"]["stiffness"]["value"]["extra"] = json!(true);
        assert!(validate_support_configuration(&m, &s).is_err());
    }
    #[test]
    fn constant_hanger_and_spring_have_no_inferred_inputs() {
        let m = model();
        let mut s = json!({"id":"new","node":"n","restraints":[],"family":"constant_effort_support","hanger":{"hanger_type":"constant_effort_support","source_reference":"user","constant_load":q(2.0,"lbf"),"travel_range":q(1.0,"in")}});
        // Empty acting DOF remains existing consumer review-only semantics.
        validate_support_configuration(&m, &s).unwrap();
        s["hanger"]["constant_load"] = q(0.0, "N");
        assert!(validate_support_configuration(&m, &s).is_err());
        s = json!({"node":"n","restraints":["UX"],"family":"spring"});
        assert!(validate_support_configuration(&m, &s).is_err());
        s["stiffness"] = json!({"dof":"RX","value":q(3.0,"N*m/rad")});
        validate_support_configuration(&m, &s).unwrap();
    }
    #[test]
    fn nonlinear_aliases_and_explicit_normal_sources_match_consumers() {
        let m = model();
        for behavior in [
            "one_way", "one-way", "oneway", "lift_off", "lift-off", "liftoff",
        ] {
            let n = json!({"behavior":behavior,"dof":"ux","initial_state":"ACTIVE","active_when":"positive","contact_when":"NEGATIVE_REACTION"});
            validate_nonlinear(&m, &n).unwrap();
        }
        let mut n = m["supports"][1]["nonlinear"].clone();
        validate_nonlinear(&m, &n).unwrap();
        n["normal_reaction"] = q(1.0, "N");
        assert!(validate_nonlinear(&m, &n).is_err());
        n.as_object_mut().unwrap().remove("normal_reaction_source");
        validate_nonlinear(&m, &n).unwrap();
        n["friction_coefficient"] = q(-0.1, "none");
        assert!(validate_nonlinear(&m, &n).is_err());
        n["friction_coefficient"] = q(0.1, "N");
        assert!(validate_nonlinear(&m, &n).is_err());
        n["friction_coefficient"] = q(0.1, "1");
        n["initial_state"] = json!("guess");
        assert!(validate_nonlinear(&m, &n).is_err());
    }
    #[test]
    fn material_partial_rows_warn_and_exact_selection_cannot_be_broken() {
        let mut m = model();
        let e = edit(
            &m,
            "Material",
            "m",
            "temperature_points",
            &json!([{"id":"hot"}]),
        )
        .unwrap();
        assert_eq!(e.warnings.len(), 1);
        m["load_cases"][0]["modulus_basis_ref"] = json!("hot");
        assert!(edit(&m, "Material", "m", "temperature_points", &json!([])).is_err());
        assert!(edit(
            &m,
            "Material",
            "m",
            "temperature_points",
            &json!([{"id":"hot"}])
        )
        .is_err());
        let p =
            json!([{ "id":"hot","elastic_modulus":q(200.0,"MPa"),"shear_modulus":q(80.0,"MPa") }]);
        edit(&m, "Material", "m", "temperature_points", &p).unwrap();
    }
    #[test]
    fn interpolation_requires_strict_bracket_and_all_endpoint_properties() {
        let mut m = model();
        m["load_cases"][0]["modulus_basis_temperature"] = q(350.0, "K");
        let points = json!([point("cold", 300.0), point("hot", 400.0)]);
        let e = edit(&m, "Material", "m", "temperature_points", &points).unwrap();
        assert!(e.warnings.is_empty());
        assert_eq!(
            crate::canonical_json(e.writes[0].1.as_ref().unwrap()),
            crate::canonical_json(&points)
        );
        let mut missing = points.clone();
        missing[1]
            .as_object_mut()
            .unwrap()
            .remove("thermal_expansion_coefficient");
        assert!(edit(&m, "Material", "m", "temperature_points", &missing).is_err());
        m["load_cases"][0]["modulus_basis_temperature"] = q(400.0, "K");
        assert!(edit(&m, "Material", "m", "temperature_points", &points).is_err());
        m["load_cases"][0]["modulus_basis_temperature"] = q(500.0, "K");
        assert!(edit(&m, "Material", "m", "temperature_points", &points).is_err());
    }
    #[test]
    fn table_rejects_duplicate_ids_normalized_temperatures_and_unknown_fields() {
        let m = model();
        assert!(edit(
            &m,
            "Material",
            "m",
            "temperature_points",
            &json!([point("x", 300.0), point("x", 400.0)])
        )
        .is_err());
        let mut points = json!([point("x", 273.15), point("y", 400.0)]);
        points[1]["temperature"] = q(0.0, "degC");
        assert!(edit(&m, "Material", "m", "temperature_points", &points)
            .unwrap_err()
            .message
            .contains("Duplicate normalized"));
        points = json!([point("x", 300.0)]);
        points[0]["secret"] = json!(1);
        assert!(edit(&m, "Material", "m", "temperature_points", &points).is_err());
    }
    #[test]
    fn wind_atomic_switch_allows_adjacent_spans_and_preserves_authored_order() {
        let mut m = model();
        m["load_cases"][0]["equivalent_static"]["wind"]["exposed_pipe_refs"] = json!(["p"]);
        let after = json!({"exposed_pipe_refs":[],"exposed_spans":[span(0.5,1.0),span(0.0,0.5)]});
        let original = m.clone();
        let e = edit(&m, "Load", "l", "equivalent_static.wind.exposure", &after).unwrap();
        assert_eq!(
            crate::canonical_json(e.writes[1].1.as_ref().unwrap()),
            crate::canonical_json(&after["exposed_spans"])
        );
        assert_eq!(m, original);
        let empty = edit(
            &m,
            "Load",
            "l",
            "equivalent_static.wind.exposure",
            &json!({"exposed_pipe_refs":[],"exposed_spans":[]}),
        )
        .unwrap();
        assert_eq!(empty.warnings.len(), 1);
    }
    #[test]
    fn wind_rejects_overlap_collision_missing_refs_units_and_fraction_bounds() {
        let m = model();
        for after in [
            json!({"exposed_pipe_refs":[],"exposed_spans":[span(0.0,0.7),span(0.5,1.0)]}),
            json!({"exposed_pipe_refs":["p"],"exposed_spans":[span(0.0,1.0)]}),
            json!({"exposed_pipe_refs":["absent"],"exposed_spans":[]}),
            json!({"exposed_pipe_refs":[],"exposed_spans":[span(-0.1,0.5)]}),
            json!({"exposed_pipe_refs":[],"exposed_spans":[span(0.5,0.5)]}),
        ] {
            assert!(edit(&m, "Load", "l", "equivalent_static.wind.exposure", &after).is_err());
        }
        let mut after = json!({"exposed_pipe_refs":[],"exposed_spans":[span(0.0,1.0)]});
        after["exposed_spans"][0]["end_fraction"] = q(1.0, "m");
        assert!(edit(&m, "Load", "l", "equivalent_static.wind.exposure", &after).is_err());
    }
}


const GENERATED_V1: &str = "pipe_mass_per_length_times_explicit_axis_acceleration/v1";
const GENERATED_V2: &str = "pipe_mass_per_length_times_explicit_axis_acceleration/v2";
const MANUAL_WEIGHT: &str = "manual_override_of_generated_self_weight/v1";
/// W-15 slice b: a component's weight as nodal wrench primitives
/// (`self_weight::COMPONENT_WEIGHT_METHOD`).
const COMPONENT_WEIGHT: &str = open_pipe_stress_product_physics::self_weight::COMPONENT_WEIGHT_METHOD;
const GENERATED_BODY: &[&str] = &["id", "category", "target", "direction", "magnitude", "dimension"];
fn generation_record(load: &Value) -> Result<Value> {
    serde_json::from_str(text(load.get("provenance"), "provenance")?)
        .map_err(|_| err("Generated provenance must contain a JSON record"))
}
fn without(value: &Value, keys: &[&str]) -> Result<Value> {
    let mut body = value.as_object().ok_or_else(|| err("Primitive must be an object"))?.clone();
    for key in keys { body.remove(*key); }
    Ok(Value::Object(body))
}
fn generated_self_weight(model: &Value, target: &str, before: &str, after: &str, unit: &str, dimension: &str) -> Result<RichEdit> {
    if unit != "none" || dimension != "dimensionless" {
        return Err(err("Generated replacement requires unit none and dimension dimensionless"));
    }
    let case = entity(model, "load_cases", target)?;
    let current = case.get("primitive_loads").and_then(Value::as_array)
        .ok_or_else(|| err("Missing primitive_loads array"))?;
    let current_display = crate::canonical_json(&case["primitive_loads"]);
    if before != current_display {
        return Err(RichError { code: "OP-BEFORE-VALUE-MISMATCH", message: "Generated replacement before value is stale".into() });
    }
    let replacement: Value = serde_json::from_str(after).map_err(|_| err("Invalid replacement JSON"))?;
    if crate::canonical_json(&replacement) != after { return Err(err("Replacement must be canonical JSON")); }
    let next = replacement.as_array().ok_or_else(|| err("Replacement must be an array"))?;
    if next.len() != current.len() { return Err(err("Generated replacement must preserve primitive count")); }
    // Delegate source-owned mass and lineage checks; never reimplement their
    // formula or turn submitted provenance into proof of source consistency.
    let typed_before: PreviewModel = serde_json::from_value(model.clone())
        .map_err(|e| err(format!("Cannot inspect generated source model: {e}")))?;
    let before_states = inspect_applied_self_weight(&typed_before, None);
    let mut required_after = Vec::new();
    let mut ids = HashSet::new();
    let mut changed = false;
    let mut preserved = current.clone();
    for (index, (old, new)) in current.iter().zip(next).enumerate() {
        let id = text(old.get("id"), "primitive id")?;
        if !ids.insert(id) || old.get("id") != new.get("id") { return Err(err("Primitive identities and order must be unique and unchanged")); }
        if crate::canonical_json(old) == crate::canonical_json(new) { continue; }
        changed = true;
        let prior = generation_record(old)?;
        let component = prior.get("method").and_then(Value::as_str) == Some(COMPONENT_WEIGHT);
        if !component && !matches!(prior.get("method").and_then(Value::as_str), Some(GENERATED_V1 | GENERATED_V2)) {
            return Err(err("Only recognized generated records may be reconciled"));
        }
        let record = generation_record(new)?;
        if component {
            // W-15 slice b: a nodal wrench primitive keeps its category,
            // dimension, node and direction; the product's inspection below
            // recomputes its value from the retained and current inputs.
            validate_component_record(&prior)?;
            let moment = match (new["category"].as_str(), new["dimension"].as_str()) {
                (Some("weight"), Some("force")) => false,
                (Some("weight"), Some("moment")) => true,
                _ => return Err(err("Generated component weight must remain a nodal weight force or moment")),
            };
            if new.pointer("/target/type").and_then(Value::as_str) != Some("node") { return Err(err("Generated component weight target must be a node")); }
            let directions: &[&str] = if moment { &["rotation_x", "rotation_y", "rotation_z"] } else { &["global_x", "global_y", "global_z"] };
            enum_text(new.get("direction"), "direction", directions)?;
            quantity(&new["magnitude"], if moment { Dimension::Moment } else { Dimension::Force }, false)?;
            entity(model, "nodes", text(new.pointer("/target/node"), "target.node")?)?;
        } else {
            validate_generation_record(&prior)?;
            if new["category"] != "distributed_force" || new["dimension"] != "force_per_length" {
                return Err(err("Generated self-weight must remain a distributed force"));
            }
            if new.pointer("/target/type").and_then(Value::as_str) != Some("element") { return Err(err("Generated target must be an element")); }
            enum_text(new.get("direction"), "direction", &["global_x", "global_y", "global_z"])?;
            quantity(&new["magnitude"], Dimension::ForcePerLength, false)?;
            entity(model, "pipe_segments", text(new.pointer("/target/pipe"), "target.pipe")?)?;
        }
        let before_state = before_states.iter().find(|status| status.case_id == target && status.primitive_index == index)
            .map(|status| status.state).ok_or_else(|| err("Generated record has no source inspection state"))?;
        match record.get("method").and_then(Value::as_str) {
            Some(COMPONENT_WEIGHT) if component => {
                if !matches!(before_state, AppliedSelfWeightState::Fresh | AppliedSelfWeightState::Stale) {
                    return Err(err("Managed refresh requires an unmodified valid generated source record"));
                }
                required_after.push((index, AppliedSelfWeightState::Fresh));
                validate_component_record(&record)?;
                for key in ["component_id", "component_node", "omitted_pipe_id", "wrench_part", "wrench_axis", "request_provenance"] {
                    if record.get(key) != prior.get(key) {
                        return Err(err(format!("Managed refresh must preserve the generated record's {key}")));
                    }
                }
                if crate::canonical_json(&record["gravity"]) != crate::canonical_json(&prior["gravity"])
                    || crate::canonical_json(&record["normalized_acceleration_m_per_s2"]) != crate::canonical_json(&prior["normalized_acceleration_m_per_s2"]) {
                    return Err(err("Managed refresh must preserve the original explicit gravity and normalized acceleration"));
                }
                if crate::canonical_json(&without(old, &["magnitude", "provenance"])?) != crate::canonical_json(&without(new, &["magnitude", "provenance"])?)
                    || old.pointer("/magnitude/unit") != new.pointer("/magnitude/unit") {
                    return Err(err("Refresh may change only magnitude value and generated provenance"));
                }
                if record.get("generated_payload").map(crate::canonical_json) != Some(crate::canonical_json(&projection(new, GENERATED_BODY))) {
                    return Err(err("Refreshed provenance must bind the generated payload and dependency projection"));
                }
            }
            Some(GENERATED_V2) => {
                if !matches!(before_state, AppliedSelfWeightState::Fresh | AppliedSelfWeightState::Stale) {
                    return Err(err("Managed refresh requires an unmodified valid generated source record"));
                }
                required_after.push((index, AppliedSelfWeightState::Fresh));
                if prior.get("pipe_id") != old.pointer("/target/pipe") {
                    return Err(err("Generated provenance pipe identity does not match primitive"));
                }
                validate_generation_record(&record)?;
                if crate::canonical_json(&record["gravity"]) != crate::canonical_json(&prior["gravity"])
                    || crate::canonical_json(&record["normalized_acceleration_m_per_s2"]) != crate::canonical_json(&prior["normalized_acceleration_m_per_s2"]) {
                    return Err(err("Managed refresh must preserve the original explicit gravity and normalized acceleration"));
                }
                if record.get("request_provenance") != prior.get("request_provenance") {
                    return Err(err("Managed refresh must preserve original user generation provenance"));
                }
                let expected_legacy = if prior["method"] == GENERATED_V1 {
                    old.get("provenance")
                } else {
                    prior.get("legacy_generation_provenance")
                };
                if record.get("legacy_generation_provenance") != expected_legacy {
                    return Err(err("Refresh must retain the original legacy provenance verbatim without introducing new lineage"));
                }
                if crate::canonical_json(&without(old, &["magnitude", "provenance"])?) != crate::canonical_json(&without(new, &["magnitude", "provenance"])?)
                    || old.pointer("/magnitude/unit") != new.pointer("/magnitude/unit") {
                    return Err(err("Refresh may change only magnitude value and generated provenance"));
                }
                if record.get("generated_payload").map(crate::canonical_json) != Some(crate::canonical_json(&projection(new, GENERATED_BODY)))
                    || record.get("pipe_id") != prior.get("pipe_id")
                    || !record.get("normalized_dependencies").is_some_and(Value::is_object) {
                    return Err(err("Refreshed provenance must bind the generated payload and dependency projection"));
                }
            }
            Some(MANUAL_WEIGHT) => {
                if before_state != AppliedSelfWeightState::Modified {
                    return Err(err("Manual preservation requires an explicitly modified generated record"));
                }
                required_after.push((index, AppliedSelfWeightState::ManualOverride));
                object(&record, &["method", "original_generation_provenance", "decision", "source_model_hash"])?;
                if crate::canonical_json(&without(old, &["provenance"])?) != crate::canonical_json(&without(new, &["provenance"])?)
                    || record.get("original_generation_provenance") != Some(&prior)
                    || record["decision"] != "preserve_modified_generated_load" {
                    return Err(err("Manual preservation requires exact physical payload and original lineage"));
                }
            }
            _ => return Err(err("Unsupported generated replacement method")),
        }
        let source = text(record.get("source_model_hash"), "source_model_hash")?;
        let expected = format!("sha256:{}", crate::sha256_hex(&crate::canonical_json(model)));
        if source != expected { return Err(err("Replacement provenance source hash does not match current model")); }
        // Preserve original representations and every unmodified field. Canonical
        // transport may parse an integral float as an integer, without a change
        // to its exact JSON numeric payload. Only permitted changed fields cross
        // this boundary; there is no numerical tolerance or approximate match.
        if (record["method"] == GENERATED_V2 || record["method"] == COMPONENT_WEIGHT)
            && crate::canonical_json(&old["magnitude"]["value"]) != crate::canonical_json(&new["magnitude"]["value"]) {
            preserved[index]["magnitude"]["value"] = new["magnitude"]["value"].clone();
        }
        preserved[index]["provenance"] = new["provenance"].clone();
    }
    if !changed { return Err(err("No generated self-weight refresh is needed")); }
    let mut candidate = model.clone();
    let candidate_case = candidate["load_cases"].as_array_mut().ok_or_else(|| err("Missing load_cases"))?
        .iter_mut().find(|case| case.get("id").and_then(Value::as_str) == Some(target))
        .ok_or_else(|| err("Missing target load case"))?;
    candidate_case["primitive_loads"] = Value::Array(preserved.clone());
    let typed_after: PreviewModel = serde_json::from_value(candidate)
        .map_err(|e| err(format!("Cannot inspect generated candidate model: {e}")))?;
    let after_states = inspect_applied_self_weight(&typed_after, None);
    if after_states.iter().any(|status| status.case_id == target
        && !matches!(status.state, AppliedSelfWeightState::Fresh | AppliedSelfWeightState::ManualOverride)) {
        return Err(err("Generated reconciliation must leave every managed record in the target case fresh or explicitly preserved"));
    }
    for (index, required) in required_after {
        if !after_states.iter().any(|status| status.case_id == target && status.primitive_index == index && status.state == required) {
            return Err(err("Generated replacement is inconsistent with actual current mass inputs or preserved manual lineage"));
        }
    }
    Ok(RichEdit { writes: vec![(vec!["primitive_loads".into()], Some(Value::Array(preserved)))], current_display, warnings: vec![] })
}

/// W-15 slice b: the shape of a component-weight record. Its values are
/// checked by the product's inspection (`inspect_applied_self_weight`), which
/// recomputes the wrench; this only refuses a record that is not one.
fn validate_component_record(record: &Value) -> Result<()> {
    for key in ["component_id", "component_node", "omitted_pipe_id", "request_provenance"] {
        text(record.get(key), key)?;
    }
    let gravity = record.get("gravity").ok_or_else(|| err("Missing gravity"))?;
    object(gravity, &["value", "unit", "axis"])?;
    enum_text(gravity.get("axis"), "gravity.axis", &["global_x", "global_y", "global_z"])?;
    enum_text(record.get("wrench_part"), "wrench_part", &["force", "moment"])?;
    enum_text(record.get("wrench_axis"), "wrench_axis", &["x", "y", "z"])?;
    let weight = record.get("weight_N").and_then(Value::as_f64).filter(|w| w.is_finite() && *w > 0.0);
    if weight.is_none() { return Err(err("Missing finite positive weight_N")); }
    let payload = object(record.get("generated_payload").ok_or_else(|| err("Missing generated payload"))?, GENERATED_BODY)?;
    if GENERATED_BODY.iter().any(|key| !payload.contains_key(*key)) { return Err(err("Incomplete generated payload")); }
    let source = text(record.get("source_model_hash"), "source_model_hash")?;
    if !source.strip_prefix("sha256:").is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))) {
        return Err(err("Malformed generated source hash"));
    }
    if !record.get("normalized_dependencies").is_some_and(Value::is_object) {
        return Err(err("Missing normalized dependencies"));
    }
    Ok(())
}

fn validate_generation_record(record: &Value) -> Result<()> {
    text(record.get("pipe_id"), "pipe_id")?;
    text(record.get("request_provenance"), "request_provenance")?;
    let gravity = record.get("gravity").ok_or_else(|| err("Missing gravity"))?;
    object(gravity, &["value", "unit", "axis"])?;
    enum_text(gravity.get("axis"), "gravity.axis", &["global_x", "global_y", "global_z"])?;
    let acceleration = quantity(&projection(gravity, &["value", "unit"]), Dimension::Acceleration, false)?;
    if acceleration == 0.0 { return Err(err("Gravity must be nonzero")); }
    for (key, positive) in [("normalized_acceleration_m_per_s2", false), ("mass_kg_per_m", true)] {
        let n = record.get(key).and_then(Value::as_f64).filter(|v| v.is_finite())
            .ok_or_else(|| err(format!("Missing finite {key}")))?;
        if n == 0.0 || (positive && n < 0.0) { return Err(err(format!("Invalid {key}"))); }
    }
    let section = record.get("section_ref").ok_or_else(|| err("Missing section_ref"))?;
    let mass = record.get("mass_inputs").and_then(Value::as_object).ok_or_else(|| err("Missing mass_inputs"))?;
    for (key, dim, required) in [
        ("outside_diameter", Dimension::Length, true), ("wall_thickness", Dimension::Length, true),
        ("material_density", Dimension::Density, true), ("mill_tolerance", Dimension::Length, false),
        ("contents_density", Dimension::Density, false), ("insulation_thickness", Dimension::Length, false),
        ("insulation_density", Dimension::Density, false)] {
        let value = mass.get(key).ok_or_else(|| err(format!("Missing mass input {key}")))?;
        if required || !value.is_null() { nonnegative(value, dim)?; }
    }
    if section.is_null() {
        if record.get("referenced_section") != Some(&Value::Null) { return Err(err("Unexpected referenced section")); }
    } else {
        text(Some(section), "section_ref")?;
        let shared = record.get("referenced_section").ok_or_else(|| err("Missing referenced section"))?;
        if shared.get("id") != Some(section) || shared["section_type"] != "pipe"
            || shared.pointer("/properties/outside_diameter") != mass.get("outside_diameter")
            || shared.pointer("/properties/wall_thickness") != mass.get("wall_thickness") {
            return Err(err("Referenced section lineage does not match mass inputs"));
        }
    }
    if record["method"] == GENERATED_V2 {
        // The preview mass method, or D-5's on an exact-contract section
        // (DEL-05-03 Design §1), which also consumes the corrosion allowance.
        let exact = match record["mass_method"].as_str() {
            Some("source_od_effective_wall_areas/v1") => false,
            Some("source_od_nominal_wall_pressure_bore_areas/v1") => true,
            _ => return Err(err("Unsupported generated self-weight mass method")),
        };
        if exact {
            let value = mass.get("corrosion_allowance").ok_or_else(|| err("Missing mass input corrosion_allowance"))?;
            nonnegative(value, Dimension::Length)?;
        }
        if let Some(legacy) = record.get("legacy_generation_provenance") {
            text(Some(legacy), "legacy_generation_provenance")?;
        }
        let payload = object(record.get("generated_payload").ok_or_else(|| err("Missing generated payload"))?, GENERATED_BODY)?;
        if GENERATED_BODY.iter().any(|key| !payload.contains_key(*key)) { return Err(err("Incomplete generated payload")); }
        let source = text(record.get("source_model_hash"), "source_model_hash")?;
        if !source.strip_prefix("sha256:").is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))) {
            return Err(err("Malformed generated source hash"));
        }
        let deps = record.get("normalized_dependencies").and_then(Value::as_object).ok_or_else(|| err("Missing normalized dependencies"))?;
        for key in ["section_ref", "outside_diameter", "wall_thickness", "material_density", "mill_tolerance", "contents_density", "insulation_thickness", "insulation_density"] {
            if !deps.contains_key(key) { return Err(err(format!("Missing normalized dependency {key}"))); }
        }
        if exact && !deps.contains_key("corrosion_allowance") {
            return Err(err("Missing normalized dependency corrosion_allowance"));
        }
    }
    Ok(())
}

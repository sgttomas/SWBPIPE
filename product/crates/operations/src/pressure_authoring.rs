//! Explicit pressure-profile inputs, carried through the common operation seam.
use crate::rich_authoring::{RichEdit, RichError};
use open_pipe_stress_units::{canonical_unit, convert_for_dimension, unit_by_symbol, Dimension};
use serde_json::{Map, Value};
use std::collections::HashSet;
type Result<T> = std::result::Result<T, RichError>;
const MATERIAL_KEYS: &[&str] = &[
    "constitutive_basis",
    "elastic_modulus",
    "shear_modulus",
    "poisson_ratio",
    "thermal_expansion_coefficient",
    "provenance",
];
const PROFILE_KEYS: &[&str] = &["schema_version", "pressure_contract"];
fn err(message: impl Into<String>) -> RichError {
    RichError {
        code: "OP-PRESSURE-PAYLOAD-INVALID",
        message: message.into(),
    }
}
fn object<'a>(v: &'a Value, keys: &[&str]) -> Result<&'a Map<String, Value>> {
    let o = v.as_object().ok_or_else(|| err("Expected an object"))?;
    if let Some(k) = o.keys().find(|k| !keys.contains(&k.as_str())) {
        return Err(err(format!("Unknown field {k}")));
    }
    Ok(o)
}
fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| err(format!("{key} is required")))
}
fn quantity(v: &Value, dim: Dimension) -> Result<f64> {
    object(v, &["value", "unit"])?;
    let value = v["value"]
        .as_f64()
        .filter(|v| v.is_finite())
        .ok_or_else(|| err("Quantity must be finite"))?;
    let from = unit_by_symbol(text(v, "unit")?, dim).map_err(|e| err(e.to_string()))?;
    let normalized = convert_for_dimension(
        value,
        dim,
        from,
        canonical_unit(dim).ok_or_else(|| err("Canonical unit unavailable"))?,
    )
    .map_err(|e| err(e.to_string()))?;
    if !normalized.is_finite() {
        return Err(err("Normalized quantity must be finite"));
    }
    Ok(normalized)
}
pub(crate) fn validate_nu(v: &Value) -> Result<()> {
    object(v, &["value", "unit"])?;
    if v["unit"] != "1"
        || !v["value"]
            .as_f64()
            .is_some_and(|n| n.is_finite() && n > -1.0 && n < 0.5)
    {
        return Err(err(
            "Poisson ratio requires explicit unit 1 and -1 < nu < 0.5",
        ));
    }
    Ok(())
}
fn elastic_modulus(v: &Value) -> Result<f64> {
    let e = quantity(&v["elastic_modulus"], Dimension::Stress)?;
    if e <= 0.0 {
        return Err(err("Elastic modulus must be positive"));
    }
    Ok(e)
}

pub(crate) fn validate_material(v: &Value) -> Result<()> {
    let e = elastic_modulus(v)?;
    text(v, "provenance")?;
    check_shear(v, e)
}

pub(crate) fn validate_moduli(v: &Value) -> Result<()> {
    check_shear(v, elastic_modulus(v)?)
}

fn check_shear(v: &Value, e: f64) -> Result<()> {
    if v["constitutive_basis"] == "homogeneous_isotropic_E_nu_v1" {
        validate_nu(&v["poisson_ratio"])?;
        let g = e / (2.0 * (1.0 + v["poisson_ratio"]["value"].as_f64().unwrap()));
        if !g.is_finite() || g <= 0.0 {
            return Err(err("E/nu must produce finite positive G"));
        }
        if let Some(g) = v.get("shear_modulus") {
            if quantity(g, Dimension::Stress)? <= 0.0 {
                return Err(err("Retained shear modulus must be positive"));
            }
        }
    } else {
        if v.get("constitutive_basis").is_some() || v.get("poisson_ratio").is_some() {
            return Err(err("E/nu authoring requires homogeneous_isotropic_E_nu_v1"));
        }
        if quantity(&v["shear_modulus"], Dimension::Stress)? <= 0.0 {
            return Err(err("Legacy material requires positive shear modulus"));
        }
    }
    Ok(())
}
/// G5b: an existing material's coefficient is added, changed or removed with
/// its constitutive inputs. As on `create_material`, the project's temperature
/// unit must be stated and the coefficient must be a finite quantity in an
/// accepted thermal-expansion unit; its sign is the user's.
fn validate_material_alpha(model: &Value, alpha: &Value) -> Result<()> {
    let temperature = model
        .pointer("/project/units/temperature")
        .and_then(Value::as_str)
        .ok_or_else(|| RichError {
            code: "OP-UNIT-METADATA-MISSING",
            message: "Project temperature unit metadata is missing; thermal expansion cannot be accepted".into(),
        })?;
    if unit_by_symbol(temperature, Dimension::Temperature).is_err() {
        return Err(RichError {
            code: "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            message: format!("Project temperature unit metadata `{temperature}` is not an accepted DEC-018 temperature unit"),
        });
    }
    quantity(alpha, Dimension::ThermalExpansionCoefficient).map(|_| ())
}
pub(crate) fn validate_create_material(v: &Value) -> Result<()> {
    object(
        v,
        &[
            "id",
            "label",
            "constitutive_basis",
            "elastic_modulus",
            "shear_modulus",
            "poisson_ratio",
            "thermal_expansion_coefficient",
            "provenance",
        ],
    )?;
    validate_material(v)
}
fn entity<'a>(model: &'a Value, collection: &str, id: &str) -> Result<&'a Value> {
    let mut found = model[collection]
        .as_array()
        .ok_or_else(|| err(format!("Missing {collection}")))?
        .iter()
        .filter(|v| v["id"] == id);
    let value = found
        .next()
        .ok_or_else(|| err(format!("Unknown {collection} reference {id}")))?;
    if found.next().is_some() {
        return Err(err(format!("Ambiguous {collection} reference {id}")));
    }
    Ok(value)
}
fn projection(v: &Value, keys: &[&str]) -> Value {
    Value::Object(
        keys.iter()
            .filter_map(|k| v.get(*k).map(|v| ((*k).to_string(), v.clone())))
            .collect(),
    )
}
/// The pressure-free route's shear selection, `model_settings.shear_model`, when the
/// document states one.
pub(crate) fn stated_free_shear_model(model: &Value) -> Option<&Value> {
    model.pointer("/model_settings/shear_model")
}
/// The path whose removal takes the pressure-free selection out of the document: the
/// whole `model_settings` record when the selection is its only member (an emptied
/// record is removed, as clearing a setting removes it), else the member alone.
pub(crate) fn free_shear_model_removal(model: &Value) -> Vec<String> {
    if model["model_settings"].as_object().is_some_and(|settings| settings.len() == 1) {
        vec!["model_settings".into()]
    } else {
        vec!["model_settings".into(), "shear_model".into()]
    }
}
pub(crate) fn owns(object_type: &str, path: &str) -> bool {
    matches!(
        (object_type, path),
        ("Model", "pressure_profile")
            | ("Material", "constitutive_properties")
            | ("Load", "pressure_regions")
    )
}
/// `signed`: the document's contract (3.0.0/exact_pressure_v3) admits a
/// negative pressure, a net external differential. Bends are checked against
/// the shared arc and tangency definitions (`bend_authoring`).
fn validate_regions(model: &Value, value: &Value, signed: bool) -> Result<()> {
    let regions = value
        .as_array()
        .ok_or_else(|| err("pressure_regions must be an explicit array"))?;
    let mut ids = HashSet::new();
    let mut owned_pipes = HashSet::new();
    for region in regions {
        let mut region_keys = vec!["id","member_pipe_ids","pressure_basis","pressure","terminals","provenance"];
        if model["schema_version"] == open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION { region_keys.push("member_connector_ids"); }
        object(
            region,
            &region_keys,
        )?;
        if !ids.insert(text(region, "id")?) {
            return Err(err("Duplicate region ID"));
        }
        text(region, "provenance")?;
        if region["pressure_basis"] != "internal_differential_zero_external_v1" {
            return Err(err(
                "Explicit internal differential zero-external pressure basis is required",
            ));
        }
        if !signed && quantity(&region["pressure"], Dimension::Stress)? < 0.0 {
            return Err(err("Pressure must be nonnegative unless the document declares 3.0.0/exact_pressure_v3, which admits a signed differential (external-pressure stability and collapse are not assessed)"));
        }
        let pipes = region["member_pipe_ids"]
            .as_array()
            .filter(|p| !p.is_empty())
            .ok_or_else(|| err("Region requires member pipe IDs"))?;
        let mut nodes = HashSet::new();
        let mut members = Vec::new();
        for id in pipes {
            let id = id
                .as_str()
                .ok_or_else(|| err("Member pipe ID must be a string"))?;
            if !owned_pipes.insert(id) {
                return Err(err(
                    "A pipe can belong to only one pressure region in a case",
                ));
            }
            let pipe = entity(model, "pipe_segments", id)?;
            nodes.insert(text(pipe, "from")?);
            nodes.insert(text(pipe, "to")?);
            members.push(id);
        }
        crate::bend_authoring::check_region_members(model, &members)?;
        let terminals = region["terminals"]
            .as_array()
            .filter(|t| t.len() == 2)
            .ok_or_else(|| err("Region requires exactly two ordered terminals"))?;
        let mut terminal_ids = HashSet::new();
        for terminal in terminals {
            object(terminal, &["node_ref", "closure_transfer", "provenance"])?;
            let id = text(terminal, "node_ref")?;
            entity(model, "nodes", id)?;
            if !nodes.contains(id) || !terminal_ids.insert(id) {
                return Err(err(
                    "Terminals must be distinct nodes on the authored member pipes",
                ));
            }
            if !matches!(
                text(terminal, "closure_transfer")?,
                "transfers_to_wall" | "separately_supported_or_compensated"
            ) {
                return Err(err("Each terminal requires explicit closure transfer"));
            }
            text(terminal, "provenance")?;
        }
    }
    if crate::is_exact_pressure_document(model) {
        let mut candidate = model.clone();
        candidate["load_cases"] = serde_json::json!([{"id":"authoring:joint-pressure-region","primitive_loads":[],"pressure_regions":value}]);
        let findings = open_pipe_stress_product_physics::validate_joint_pressure_authoring(&candidate).map_err(err)?;
        if !findings.is_empty() { return Err(err(findings.iter().map(|finding|format!("{}: {}",finding.code,finding.message)).collect::<Vec<_>>().join("; "))); }
    } else if regions.iter().any(|region| region.get("member_connector_ids").is_some()) {
        return Err(RichError {
            code: "JOINT_PRESSURE_INTERFACE_UNRESOLVED",
            message: "member_connector_ids requires the current exact pressure contract; ordinary region arrays can be authored explicitly before activation".into(),
        });
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve(
    model: &Value,
    object_type: &str,
    target: &str,
    path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
) -> Result<Option<RichEdit>> {
    if !owns(object_type, path) {
        return Ok(None);
    }
    if unit != "none" || dimension != "dimensionless" {
        return Err(err(
            "Structured input envelope requires unit none and dimension dimensionless",
        ));
    }
    let current = match object_type {
        "Model" => {
            if model.pointer("/project/id").and_then(Value::as_str) != Some(target) {
                return Err(err("Profile target must be the current project ID"));
            }
            projection(model, PROFILE_KEYS)
        }
        "Material" => projection(entity(model, "materials", target)?, MATERIAL_KEYS),
        _ => entity(model, "load_cases", target)?
            .get("pressure_regions")
            .cloned()
            .unwrap_or(Value::Null),
    };
    let current_display = if current.is_null() {
        "not_present".to_string()
    } else {
        crate::canonical_json(&current)
    };
    if before != current_display {
        return Err(RichError {
            code: "OP-BEFORE-VALUE-MISMATCH",
            message: "Explicit input before-value is stale; refresh the draft".into(),
        });
    }
    let after: Value = serde_json::from_str(after).map_err(|e| err(e.to_string()))?;
    let writes = match object_type {
        "Model" => {
            object(&after, PROFILE_KEYS)?;
            // Activation supplies the current identity and an explicit admitted shear
            // model (T4-U8, D-6/O3: timoshenko_annulus_energy_v1, the authoring
            // default, or euler_bernoulli; an unknown value is refused), while every
            // real user section retains its own authored allowance: no allowance is
            // written or manufactured here.
            if !crate::is_pressure_v3_contract(&after) {
                return Err(RichError {
                    code: "OP-PRESSURE-PROFILE-SUCCESSOR-REQUIRED",
                    message: "New pressure authoring requires the closed 3.0.0/exact_pressure_v3 contract with an explicit shear_model: timoshenko_annulus_energy_v1 (the default) or euler_bernoulli".into(),
                });
            }
            if model["schema_version"] != open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION
                || after["schema_version"] != open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION {
                return Err(RichError {
                    code: "OP-PRESSURE-PROFILE-SCHEMA-VERSION-LOCKED",
                    message: format!("pressure_profile is authored only on current model {}; re-author retired documents explicitly", open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION),
                });
            }
            for pipe in model["pipe_segments"].as_array().ok_or_else(|| err("Missing pipe segments"))? {
                if pipe["section"].get("corrosion_allowance").is_none() {
                    return Err(RichError {
                        code: "EXACT_PRESSURE_CORROSION_ALLOWANCE_REQUIRED",
                        message: format!("{} requires an explicitly entered section.corrosion_allowance before pressure activation; no zero is supplied", pipe["id"]),
                    });
                }
                if quantity(&pipe["section"]["corrosion_allowance"], Dimension::Length)? < 0.0 {
                    return Err(err("Corrosion allowance must be nonnegative"));
                }
            }
            // A pressure-free selection (`model_settings.shear_model`) is the user's
            // choice for the straight members, and the exact route holds that choice in
            // the contract: activation carries it there and removes it from the model
            // settings in the same operation, so no document holds both. A contract that
            // names the other model is refused rather than overwriting the choice.
            let stated = stated_free_shear_model(model);
            if let Some(stated) = stated {
                if after["pressure_contract"]["shear_model"] != *stated {
                    return Err(RichError {
                        code: "OP-PRESSURE-PROFILE-SHEAR-MODEL-CONFLICT",
                        message: format!(
                            "The document's model settings select shear model {stated} for its straight members; activation carries that selection into pressure_contract.shear_model, so a contract naming {} is refused. Author {stated}, or change the selection in model settings first",
                            after["pressure_contract"]["shear_model"]
                        ),
                    });
                }
            }
            let mut candidate = model.clone();
            candidate["pressure_contract"] = after["pressure_contract"].clone();
            for case in model["load_cases"]
                .as_array()
                .ok_or_else(|| err("Missing load cases"))?
            {
                validate_regions(&candidate, &case["pressure_regions"], true)?;
                if case["primitive_loads"]
                    .as_array()
                    .is_some_and(|loads| loads.iter().any(|l| l["category"] == "pressure"))
                {
                    return Err(err("Exact profile admits no pressure primitives, including zero. Review and remove those loads explicitly before changing profile"));
                }
            }
            let mut writes: Vec<(Vec<String>, Option<Value>)> = PROFILE_KEYS
                .iter()
                .map(|k| (vec![(*k).into()], after.get(*k).cloned()))
                .collect();
            if stated.is_some() {
                writes.push((free_shear_model_removal(model), None));
            }
            writes
        }
        "Material" => {
            object(&after, MATERIAL_KEYS)?;
            validate_material(&after)?;
            if let Some(alpha) = after.get("thermal_expansion_coefficient") {
                validate_material_alpha(model, alpha)?;
            }
            MATERIAL_KEYS
                .iter()
                .map(|k| (vec![(*k).into()], after.get(*k).cloned()))
                .collect()
        }
        _ => {
            validate_regions(model, &after, crate::is_pressure_v3_contract(model))?;
            vec![(vec!["pressure_regions".into()], Some(after.clone()))]
        }
    };
    Ok(Some(RichEdit {
        writes: if crate::canonical_json(&after) == current_display {
            vec![]
        } else {
            writes
        },
        current_display,
        warnings: vec![],
    }))
}

#[cfg(test)]
mod input_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn both_editors_check_the_same_moduli_and_the_old_input_still_needs_provenance() {
        let mut material = json!({
            "elastic_modulus":{"value":200,"unit":"GPa"},
            "shear_modulus":{"value":76,"unit":"GPa"}
        });
        validate_moduli(&material).unwrap();
        assert!(validate_material(&material)
            .unwrap_err()
            .message
            .contains("provenance"));
        material["provenance"] = json!("Invented material");
        validate_material(&material).unwrap();
        for (key, value) in [
            ("elastic_modulus", json!(0.0)),
            ("elastic_modulus", json!(-1.0)),
            ("elastic_modulus", json!("200")),
            ("shear_modulus", json!(-1.0)),
        ] {
            let mut invalid = material.clone();
            invalid[key]["value"] = value;
            let earlier = validate_material(&invalid).unwrap_err();
            let native = validate_moduli(&invalid).unwrap_err();
            assert_eq!(earlier.message, native.message);
            assert_eq!(earlier.code, native.code);
        }
    }
}

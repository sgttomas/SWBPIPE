//! Material properties needed by a pressure model.
use crate::rich_authoring::RichError;
use open_pipe_stress_units::{canonical_unit, convert_for_dimension, unit_by_symbol, Dimension};
use serde_json::{Map, Value};

type Result<T> = std::result::Result<T, RichError>;

fn err(message: impl Into<String>) -> RichError {
    RichError {
        #[cfg(test)]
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

#[cfg(test)]
fn validate_material(v: &Value) -> Result<()> {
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

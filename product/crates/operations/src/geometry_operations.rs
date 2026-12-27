//! Geometry shared by the native run operations.
use crate::{quantity_value_in_unit, Dimension, EnteredQuantity};
use serde_json::Value;

pub(crate) struct GeometryError {
    pub message: String,
}
type Result<T> = std::result::Result<T, GeometryError>;
type Vec3 = [f64; 3];
fn err(message: impl Into<String>) -> GeometryError {
    GeometryError {
        message: message.into(),
    }
}
pub(crate) fn fields(value: &Value, required: &[&str], optional: &[&str]) -> Result<()> {
    let map = value
        .as_object()
        .ok_or_else(|| err("Expected an explicit object"))?;
    if required.iter().any(|k| !map.contains_key(*k))
        || map
            .keys()
            .any(|k| !required.contains(&k.as_str()) && !optional.contains(&k.as_str()))
    {
        return Err(err(format!(
            "Required fields {required:?}; optional {optional:?}; unknown fields are unsupported"
        )));
    }
    Ok(())
}
pub(crate) fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v.get(k)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| err(format!("{k} must be nonblank text")))
}
fn number(v: &Value) -> Result<f64> {
    v.as_f64()
        .filter(|n| n.is_finite())
        .ok_or_else(|| err("Expected finite number"))
}
pub(crate) fn vector(v: &Value) -> Result<Vec3> {
    fields(v, &["x", "y", "z"], &[])?;
    Ok([number(&v["x"])?, number(&v["y"])?, number(&v["z"])?])
}

pub(crate) fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(crate) fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(crate) fn scale(a: Vec3, s: f64) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub(crate) fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn axis_length(v: Vec3) -> Result<f64> {
    let norm = dot(v, v).sqrt();
    if !norm.is_finite() || norm <= 1e-12 {
        return Err(err(
            "Degenerate or nonfinite axis/length (frame kernel AXIS_TOLERANCE 1e-12)",
        ));
    }
    Ok(norm)
}
pub(crate) fn convert(n: f64, from: &str, to: &str, dim: Dimension) -> Result<f64> {
    quantity_value_in_unit(
        &EnteredQuantity {
            value: n,
            unit: from.into(),
        },
        to,
        dim,
    )
    .filter(|x| x.is_finite())
    .ok_or_else(|| err("Unavailable accepted-catalog unit conversion or nonfinite result"))
}
fn length_vector(v: &Value, unit: &str) -> Result<Vec3> {
    fields(v, &["x", "y", "z", "unit"], &[])?;
    let from = text(v, "unit")?;
    Ok([
        convert(number(&v["x"])?, from, unit, Dimension::Length)?,
        convert(number(&v["y"])?, from, unit, Dimension::Length)?,
        convert(number(&v["z"])?, from, unit, Dimension::Length)?,
    ])
}

#[derive(Clone, Copy)]
pub(crate) enum Transform {
    Translate(Vec3),
    Rotate {
        origin: Vec3,
        axis: Vec3,
        angle: f64,
    },
    Mirror {
        origin: Vec3,
        normal: Vec3,
    },
}
impl Transform {
    pub(crate) fn parse(v: &Value, unit: &str) -> Result<Self> {
        match text(v, "kind")? {
            "translate" => {
                fields(v, &["kind", "translation"], &[])?;
                Ok(Self::Translate(length_vector(&v["translation"], unit)?))
            }
            "rotate" => {
                fields(v, &["kind", "origin", "axis", "angle"], &[])?;
                fields(&v["angle"], &["value", "unit"], &[])?;
                let axis = vector(&v["axis"])?;
                Ok(Self::Rotate {
                    origin: length_vector(&v["origin"], unit)?,
                    axis: scale(axis, 1.0 / axis_length(axis)?),
                    angle: convert(
                        number(&v["angle"]["value"])?,
                        text(&v["angle"], "unit")?,
                        "rad",
                        Dimension::Angle,
                    )?,
                })
            }
            "mirror" => {
                fields(v, &["kind", "origin", "normal"], &[])?;
                let supplied = vector(&v["normal"])?;
                axis_length(supplied)?;
                // Why: Dividing by the largest component preserves equal components of a diagonal normal exactly.
                let largest = supplied.into_iter().map(f64::abs).fold(0., f64::max);
                Ok(Self::Mirror {
                    origin: length_vector(&v["origin"], unit)?,
                    normal: supplied.map(|value| value / largest),
                })
            }
            _ => Err(err("Unsupported transform kind")),
        }
    }
    pub(crate) fn direction(&self, v: Vec3) -> Vec3 {
        match self {
            Self::Translate(_) => v,
            Self::Rotate { axis, angle, .. } => {
                let (c, s) = (angle.cos(), angle.sin());
                add(
                    add(scale(v, c), scale(cross(*axis, v), s)),
                    scale(*axis, dot(*axis, v) * (1. - c)),
                )
            }
            Self::Mirror { normal, .. } => {
                // Why: Scaling by a power of two keeps the projection finite even when the dot product would overflow.
                let factor = if v.iter().any(|n| n.abs() > f64::MAX / 4.) {
                    0.25
                } else {
                    1.
                };
                let input = scale(v, factor);
                let projection = dot(*normal, input) / dot(*normal, *normal);
                [0, 1, 2].map(|i| (-2. * normal[i]).mul_add(projection, input[i]) / factor)
            }
        }
    }
    pub(crate) fn point(&self, v: Vec3) -> Vec3 {
        match self {
            Self::Translate(t) => add(v, *t),
            Self::Rotate { origin, .. } | Self::Mirror { origin, .. } => {
                add(*origin, self.direction(sub(v, *origin)))
            }
        }
    }
}

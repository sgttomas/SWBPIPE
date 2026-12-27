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
const MIN_AXIS: f64 = 1e-12;

fn axis_length(v: Vec3) -> Result<f64> {
    let norm = dot(v, v).sqrt();
    if !norm.is_finite() || norm <= MIN_AXIS {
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

// Why: The two large terms in a reflected coordinate can cancel, leaving only their rounding errors.
fn sum_products(terms: impl IntoIterator<Item = (f64, f64)>) -> (f64, f64) {
    let mut sum = 0_f64;
    let mut error = 0.;
    for (a, b) in terms {
        let term = a * b;
        let next = sum + term;
        error += a.mul_add(b, -term);
        error += if sum.abs() >= term.abs() {
            (sum - next) + term
        } else {
            (term - next) + sum
        };
        sum = next;
    }
    (sum, error)
}

fn reflect(point: Vec3, origin: Vec3, normal: Vec3) -> Vec3 {
    if normal.iter().filter(|n| **n != 0.).count() == 1 {
        return [0, 1, 2].map(|i| {
            if normal[i] == 0. {
                point[i]
            } else {
                origin[i].mul_add(2., -point[i])
            }
        });
    }
    // Why: With |n_i| below two, the numerator needs at most six extra bits of exponent range.
    let largest = (0..3)
        .filter(|&i| normal[i] != 0.)
        .map(|i| point[i].abs().max(origin[i].abs()))
        .fold(0., f64::max);
    let factor = if largest > f64::MAX / 64. {
        1. / 64.
    } else if largest < f64::MIN_POSITIVE * 64. {
        2_f64.powi(64)
    } else {
        1.
    };
    let (square, tail) = sum_products(normal.into_iter().zip(normal));
    let (along, rest) = sum_products((0..3).filter(|&i| normal[i] != 0.).flat_map(|i| {
        [
            (normal[i], point[i] * factor),
            (-normal[i], origin[i] * factor),
        ]
    }));
    [0, 1, 2].map(|i| {
        if normal[i] == 0. {
            return point[i];
        }
        // Why: Form p_i (n·n) − 2 n_i n·(p−origin) before division, preserving exact integer ratios.
        let x = point[i] * factor;
        let k = -2. * normal[i];
        let (numerator, low) = sum_products([(x, square), (k, along), (x, tail), (k, rest)]);
        let image = numerator / square;
        let residual = (-image).mul_add(square, numerator) + (low - image * tail);
        (image + residual / square) / factor
    })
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
                let largest = supplied.into_iter().map(f64::abs).fold(0., f64::max);
                if largest <= MIN_AXIS {
                    axis_length(supplied)?;
                }
                // Why: Clearing the significand gives a power of two and keeps the normal's original ratios.
                let divisor = f64::from_bits(largest.to_bits() & (0x7ff_u64 << 52));
                let normal = supplied.map(|value| value / divisor);
                if (0..3).any(|i| normal[i] * divisor != supplied[i]) {
                    return Err(err(
                        "Scaling the mirror normal would change its component ratios",
                    ));
                }
                Ok(Self::Mirror {
                    origin: length_vector(&v["origin"], unit)?,
                    normal,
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
            Self::Mirror { normal, .. } => reflect(v, [0.; 3], *normal),
        }
    }
    pub(crate) fn point(&self, v: Vec3) -> Vec3 {
        match self {
            Self::Translate(t) => add(v, *t),
            Self::Mirror { origin, normal } => reflect(v, *origin, *normal),
            Self::Rotate { origin, .. } => add(*origin, self.direction(sub(v, *origin))),
        }
    }
}

//! Direction changes and factors for bend placement.
use open_pipe_stress_product_physics::TANGENCY_TOLERANCE_RAD;
/// PP's rule for an authored bend angle against the arc's included angle
/// (`DEC_070_CURVED_BEND_ANGLE_MATCH_TOLERANCE`, relative to max(|φ|, 1)).
pub(crate) const ANGLE_MATCH: f64 = 1.0e-6;

type Vec3 = [f64; 3];

pub(crate) fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn norm(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}
pub(crate) fn unit(a: Vec3) -> Option<Vec3> {
    let length = norm(a);
    (length.is_finite() && length > 0.0).then(|| a.map(|v| v / length))
}
pub(crate) fn tangent_slope(incoming: Vec3, outgoing: Vec3) -> f64 {
    // Why: Adding one to the dot product loses the remaining angle near a reversal.
    norm(sub(incoming, outgoing)) / norm(sub(incoming, negate(outgoing)))
}
pub(crate) fn valid_turn(angle: f64) -> bool {
    angle > TANGENCY_TOLERANCE_RAD && angle < std::f64::consts::PI - 1.0e-9
}
fn negate(a: Vec3) -> Vec3 {
    a.map(|v| -v)
}

pub(crate) fn admissible_factor(n: f64) -> bool {
    n.is_finite() && n > 0.0
}

#[cfg(test)]
mod factor_tests {
    use super::*;

    #[test]
    fn both_planes_and_all_directional_pairs_use_finite_positive_factors() {
        for value in [1., 0.55, 1e300, f64::from_bits(1)] {
            assert!(admissible_factor(value));
        }
        for value in [-1., 0., -0., f64::INFINITY, f64::NAN] {
            assert!(!admissible_factor(value));
        }
    }
}

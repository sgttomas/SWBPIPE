//! Use the frame kernel's chord and orientation checks on the entered coordinates.
use crate::geometry_operations::convert;
use crate::Dimension;
use open_pipe_stress_frame_kernel::{FrameElement, FrameKernelError, FrameNode, FrameSection};

type Vec3 = [f64; 3];
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn norm(a: Vec3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Why the kernel orientation predicate refused a pipe.
pub(crate) enum OrientationFault {
    /// R6: the chord in metres cannot be formed, is nonfinite, or is at or
    /// below the kernel's axis tolerance. The text completes "the chord ...".
    Chord(String),
    /// R7: the kernel's orientation constructor refuses the chord with the
    /// effective `y_reference`.
    Orientation(FrameKernelError),
}

fn member(from: Vec3, to: Vec3, y: Vec3) -> FrameElement {
    FrameElement {
        node_i: FrameNode { index: 0, coordinates: from },
        node_j: FrameNode { index: 1, coordinates: to },
        section: FrameSection::new(1.0, 1.0, 1.0, 1.0, 1.0, 1.0).expect("unit placeholder section is valid"),
        y_reference: y,
    }
}

/// The axes the solver gives a member with this chord in metres.
pub(crate) fn kernel_axes(chord: Vec3, y: Vec3) -> Option<[Vec3; 3]> {
    Some(member([0.0; 3], chord, y).orientation().ok()?.local_axes)
}

pub(crate) fn kernel_span(from: Vec3, to: Vec3, unit: &str, y: Option<Vec3>) -> Result<f64, OrientationFault> {
    let metres = |point: Vec3| -> Result<Vec3, OrientationFault> {
        let mut out = [0.0; 3];
        for i in 0..3 {
            out[i] = convert(point[i], unit, "m", Dimension::Length)
                .map_err(|_| OrientationFault::Chord("cannot be converted to metres as a finite length".into()))?;
        }
        Ok(out)
    };
    let element = member(metres(from)?, metres(to)?, y.unwrap_or([0.0, 0.0, 0.0]));
    let length = match element.length() {
        Ok(length) if length.is_finite() => length,
        Ok(length) => return Err(OrientationFault::Chord(format!("is nonfinite (|x| = {length:e} m)"))),
        Err(_) => {
            let chord = sub(element.node_j.coordinates, element.node_i.coordinates);
            return Err(OrientationFault::Chord(format!(
                "is degenerate or nonfinite (|x| = {:e} m, frame kernel axis tolerance 1e-12)",
                norm(chord)
            )));
        }
    };
    if y.is_none() {
        return Ok(length);
    }
    element.orientation().map(|_| length).map_err(orientation_fault)
}

fn orientation_fault(error: FrameKernelError) -> OrientationFault {
    match error {
        FrameKernelError::NonFiniteInput { name: "local_x_axis", .. } => OrientationFault::Chord("is nonfinite".into()),
        other => OrientationFault::Orientation(other),
    }
}

#[cfg(test)]
mod span_tests {
    use super::*;
    use open_pipe_stress_frame_kernel::FrameOrientation;

    #[test]
    fn the_chord_length_in_metres_is_the_same_with_or_without_a_transverse_reference() {
        let from = [1000.0, -500.0, 20.0];
        let to = [4000.0, 3500.0, 20.0];
        for reference in [None, Some([0.0, 0.0, 1.0])] {
            let span = kernel_span(from, to, "mm", reference);
            assert!(matches!(span, Ok(length) if length == 5.0));
        }
    }

    #[test]
    fn an_invalid_chord_and_an_invalid_local_reference_have_distinct_causes() {
        let invalid = [f64::INFINITY, 0., 0.];
        let axis = [0., 1., 0.];
        let bad_x = FrameOrientation::from_x_axis_and_y_reference(invalid, axis).unwrap_err();
        let bad_y = FrameOrientation::from_x_axis_and_y_reference(axis, invalid).unwrap_err();
        assert!(matches!(orientation_fault(bad_x), OrientationFault::Chord(s) if s == "is nonfinite"));
        assert!(matches!(orientation_fault(bad_y), OrientationFault::Orientation(
            FrameKernelError::NonFiniteInput { name: "y_reference", .. }
        )));
        let huge = kernel_span([-1e308, 0., 0.], [1e308, 0., 0.], "m", Some(axis));
        assert!(matches!(huge, Err(OrientationFault::Chord(s)) if s.contains("nonfinite")));
    }
}

//! Support actions and gap closure used by the load-state resolver.
use super::*;
use open_pipe_stress_nonlinear_integration::exact_gap_closing_position;
use open_pipe_stress_nonlinear_supports::GapDirection;
use open_pipe_stress_linear_supports::FrameDof;
use open_pipe_stress_units::Dimension;

/// Whether a record's `restraints` are rigid restraints, as `build_model`
/// assembles them: not a spring or variable spring hanger (whose restraint is
/// its spring axis) and not a constant-effort device (whose restraints are
/// force axes). A nonlinear record's restraints are its rigid restraints on
/// other DOFs (R-d); they never overlap its nonlinear DOF
/// (`SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT`).
pub(crate) fn restraints_rigid(support: &PreviewSupport) -> bool {
    !is_spring_family(support) && !is_constant_effort_support(support)
}

/// How a record acts on one DOF (Design `pf-nonlinear-imposed-motion.md`
/// §10.1); a support-targeted primitive moves the base of that action only.
/// A constant-effort record has no base on any DOF and is refused as a
/// target before classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Acting {
    /// The record's nonlinear DOF: a primitive moves its ground (R-b).
    Nonlinear,
    /// The stiffness axis of a spring or variable spring hanger record,
    /// chosen as `build_model` chooses it: a primitive moves its base (R-c).
    Spring,
    /// A rigid restraint, a mixed nonlinear record's included: a base
    /// prescribed value (stage 1, R-a, R-d).
    Rigid,
    /// None of the record's actions.
    None,
}

pub(crate) fn is_spring_family(support: &PreviewSupport) -> bool {
    support.family.as_deref() == Some("spring") || is_variable_spring_hanger(support)
}

pub(crate) fn acting(support: &PreviewSupport, dof: FrameDof) -> Acting {
    let spring_axis = || {
        support_stiffness_input(support)
            .and_then(|input| parse_dof(&input.dof).ok())
            .or_else(|| support.restraints.first().and_then(|token| parse_dof(token).ok()))
    };
    if nonlinear_dof(support) == Some(dof) {
        Acting::Nonlinear
    } else if is_spring_family(support) && spring_axis() == Some(dof) {
        Acting::Spring
    } else if restraints_rigid(support) && restrains(support, dof) > 0 {
        Acting::Rigid
    } else {
        Acting::None
    }
}

/// The nonlinear DOF a record acts on, when its token parses.
pub(crate) fn nonlinear_dof(support: &PreviewSupport) -> Option<FrameDof> {
    support.nonlinear.as_ref().and_then(|nonlinear| parse_dof(&nonlinear.dof).ok())
}

/// R-4 §3.7 S6: [`gap_closure_exact`] for a ground already normalized by the
/// load/reference-state resolver (m), with the clearance normalized by the
/// solve's own path; `None` for a non-gap record or an unnormalizable
/// clearance, which generic validation refuses.
pub(crate) fn normalized_gap_closure_exact(support: &PreviewSupport, ground: f64) -> Option<bool> {
    let nonlinear = support.nonlinear.as_ref()?;
    if nonlinear.behavior != "gap" {
        return None;
    }
    let sigma = match parse_gap_direction(nonlinear.closes_when.as_deref()?).ok()? {
        GapDirection::PositiveDisplacement => 1.0,
        GapDirection::NegativeDisplacement => -1.0,
    };
    let mut scratch = Vec::new();
    let mut clearance = nonlinear.gap.clone()?;
    normalize_quantity(&mut clearance, Dimension::Length, "", Vec::new(), &mut scratch);
    if !scratch.is_empty() || !clearance.value.is_finite() || !ground.is_finite() {
        return None;
    }
    Some(exact_gap_closing_position(clearance.value, sigma, ground).is_some())
}

pub(crate) fn restrains(support: &PreviewSupport, dof: FrameDof) -> usize {
    support.restraints.iter().filter(|token| parse_dof(token).ok() == Some(dof)).count()
}

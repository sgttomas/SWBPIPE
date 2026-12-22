//! Apply the shared record checks and mechanics-specific support and combination rules.
pub use open_pipe_stress_canonical_json::records::document_members::*;
use crate::{Diagnostic, PreviewModel};
use open_pipe_stress_frame_kernel::restraint_basis::{self, DirectionError, SkewCode, SkewRecordFacts};
use serde_json::Value;
use std::collections::HashMap;
/// The one source of the skew code strings (M-1; §11.2): the kernel's codes by name.
pub fn skew_code(code: SkewCode) -> &'static str {
    match code {
        SkewCode::DirectionInvalid => SUPPORT_DIRECTION_INVALID,
        SkewCode::DirectionZero => SUPPORT_DIRECTION_ZERO,
        SkewCode::NonlinearModelUnsupported => SUPPORT_DIRECTION_SKEW_NONLINEAR_MODEL_UNSUPPORTED,
        SkewCode::RangeUnsupported => SUPPORT_DIRECTION_RANGE_UNSUPPORTED,
        SkewCode::ImposedDisplacementSkewSupport => IMPOSED_DISPLACEMENT_SKEW_SUPPORT_UNSUPPORTED,
        SkewCode::NodeUnconnected => SUPPORT_DIRECTION_NODE_UNCONNECTED,
        SkewCode::StopsPerNode => SUPPORT_SKEW_STOPS_PER_NODE_UNSUPPORTED,
        SkewCode::ConstraintRedundant => SUPPORT_CONSTRAINT_REDUNDANT,
        SkewCode::NodePrescribedMotion => SUPPORT_SKEW_NODE_PRESCRIBED_MOTION_UNSUPPORTED,
        SkewCode::ForceScaledUnsupported => SUPPORT_DIRECTION_SKEW_FORCE_SCALED_UNSUPPORTED,
        SkewCode::ReactionRange => SUPPORT_SKEW_REACTION_RANGE_UNSUPPORTED,
    }
}

/// Whether a support carries a skewed `direction` (two or more nonzero components)
/// that the record rules admit on a static solve (not a snubber, whose refusal governs).
pub fn is_skewed_record(support: &crate::PreviewSupport) -> bool {
    support.family.as_deref() != Some("snubber") && support.direction.as_ref().is_some_and(is_skew)
}
/// Check the direction range on a single support. The record validator owns
/// malformed directions and invalid records. Model-wide restrictions are
/// checked at solve admission. A pressure contract has no bearing on either.
pub fn skew_record_refusal_json(record: &Value, _pressure_contract: bool) -> Option<(&'static str, String)> {
    let mut shapes = Vec::new();
    let view = json_support_view(record, 0, &mut shapes);
    let mut found = MemberFindings::default();
    supports_findings(std::slice::from_ref(&view), &mut found);
    if !shapes.is_empty() || !found.is_empty() || view.family == Some("snubber") {
        return None;
    }
    let Some(DirectionInput::Vector(authored)) = view.direction else { return None };
    if !is_skew(&DirectionInput::Vector(authored)) {
        return None;
    }
    let facts = SkewRecordFacts { authored, nonlinear_model: false };
    let refusal = restraint_basis::judge(&facts).err()?;
    let (_, reason) = skew_refusal_reason(&refusal)?;
    Some((skew_code(refusal.code), format!("support `{}` {reason}", view.id)))
}

// ---- interim solve behaviour (S1) ------------------------------------------------

/// The axis of an exactly axis-aligned direction (one nonzero component).
fn single_axis(d: [f64; 3]) -> Option<usize> {
    let nonzero: Vec<usize> = (0..3).filter(|&axis| d[axis] != 0.0).collect();
    (nonzero.len() == 1).then(|| nonzero[0])
}

/// A skewed snubber takes the snubber refusal on every static solve.
pub(crate) fn interim_support_refusals(model: &PreviewModel, diagnostics: &mut Vec<Diagnostic>) {
    for support in &model.supports {
        if support.family.as_deref() == Some("snubber") {
            diagnostics.push(crate::diag(
                &format!("diagnostic:support:{}:snubber-dynamic-only", crate::stable_suffix(&support.id)),
                SNUBBER_DYNAMIC_ONLY_UNSUPPORTED,
                "blocking",
                format!("support `{}`: {SNUBBER_DYNAMIC_ONLY_MESSAGE}", support.id),
                vec![support.id.clone()],
            ));
        } else if let (true, Some(DirectionInput::Vector(authored))) = (is_skewed_record(support), support.direction) {
            skew_admission(model, support, authored, diagnostics);
        }
    }
}

/// Report one refusal per skew record in document order. A nonlinear support
/// anywhere in the model takes precedence over a direction range refusal.
fn skew_admission(model: &PreviewModel, support: &crate::PreviewSupport, authored: [f64; 3], diagnostics: &mut Vec<Diagnostic>) {
    let facts = SkewRecordFacts {
        authored,
        nonlinear_model: model.supports.iter().any(|s| s.nonlinear.is_some()),
    };
    let Err(refusal) = restraint_basis::judge(&facts) else { return };
    let Some((slug, reason)) = skew_refusal_reason(&refusal) else { return };
    diagnostics.push(crate::diag(
        &format!("diagnostic:support:{}:{slug}", crate::stable_suffix(&support.id)),
        skew_code(refusal.code),
        "blocking",
        format!("support `{}` {reason}", support.id),
        vec![support.id.clone()],
    ));
}

/// Reasons shared by the model and single-record checks.
fn skew_refusal_reason(refusal: &restraint_basis::SkewRefusal) -> Option<(&'static str, String)> {
    Some(match refusal.code {
        SkewCode::NonlinearModelUnsupported => ("direction-skew-nonlinear-model", "is in a model with a nonlinear support; skewed restraints are built for linear models only, so nothing is solved".to_string()),
        SkewCode::RangeUnsupported => {
            let named = match refusal.direction {
                Some(DirectionError::RangeUnsupported { components, scale_exponent }) => {
                    let axes: Vec<&str> = (0..3).filter(|&i| components[i]).map(restraint_basis::axis_name).collect();
                    format!("component(s) {} are subnormal after the exact canonical scaling 2^{scale_exponent}", axes.join(", "))
                }
                _ => "has a subnormal canonical component".to_string(),
            };
            ("direction-range", format!("has a direction whose {named}; an axis-aligned direction is the authored form if that axis is meant"))
        }
        // The record rules give the invalid and zero codes first (§2.2 item 1).
        _ => return None,
    })
}

/// Whether an authored direction is skewed (two or more nonzero components).
pub fn is_skew(direction: &DirectionInput) -> bool {
    matches!(direction, DirectionInput::Vector(d) if single_axis(*d).is_none() && d.iter().any(|c| *c != 0.0))
}

/// §2.1: an exactly axis-aligned direction takes today's path, byte for byte. It is
/// removed, and when its axis is not the record's DOF axis, the record's DOF tokens
/// (its single restraint and its stiffness DOF) are set to `UX`, `UY` or `UZ` for it.
/// A record that carries a hanger keeps its direction, whose sign is the side the
/// hanger pushes the pipe toward (DEL-04-03 REQ-014): `{0, 0, -1}` pushes along -Z. Its
/// DOF tokens are set as for any record, and it is not skewed, so it takes the axis path.
pub(crate) fn lower_axis_aligned_directions(model: &mut PreviewModel) {
    for support in &mut model.supports {
        let Some(DirectionInput::Vector(d)) = support.direction else { continue };
        let Some(axis) = single_axis(d) else { continue };
        if support.hanger.is_none() {
            support.direction = None;
        }
        let token = TRANSLATION_TOKENS[axis];
        let differs = |dof: &str| dof_axis(dof).is_some_and(|(_, current)| current != axis);
        for restraint in &mut support.restraints {
            if differs(restraint) {
                *restraint = token.to_string();
            }
        }
        if let Some(stiffness) = support.stiffness.as_mut() {
            if differs(&stiffness.dof) {
                stiffness.dof = token.to_string();
            }
        }
        if let Some(stiffness) = support.hanger.as_mut().and_then(|hanger| hanger.stiffness.as_mut()) {
            if differs(&stiffness.dof) {
                stiffness.dof = token.to_string();
            }
        }
    }
}

/// Solve both cases independently. A declared operating comparison needs
/// its own rules, including the requested support state. Do not publish a
/// plain subtraction under that declaration. Replay still runs its original
/// gates and held solve.
fn interim_reasons(combination: &crate::PreviewCombination) -> Option<(&'static str, String)> {
    combination.difference_basis.map(|_| (
        "LOAD_COMBINATION_DECLARED_DIFFERENCE_WITHHELD",
        format!("Combination {} withheld: the declared operating-minus-sustained comparison is unavailable. Its two cases are evaluated independently.", combination.id),
    ))
}

/// Runs after validation of all combinations, including their operands and
/// cycles. Withhold each dependant in turn and preserve unrelated combinations.
pub(crate) fn withhold_interim_combinations(model: &mut PreviewModel, diagnostics: &mut Vec<Diagnostic>) {
    if !crate::pressure_runtime::is_exact(model) || !model.combinations.iter().any(|c| c.difference_basis.is_some()) {
        return;
    }
    let plan = crate::combination_plan::Plan::new(model);
    let mut withheld = HashMap::new();
    for &index in &plan.order {
        let combination = &model.combinations[index];
        let mut refs = vec![combination.id.clone()];
        let (code, message) = match interim_reasons(combination) {
            Some(reason) => reason,
            None => {
                let Some(expression) = crate::CombinationExpression::resolve(combination) else { continue };
                let targets = expression.targets(&plan.resolver);
                let operands = crate::combination_messages::withheld_operands(&targets, &withheld);
                if operands.is_empty() {
                    continue;
                }
                refs.extend(operands.iter().map(|(id, _)| id.to_string()));
                (LOAD_COMBINATION_OPERAND_WITHHELD, crate::combination_messages::operand_withheld_message(&operands))
            }
        };
        diagnostics.push(crate::diag(
            &format!("diagnostic:combination:{}:{}", crate::exact_source_identity(&[&combination.id]), code.to_ascii_lowercase()),
            code,
            "warning",
            message,
            refs,
        ));
        withheld.insert(combination.id.clone(), code);
    }
    model.combinations.retain(|c| !withheld.contains_key(&c.id));
}

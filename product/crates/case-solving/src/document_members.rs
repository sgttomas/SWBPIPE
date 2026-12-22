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
        SkewCode::ExactUnsupported => SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED,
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
/// R-6/R-7 S-K1 (DEL-04-03 Work `skew-restraints.md` §2.2, §9, §11.2 should-fix): the
/// applier's direction admission for one JSON support record. The document
/// validator's own record rules run first, through its own reading
/// (`json_support_view`, `supports_findings`): a record they refuse, or whose
/// direction is malformed, is left to them (`None`; one code per object). For a
/// record they admit, a skewed vector is refused by name on a document with a
/// pressure contract (item 2) or outside §4.2's range (item 4), with the solve's own
/// code and message. The nonlinear-model code, a second stop, redundancy and motion
/// are solve-time refusals.
pub fn skew_record_refusal_json(record: &Value, pressure_contract: bool) -> Option<(&'static str, String)> {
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
    let facts = SkewRecordFacts { authored, pressure_contract, nonlinear_model: false };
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

/// §2.4's snubber refusal on every static solve, and §2.1's skew refusal (interim
/// until the skew kernel). A skewed snubber is under the snubber's refusal.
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

/// S-K1 skew admission (DEL-04-03 Work `skew-restraints.md` §2.2 items 2 to 4), one code
/// per record, in document order: the first that applies of a pressure contract (EX), a
/// nonlinear support anywhere in the model, and §4.2's range rule. An admitted record
/// solves on the pressure-free linear route.
fn skew_admission(model: &PreviewModel, support: &crate::PreviewSupport, authored: [f64; 3], diagnostics: &mut Vec<Diagnostic>) {
    let facts = SkewRecordFacts {
        authored,
        pressure_contract: !crate::replaying() || model.pressure_contract.is_some(),
        nonlinear_model: model.supports.iter().any(|s| s.nonlinear.is_some()),
    };
    let Err(refusal) = restraint_basis::judge(&facts) else { return };
    let Some((slug, reason)) = skew_refusal_reason(&refusal) else { return };
    let reason = if model.pressure_contract.is_none() && refusal.code == SkewCode::ExactUnsupported {
        "is inclined and the exact route cannot yet solve an inclined restraint".to_string()
    } else {
        reason
    };
    diagnostics.push(crate::diag(
        &format!("diagnostic:support:{}:{slug}", crate::stable_suffix(&support.id)),
        skew_code(refusal.code),
        "blocking",
        format!("support `{}` {reason}", support.id),
        vec![support.id.clone()],
    ));
}

/// Items 2-4's slug and reason, shared by the solve and the applier.
fn skew_refusal_reason(refusal: &restraint_basis::SkewRefusal) -> Option<(&'static str, String)> {
    Some(match refusal.code {
        SkewCode::ExactUnsupported => ("direction-skew-exact", "is on a document with a pressure contract; skewed restraints are built on the pressure-free route only, so nothing is solved".to_string()),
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

/// §2.2: a declared operating comparison is refused by name on the exact route.
pub(crate) fn interim_exact_combination_refusals(model: &PreviewModel, diagnostics: &mut Vec<Diagnostic>) {
    if crate::replaying() && model.pressure_contract.is_none() {
        return;
    }
    for combination in &model.combinations {
        if combination.difference_basis.is_some() {
            diagnostics.push(crate::diag(
                &format!("diagnostic:combination:{}:difference-basis-exact", crate::stable_suffix(&combination.id)),
                LOAD_COMBINATION_DIFFERENCE_BASIS_EXACT_UNSUPPORTED,
                "blocking",
                if model.pressure_contract.is_none() {
                    format!("combination `{}` declares a difference basis that the exact route cannot yet resolve", combination.id)
                } else {
                    format!("combination `{}` declares a difference basis on a document with a pressure contract; the exact route's operating comparison is not built", combination.id)
                },
                vec![combination.id.clone()],
            ));
        }
    }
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

/// The interim withholding codes of one combination, in the order they are stated. RT-A5
/// (DEL-05-02 `operating-case.md` §7.5) removed the last, `minuend_final`'s: the solve forms
/// it, and its gates are G-1, G-2 and the held-status gates at the solve. None remains.
fn interim_reasons(_combination: &crate::PreviewCombination) -> Vec<(&'static str, String)> {
    Vec::new()
}

/// S1's withholding (§2.2, §2.4) as RT-A5 leaves it: no combination has an interim reason
/// (a declared difference basis and a `minuend_final` subtrahend are gated at the solve),
/// so nothing is withheld here; a reason would withhold its combination and each
/// combination that names one, directly or through others
/// (`LOAD_COMBINATION_OPERAND_WITHHELD`, absolute-sum-srss §4, naming the operand and
/// its own code). The unsigned bases and combination operands are evaluated. The
/// cases and the other combinations publish. Runs after validation, which judged
/// every combination (so no cycle remains).
pub(crate) fn withhold_interim_combinations(model: &mut PreviewModel, diagnostics: &mut Vec<Diagnostic>) {
    let mut withheld: HashMap<usize, &'static str> = HashMap::new();
    for (index, combination) in model.combinations.iter().enumerate() {
        let reasons = interim_reasons(combination);
        for (code, message) in &reasons {
            diagnostics.push(crate::diag(
                &format!("diagnostic:combination:{}:{}", crate::stable_suffix(&combination.id), code.to_ascii_lowercase()),
                code,
                "warning",
                message.clone(),
                vec![combination.id.clone()],
            ));
        }
        if let Some((code, _)) = reasons.first() {
            withheld.insert(index, code);
        }
    }
    if withheld.is_empty() {
        return;
    }
    // Dependants, in evaluation order, so that each names its own withheld operands.
    let plan = crate::combination_plan::Plan::new(model);
    for &index in &plan.order {
        if withheld.contains_key(&index) {
            continue;
        }
        let combination = &model.combinations[index];
        let Some(expression) = crate::CombinationExpression::resolve(combination) else { continue };
        let named: Vec<(String, &'static str)> = expression
            .targets(&plan.resolver)
            .iter()
            .filter_map(|target| match target {
                crate::combination_plan::Target::Combination(id) => plan.index(id).and_then(|at| withheld.get(&at)).map(|code| (id.to_string(), *code)),
                crate::combination_plan::Target::Case(_) => None,
            })
            .fold(Vec::new(), |mut out, (id, code)| {
                if !out.iter().any(|(named, _)| *named == id) {
                    out.push((id, code));
                }
                out
            });
        if named.is_empty() {
            continue;
        }
        let pairs: Vec<(&str, &str)> = named.iter().map(|(id, code)| (id.as_str(), *code)).collect();
        let mut refs = vec![combination.id.clone()];
        refs.extend(named.iter().map(|(id, _)| id.clone()));
        diagnostics.push(crate::diag(
            &format!("diagnostic:combination:{}:{}", crate::stable_suffix(&combination.id), LOAD_COMBINATION_OPERAND_WITHHELD.to_ascii_lowercase()),
            LOAD_COMBINATION_OPERAND_WITHHELD,
            "warning",
            crate::combination_messages::operand_withheld_message(&pairs),
            refs,
        ));
        withheld.insert(index, LOAD_COMBINATION_OPERAND_WITHHELD);
    }
    let mut index = 0;
    model.combinations.retain(|_| {
        let keep = !withheld.contains_key(&index);
        index += 1;
        keep
    });
}

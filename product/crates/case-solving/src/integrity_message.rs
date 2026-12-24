//! Why a gap support left a load case's numerical checks unresolved, in a message whose length does not grow with the model.
use super::PreviewModel;
use open_pipe_stress_frame_kernel::structural::StructuralReport;
use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_integration::product_equilibrium::ProductEquilibriumReport;

#[cfg(not(swbpipe_replay))]
use current as text;
#[cfg(swbpipe_replay)]
use historical as text;

#[cfg(test)]
thread_local! {
    // Why: The message prints one row, and tests check values formed from others.
    pub(crate) static EQUILIBRIUM: std::cell::RefCell<Option<ProductEquilibriumReport>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn exact_gap(
    model: &PreviewModel, case: &str, report: &StructuralReport, equilibrium: &ProductEquilibriumReport,
) -> String {
    #[cfg(test)]
    EQUILIBRIUM.with(|seen| *seen.borrow_mut() = Some(equilibrium.clone()));
    text::exact_gap(model, case, report, equilibrium)
}

pub(crate) fn unproven_gap(
    model: &PreviewModel, case: &str, reason: &str, report: &StructuralReport, equilibrium: &ProductEquilibriumReport,
) -> String {
    #[cfg(test)]
    EQUILIBRIUM.with(|seen| *seen.borrow_mut() = Some(equilibrium.clone()));
    text::unproven_gap(model, case, reason, report, equilibrium)
}

#[cfg(not(swbpipe_replay))]
mod current {
    use super::*;
    use open_pipe_stress_frame_kernel::structural::ResidualRow;
    use open_pipe_stress_result_export::support_law::clip;

    // Why: Each equation has its own allowance, so the largest ratio need not be the nearest to failing.
    fn nearest<'a>(model: &PreviewModel, rows: impl Iterator<Item = &'a ResidualRow>) -> String {
        let mut found: Option<(&ResidualRow, f64)> = None;
        for row in rows {
            let share = if row.target > 0.0 { row.guarded_ratio / row.target } else { row.guarded_ratio };
            if found.is_none_or(|(_, most)| share > most) {
                found = Some((row, share));
            }
        }
        let Some((row, _)) = found else { return "none, because no equation is free".to_string() };
        let label = crate::integrity_dof_label(model, row.global_dof);
        let (node, dof) = label.rsplit_once(':').unwrap_or((&label, ""));
        format!("residual ratio {:.2e} of {:.2e} allowed, at {}:{dof}", row.guarded_ratio, row.target, clip(node))
    }

    fn solve(model: &PreviewModel, report: &StructuralReport) -> String {
        // Why: CON-01 reads the condition estimate from this text, so it keeps every digit.
        format!(
            "Structural solve quality: {:?}. Reciprocal condition estimate: {:?}, sensitive below {:.2e}. Equation nearest its allowance: {}. Refinement steps: {}.",
            report.quality,
            report.reciprocal_condition_estimate,
            f64::EPSILON.sqrt(),
            nearest(model, report.residual_rows.iter().chain(&report.intended_residual_rows)),
            report.refinement_attempts,
        )
    }

    fn balance(model: &PreviewModel, equilibrium: &ProductEquilibriumReport) -> String {
        format!("Equilibrium in the final support states, equation nearest its allowance: {}.", nearest(model, equilibrium.rows.iter()))
    }

    // Why: Member results come from rounded displacements, so the exact comparison does not establish them.
    pub(super) fn exact_gap(
        model: &PreviewModel, case: &str, report: &StructuralReport, equilibrium: &ProductEquilibriumReport,
    ) -> String {
        format!(
            "Load case {} has a gap support whose open or closed state was decided by an exact comparison. Displacements and support reactions follow that comparison. Member forces, moments and stresses are recovered from the rounded displacements, so their accuracy is not established. Use the results of this case for inspection only. Ordinary solve before that comparison: {} Rounded displacements after it: {}",
            clip(case), solve(model, report), balance(model, equilibrium)
        )
    }

    pub(super) fn unproven_gap(
        model: &PreviewModel, case: &str, reason: &str, report: &StructuralReport, equilibrium: &ProductEquilibriumReport,
    ) -> String {
        format!(
            "Load case {} has a gap support whose open or closed state could not be confirmed by an exact comparison ({reason}). The ordinary checks of equilibrium, support states, contact and sliding passed. Use the results of this case for inspection only. {} {}",
            clip(case), solve(model, report), balance(model, equilibrium)
        )
    }
}

// Why: Replay must reproduce the earlier version's bytes, and that version printed both reports whole.
#[cfg(swbpipe_replay)]
mod historical {
    use super::*;

    pub(super) fn exact_gap(_: &PreviewModel, case: &str, report: &StructuralReport, equilibrium: &ProductEquilibriumReport) -> String {
        format!("Load case {case} selected represented-exact-ratio global displacement and support reactions, while member fields are recovered from projected binary64 displacement. The ordinary structural report is a preprojection precondition, and selected-public-displacement equilibrium does not prove exact-ratio equilibrium or complete field recovery. Mixed recovery remains numerically unresolved and unavailable for Current reliance; computed loop and quantity rows remain inspection evidence only. Ordinary structural precondition: {report:?}; selected-public-displacement equilibrium: {equilibrium:?}")
    }

    pub(super) fn unproven_gap(_: &PreviewModel, case: &str, reason: &str, report: &StructuralReport, equilibrium: &ProductEquilibriumReport) -> String {
        format!("Load case {case} retains source-bound ordinary binary64 mechanics for inspection only: strict-gap proof is unavailable ({reason}). Ordinary original-system equilibrium, returned-state classifier, separate zero count/cap/contact/sliding checks passed. Delta rows retain their scoped observation/policy metadata; no universal delta acceptance is asserted. Exact-gap and recovery qualification remain unresolved; these rows do not grant Current or downstream qualified use. Ordinary structural report: {report:?}; ordinary selected-state equilibrium: {equilibrium:?}")
    }
}

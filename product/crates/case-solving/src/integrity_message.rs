//! Why a gap support left a load case's numerical checks unresolved, in a message whose length does not grow with the model.
use super::{integrity_dof_label, PreviewModel};
use open_pipe_stress_frame_kernel::structural::{ResidualRow, StructuralReport};
use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_integration::product_equilibrium::ProductEquilibriumReport;

#[cfg(test)]
thread_local! {
    // Why: The message prints one row, and tests check values formed from others.
    pub(crate) static EQUILIBRIUM: std::cell::RefCell<Option<ProductEquilibriumReport>> = const { std::cell::RefCell::new(None) };
}

// Why: The equation closest to its own allowance decides the check, whatever the size of its ratio.
fn largest<'a>(model: &PreviewModel, rows: impl Iterator<Item = &'a ResidualRow>) -> String {
    let mut found: Option<(&ResidualRow, f64)> = None;
    for row in rows {
        let share = if row.target > 0.0 { row.guarded_ratio / row.target } else { row.guarded_ratio };
        if found.is_none_or(|(_, most)| share > most) {
            found = Some((row, share));
        }
    }
    found.map_or_else(
        || "no free equation".to_string(),
        |(row, _)| {
            format!("largest residual ratio {:.2e} at {}, allowed {:.2e}",
                row.guarded_ratio, integrity_dof_label(model, row.global_dof), row.target)
        },
    )
}

fn figures(model: &PreviewModel, report: &StructuralReport, equilibrium: &ProductEquilibriumReport) -> String {
    #[cfg(test)]
    EQUILIBRIUM.with(|seen| *seen.borrow_mut() = Some(equilibrium.clone()));
    // Why: CON-01 reads the condition estimate from this text, so it keeps every digit.
    format!(
        "Structural solve quality: {:?}. Reciprocal condition estimate: {:?}, sensitive below {:.2e}. Equations: {}. Refinement steps: {}. Equilibrium in the final support states: {}.",
        report.quality,
        report.reciprocal_condition_estimate,
        f64::EPSILON.sqrt(),
        largest(model, report.residual_rows.iter().chain(&report.intended_residual_rows)),
        report.refinement_attempts,
        largest(model, equilibrium.rows.iter()),
    )
}

// Why: Member forces come from rounded displacements, so the exact comparison does not establish them.
pub(crate) fn exact_gap(
    model: &PreviewModel, case: &str, report: &StructuralReport, equilibrium: &ProductEquilibriumReport,
) -> String {
    let text = format!(
        "Load case {case} has a gap support whose open or closed state was decided by an exact comparison. Displacements and support reactions follow that comparison. Member forces are recovered from the rounded displacements, so their accuracy is not established. Use the results of this case for inspection only. {}",
        figures(model, report, equilibrium)
    );
    #[cfg(swbpipe_replay)]
    let text = historical::exact_gap(case, report, equilibrium);
    text
}

pub(crate) fn unproven_gap(
    model: &PreviewModel, case: &str, reason: &str, report: &StructuralReport, equilibrium: &ProductEquilibriumReport,
) -> String {
    let text = format!(
        "Load case {case} has a gap support whose open or closed state could not be confirmed by an exact comparison ({reason}). The ordinary checks of equilibrium, support states, contact and sliding passed. Use the results of this case for inspection only. {}",
        figures(model, report, equilibrium)
    );
    #[cfg(swbpipe_replay)]
    let text = historical::unproven_gap(case, reason, report, equilibrium);
    text
}

// Why: Replay must reproduce the earlier version's bytes, and that version printed both reports whole.
#[cfg(swbpipe_replay)]
mod historical {
    use super::*;

    pub(super) fn exact_gap(case: &str, report: &StructuralReport, equilibrium: &ProductEquilibriumReport) -> String {
        format!("Load case {case} selected represented-exact-ratio global displacement and support reactions, while member fields are recovered from projected binary64 displacement. The ordinary structural report is a preprojection precondition, and selected-public-displacement equilibrium does not prove exact-ratio equilibrium or complete field recovery. Mixed recovery remains numerically unresolved and unavailable for Current reliance; computed loop and quantity rows remain inspection evidence only. Ordinary structural precondition: {report:?}; selected-public-displacement equilibrium: {equilibrium:?}")
    }

    pub(super) fn unproven_gap(case: &str, reason: &str, report: &StructuralReport, equilibrium: &ProductEquilibriumReport) -> String {
        format!("Load case {case} retains source-bound ordinary binary64 mechanics for inspection only: strict-gap proof is unavailable ({reason}). Ordinary original-system equilibrium, returned-state classifier, separate zero count/cap/contact/sliding checks passed. Delta rows retain their scoped observation/policy metadata; no universal delta acceptance is asserted. Exact-gap and recovery qualification remain unresolved; these rows do not grant Current or downstream qualified use. Ordinary structural report: {report:?}; ordinary selected-state equilibrium: {equilibrium:?}")
    }
}

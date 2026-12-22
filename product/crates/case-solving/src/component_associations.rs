//! Identities and component associations used by both stress readers.
use super::*;

pub(crate) fn identity(parts: &[&str]) -> String {
    exact_source_identity(parts)
}

/// One intensified-measure association of a component with a pipe end
/// (RT-A3: also the exact route's branch rows, `u4b_rows::append_branch_intensified`).
pub(crate) struct Association<'a> {
    pub(crate) component: &'a PreviewComponent,
    pub(crate) role: &'static str,
    pub(crate) side_label: &'static str,
    pub(crate) sif: f64,
    pub(crate) source_reference: &'a str,
}

pub(crate) fn user_sif(value: Option<&Quantity>) -> Option<f64> {
    value.map(|q| q.value).filter(|v| positive_finite(*v))
}

pub(crate) fn solver_consumption(component: &PreviewComponent) -> &str {
    component
        .mechanics_interface
        .as_ref()
        .and_then(|interface| interface.solver_consumption.as_deref())
        .unwrap_or("mechanics_geometry_only")
}

fn source_reference(component: &PreviewComponent) -> &str {
    component
        .modifiers
        .as_ref()
        .and_then(|m| m.source_reference.as_deref())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("source_reference_missing")
}

/// The associations of a straight pipe end at `node`, per S1 §4.
pub(crate) fn associations<'a>(model: &'a PreviewModel, node: &str, pipe_id: &str) -> Vec<Association<'a>> {
    let mut found = Vec::new();
    for component in model.components.iter().filter(|c| c.node == node) {
        if is_curved_bend_macro_component(component)
            || solver_consumption(component) != "mechanics_geometry_only"
        {
            continue;
        }
        let modifiers = component.modifiers.as_ref();
        if is_bend_component(component) {
            if let Some(sif) = user_sif(modifiers.and_then(|m| m.sif_user_value.as_ref())) {
                found.push(Association { component, role: "bend", side_label: "bend", sif, source_reference: source_reference(component) });
            }
        } else if is_branch_component(component) {
            let geometry = component.geometry.as_ref();
            let (role, side_label, value) = if geometry.and_then(|g| g.branch_header_pipe_ref.as_deref()) == Some(pipe_id) {
                ("branch_header", "branch header", modifiers.and_then(|m| m.branch_header_sif_user_value.as_ref()))
            } else if geometry.and_then(|g| g.branch_branch_pipe_ref.as_deref()) == Some(pipe_id) {
                ("branch_branch", "branch branch", modifiers.and_then(|m| m.branch_branch_sif_user_value.as_ref()))
            } else {
                continue;
            };
            if let Some(sif) = user_sif(value) {
                found.push(Association { component, role, side_label, sif, source_reference: source_reference(component) });
            }
        }
    }
    found
}

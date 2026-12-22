//! Shared combination refusals and operand identities.
use super::*;

/// §5.1's codes on this route, whose fixed-load source is a consuming
/// constant-effort support.
pub(crate) const CONSTANT_EFFORT_REQUIRES_SOLVE: &str = "CONSTANT_EFFORT_COMBINATION_REQUIRES_SOLVE";
pub(crate) const CONSTANT_EFFORT_UNSIGNED_OPERAND: &str = "CONSTANT_EFFORT_UNSIGNED_COMBINATION_OPERAND";
pub(crate) const CONSTANT_EFFORT_OPERAND_MIXED: &str = "CONSTANT_EFFORT_COMBINATION_OPERAND_MIXED";
/// §4: an operand combination withheld whole by a gate withholds its dependants.
pub(crate) const OPERAND_WITHHELD: &str = "LOAD_COMBINATION_OPERAND_WITHHELD";
/// §5.1: a combination whose own κ needs more than 4,096 significand bits.
pub(crate) const FIXED_LOAD_COUNT_UNREPRESENTABLE: &str = "COMBINATION_FIXED_LOAD_COUNT_UNREPRESENTABLE";

/// §5.1: the info naming a combination whose own κ is unrepresentable (both routes).
pub(crate) fn fixed_load_count_message(id: &str) -> String {
    format!("combination {id}: its fixed-load count (the number of times it carries each fixed load) needs more than 4,096 significand bits exactly, so it is undefined; a gated use never treats an undefined count as passing")
}

/// §4: the withheld operand combinations of one combination, each with its own
/// code, in operand order (each once).
pub(crate) fn withheld_operands<'t>(targets: &[combination_plan::Target<'t>], withheld: &HashMap<String, &'static str>) -> Vec<(&'t str, &'static str)> {
    let mut out: Vec<(&str, &'static str)> = Vec::new();
    for target in targets {
        if let combination_plan::Target::Combination(id) = target {
            if let Some(code) = withheld.get(*id) {
                if !out.iter().any(|(named, _)| named == id) {
                    out.push((id, code));
                }
            }
        }
    }
    out
}

/// The message of [`OPERAND_WITHHELD`] (both routes).
pub(crate) fn operand_withheld_message(operands: &[(&str, &str)]) -> String {
    let named = operands.iter().map(|(id, code)| format!("{id} ({code})")).collect::<Vec<_>>().join(", ");
    format!("Combination withheld: its operand combination(s) {named} are withheld, so it is withheld whole.")
}

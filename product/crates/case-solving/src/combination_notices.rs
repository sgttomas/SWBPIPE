//! What a person should know about the cases that a combination takes.
use super::*;

const STATES_DIFFER: &str = "COMBINATION_OPERAND_SUPPORT_STATES_DIFFER";
const CHECKS_NOT_PASSED: &str = "COMBINATION_OPERAND_CHECKS_NOT_PASSED";
const NAMED: usize = 8;

fn joined(mut parts: Vec<String>, separator: &str) -> String {
    let more = parts.len().saturating_sub(NAMED);
    parts.truncate(NAMED);
    let text = parts.join(separator);
    if more == 0 { text } else { format!("{text} and {more} more") }
}

pub(crate) struct SupportStates<'m> {
    supports: Vec<&'m str>,
    mixed: bool,
    ended: HashMap<(String, &'m str), String>,
}

impl<'m> SupportStates<'m> {
    pub(crate) fn of(model: &'m PreviewModel, results: &[ResultItem]) -> Self {
        let laws: BTreeMap<&str, _> = model.supports.iter().filter_map(|s| Some((s.id.as_str(), s.nonlinear.as_ref()?))).collect();
        // Why: The result names the case's classes, without a gap/rest mapping per support.
        let mixed = laws.values().any(|law| law.behavior == "gap")
            && laws.values().any(|law| !matches!(law.behavior.as_str(), "gap" | "friction"));
        let (mut codes, mut slips) = (HashMap::new(), HashMap::new());
        for row in results.iter().filter(|r| r.kind.starts_with("nonlinear_support_")) {
            let (Some(basis), Some((support, _))) = (row.basis_ref.as_ref(), laws.get_key_value(row.entity_ref.as_str())) else { continue };
            let place = (basis.ref_id.as_str(), *support);
            match row.kind.as_str() {
                "nonlinear_support_active_set_state_code" => { codes.insert(place, row.value); }
                // Why: On a moved ground a support slides by its movement from that ground.
                "nonlinear_support_final_relative_displacement" => { slips.insert(place, row.value); }
                "nonlinear_support_final_displacement" => { slips.entry(place).or_insert(row.value); }
                _ => {}
            }
        }
        let ended = codes.into_iter().map(|((case, support), code)| {
            let law = laws[support];
            let slip = slips.get(&(case, support)).copied().unwrap_or(0.0);
            let axis = law.dof.to_ascii_uppercase();
            let state = match (law.behavior.as_str(), code as i64) {
                (_, 3) if slip > 0.0 => format!("sliding toward +{axis}"),
                (_, 3) if slip < 0.0 => format!("sliding toward -{axis}"),
                (_, 3) => "sliding".to_string(),
                (_, 2) => "holding".to_string(),
                ("friction", 0) => "out of contact".to_string(),
                (_, 0) if mixed => "out of contact".to_string(),
                (_, 1) if mixed => "in contact".to_string(),
                ("gap", 0) => "open".to_string(),
                ("gap", _) => "closed".to_string(),
                (_, 0) => "lifted off".to_string(),
                _ => "resting".to_string(),
            };
            ((case.to_string(), support), state)
        }).collect();
        Self { supports: laws.into_keys().collect(), ended, mixed }
    }

    pub(crate) fn name_differences(&self, combination: &str, cases: &[&str], diagnostics: &mut Vec<Diagnostic>) {
        let mut differing = Vec::new();
        let mut explain = "";
        for support in &self.supports {
            let mut found: Vec<(&str, Vec<String>)> = Vec::new();
            for case in cases {
                let Some(state) = self.ended.get(&(case.to_string(), *support)) else { continue };
                match found.iter_mut().find(|(known, _)| known == state) {
                    Some((_, at)) => at.push(case.to_string()),
                    None => found.push((state, vec![case.to_string()])),
                }
            }
            if found.len() > 1 {
                if found.iter().any(|(state, _)| matches!(*state, "in contact" | "resting")) {
                    explain = if self.mixed {
                        " In contact means the solve treated a rest as resting or a gap as closed. Out of contact means it treated a rest as lifted off or a gap as open."
                    } else {
                        " Resting and lifted off describe contact along the restrained axis, regardless of orientation."
                    };
                }
                let states: Vec<_> = found.into_iter().map(|(state, at)| format!("{state} in {}", joined(at, ", "))).collect();
                let (last, earlier) = states.split_last().unwrap();
                let separator = if earlier.len() == 1 { " and " } else { ", and " };
                differing.push((support.to_string(), format!("{support} is {}{separator}{last}", earlier.join(", "))));
            }
        }
        if differing.is_empty() {
            return;
        }
        let (supports, texts): (Vec<_>, Vec<_>) = differing.into_iter().unzip();
        diagnostics.push(diag(
            &format!("diagnostic:exact-combination:support-states:{}", exact_source_identity(&[combination])),
            STATES_DIFFER,
            "info",
            format!("combination {combination} takes cases in which supports ended in different states: {}.{explain} Each case was solved with its own support states, so the combined values do not belong to one state of the line", joined(texts, "; ")),
            std::iter::once(combination.to_string()).chain(supports).collect(),
        ));
    }
}

pub(crate) fn name_failed_checks(records: &[serde_json::Value], quality: &NumericalQuality, diagnostics: &mut Vec<Diagnostic>) {
    let stated = serde_json::to_value(&quality.cases).unwrap_or_default();
    let failed: Vec<(&str, &str)> = stated.as_array().into_iter().flatten()
        .filter(|case| case["basis_ref"]["ref_type"] == "load_case" && case["solve_quality"] != "checks_passed")
        .filter_map(|case| Some((case["basis_ref"]["ref_id"].as_str()?, case["solve_quality"].as_str()?))).collect();
    let mut taken: HashMap<&str, Vec<(&str, &str)>> = HashMap::new();
    for record in records.iter().filter(|r| r["gate"]["withheld"] == false) {
        let Some(id) = record["combination_id"].as_str() else { continue };
        let mut own: Vec<(&str, &str)> = Vec::new();
        for operand in record["operands"].as_array().into_iter().flatten() {
            let found = match operand["combination_id"].as_str() {
                Some(combination) => taken.get(combination).cloned().unwrap_or_default(),
                None => failed.iter().filter(|(case, _)| operand["load_case_id"] == *case).copied().collect(),
            };
            for case in found {
                if !own.contains(&case) {
                    own.push(case);
                }
            }
        }
        if !own.is_empty() {
            let named = joined(own.iter().map(|(case, standing)| format!("{case} ({standing})")).collect(), ", ");
            diagnostics.push(diag(
                &format!("diagnostic:exact-combination:case-checks:{}", exact_source_identity(&[id])),
                CHECKS_NOT_PASSED,
                "warning",
                format!("combination {id} takes cases whose numerical checks did not pass: {named}. Use its values for inspection only"),
                std::iter::once(id).chain(own.iter().map(|(case, _)| *case)).map(str::to_string).collect(),
            ));
        }
        taken.insert(id, own);
    }
}

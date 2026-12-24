//! Name the values entered for an operating condition that no load case applied.
use super::{ConditionSetInput, ConditionUseInput};
use crate::{Diagnostic, PreviewLoadCase, PreviewModel, Quantity};
use open_pipe_stress_units::{canonical_unit, convert_for_dimension, unit_by_symbol, Dimension};
use std::collections::HashMap;

pub const OPERATING_CONDITION_VALUES_NOT_USED: &str = "OPERATING_CONDITION_VALUES_NOT_USED";
// Why: A model can have many cases, and a person has to read this.
const NAMED: usize = 10;

fn pascals(pressure: &Quantity) -> Option<f64> {
    let unit = unit_by_symbol(&pressure.unit, Dimension::Pressure).ok()?;
    convert_for_dimension(pressure.value, Dimension::Pressure, unit, canonical_unit(Dimension::Pressure)?).ok()
}

// Why: A case's pressure comes from its regions, so the entered number acts only where a region repeats it.
fn applies(case: &PreviewLoadCase, pipe: &str, pressure: &Quantity) -> bool {
    let region = case.pressure_regions.iter().flatten().find(|region| region.member_pipe_ids.iter().flatten().any(|id| id == pipe));
    let acting = region.map_or(Some(0.0), |region| region.pressure.as_ref().and_then(pascals));
    // Why: The two may be entered in different units.
    acting.zip(pascals(pressure)).is_some_and(|(a, b)| (a - b).abs() <= 1e-12 * a.abs().max(b.abs()))
}

fn listed(names: &[&str]) -> String {
    let mut text = names.iter().take(NAMED).map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ");
    if names.len() > NAMED {
        text += &format!(" and {} more", names.len() - NAMED);
    }
    format!("load case{} {text}", if names.len() == 1 { "" } else { "s" })
}

fn on_pipes(count: usize) -> String {
    format!("on {count} pipe{}", if count == 1 { "" } else { "s" })
}

pub(crate) fn warnings(model: &PreviewModel) -> Vec<Diagnostic> {
    let sets: HashMap<&str, &ConditionSetInput> = model.condition_sets.iter().map(|set| (set.id.as_str(), set)).collect();
    let mut keys: Vec<&str> = Vec::new();
    for condition in model.condition_sets.iter().flat_map(|set| set.conditions.iter().flatten()) {
        if !keys.contains(&condition.key.as_str()) {
            keys.push(&condition.key);
        }
    }
    keys.into_iter().filter_map(|key| warning(model, &sets, key)).collect()
}

fn warning(model: &PreviewModel, sets: &HashMap<&str, &ConditionSetInput>, key: &str) -> Option<Diagnostic> {
    let (mut temperatures, mut contents, mut pressures) = (0, 0, Vec::new());
    for pipe in &model.pipe_segments {
        let set = pipe.condition_set_ref.as_deref().and_then(|id| sets.get(id));
        let Some(condition) = set.and_then(|set| set.conditions.iter().flatten().find(|c| c.key == key)) else { continue };
        temperatures += usize::from(condition.temperature.is_some());
        contents += usize::from(condition.contents_density.is_some());
        pressures.extend(condition.pressure.as_ref().map(|pressure| (pipe.id.as_str(), pressure)));
    }
    let takes = |case: &PreviewLoadCase, of: fn(&ConditionUseInput) -> &Option<String>| {
        case.condition_use.as_ref().is_some_and(|using| of(using).as_deref() == Some(key))
    };
    let cases = &model.load_cases;
    let mut missing = Vec::new();
    if temperatures > 0 && !cases.iter().any(|case| takes(case, |using| &using.temperature)) {
        missing.push(format!("No load case took its temperature ({}). To apply one, enter the change from the installation temperature as a temperature load in the load case.", on_pipes(temperatures)));
    }
    if contents > 0 && !cases.iter().any(|case| takes(case, |using| &using.contents_density)) {
        missing.push(format!("No load case took its contents density ({}). To include the weight of the contents, enter it as a distributed load in the load case.", on_pipes(contents)));
    }
    let applied = |case: &PreviewLoadCase| pressures.iter().all(|(pipe, pressure)| applies(case, pipe, pressure));
    let without: Vec<&str> = cases.iter()
        .filter(|case| (takes(case, |using| &using.temperature) || takes(case, |using| &using.contents_density)) && !applied(case))
        .map(|case| case.id.as_str())
        .collect();
    if !pressures.is_empty() {
        let held = on_pipes(pressures.len());
        let finding = if !without.is_empty() {
            Some(format!("Its pressure ({held}) was not applied in {}, which used the condition's other values.", listed(&without)))
        } else {
            (!cases.iter().any(applied)).then(|| format!("No load case applied its pressure ({held})."))
        };
        if let Some(finding) = finding {
            missing.push(format!("{finding} To apply it, enter the same pressure in a pressure region that the load case lists."));
        }
    }
    if missing.is_empty() {
        return None;
    }
    let mut refs = vec![key.to_string()];
    refs.extend(without.iter().take(NAMED).map(|id| id.to_string()));
    Some(crate::diag(
        &format!("diagnostic:operating-condition:{}:not-used", crate::stable_suffix(key)),
        OPERATING_CONDITION_VALUES_NOT_USED,
        "warning",
        format!("Operating condition `{key}` holds values that are not in these results. {}", missing.join(" ")),
        refs,
    ))
}

#[cfg(test)]
#[path = "unused_tests.rs"]
mod tests;

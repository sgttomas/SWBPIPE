//! Name the values entered for an operating condition that did not act in every case they were meant for.
//! The solve adds these findings to a finished result, so they cannot change how anything is solved.
use super::ConditionSetInput;
use crate::{Diagnostic, PreviewComponent, PreviewLoadCase, PreviewModel, Quantity};
use open_pipe_stress_result_export::support_law::clip;
use open_pipe_stress_units::{canonical_unit, convert_for_dimension, unit_by_symbol, Dimension};
use std::collections::{BTreeSet, HashMap};

pub const OPERATING_CONDITION_VALUES_NOT_USED: &str = "OPERATING_CONDITION_VALUES_NOT_USED";
/// Two pressures are the same when they agree to this part of the larger, since each may have its own unit.
pub const SAME_PRESSURE: f64 = 1e-12;
// Why: A model can have many cases, and a person has to read this.
const NAMED: usize = 10;

fn pascals(pressure: &Quantity) -> Option<f64> {
    let unit = unit_by_symbol(&pressure.unit, Dimension::Pressure).ok()?;
    convert_for_dimension(pressure.value, Dimension::Pressure, unit, canonical_unit(Dimension::Pressure)?).ok()
}

// Why: A joint that takes the place of a pipe has the pressure of the region that lists the joint.
fn joint_in_place_of<'a>(model: &'a PreviewModel, pipe: &str) -> Option<&'a PreviewComponent> {
    let span = |c: &PreviewComponent| c.objective_connector.as_ref().is_some_and(|joint| joint.pointer("/topology/span_ref").is_some_and(|id| id == pipe));
    model.components.iter().find(|component| span(component))
}

// Why: The weight of a valve or flange is entered whole and replaces that of the pipe inside its body.
fn component_weighs_for(model: &PreviewModel, case: &PreviewLoadCase, pipe: &str) -> bool {
    model.components.iter().filter(|c| c.geometry.as_ref().is_some_and(|geometry| geometry.rigid_pipe_ref.as_deref() == Some(pipe))).any(|component| {
        let own = format!("load:self-weight:{}:{}:component:{}:{}:force:", case.id.len(), case.id, component.id.len(), component.id);
        let applied = |id: &str| case.analysis_state.value().is_none_or(|state| state.load_sources.iter().any(|source| source.source_ref == id));
        case.primitive_loads.iter().any(|load| load.id.starts_with(&own) && applied(&load.id))
    })
}

// Why: A case's pressure comes from its regions, so the entered number acts only where a region repeats it.
fn pressure_acts(model: &PreviewModel, case: &PreviewLoadCase, pipe: &str, pressure: &Quantity) -> bool {
    let joint = joint_in_place_of(model, pipe).map(|component| component.id.as_str());
    let region = case.pressure_regions.iter().flatten().find(|region| {
        region.member_pipe_ids.iter().flatten().any(|id| id == pipe)
            || region.member_connector_ids.iter().flatten().any(|id| Some(id.as_str()) == joint)
    });
    let acting = region.map_or(Some(0.0), |region| region.pressure.as_ref().and_then(pascals));
    acting.zip(pascals(pressure)).is_some_and(|(a, b)| (a - b).abs() <= SAME_PRESSURE * a.abs().max(b.abs()))
}

fn cases_named(cases: &[(&str, String)], named: &[&str]) -> String {
    let shown: Vec<&str> = cases.iter().filter(|(id, _)| named.contains(id)).map(|(_, text)| text.as_str()).collect();
    let plural = if cases.len() == 1 { "" } else { "s" };
    match cases.len() - shown.len() {
        0 => format!("load case{plural} {}", shown.join(", ")),
        more if shown.is_empty() => format!("{more} load case{plural}"),
        more => format!("load case{plural} {} and {more} more", shown.join(", ")),
    }
}

// Why: A case may give a value to some of the pipes, so say where it is missing.
fn places(cases: &[(&str, Vec<&str>)], held: usize, named: &[&str]) -> String {
    let texts: Vec<(&str, String)> = cases.iter().map(|(case, missing)| (*case, match missing.as_slice() {
        [pipe] => format!("`{}` (pipe `{}`)", clip(case), clip(pipe)),
        _ => format!("`{}` ({} of {held} pipes)", clip(case), missing.len()),
    })).collect();
    cases_named(&texts, named)
}

fn on_pipes(count: usize) -> String {
    format!("on {count} pipe{}", if count == 1 { "" } else { "s" })
}

pub(crate) fn warnings(model: &PreviewModel) -> Vec<Diagnostic> {
    let sets: HashMap<&str, &ConditionSetInput> = model.condition_sets.iter().map(|set| (set.id.as_str(), set)).collect();
    // Why: The order of the sets must not change a result, so the warnings follow the names.
    let keys: BTreeSet<&str> = model.condition_sets.iter().flat_map(|set| set.conditions.iter().flatten()).map(|condition| condition.key.as_str()).collect();
    keys.into_iter().filter_map(|key| warning(model, &sets, key)).collect()
}

fn warning(model: &PreviewModel, sets: &HashMap<&str, &ConditionSetInput>, key: &str) -> Option<Diagnostic> {
    let (mut temperatures, mut contents, mut pressures) = (0, Vec::new(), Vec::new());
    for pipe in &model.pipe_segments {
        let set = pipe.condition_set_ref.as_deref().and_then(|id| sets.get(id));
        let Some(condition) = set.and_then(|set| set.conditions.iter().flatten().find(|c| c.key == key)) else { continue };
        temperatures += usize::from(condition.temperature.is_some());
        contents.extend(condition.contents_density.as_ref().map(|_| pipe.id.as_str()));
        pressures.extend(condition.pressure.as_ref().map(|pressure| (pipe.id.as_str(), pressure)));
    }
    let takes = |selected: &Option<String>| selected.as_deref() == Some(key);
    let mut heated = Vec::new();
    let (mut filled, mut users) = (Vec::new(), Vec::new());
    let (mut without_contents, mut without_pressure, mut fully_pressed) = (Vec::new(), Vec::new(), false);
    for (index, case) in model.load_cases.iter().enumerate() {
        let id = case.id.as_str();
        let (warm, full) = case.condition_use.as_ref().map_or((false, false), |using| (takes(&using.temperature), takes(&using.contents_density)));
        if warm {
            heated.push(id);
        }
        if full {
            let missing: Vec<&str> = contents.iter().copied()
                .filter(|pipe| !model.test_contents.iter().any(|entry| entry.case_index == index && entry.pipe_id == *pipe))
                .filter(|pipe| joint_in_place_of(model, pipe).is_none() && !component_weighs_for(model, case, pipe))
                .collect();
            if missing.is_empty() {
                filled.push(id);
            } else {
                without_contents.push((id, missing));
            }
        }
        let missing: Vec<&str> = pressures.iter().filter(|(pipe, pressure)| !pressure_acts(model, case, pipe, pressure)).map(|(pipe, _)| *pipe).collect();
        fully_pressed |= missing.is_empty();
        if warm || full {
            users.push(id);
            if !missing.is_empty() {
                without_pressure.push((id, missing));
            }
        }
    }

    // Why: One limit holds for the whole text, and the cases that miss a value come first.
    let misses = |id: &&str| without_contents.iter().chain(&without_pressure).any(|(case, _)| case == id);
    let (missing, complete): (Vec<&str>, Vec<&str>) = users.iter().copied().partition(misses);
    let mut named: Vec<&str> = missing.into_iter().chain(complete).take(NAMED).collect();
    named.sort_by_key(|id| users.iter().position(|user| user == id));

    let (mut left_out, mut entries) = (Vec::new(), Vec::new());
    if temperatures > 0 && heated.is_empty() {
        left_out.push(format!("Its temperature ({}) acts in no load case.", on_pipes(temperatures)));
        entries.push("a temperature load with the change from the installation temperature");
    }
    if !contents.is_empty() && filled.is_empty() && without_contents.is_empty() {
        left_out.push(format!("Its contents density ({}) acts in no load case.", on_pipes(contents.len())));
        entries.push("a distributed load with the weight of the contents");
    } else if !without_contents.is_empty() {
        left_out.push(format!("Its contents density does not act in {}.", places(&without_contents, contents.len(), &named)));
        entries.push("generated self-weight on the pipe");
    }
    if !without_pressure.is_empty() || (!pressures.is_empty() && !fully_pressed) {
        left_out.push(match pressures.as_slice() {
            _ if !without_pressure.is_empty() => format!("Its pressure does not act in {}.", places(&without_pressure, pressures.len(), &named)),
            [(pipe, _)] => format!("Its pressure (pipe `{}`) acts in no load case.", clip(pipe)),
            _ => format!("No load case applies its pressure on all {} pipes that hold it.", pressures.len()),
        });
        entries.push("a pressure region with the same pressure");
    }
    if left_out.is_empty() {
        return None;
    }

    let mut text = format!("Some values of operating condition `{}` did not act.", clip(key));
    for (users, value) in [(&heated, "temperature"), (&filled, "contents density")] {
        if !users.is_empty() {
            let texts: Vec<(&str, String)> = users.iter().map(|case| (*case, format!("`{}`", clip(case)))).collect();
            text += &format!(" Its {value} is used in {}.", cases_named(&texts, &named));
        }
    }
    text += &format!(
        " {} A load case takes such a value from an entry of its own: {}. If the case already has an equal entry, do not add another.",
        left_out.join(" "), entries.join(", ")
    );
    let mut refs = vec![key.to_string()];
    refs.extend(named.into_iter().map(String::from));
    // Why: Two names that differ only in punctuation must not share an identity, so the key stays as entered.
    Some(crate::diag(&format!("diagnostic:operating-condition:not-used:{}:{key}", key.len()), OPERATING_CONDITION_VALUES_NOT_USED, "warning", text, refs))
}

#[cfg(test)]
#[path = "unused_tests.rs"]
mod tests;

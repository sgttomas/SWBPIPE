//! Resolve ordinary operating cases before formation (DEL-03-13, P-09c).
//! Preview, admission and solve share this read-only plan. D-4 uses the same
//! ordinary records when replaying the original pressure-free requests.
//! Hydrostatic contents have their own self-weight path and never generate
//! a second primitive here.
use super::{ConditionSetInput, ConditionUseInput, GlobalAxis};
use crate::case_state::temperature::canonical_decimal::{
    canonical_decimal, kelvin_numerator, round_kelvin_ratio,
};
use crate::{Diagnostic, LoadTargetInput, PreviewLoadCase, PreviewModel, PreviewPrimitiveLoad, Quantity};
use open_pipe_stress_units::{unit_by_symbol, Dimension};
use std::collections::HashMap;

pub use super::codes::*;
/// The `method` of every generated record's provenance.
pub const RESOLUTION_METHOD: &str = "operating_condition_set_v1";
/// The token the desktop writes for thermal primitives (§1.5 step 1); it changes
/// neither the thermal magnitude nor its sign.
pub const THERMAL_DIRECTION: &str = "global_z";

/// The generated thermal primitive's id for (case, pipe), length-prefixed so
/// that distinct pairs never share an id.
pub fn temperature_load_id(case: &str, pipe: &str) -> String {
    format!("load:condition-temperature:{}:{case}:{}:{pipe}", case.len(), pipe.len())
}

/// The generated added-weight primitive's id for (case, pipe).
pub fn added_weight_load_id(case: &str, pipe: &str) -> String {
    format!("load:condition-added-weight:{}:{case}:{}:{pipe}", case.len(), pipe.len())
}

/// JCS (RFC 8785) text of a string: JSON string escaping as ECMAScript's
/// `JSON.stringify` writes it, which is serde_json's (short escapes for
/// `\b \t \n \f \r`, `\u00xx` in lower case for other controls, nothing else).
fn jcs_string(text: &str) -> String {
    serde_json::to_string(text).expect("a string serializes")
}

/// §1.5: the provenance of a generated thermal primitive, members in JCS order.
pub fn temperature_provenance(set: &str, key: &str) -> String {
    format!(
        "{{\"condition\":{},\"condition_set\":{},\"method\":\"{RESOLUTION_METHOD}\",\"quantity\":\"temperature\"}}",
        jcs_string(key),
        jcs_string(set)
    )
}

/// §1.5: the provenance of a generated added-weight primitive.
pub fn added_weight_provenance(set: &str) -> String {
    format!(
        "{{\"condition_set\":{},\"method\":\"{RESOLUTION_METHOD}\",\"quantity\":\"added_weight\"}}",
        jcs_string(set)
    )
}

/// Why an exact temperature difference was not formed. Document-level
/// admission refuses each of these first, so the resolution meets them only if
/// that order is broken; it then refuses by name rather than guessing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DifferenceError {
    /// A unit outside the catalog's absolute temperatures.
    Unit,
    /// A non-finite value, or one outside §1.5.1's domain.
    Range,
}

/// §1.5.1: ΔT = RN(K(T) − K(T₀)) in kelvin, from each operand's canonical
/// decimal under its unit's exact affine definition; an exact zero is +0.0.
pub(crate) fn exact_temperature_difference(
    temperature: &Quantity,
    installation: &Quantity,
) -> Result<f64, DifferenceError> {
    let numerator = |quantity: &Quantity| -> Result<i128, DifferenceError> {
        let unit = unit_by_symbol(&quantity.unit, Dimension::Temperature)
            .map_err(|_| DifferenceError::Unit)?;
        let decimal = canonical_decimal(quantity.value).map_err(|_| DifferenceError::Range)?;
        kelvin_numerator(decimal, unit).ok_or(DifferenceError::Unit)
    };
    Ok(round_kelvin_ratio(numerator(temperature)? - numerator(installation)?))
}

/// One resolved case: what the solve appends to it, in §1.5's order.
#[derive(Debug, Clone)]
pub struct CaseResolution {
    /// Index of the case in `load_cases`.
    pub case_index: usize,
    pub case_id: String,
    /// Generated thermal primitives, in `pipe_segments` order.
    pub temperatures: Vec<PreviewPrimitiveLoad>,
    /// Generated added-weight primitives, in `pipe_segments` order.
    pub added_weights: Vec<PreviewPrimitiveLoad>,
    /// The resolved `equivalent_static.wind.exposed_pipe_refs`, when the case
    /// uses `wind_exposure`; possibly empty.
    pub wind_exposed_pipe_refs: Option<Vec<String>>,
}

/// The resolution of ordinary cases that use conditions, computed without
/// touching the model. Cases appear in `load_cases` order.
#[derive(Debug, Clone, Default)]
pub struct ResolutionPlan {
    pub cases: Vec<CaseResolution>,
}

impl ResolutionPlan {
    /// Appends the plan to the model it was computed from: generated primitives
    /// after the authored ones (temperature, then added weight), and the case's
    /// wind exposure. Returns the added weights it appended, as (case index,
    /// load id).
    pub(crate) fn apply(self, model: &mut PreviewModel) -> Vec<(usize, String)> {
        let mut added = Vec::new();
        for resolved in self.cases {
            let case = &mut model.load_cases[resolved.case_index];
            debug_assert_eq!(case.id, resolved.case_id);
            case.primitive_loads.extend(resolved.temperatures);
            added.extend(resolved.added_weights.iter().map(|load| (resolved.case_index, load.id.clone())));
            case.primitive_loads.extend(resolved.added_weights);
            if let Some(refs) = resolved.wind_exposed_pipe_refs {
                let wind = case
                    .equivalent_static
                    .as_mut()
                    .and_then(|generation| generation.wind.as_mut())
                    .expect("planned only with an authored equivalent_static.wind");
                wind.exposed_pipe_refs = refs;
                // The lowered case states its exposure, as its twin authors it (§1.8).
                wind.exposed_pipe_refs_authored = true;
            }
        }
        added
    }
}

fn case_diag(case: &str, suffix: &str, code: &'static str, message: String, refs: Vec<String>) -> Diagnostic {
    crate::diag(
        &format!("diagnostic:load-case:{}:condition:{suffix}", crate::stable_suffix(case)),
        code,
        "blocking",
        message,
        refs,
    )
}

fn axis_token(axis: GlobalAxis) -> &'static str {
    match axis {
        GlobalAxis::GlobalX => "global_x",
        GlobalAxis::GlobalY => "global_y",
        GlobalAxis::GlobalZ => "global_z",
    }
}

/// Ordinary condition records augment the case's authored loads. The
/// load/reference-state contract owns its thermal strain and source ledger,
/// so appending those primitives there could leave a requested action out.
fn unsupported(case: &PreviewLoadCase, reason: &str) -> Diagnostic {
    crate::diag(
        &format!("diagnostic:load-case:{}:condition-use", crate::stable_suffix(&case.id)),
        super::LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED,
        "blocking",
        format!("load case `{}` cannot use operating conditions this way: {reason}; nothing is solved", case.id),
        vec![case.id.clone()],
    )
}

/// Report source conflicts before checking individual pipe assignments.
fn check_sources(case: &PreviewLoadCase, using: &ConditionUseInput, refusals: &mut Vec<Diagnostic>) {
    let id = case.id.as_str();
    if let Some(key) = &using.pressure {
        refusals.push(case_diag(id, "pressure", LOAD_CASE_CONDITION_PRESSURE_WITHOUT_PRESSURE_CONTRACT,
            format!("load case `{id}` uses condition `{key}` for pressure on a pressure-free document, which has no pressure carrier; pressure from conditions needs a pressure contract, so nothing is solved"),
            vec![id.to_string(), key.clone()]));
    }
    if let Some(key) = &using.contents_density {
        refusals.push(case_diag(id, "contents-density", LOAD_CASE_CONDITION_CONTENTS_UNSUPPORTED,
            format!("load case `{id}` uses condition `{key}` for contents density; the resolution of contents density is not designed yet, so nothing is solved"),
            vec![id.to_string(), key.clone()]));
    }
    if using.temperature.is_some() {
        for load in case.primitive_loads.iter().filter(|load| load.category == "thermal") {
            refusals.push(case_diag(id, &format!("temperature-conflict:{}", crate::stable_suffix(&load.id)),
                LOAD_CASE_CONDITION_TEMPERATURE_CONFLICT,
                format!("load case `{id}` takes its temperature from conditions and also carries thermal primitive `{}`; a case takes temperature from one source only, so nothing is solved", load.id),
                vec![id.to_string(), load.id.clone()]));
        }
    }
    let wind_uses = using.wind_exposure == Some(true);
    if wind_uses {
        match case.equivalent_static.as_ref().and_then(|generation| generation.wind.as_ref()) {
            None => refusals.push(case_diag(id, "wind-input", LOAD_CASE_CONDITION_WIND_INPUT_MISSING,
                format!("load case `{id}` takes its wind exposure from conditions but has no equivalent_static.wind input; nothing is defaulted, so nothing is solved"),
                vec![id.to_string()])),
            Some(wind) => {
                for (member, authored) in [("exposed_pipe_refs", wind.authors_exposed_pipe_refs()), ("exposed_spans", wind.authors_exposed_spans())] {
                    if authored {
                        refusals.push(case_diag(id, &format!("wind-conflict:{member}"), LOAD_CASE_CONDITION_WIND_EXPOSURE_CONFLICT,
                            format!("load case `{id}` takes its wind exposure from conditions and also authors equivalent_static.wind.{member}; a case takes wind exposure from one source only, so nothing is solved"),
                            vec![id.to_string(), member.to_string()]));
                    }
                }
            }
        }
    }
}

/// Keep the two absolute temperatures in the exact decimal domain until
/// their difference is rounded. Report both missing operands when applicable.
fn temperature_load(
    id: &str,
    pipe: &str,
    set: &ConditionSetInput,
    key: &str,
    refusals: &mut Vec<Diagnostic>,
) -> Option<PreviewPrimitiveLoad> {
    let set_id = &set.id;
    let problem = |slug: &str, code, message, quantity: &str| case_diag(
        id, &format!("temperature:{}:{slug}", crate::stable_suffix(pipe)), code, message,
        vec![id.into(), pipe.into(), set_id.clone(), key.into(), quantity.into()],
    );
    let condition = set.conditions.iter().flatten().find(|c| c.key == key);
    let value = condition.and_then(|c| c.temperature.as_ref());
    if condition.is_none() {
        refusals.push(problem("key-missing", OPERATING_CONDITION_KEY_MISSING,
            format!("load case `{id}` uses condition `{key}` for temperature and condition set `{set_id}` of pipe `{pipe}` has no condition `{key}`; nothing is solved"), "temperature"));
    } else if value.is_none() {
        refusals.push(problem("value-missing", OPERATING_CONDITION_VALUE_MISSING,
            format!("load case `{id}` uses condition `{key}` for temperature and condition `{key}` of set `{set_id}` (pipe `{pipe}`) states no temperature; no temperature is assumed, so nothing is solved"), "temperature"));
    }
    let Some(installation) = &set.installation_temperature else {
        refusals.push(problem("installation-missing", OPERATING_CONDITION_INSTALLATION_TEMPERATURE_MISSING,
            format!("load case `{id}` uses condition `{key}` for temperature and condition set `{set_id}` of pipe `{pipe}` states no installation_temperature; no installation temperature is assumed, so nothing is solved"), "installation_temperature"));
        return None;
    };
    let difference = exact_temperature_difference(value?, installation).map_err(|error| {
        let (code, reason) = match error {
            DifferenceError::Unit => (super::OPERATING_CONDITION_QUANTITY_INVALID, "an operand is not in an absolute-temperature unit of the units catalog"),
            DifferenceError::Range => (super::OPERATING_CONDITION_TEMPERATURE_RANGE_UNSUPPORTED, "an operand is outside the exact-arithmetic range of absolute temperatures"),
        };
        refusals.push(problem("difference", code,
            format!("load case `{id}`: the temperature difference of condition `{key}` of set `{set_id}` (pipe `{pipe}`) is not formed: {reason}; nothing is solved"), "temperature"));
    }).ok()?;
    Some(PreviewPrimitiveLoad {
        id: temperature_load_id(id, pipe),
        category: "thermal".into(),
        target: LoadTargetInput::Element { pipe: pipe.into() },
        direction: THERMAL_DIRECTION.into(),
        magnitude: Quantity { value: difference, unit: "K".into() },
        dimension: "temperature_change".into(),
        provenance: Some(temperature_provenance(set_id, key)),
    })
}

impl CaseResolution {
    fn include_pipe(&mut self, pipe: &str, set: &ConditionSetInput, using: &ConditionUseInput, refusals: &mut Vec<Diagnostic>) {
        if let Some(key) = &using.temperature {
            self.temperatures.extend(temperature_load(&self.case_id, pipe, set, key, refusals));
        }
        // A set without added weight contributes no record, even when selected.
        if let (Some(true), Some(weight)) = (using.added_weight, &set.added_weight) {
            self.added_weights.push(PreviewPrimitiveLoad {
                id: added_weight_load_id(&self.case_id, pipe),
                category: "weight".into(),
                target: LoadTargetInput::Element { pipe: pipe.into() },
                direction: axis_token(weight.direction).into(),
                magnitude: weight.magnitude.clone(),
                dimension: "force_per_length".into(),
                provenance: Some(added_weight_provenance(&set.id)),
            });
        }
        if let Some(exposed) = &mut self.wind_exposed_pipe_refs {
            if set.exposure.as_ref().and_then(|e| e.wind) == Some(true) {
                exposed.push(pipe.into());
            }
        }
    }
}

/// Document checks have already validated each assigned set. Resolve in case
/// and pipe order, retaining every refusal and publishing no partial plan.
pub(crate) fn plan(model: &PreviewModel) -> Result<ResolutionPlan, Vec<Diagnostic>> {
    let sets: HashMap<_, _> = model.condition_sets.iter().map(|s| (s.id.as_str(), s)).collect();
    let mut plan = ResolutionPlan::default();
    let mut refusals = Vec::new();
    let contracted = model.pressure_contract.is_some();
    let exact = !crate::replaying() || contracted;
    for (case_index, case) in model.load_cases.iter().enumerate() {
        let Some(using) = &case.condition_use else { continue };
        if exact && case.test_condition.is_some() {
            if !crate::hydrostatic::admits_exact_use(case) {
                refusals.push(unsupported(case, "a hydrostatic test may select only contents_density"));
            }
            continue;
        }
        if contracted && (using.pressure.is_some() || using.contents_density.is_some()) {
            refusals.push(unsupported(case, "ordinary cases cannot select pressure or contents_density"));
            continue;
        }
        if exact && case.analysis_state.is_authored() && (using.temperature.is_some() || using.added_weight == Some(true)) {
            refusals.push(unsupported(case, "analysis_state defines the element thermal_state and load_sources, so condition temperature and added_weight cannot supply them"));
            continue;
        }
        check_sources(case, using, &mut refusals);
        let id = case.id.as_str();
        let mut resolved = CaseResolution {
            case_index,
            case_id: case.id.clone(),
            temperatures: Vec::new(),
            added_weights: Vec::new(),
            wind_exposed_pipe_refs: (using.wind_exposure == Some(true)).then(Vec::new),
        };
        for pipe in &model.pipe_segments {
            let pipe_id = pipe.id.as_str();
            let Some(set_id) = pipe.condition_set_ref.as_deref() else {
                for (quantity, selected) in [
                    ("temperature", using.temperature.is_some()),
                    ("added_weight", using.added_weight == Some(true)),
                    ("wind_exposure", using.wind_exposure == Some(true)),
                ] {
                    if selected {
                        refusals.push(case_diag(id, &format!("{}:{}:set-missing", quantity.replace('_', "-"), crate::stable_suffix(pipe_id)),
                            OPERATING_CONDITION_SET_MISSING,
                            format!("load case `{id}` uses {quantity} from conditions and pipe `{pipe_id}` carries no condition set; no pipe is skipped and no value is assumed, so nothing is solved"),
                            vec![id.into(), pipe_id.into(), quantity.into()]));
                    }
                }
                continue;
            };
            let Some(set) = sets.get(set_id) else {
                refusals.push(case_diag(id, &format!("set-unresolved:{}", crate::stable_suffix(pipe_id)), super::OPERATING_CONDITION_SET_UNRESOLVED,
                    format!("load case `{id}` uses conditions and condition_set_ref `{set_id}` of pipe `{pipe_id}` names no condition set; nothing is solved"),
                    vec![id.into(), pipe_id.into(), set_id.into()]));
                continue;
            };
            resolved.include_pipe(pipe_id, set, using, &mut refusals);
        }
        plan.cases.push(resolved);
    }
    if refusals.is_empty() { Ok(plan) } else { Err(refusals) }
}

#[cfg(test)]
#[path = "resolution_tests.rs"]
mod tests;

//! Document checks on the operating-condition records, before resolution for a case.
use crate::records::case_state::canonical_decimal::{canonical_decimal, kelvin_numerator, CanonicalError};
use crate::records::document_members::{Finding, MemberFindings};
use super::Quantity;
use open_pipe_stress_units::{convert, unit_by_symbol, Dimension, UnitId};
use serde::Deserialize;
use std::collections::HashSet;

/// Two conditions in one set share a key.
pub const OPERATING_CONDITION_KEY_DUPLICATE: &str = "OPERATING_CONDITION_KEY_DUPLICATE";
/// A condition-set value is non-finite, in a unit of the wrong dimension or outside the
/// catalog, an absolute temperature below zero kelvin, or a negative contents density.
pub const OPERATING_CONDITION_QUANTITY_INVALID: &str = "OPERATING_CONDITION_QUANTITY_INVALID";
/// An absolute temperature of a set outside the exact-arithmetic range of §1.5.1.
pub const OPERATING_CONDITION_TEMPERATURE_RANGE_UNSUPPORTED: &str = "OPERATING_CONDITION_TEMPERATURE_RANGE_UNSUPPORTED";
/// A set's provenance is blank.
pub const OPERATING_CONDITION_PROVENANCE_MISSING: &str = "OPERATING_CONDITION_PROVENANCE_MISSING";
/// A pipe's `condition_set_ref` names no set.
pub const OPERATING_CONDITION_SET_UNRESOLVED: &str = "OPERATING_CONDITION_SET_UNRESOLVED";
/// An empty `condition_use`, or `false` in a `true`-only member.
pub const LOAD_CASE_CONDITION_USE_EMPTY: &str = "LOAD_CASE_CONDITION_USE_EMPTY";
/// Interim refusal of S1, removed from the solve by S2 (the PF resolution). The
/// applier still refuses authoring a `condition_use` with it until S3a.
pub const LOAD_CASE_CONDITION_USE_UNSUPPORTED: &str = "LOAD_CASE_CONDITION_USE_UNSUPPORTED";
/// A `condition_use` on a document with `pressure_contract` other than a
/// hydrostatic test case's contents selection.
pub const LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED: &str = "LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED";

/// The entity name of a condition set in `EMPTY_ID` and `DUPLICATE_ID`.
pub const CONDITION_SET_ENTITY: &str = "condition-set";

/// One operating-condition set (closed). An authored `null` is refused for every
/// optional member: absence means none.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionSetInput {
    pub id: String,
    #[serde(default, deserialize_with = "crate::records::deserialize_present_value")]
    pub label: Option<String>,
    #[serde(default, deserialize_with = "crate::records::deserialize_present_value")]
    pub conditions: Option<Vec<OperatingConditionInput>>,
    #[serde(default, deserialize_with = "crate::records::model_fields::closed_present_quantity")]
    pub installation_temperature: Option<Quantity>,
    #[serde(default, deserialize_with = "crate::records::deserialize_present_object")]
    pub design: Option<ConditionValuesInput>,
    #[serde(default, deserialize_with = "crate::records::deserialize_present_object")]
    pub peak: Option<ConditionValuesInput>,
    #[serde(default, deserialize_with = "crate::records::deserialize_present_object")]
    pub added_weight: Option<AddedWeightInput>,
    #[serde(default, deserialize_with = "crate::records::deserialize_present_object")]
    pub exposure: Option<ConditionExposureInput>,
    pub provenance: String,
    #[serde(default)]
    pub tags: serde::de::IgnoredAny,
    #[serde(default)]
    pub notes: serde::de::IgnoredAny,
}

/// One keyed condition of a set (closed).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperatingConditionInput {
    pub key: String,
    #[serde(default, deserialize_with = "crate::records::deserialize_present_value")]
    pub label: Option<String>,
    #[serde(default, deserialize_with = "crate::records::model_fields::closed_present_quantity")]
    pub temperature: Option<Quantity>,
    #[serde(default, deserialize_with = "crate::records::model_fields::closed_present_quantity")]
    pub pressure: Option<Quantity>,
    #[serde(default, deserialize_with = "crate::records::model_fields::closed_present_quantity")]
    pub contents_density: Option<Quantity>,
}

/// Design or peak values (closed); read by no solve in 0.9.0.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionValuesInput {
    #[serde(default, deserialize_with = "crate::records::model_fields::closed_present_quantity")]
    pub temperature: Option<Quantity>,
    #[serde(default, deserialize_with = "crate::records::model_fields::closed_present_quantity")]
    pub pressure: Option<Quantity>,
}

/// A set's uniform added weight (closed): what a user types into a weight primitive.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddedWeightInput {
    #[serde(deserialize_with = "crate::records::model_fields::closed_quantity")]
    pub magnitude: Quantity,
    pub direction: GlobalAxis,
}

/// The entered direction of an added weight; the model has no vertical axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlobalAxis {
    GlobalX,
    GlobalY,
    GlobalZ,
}

/// Exposure marks (closed); absent means not marked.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionExposureInput {
    #[serde(default, deserialize_with = "crate::records::deserialize_present_value")]
    pub wind: Option<bool>,
    #[serde(default, deserialize_with = "crate::records::deserialize_present_value")]
    pub snow_ice: Option<bool>,
    #[serde(default, deserialize_with = "crate::records::deserialize_present_value")]
    pub wave: Option<bool>,
}

/// A load case's use of its pipes' sets (closed): condition keys, and the
/// set-level uses, which admit only `true`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionUseInput {
    #[serde(default, deserialize_with = "crate::records::deserialize_present_value")]
    pub temperature: Option<String>,
    #[serde(default, deserialize_with = "crate::records::deserialize_present_value")]
    pub pressure: Option<String>,
    #[serde(default, deserialize_with = "crate::records::deserialize_present_value")]
    pub contents_density: Option<String>,
    #[serde(default, deserialize_with = "crate::records::deserialize_present_value")]
    pub added_weight: Option<bool>,
    #[serde(default, deserialize_with = "crate::records::deserialize_present_value")]
    pub wind_exposure: Option<bool>,
}

/// The earlier hydrostatic test declaration, including its explicit restraint choice.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestConditionInput {
    pub kind: TestConditionKind,
    pub held_supports: HeldSupports,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestConditionKind {
    Hydrostatic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeldSupports {
    SpringsAndConstantEffort,
    None,
}

#[derive(Clone, Copy)]
enum ValueKind {
    AbsoluteTemperature,
    Pressure,
    ContentsDensity,
    ForcePerLength,
}

impl ValueKind {
    fn dimension(self) -> Dimension {
        match self {
            ValueKind::AbsoluteTemperature => Dimension::Temperature,
            ValueKind::Pressure => Dimension::Pressure,
            ValueKind::ContentsDensity => Dimension::Density,
            ValueKind::ForcePerLength => Dimension::ForcePerLength,
        }
    }

    fn what(self) -> &'static str {
        match self {
            ValueKind::AbsoluteTemperature => "an absolute temperature",
            ValueKind::Pressure => "a pressure",
            ValueKind::ContentsDensity => "a contents density",
            ValueKind::ForcePerLength => "a force per length",
        }
    }
}

// Why: The sign near absolute zero must come from exact decimal conversion.
fn below_zero_kelvin(value: f64, unit: UnitId) -> Result<bool, CanonicalError> {
    match canonical_decimal(value) {
        Ok(decimal) => Ok(kelvin_numerator(decimal, unit).is_some_and(|numerator| numerator < 0)),
        Err(CanonicalError::RangeUnsupported) => {
            let kelvin = convert(value, unit, UnitId::Kelvin).map_err(|_| CanonicalError::RangeUnsupported)?;
            outside_exact_range(kelvin)
        }
        Err(error) => Err(error),
    }
}

// Why: A rounded zero alone cannot establish the physical sign of an out-of-range input.
fn outside_exact_range(kelvin: f64) -> Result<bool, CanonicalError> {
    if kelvin < 0.0 {
        Ok(true)
    } else {
        Err(CanonicalError::RangeUnsupported)
    }
}

// Why: A physically invalid temperature takes precedence over a conversion range error.
fn quantity(quantity: &Quantity, kind: ValueKind, path: &str, refs: &[String], found: &mut MemberFindings) {
    let invalid = |reason: String| Finding::new(OPERATING_CONDITION_QUANTITY_INVALID, path, format!("{path} is not {}: {reason}.", kind.what()), refs.to_vec());
    let Ok(unit) = unit_by_symbol(&quantity.unit, kind.dimension()) else {
        found.push(invalid(format!("its unit `{}` is not a {} unit of the units catalog", quantity.unit, kind.dimension().as_str())));
        return;
    };
    if !quantity.value.is_finite() {
        found.push(invalid(format!("its value {} is not finite", quantity.value)));
        return;
    }
    match kind {
        ValueKind::AbsoluteTemperature => match below_zero_kelvin(quantity.value, unit) {
            Ok(true) => found.push(invalid(format!("{} {} is below zero kelvin", quantity.value, quantity.unit))),
            Ok(false) => {}
            Err(_) => found.push(Finding::new(
                OPERATING_CONDITION_TEMPERATURE_RANGE_UNSUPPORTED,
                path,
                format!("{path} is outside the exact-arithmetic range of absolute temperatures (|value| <= 1e6 in its authored unit, canonical decimal exponent >= -24)."),
                refs.to_vec(),
            )),
        },
        ValueKind::ContentsDensity if quantity.value < 0.0 => {
            found.push(invalid(format!("{} {} is negative", quantity.value, quantity.unit)));
        }
        _ => {}
    }
}

fn values(values: &ConditionValuesInput, path: &str, refs: &[String], found: &mut MemberFindings) {
    if let Some(temperature) = &values.temperature {
        quantity(temperature, ValueKind::AbsoluteTemperature, &format!("{path}.temperature"), refs, found);
    }
    if let Some(pressure) = &values.pressure {
        quantity(pressure, ValueKind::Pressure, &format!("{path}.pressure"), refs, found);
    }
}

/// §1.3's document-level rules over the sets, the pipes' references and the
/// cases' uses, in document order. `pipes` and `cases` are `(id, member)` in
/// collection order.
pub fn findings(
    sets: &[ConditionSetInput],
    pipes: &[(&str, Option<&str>)],
    cases: &[(&str, Option<&ConditionUseInput>)],
    found: &mut MemberFindings,
) {
    let mut seen = HashSet::new();
    let mut reported = HashSet::new();
    for (index, set) in sets.iter().enumerate() {
        let at = format!("condition_sets[{index}]");
        let refs = vec![set.id.clone()];
        if set.id.trim().is_empty() {
            found.push(Finding::empty_id(CONDITION_SET_ENTITY, &format!("{at}.id")));
        } else if !seen.insert(set.id.as_str()) && reported.insert(set.id.as_str()) {
            found.push(Finding::duplicate_id(CONDITION_SET_ENTITY, &set.id, &format!("{at}.id")));
        }
        if set.provenance.trim().is_empty() {
            let path = format!("{at}.provenance");
            found.push(Finding::new(OPERATING_CONDITION_PROVENANCE_MISSING, &path,
                format!("{path} is blank; a condition set states the source of its values."), refs.clone()));
        }
        let mut keys = HashSet::new();
        for (k, condition) in set.conditions.iter().flatten().enumerate() {
            let path = format!("{at}.conditions[{k}]");
            if !keys.insert(condition.key.as_str()) {
                found.push(Finding::new(OPERATING_CONDITION_KEY_DUPLICATE, &format!("{path}.key"),
                    format!("{path}.key `{}` repeats a key of condition set `{}`; keys are unique within a set.", condition.key, set.id),
                    vec![set.id.clone(), condition.key.clone()]));
            }
            if let Some(temperature) = &condition.temperature {
                quantity(temperature, ValueKind::AbsoluteTemperature, &format!("{path}.temperature"), &refs, found);
            }
            if let Some(pressure) = &condition.pressure {
                quantity(pressure, ValueKind::Pressure, &format!("{path}.pressure"), &refs, found);
            }
            if let Some(density) = &condition.contents_density {
                quantity(density, ValueKind::ContentsDensity, &format!("{path}.contents_density"), &refs, found);
            }
        }
        if let Some(temperature) = &set.installation_temperature {
            quantity(temperature, ValueKind::AbsoluteTemperature, &format!("{at}.installation_temperature"), &refs, found);
        }
        if let Some(design) = &set.design {
            values(design, &format!("{at}.design"), &refs, found);
        }
        if let Some(peak) = &set.peak {
            values(peak, &format!("{at}.peak"), &refs, found);
        }
        if let Some(weight) = &set.added_weight {
            quantity(&weight.magnitude, ValueKind::ForcePerLength, &format!("{at}.added_weight.magnitude"), &refs, found);
        }
    }
    let set_ids: HashSet<&str> = sets.iter().map(|set| set.id.as_str()).collect();
    for (index, (pipe, reference)) in pipes.iter().enumerate() {
        let Some(reference) = reference else { continue };
        if !set_ids.contains(reference) {
            let path = format!("pipe_segments[{index}].condition_set_ref");
            found.push(Finding::new(OPERATING_CONDITION_SET_UNRESOLVED, &path,
                format!("{path} `{reference}` of pipe `{pipe}` names no condition set."),
                vec![pipe.to_string(), reference.to_string()]));
        }
    }
    for (index, (case, using)) in cases.iter().enumerate() {
        let Some(using) = using else { continue };
        let path = format!("load_cases[{index}].condition_use");
        let refs = vec![case.to_string()];
        let members = [
            using.temperature.is_some(),
            using.pressure.is_some(),
            using.contents_density.is_some(),
            using.added_weight.is_some(),
            using.wind_exposure.is_some(),
        ];
        if !members.contains(&true) {
            found.push(Finding::new(LOAD_CASE_CONDITION_USE_EMPTY, &path,
                format!("{path} of load case `{case}` is empty; it names at least one use, and absence means none."), refs.clone()));
        }
        for (member, value) in [("added_weight", using.added_weight), ("wind_exposure", using.wind_exposure)] {
            if value == Some(false) {
                let at = format!("{path}.{member}");
                found.push(Finding::new(LOAD_CASE_CONDITION_USE_EMPTY, &at,
                    format!("{at} of load case `{case}` is false; it admits only true, and absence means not used."), refs.clone()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(value: f64, unit: &str) -> Quantity {
        Quantity { value, unit: unit.into() }
    }

    fn codes(set: ConditionSetInput) -> Vec<&'static str> {
        let mut found = MemberFindings::default();
        findings(&[set], &[], &[], &mut found);
        found.into_vec().into_iter().map(|finding| finding.code).collect()
    }

    fn set_with(temperature: Quantity) -> ConditionSetInput {
        let mut set: ConditionSetInput = serde_json::from_value(serde_json::json!({
            "id": "cs", "provenance": "user",
            "conditions": [{"key": "OPE", "temperature": {"value": 0.0, "unit": "K"}}],
        }))
        .unwrap();
        // Why: Nonfinite input is reachable only by direct construction.
        set.conditions.as_mut().unwrap()[0].temperature = Some(temperature);
        set
    }

    #[test]
    fn the_sign_of_a_rounded_zero_cannot_turn_a_range_refusal_into_a_physical_one() {
        let tiny = f64::from_bits(1);
        assert_eq!(outside_exact_range(-tiny), Ok(true));
        for kelvin in [0.0, -0.0, tiny] {
            assert_eq!(outside_exact_range(kelvin), Err(CanonicalError::RangeUnsupported));
        }
        assert_eq!(below_zero_kelvin(tiny, UnitId::Meter), Err(CanonicalError::RangeUnsupported));
        for (start, unit) in [(0.0_f64, UnitId::Kelvin), (-273.15, UnitId::DegreeCelsius),
                              (-459.67, UnitId::DegreeFahrenheit), (-0.0, UnitId::DegreeRankine)] {
            assert_eq!(below_zero_kelvin(start, unit), Ok(false));
            assert_eq!(below_zero_kelvin(start.next_down(), unit), Ok(true));
        }
    }

    #[test]
    fn temperatures_take_normalization_first_then_the_exact_range() {
        assert_eq!(below_zero_kelvin(f64::NAN, UnitId::Kelvin), Err(CanonicalError::NonFinite));
        assert!(codes(set_with(q(350.1, "degC"))).is_empty());
        assert!(codes(set_with(q(1.0e6, "K"))).is_empty());
        assert!(codes(set_with(q(1e-24, "K"))).is_empty());
        assert_eq!(codes(set_with(q(1.5e-24, "K"))), [OPERATING_CONDITION_TEMPERATURE_RANGE_UNSUPPORTED]);
        assert_eq!(codes(set_with(q(1.000001e6, "K"))), [OPERATING_CONDITION_TEMPERATURE_RANGE_UNSUPPORTED]);
        assert_eq!(codes(set_with(q(1e-310, "K"))), [OPERATING_CONDITION_TEMPERATURE_RANGE_UNSUPPORTED]);
        // Why: Temperatures below absolute zero remain invalid outside the conversion range.
        assert_eq!(codes(set_with(q(-273.16, "degC"))), [OPERATING_CONDITION_QUANTITY_INVALID]);
        assert_eq!(codes(set_with(q(-2.0e6, "degC"))), [OPERATING_CONDITION_QUANTITY_INVALID]);
        assert_eq!(codes(set_with(q(-1.5e-24, "K"))), [OPERATING_CONDITION_QUANTITY_INVALID]);
        assert!(codes(set_with(q(-273.15, "degC"))).is_empty(), "exactly zero kelvin");
        assert!(codes(set_with(q(-459.67, "degF"))).is_empty(), "exactly zero kelvin");
        assert_eq!(codes(set_with(q(20.0, "K/s"))), [OPERATING_CONDITION_QUANTITY_INVALID]);
        assert_eq!(codes(set_with(q(20.0, "MPa"))), [OPERATING_CONDITION_QUANTITY_INVALID]);
        assert_eq!(codes(set_with(q(f64::NAN, "K"))), [OPERATING_CONDITION_QUANTITY_INVALID]);
    }
}

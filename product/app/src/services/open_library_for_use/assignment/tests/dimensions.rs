use super::*;
use swbpipe_results::reader::{Builder, Frame, Held, Identity};
use swbpipe_rules::expression_evaluator::NoRatio;
use swbpipe_rules::rule_check_runner::{Outcome, Ratio, Reason, Standing};

const READINGS: &str = r#"{"version":"trial","records":{
    "Birch":{"kind":"material","values":{"datum_temperature":{"value":20,"unit":"degC","source":"Invented datum"}}},
    "Larch":{"kind":"material","values":{"datum_temperature":{"value":68,"unit":"degF","source":"Invented datum"}}},
    "Reed":{"kind":"material","values":{"datum_temperature":{"value":20,"unit":"C","source":"Invented legacy"}}},
    "Pine":{"kind":"material","values":{"datum_temperature":{"value":527.67,"unit":"degR","source":"Invented datum"}}},
    "Elm":{"kind":"component","family":"bend","values":{"installation_temperature":{"value":68,"unit":"degF","source":"Invented installation"}}},
    "Ash":{"kind":"component","family":"expansion_joint","values":{"installed_reference_temperature":{"value":293.15,"unit":"K","source":"Invented joint"}}}
}}"#;

const FIELDS: [(&str, &str, &str); 6] = [
    ("Birch", "datum_temperature", "degC"),
    ("Larch", "datum_temperature", "degF"),
    ("Reed", "datum_temperature", "C"),
    ("Pine", "datum_temperature", "degR"),
    ("Elm", "installation_temperature", "degF"),
    ("Ash", "installed_reference_temperature", "K"),
];

fn comparison(dimension: &str, unit: &str, double: bool) -> Pack {
    let mut doc = document(dimension, unit);
    let rule = &mut doc["check_definitions"][0];
    rule["value_slot_refs"] = json!([{"ref_type":"value_slot","ref_id":"maximum"}]);
    rule["acceptability_relation"] = json!("less_than_or_equal");
    let mut expression = json!({"node":"variable_ref","variable_id":"held"});
    if double {
        expression = json!({"node":"binary","operator":"multiply","right":expression,
            "left":{"node":"literal","quantity":{"value":2,"dimension":"dimensionless","unit_ref":"1"}}});
    }
    let refs = rule["required_input_refs"].clone();
    doc["formula_declarations"] = json!([{"formula_id":"sum","input_refs":refs,
        "declaration_payload":{"expression_ast":expression}}]);
    doc["required_load_cases"] = json!([{"required_load_case_id":"base","basis_ref":{"ref_type":"load_case","ref_id":"tip-load"}}]);
    doc["load_case_mappings"] = json!([{"category_ref":{"ref_type":"stress_category","ref_id":"group"},
        "required_load_case_refs":[{"ref_type":"required_load_case","ref_id":"base"}]}]);
    doc["value_slots"] = json!([{"slot_id":"maximum","quantity_intent":{"dimension":dimension,"unit_ref":unit},
        "supplied_value":{"value":30,"unit_ref":unit}}]);
    Pack::draft(&doc).unwrap()
}

// Why: The rule reads only the selected field, so its load case needs no solver rows.
fn evaluate(pack: &Pack, selected: Selected<'_>) -> Result<Outcome, Vec<Reason>> {
    let model = crate::Model::open(include_str!(
        "../../../../../tests/fixtures/supplied-model.json"
    ))
    .unwrap();
    let id = Identity {
        solve: "trial".into(),
        state: model.state_id(),
        revision: 1,
    };
    let data = Builder::with_context(0, usize::MAX, r#"{"diagnostics":[]}"#.into())
        .unwrap()
        .finish()
        .unwrap();
    let held = Held::new(
        id,
        Frame::open(data).unwrap(),
        crate::Capabilities::installed().unwrap().kinds,
    )
    .unwrap();
    let run = pack.evaluate(&model, &held, &[selected.value()]).unwrap();
    assert_eq!(run.evaluation.evaluations.len(), 1);
    run.evaluation
        .evaluations
        .into_iter()
        .next()
        .unwrap()
        .result
}

#[test]
fn equal_readings_compare_affinely_without_a_ratio_or_scaling() {
    let trial = Trial::new();
    let mut state = State::default();
    let id = trial.open(&mut state, READINGS);
    let copies = state.get::<Libraries>();
    assert!(copies[&id].library.unreadable().is_empty());
    let absolute = comparison("temperature", "degC", false);
    let doubled = comparison("temperature", "degC", true);
    for (name, field, unit) in FIELDS {
        let pick = choice(&id, name, field);
        let selected = resolve(copies, &absolute, &pick).unwrap();
        assert_eq!(selected.value().unit, unit);
        let outcome = evaluate(&absolute, selected).unwrap();
        assert_eq!(outcome.standing, Standing::Within);
        assert_eq!(outcome.ratio, Ratio::Missing(NoRatio::TemperatureReading));
        // Why: The readings agree because (68 - 32) * 5 / 9 = 293.15 - 273.15 = 20 degrees Celsius.
        assert_eq!(
            outcome
                .value_in_limit_unit
                .unwrap_or(outcome.value.unwrap().value),
            20.
        );
        let reasons = evaluate(&doubled, resolve(copies, &doubled, &pick).unwrap()).unwrap_err();
        assert!(
            reasons
                .iter()
                .any(|r| r.code == "UnsupportedExpressionForm")
        );
    }
}

#[test]
fn a_temperature_field_cannot_supply_an_interval() {
    let trial = Trial::new();
    let mut state = State::default();
    let id = trial.open(&mut state, READINGS);
    let copies = state.get::<Libraries>();
    let interval = comparison("temperature_interval", "degC", false);
    let resolved = FIELDS.map(|(name, field, _)| {
        let pick = choice(&id, name, field);
        resolve(copies, &interval, &pick).map(|s| evaluate(&interval, s))
    });
    assert_eq!(resolved, FIELDS.map(|_| Err(Refusal::Unit)));
}

#[test]
fn legacy_celsius_cannot_become_a_custom_force() {
    let trial = Trial::new();
    let mut state = State::default();
    let id = trial.open(&mut state, READINGS);
    let copies = state.get::<Libraries>();
    let pick = choice(&id, "Reed", "datum_temperature");
    let force = comparison("force", "C", false);
    assert_eq!(
        resolve(copies, &force, &pick).map(|s| evaluate(&force, s)),
        Err(Refusal::Unit)
    );
    for dimension in [
        "force",
        "stress",
        "length",
        "mass",
        "moment",
        "dimensionless",
    ] {
        assert_eq!(
            resolve(copies, &pack(dimension, ""), &pick).err(),
            Some(Refusal::Unit)
        );
    }
}

#[test]
fn compatible_linear_dimensions_keep_the_rate_source_and_axis_on_revalidation() {
    let trial = Trial::new();
    let mut state = State::default();
    let id = trial.open(&mut state, MIXED);
    let copies = state.get::<Libraries>();
    let pick = choice(&id, "Plover", "spring_stiffness");
    let rules = comparison("force_per_length", "N/m", false);
    let bound = resolve(copies, &rules, &pick).unwrap().associate();
    let selected = bound.revalidate(copies, &rules, &pick).unwrap();
    assert_eq!(selected.field(), "spring_stiffness");
    assert_eq!(selected.quantity().source, " Δ\0note ");
    assert_eq!(selected.quantity().dof.as_deref(), Some("UY"));
    let outcome = evaluate(&rules, selected).unwrap();
    assert_eq!(outcome.standing, Standing::Exceeding);
    assert_eq!(outcome.ratio, Ratio::Formed(7100. / 30.));
}

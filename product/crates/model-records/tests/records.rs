//! Test the record readers at the boundary where wire data becomes typed input.
use open_pipe_stress_canonical_json::records::case_state::input::{
    ElementStateInput, FitReferenceInput,
};
use open_pipe_stress_canonical_json::records::document_members::{self as dm, DirectionInput};
use open_pipe_stress_canonical_json::records::model_fields as fields;
use open_pipe_stress_canonical_json::records::model_settings::{self, ShearModelSetting};
use open_pipe_stress_canonical_json::records::*;
use serde_json::{json, Value};

fn document() -> Value {
    serde_json::from_str(include_str!(
        "../../../../fixtures/product_preview/invented_demo_model.json"
    ))
    .unwrap()
}

fn model(data: Value) -> PreviewModel {
    serde_json::from_value(data).unwrap()
}

#[test]
fn absence_null_and_value_are_distinct() {
    let absent = Authored::<String>::default();
    assert!(!absent.is_authored());
    assert!(!absent.is_null());
    assert!(absent.value().is_none());
    let null: Authored<String> = serde_json::from_str("null").unwrap();
    assert!(null.is_authored() && null.is_null());
    assert!(null.value().is_none());
    let present: Authored<String> = serde_json::from_str("\"reference\"").unwrap();
    assert!(present.is_authored() && !present.is_null());
    assert_eq!(present.value().unwrap(), "reference");
    assert!(serde_json::from_str::<Authored<String>>("1").is_err());
}

#[test]
fn state_quantities_reject_unexpected_keys() {
    let input = json!({"kind":"fit_strain","strain":{"value":-0.02,"unit":"1"}});
    let FitReferenceInput::FitStrain { strain } = serde_json::from_value(input.clone()).unwrap()
    else {
        panic!()
    };
    assert_eq!((strain.value, strain.unit.as_str()), (-0.02, "1"));
    let mut bad = input;
    bad["strain"]["other"] = json!(true);
    assert!(serde_json::from_value::<FitReferenceInput>(bad).is_err());
    let mut elt = json!({"pipe_ref":"AB","operating_temperature":{"value":20,"unit":"degC"},
        "material_selection":{"kind":"explicit_base_properties","material_ref":"P","applicability_reference":"trial"},
        "thermal_state":{"kind":"unchanged_reference","provenance":"entered"}});
    let item: ElementStateInput = serde_json::from_value(elt.clone()).unwrap();
    let t = item.operating_temperature.unwrap();
    assert_eq!((t.value, t.unit.as_str()), (20.0, "degC"));
    elt["operating_temperature"]["units"] = json!("degF");
    assert!(serde_json::from_value::<ElementStateInput>(elt).is_err());
}

#[test]
fn material_law_and_metadata_belong_to_the_material() {
    let mut doc = document();
    let m = &mut doc["materials"][0];
    for name in ["notes", "label", "tags", "provenance_record"] {
        m[name] = json!("example");
    }
    m["expansion_laws"] = json!([{"definition":"engineering_secant","id":"E1","provenance":"trial",
        "datum_temperature":{"value":65,"unit":"degF"},"data":{"kind":"constant","coefficient":{"value":0.0001,"unit":"1/K"}}}]);
    let read = model(doc.clone());
    let law = &read.material_expansion_laws[0].value().unwrap()[0];
    assert_eq!((law.id(), law.provenance()), ("E1", "trial"));
    doc["materials"][0]["lable"] = json!("typo");
    let err = serde_json::from_value::<PreviewModel>(doc.clone()).unwrap_err();
    assert!(err.to_string().contains("unknown field `lable`"));
    doc["materials"] = json!([{}]);
    assert!(serde_json::from_value::<PreviewModel>(doc).is_err());
}

#[test]
fn pressure_and_replay_shear_choices_cannot_be_mixed() {
    let mut doc = document();
    doc.as_object_mut().unwrap().remove("pressure_contract");
    doc["shear_model"] = Value::Null;
    let refusal = |v| {
        serde_json::from_value::<PreviewModel>(v)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(refusal(doc.clone()),"SHEAR_MODEL_WITHOUT_PRESSURE_CONTRACT: shear_model is accepted only inside pressure_contract");
    doc["pressure_contract"] = json!({});
    assert_eq!(
        refusal(doc.clone()),
        "unknown field `shear_model`: shear_model is accepted only inside pressure_contract"
    );
    doc.as_object_mut().unwrap().remove("shear_model");
    doc.as_object_mut().unwrap().remove("pressure_contract");
    for (name, setting) in [
        (json!("euler_bernoulli"), ShearModelSetting::EulerBernoulli),
        (
            json!("timoshenko_annulus_energy_v1"),
            ShearModelSetting::TimoshenkoAnnulusEnergyV1,
        ),
        (Value::Null, ShearModelSetting::Unknown),
        (json!("typo"), ShearModelSetting::Unknown),
    ] {
        doc["model_settings"] = json!({"shear_model":name});
        let read = model(doc.clone());
        assert_eq!(
            read.model_settings.as_ref().unwrap().shear_model,
            Some(setting)
        );
        if setting == ShearModelSetting::Unknown {
            let err = model_settings::shear_model_refusal(setting, false).unwrap();
            assert_eq!(err.code, model_settings::MODEL_SETTING_SHEAR_MODEL_UNKNOWN);
            assert!(err.message.contains("timoshenko_annulus_energy_v1"));
        } else {
            assert_eq!(read.shear_model(), setting);
            assert!(model_settings::shear_model_refusal(setting, false).is_none());
            let err = model_settings::shear_model_refusal(setting, true).unwrap();
            assert_eq!(
                err.code,
                model_settings::MODEL_SETTING_SHEAR_MODEL_WITH_PRESSURE_CONTRACT
            );
            assert!(err.message.contains("pressure_contract.shear_model"));
        }
    }
}

#[test]
fn wind_lists_preserve_authorship_including_explicitly_empty_lists() {
    let mut none: WindGenerationInput = serde_json::from_value(json!({})).unwrap();
    assert!(!none.authors_exposed_pipe_refs() && !none.authors_exposed_spans());
    let explicit: WindGenerationInput =
        serde_json::from_value(json!({"exposed_pipe_refs":[],"exposed_spans":[]})).unwrap();
    assert!(explicit.authors_exposed_pipe_refs() && explicit.authors_exposed_spans());
    none.exposed_pipe_refs.push("AB".into());
    none.exposed_spans
        .push(serde_json::from_value(json!({"pipe_ref":"BC"})).unwrap());
    assert!(none.authors_exposed_pipe_refs() && none.authors_exposed_spans());
    for key in ["exposed_pipe_refs", "exposed_spans"] {
        assert!(serde_json::from_value::<WindGenerationInput>(json!({key: null})).is_err());
    }
}

#[test]
fn terms_keep_the_referenced_kind_and_factor() {
    let a = PreviewCombinationTerm::of_load_case("A", -1.25);
    assert!(a.authored_load_case() && a.combination.is_none());
    assert_eq!((a.load_case.as_str(), a.factor), ("A", -1.25));
    let b: PreviewCombinationTerm =
        serde_json::from_value(json!({"combination":"A","factor":1e80})).unwrap();
    assert!(!b.authored_load_case());
    assert_eq!(b.combination.as_deref(), Some("A"));
    assert_eq!(b.factor, 1e80);
    assert!(serde_json::from_value::<PreviewCombinationTerm>(json!({"combination":"A"})).is_err());
}

#[test]
fn closed_components_preserve_units_and_reject_partial_or_unknown_members() {
    let q = json!({"value":33.125,"unit":"in"});
    let mut bad = q.clone();
    bad["other"] = json!(0);
    assert!(fields::closed_quantity(bad.clone()).is_err());
    assert!(fields::closed_optional_quantity(bad.clone()).is_err());
    assert!(fields::closed_present_quantity(Value::Null).is_err());
    let map = fields::closed_quantity_map(json!({"b":q})).unwrap();
    assert_eq!(map["b"].unit, "in");
    assert_eq!(map["b"].value, 33.125);
    assert!(fields::closed_quantity_map(json!({"b":bad})).is_err());
    assert!(fields::closed_vec3(json!({"x":0,"y":1})).is_err());
    assert!(fields::closed_optional_vec3(json!({"x":0,"y":1})).is_err());
    assert!(fields::closed_optional_vector_quantity(json!({"x":0,"y":1,"z":2})).is_err());
    let v = fields::closed_optional_vector_quantity(json!({"x":2,"y":3,"z":-4,"unit":"mm"}))
        .unwrap()
        .unwrap();
    assert_eq!((v.x, v.y, v.z, v.unit.as_str()), (2., 3., -4., "mm"));
    assert!(fields::closed_connector(Value::Null).unwrap().is_none());
    let connector = json!({"version":"1.0.0"});
    assert_eq!(
        fields::closed_connector(connector.clone()).unwrap(),
        Some(connector)
    );
    assert!(fields::closed_connector(json!({"unexpected":true}))
        .unwrap_err()
        .to_string()
        .contains("unexpected"));
    assert!(fields::closed_connector(&mut serde_json::Deserializer::from_str("{")).is_err());
}

fn findings(source: &Value) -> Vec<dm::Finding> {
    dm::json_findings(source.as_object().unwrap())
        .into_iter()
        .map(|v| match v {
            dm::JsonFinding::Rule(rule) => rule,
            other => panic!("unexpected shape error {other:?}"),
        })
        .collect()
}

fn expected_finding(source: &Value, code: &str, path: &str) -> dm::Finding {
    let observed = findings(source);
    assert_eq!(observed.len(), 1, "{observed:?}");
    let rule = observed.into_iter().next().unwrap();
    assert_eq!((rule.code, rule.path.as_str()), (code, path));
    assert!(rule.message.contains(path));
    assert!(!rule.refs.is_empty());
    rule
}

fn directed(family: &str, restraint: &str) -> Value {
    json!({"id":"S","node":"n","family":family,"restraints":[restraint],"direction":{"x":0.25,"y":0.5,"z":-1}})
}

#[test]
fn direction_checks_agree_for_wire_and_typed_inputs() {
    let mut doc = document();
    doc["supports"] = json!([directed("spring", "UX")]);
    let mut valid = model(doc.clone());
    assert!(dm::model_findings(&valid).is_empty());
    let active = valid.supports.first_mut().unwrap();
    assert_eq!(
        active.direction,
        Some(DirectionInput::Vector([0.25, 0.5, -1.]))
    );
    assert_eq!(dm::support_view(active).stiffness, None);
    for family in ["spring", "line_stop", "snubber"] {
        for token in ["UX", "Ux", "uy", "UZ"] {
            let s = directed(family, token);
            assert!(
                findings(&json!({"supports":[s]})).is_empty(),
                "{family} {token}"
            );
        }
    }
    let trials = [
        (
            json!({"direction":null}),
            dm::SUPPORT_DIRECTION_INVALID,
            "three finite numbers",
        ),
        (
            json!({"direction":{"x":0.0,"y":-0.0,"z":0.0}}),
            dm::SUPPORT_DIRECTION_ZERO,
            "non-zero vector",
        ),
        (
            json!({"family":"anchor"}),
            dm::SUPPORT_DIRECTION_RECORD_UNSUPPORTED,
            "explicit line_stop",
        ),
        (
            json!({"family":null}),
            dm::SUPPORT_DIRECTION_RECORD_UNSUPPORTED,
            "explicit line_stop",
        ),
        (
            json!({"nonlinear":{}}),
            dm::SUPPORT_DIRECTION_RECORD_UNSUPPORTED,
            "nonlinear member",
        ),
        (
            json!({"restraints":["RX"]}),
            dm::SUPPORT_DIRECTION_ROTATIONAL_UNSUPPORTED,
            "rotational DOF",
        ),
        (
            json!({"restraints":["RZ","UY"]}),
            dm::SUPPORT_DIRECTION_RECORD_UNSUPPORTED,
            "exactly one DOF",
        ),
        (
            json!({"restraints":["?"]}),
            dm::SUPPORT_DIRECTION_RECORD_UNSUPPORTED,
            "exactly one DOF",
        ),
        (
            json!({"restraints":[]}),
            dm::SUPPORT_DIRECTION_RECORD_UNSUPPORTED,
            "exactly one DOF",
        ),
        (
            json!({"family":"snubber","restraints":["UX","UZ"]}),
            dm::SUPPORT_DIRECTION_RECORD_UNSUPPORTED,
            "snubber only with exactly one translational restraint",
        ),
    ];
    for (patch, code, reason) in trials {
        let mut s = directed("spring", "UZ");
        s.as_object_mut()
            .unwrap()
            .extend(patch.as_object().unwrap().clone());
        let found = expected_finding(&json!({"supports":[s]}), code, "supports[0].direction");
        assert_eq!(found.refs, ["S"]);
        assert!(found.message.contains(reason), "{}", found.message);
    }
    let mut repeated = directed("line_stop", "UX");
    repeated["restraints"] = json!(["UX", "ux"]);
    assert!(findings(&json!({"supports":[repeated]})).is_empty());
    repeated["family"] = json!("snubber");
    let issue = expected_finding(
        &json!({"supports":[repeated]}),
        dm::SUPPORT_DIRECTION_RECORD_UNSUPPORTED,
        "supports[0].direction",
    );
    assert!(issue
        .message
        .contains("exactly one translational restraint"));
    let mut hanger = directed("variable_spring_hanger", "UZ");
    hanger["hanger"] = json!({"stiffness":{"dof":"uz","value":{"value":40,"unit":"N/m"}}});
    assert!(findings(&json!({"supports":[hanger]})).is_empty());
    let mut input: PreviewSupport = serde_json::from_value(hanger).unwrap();
    assert_eq!(
        dm::support_view(&input).stiffness,
        Some(("uz", 40.0, "N/m"))
    );
    input.stiffness = Some(
        serde_json::from_value(json!({"dof":"UY","value":{"value":50,"unit":"N/mm"}})).unwrap(),
    );
    assert_eq!(
        dm::support_view(&input).stiffness,
        Some(("UY", 50.0, "N/mm"))
    );
}

#[test]
fn snubber_stiffness_belongs_to_the_single_acted_translation() {
    let mut s = directed("snubber", "UY");
    s.as_object_mut().unwrap().remove("direction");
    s["stiffness"] = json!({"dof":"uy","value":{"value":0.5,"unit":"N/m"}});
    assert!(findings(&json!({"supports":[s]})).is_empty());
    let mut found = dm::MemberFindings::default();
    let mut parsed: PreviewSupport = serde_json::from_value(s.clone()).unwrap();
    parsed.stiffness.as_mut().unwrap().value.value = f64::INFINITY;
    dm::supports_findings(&[dm::support_view(&parsed)], &mut found);
    assert_eq!(found.into_vec()[0].code, dm::SNUBBER_STIFFNESS_INVALID);
    for (pointer, bad) in [
        ("/restraints", json!(["UY", "UX"])),
        ("/restraints", json!(["bad"])),
        ("/stiffness/dof", json!("UZ")),
        ("/stiffness/value/unit", json!("N")),
        ("/stiffness/value/value", json!(0.)),
        ("/stiffness/value/value", json!(-2.)),
    ] {
        let mut copy = s.clone();
        *copy.pointer_mut(pointer).unwrap() = bad;
        expected_finding(
            &json!({"supports":[copy]}),
            dm::SNUBBER_STIFFNESS_INVALID,
            "supports[0].stiffness",
        );
    }
    for other in ["hanger", "nonlinear"] {
        let mut copy = s.clone();
        copy[other] = json!({});
        expected_finding(
            &json!({"supports":[copy]}),
            dm::SNUBBER_MEMBER_CONFLICT,
            "supports[0]",
        );
    }
    s.as_object_mut().unwrap().remove("stiffness");
    s["restraints"] = json!(["rx"]);
    expected_finding(
        &json!({"supports":[s]}),
        dm::SNUBBER_ROTATIONAL_RESTRAINT_UNSUPPORTED,
        "supports[0].restraints[0]",
    );
    for bad in [
        json!({}),
        json!({"dof":"UY"}),
        json!({"dof":"UY","value":{"value":"a"}}),
        json!({"dof":"UY","value":{"value":4}}),
        json!({"dof":"UY","value":{"value":4,"unit":false}}),
    ] {
        let wire = json!({"stiffness":bad});
        assert!(dm::json_support_view(&wire, 0, &mut vec![])
            .stiffness
            .is_none());
    }
}

#[test]
fn combination_edges_use_the_declared_basis_and_report_each_cycle_once() {
    let range = json!({"combinations":[{"id":"range","basis":"range_envelope","operand_ids":["known","missing"]}],
        "load_cases":[{"id":"known"}]});
    let absent = expected_finding(
        &range,
        dm::LOAD_COMBINATION_OPERAND_UNKNOWN,
        "combinations[0].operand_ids[1]",
    );
    assert_eq!(absent.refs, ["range", "missing"]);
    let no_basis = json!({"combinations":[{"id":"A","terms":[{"combination":"bad"}]}]});
    assert!(findings(&no_basis).is_empty());
    let rows = json!([
        {"id":"range","basis":"range_envelope","operand_ids":["B","C","A"]},
        {"id":"B","basis":"absolute_sum","terms":[{"factor":2,"combination":"C"},{"factor":-1,"combination":"C"}]},
        {"id":"C","basis":"srss","terms":[{"factor":4,"combination":"B"},{"factor":5,"load_case":"A"},{"factor":1,"combination":"leaf"}]},
        {"id":"self","basis":"result_state_subtraction","minuend_id":"self","subtrahend_id":"A"},
        {"id":"other","basis":"mechanics","terms":[{"factor":1,"combination":"range"}]},
        {"id":"leaf","basis":"mechanics","terms":[{"factor":1,"load_case":"A"}]},
        {"id":"incomplete","basis":"other","operand_ids":["bad"]}]);
    let source = json!({"load_cases":[{"id":"A"}],"combinations":rows});
    let cycles = findings(&source);
    assert_eq!(cycles.len(), 2);
    assert_eq!(cycles[0].code, dm::LOAD_COMBINATION_OPERAND_CYCLE);
    assert_eq!(cycles[0].path, "combinations[1]");
    assert_eq!(cycles[0].refs, ["B", "C"]);
    assert!(cycles[0].message.contains("`B`, `C`"));
    assert_eq!(cycles[1].refs, ["self"]);
    let mut reversed = source.clone();
    reversed["combinations"].as_array_mut().unwrap().swap(0, 2);
    let ordered = findings(&reversed);
    assert_eq!(ordered.len(), 2);
    assert_eq!(ordered[0].path, "combinations[0]");
    assert_eq!(ordered[0].refs, ["C", "B"]);
    assert_eq!(ordered[1], cycles[1]);
    let mut m = model(document());
    m.load_cases = serde_json::from_value(source["load_cases"].clone()).unwrap();
    m.combinations = serde_json::from_value(rows).unwrap();
    assert_eq!(dm::model_findings(&m).into_vec(), cycles);
    for key in ["minuend_id", "subtrahend_id"] {
        let mut a = json!({"id":"D","basis":"result_state_subtraction","minuend_id":"A","subtrahend_id":"A","difference_basis":"operating_minus_sustained","subtrahend_support_state":"own"});
        let check = |v: &Value| json!({"load_cases":[{"id":"A"}],"combinations":[v,{"id":"C","basis":"mechanics"}]});
        assert!(findings(&check(&a)).is_empty());
        a[key] = json!("C");
        let reason = expected_finding(
            &check(&a),
            dm::LOAD_COMBINATION_DIFFERENCE_BASIS_OPERAND_NOT_LOAD_CASE,
            &format!("combinations[0].{key}"),
        );
        assert_eq!(reason.refs, ["D", "C"]);
        a[key] = json!("not-a-case");
        let unknown = expected_finding(
            &check(&a),
            dm::LOAD_COMBINATION_OPERAND_UNKNOWN,
            &format!("combinations[0].{key}"),
        );
        assert_eq!(unknown.refs, ["D", "not-a-case"]);
        a[key] = json!("");
        assert!(findings(&check(&a)).is_empty());
    }
}

#[test]
fn combination_declarations_are_distinct_from_an_unmarked_subtraction() {
    for (patch, code, path) in [
        (
            json!({"difference_basis":null}),
            dm::LOAD_COMBINATION_DIFFERENCE_BASIS_UNKNOWN,
            "difference_basis",
        ),
        (
            json!({"difference_basis":"operating_minus_sustained","basis":"absolute_sum"}),
            dm::LOAD_COMBINATION_DIFFERENCE_BASIS_MISPLACED,
            "difference_basis",
        ),
        (
            json!({"subtrahend_support_state":"own"}),
            dm::LOAD_COMBINATION_SUBTRAHEND_SUPPORT_STATE_MISPLACED,
            "subtrahend_support_state",
        ),
        (
            json!({"subtrahend_support_state":"unknown"}),
            dm::LOAD_COMBINATION_SUBTRAHEND_SUPPORT_STATE_UNKNOWN,
            "subtrahend_support_state",
        ),
    ] {
        let mut term = json!({"id":"D","basis":"result_state_subtraction"});
        term.as_object_mut()
            .unwrap()
            .extend(patch.as_object().unwrap().clone());
        expected_finding(
            &json!({"combinations":[term]}),
            code,
            &format!("combinations[0].{path}"),
        );
    }
    for (token, setting) in [
        ("own", dm::SubtrahendSupportStateSetting::Own),
        (
            "minuend_final",
            dm::SubtrahendSupportStateSetting::MinuendFinal,
        ),
    ] {
        let row = json!({"basis":"result_state_subtraction","id":"D","difference_basis":"operating_minus_sustained","subtrahend_support_state":token});
        let parsed: PreviewCombination = serde_json::from_value(row.clone()).unwrap();
        assert_eq!(parsed.subtrahend_support_state, Some(setting));
        assert_eq!(
            parsed.difference_basis,
            Some(dm::DifferenceBasisSetting::OperatingMinusSustained)
        );
        assert!(findings(&json!({"combinations":[row]})).is_empty());
    }
}

#[test]
fn condition_quantities_and_lookup_fail_at_the_authored_field() {
    use operating_conditions::{
        LOAD_CASE_CONDITION_USE_EMPTY, OPERATING_CONDITION_KEY_DUPLICATE,
        OPERATING_CONDITION_PROVENANCE_MISSING, OPERATING_CONDITION_QUANTITY_INVALID,
        OPERATING_CONDITION_SET_UNRESOLVED,
    };
    let source = json!({
        "condition_sets":[{"id":"run","provenance":"invented","conditions":[{"key":"t",
            "contents_density":{"unit":"kg/m^3","value":0.0},"pressure":{"unit":"Pa","value":0}}],
            "design":{},"peak":{"temperature":{"value":20,"unit":"degC"}},
            "added_weight":{"magnitude":{"unit":"N/m","value":-5.0},"direction":"global_z"}}],
        "pipe_segments":[{"id":"A","condition_set_ref":"run"}],
        "load_cases":[{"id":"test","condition_use":{"contents_density":"t"},
             "test_condition":{"kind":"hydrostatic","held_supports":"none"}}]});
    assert!(findings(&source).is_empty());
    for (pointer, value, code, path) in [
        (
            "/condition_sets/0/id",
            json!(" "),
            "EMPTY_ID",
            "condition_sets[0].id",
        ),
        (
            "/condition_sets/0/provenance",
            json!("\t"),
            OPERATING_CONDITION_PROVENANCE_MISSING,
            "condition_sets[0].provenance",
        ),
        (
            "/condition_sets/0/conditions/0/pressure/unit",
            json!("kg"),
            OPERATING_CONDITION_QUANTITY_INVALID,
            "condition_sets[0].conditions[0].pressure",
        ),
        (
            "/condition_sets/0/conditions/0/contents_density/unit",
            json!("m"),
            OPERATING_CONDITION_QUANTITY_INVALID,
            "condition_sets[0].conditions[0].contents_density",
        ),
        (
            "/condition_sets/0/conditions/0/contents_density/value",
            json!(-1),
            OPERATING_CONDITION_QUANTITY_INVALID,
            "condition_sets[0].conditions[0].contents_density",
        ),
        (
            "/condition_sets/0/added_weight/magnitude/unit",
            json!("kg/m"),
            OPERATING_CONDITION_QUANTITY_INVALID,
            "condition_sets[0].added_weight.magnitude",
        ),
        (
            "/pipe_segments/0/condition_set_ref",
            json!("another"),
            OPERATING_CONDITION_SET_UNRESOLVED,
            "pipe_segments[0].condition_set_ref",
        ),
        (
            "/load_cases/0/condition_use",
            json!({}),
            LOAD_CASE_CONDITION_USE_EMPTY,
            "load_cases[0].condition_use",
        ),
        (
            "/load_cases/0/condition_use",
            json!({"wind_exposure": false}),
            LOAD_CASE_CONDITION_USE_EMPTY,
            "load_cases[0].condition_use.wind_exposure",
        ),
        (
            "/load_cases/0/condition_use",
            json!({"added_weight": false}),
            LOAD_CASE_CONDITION_USE_EMPTY,
            "load_cases[0].condition_use.added_weight",
        ),
    ] {
        let mut bad = source.clone();
        if code == "EMPTY_ID" {
            bad["pipe_segments"] = json!([])
        }
        *bad.pointer_mut(pointer).unwrap() = value;
        let errors = findings(&bad);
        assert_eq!(errors.len(), 1, "{pointer}: {errors:?}");
        assert_eq!((errors[0].code, errors[0].path.as_str()), (code, path));
        assert!(errors[0].message.contains(path) || code == "EMPTY_ID");
    }
    let mut copy = source["condition_sets"][0].clone();
    copy["id"] = json!("set:source");
    let duplicated = json!({"condition_sets":[copy,copy,copy]});
    let error = expected_finding_without_path(&duplicated, "DUPLICATE_ID", "condition_sets[1].id");
    assert_eq!(error.refs, ["set:source"]);
    assert_eq!(error.id, "diagnostic:id:condition-set:set-source");
    let repeated = json!({"condition_sets":[{"id":"run","provenance":"test","conditions":[{"key":"summer"},{"key":"summer"}]}]});
    expected_finding(
        &repeated,
        OPERATING_CONDITION_KEY_DUPLICATE,
        "condition_sets[0].conditions[1].key",
    );
}

fn expected_finding_without_path(source: &Value, code: &str, path: &str) -> dm::Finding {
    let mut notes = findings(source);
    assert_eq!(notes.len(), 1, "{notes:?}");
    let error = notes.remove(0);
    assert_eq!((error.code, error.path.as_str()), (code, path));
    error
}

#[test]
fn spectra_preserve_both_choices_of_axes_and_check_each_number() {
    use spectra::{SpectrumInput, SPECTRUM_ID_DUPLICATE, SPECTRUM_RECORD_INVALID};
    let input = json!({"id":"v","abscissa":"period","ordinate":"acceleration","units":{"abscissa":"s","ordinate":"m/s^2"},
        "damping_ratio":0.0,"points":[[0.1,2.0],[0.2,4.0]],"interpolation":{"abscissa":"linear","ordinate":"log"}});
    assert!(findings(&json!({"spectra":[input]})).is_empty());
    let repeated = json!({"spectra":[input,input,input]});
    let error = expected_finding(&repeated, SPECTRUM_ID_DUPLICATE, "spectra[1].id");
    assert_eq!(error.refs, ["v"]);
    let mut missing = input.clone();
    missing["id"] = json!(" ");
    expected_finding_without_path(&json!({"spectra":[missing]}), "EMPTY_ID", "spectra[0].id");
    for (pointer, value, path) in [
        (
            "/units",
            json!({"abscissa":"s"}),
            "spectra[0].units.ordinate",
        ),
        ("/units/ordinate", json!("Pa"), "spectra[0].units.ordinate"),
        ("/abscissa", json!("frequency"), "spectra[0].units.abscissa"),
        ("/points/1/0", json!(0.1), "spectra[0].points[1]"),
    ] {
        let mut copy = input.clone();
        *copy.pointer_mut(pointer).unwrap() = value;
        expected_finding(&json!({"spectra":[copy]}), SPECTRUM_RECORD_INVALID, path);
    }
    let mut copy = input.clone();
    copy["g_value"] = json!({"value":9.81,"unit":"m/s^2"});
    expected_finding(
        &json!({"spectra":[copy]}),
        SPECTRUM_RECORD_INVALID,
        "spectra[0].g_value",
    );
    copy["ordinate"] = json!("g_multiple");
    copy["units"].as_object_mut().unwrap().remove("ordinate");
    copy["g_value"]["value"] = json!(0.25);
    copy["points"] = json!([[0.05, 0.125], [0.15, 0.375]]);
    assert!(findings(&json!({"spectra":[copy]})).is_empty());
    for pointer in ["/g_value/value", "/points/0/0", "/points/0/1"] {
        let mut zero = copy.clone();
        *zero.pointer_mut(pointer).unwrap() = json!(-0.0);
        let problem = if pointer.starts_with("/g_value") {
            "spectra[0].g_value"
        } else {
            "spectra[0].points[0]"
        };
        expected_finding(&json!({"spectra":[zero]}), SPECTRUM_RECORD_INVALID, problem);
    }
    let mut typed: SpectrumInput = serde_json::from_value(copy).unwrap();
    typed.g_value.as_mut().unwrap().value = f64::INFINITY;
    typed.damping_ratio = f64::NAN;
    typed.points[0] = [f64::INFINITY, f64::NAN];
    let mut loaded = model(document());
    loaded.spectra = vec![typed];
    let problems = dm::model_findings(&loaded);
    let errors = problems.into_vec();
    assert_eq!(
        errors.iter().map(|e| e.path.as_str()).collect::<Vec<_>>(),
        [
            "spectra[0].g_value",
            "spectra[0].damping_ratio",
            "spectra[0].points[0]",
            "spectra[0].points[0]"
        ]
    );
}

#[test]
fn malformed_member_shapes_are_attributed_to_their_record() {
    for (doc, path, refs) in [
        (json!({"spectra":false}), "spectra", vec![]),
        (json!({"spectra":[{"id":"x"}]}), "spectra[0]", vec!["x"]),
        (json!({"condition_sets":{}}), "condition_sets", vec![]),
        (
            json!({"condition_sets":[{"id":"CS"}]}),
            "condition_sets[0]",
            vec!["CS"],
        ),
        (
            json!({"pipe_segments":[{"id":"P","condition_set_ref":true}]}),
            "pipe_segments[0].condition_set_ref",
            vec!["P"],
        ),
        (
            json!({"load_cases":[{"id":"L","condition_use":true}]}),
            "load_cases[0].condition_use",
            vec!["L"],
        ),
        (
            json!({"load_cases":[{"id":"L","test_condition":{"kind":"hydrostatic"}}]}),
            "load_cases[0].test_condition",
            vec!["L"],
        ),
        (
            json!({"supports":[{"id":"S","direction":{"w":1}}]}),
            "supports[0].direction.w",
            vec!["S"],
        ),
    ] {
        let errors = dm::json_findings(doc.as_object().unwrap());
        let [dm::JsonFinding::Shape {
            path: at,
            refs: names,
            message,
        }] = errors.as_slice()
        else {
            panic!("{errors:?}")
        };
        assert_eq!(path, at);
        assert_eq!(&refs, names);
        assert!(message.contains(path));
    }
}

#[test]
fn names_of_malformed_records_stay_with_their_findings() {
    for id in [None, Some("id:example")] {
        let label = id.unwrap_or("");
        let mut pipe = json!({"condition_set_ref":"missing"});
        let mut case = json!({"condition_use":{}});
        let mut combo = json!({"basis":"mechanics","terms":[{"combination":"missing"}]});
        let mut support = json!({"direction":null,"hanger":{"stiffness":{"dof":"UZ","value":{"value":4,"unit":"N/m"}}}});
        if let Some(id) = id {
            for row in [&mut pipe, &mut case, &mut combo, &mut support] {
                row["id"] = json!(id);
            }
        }
        let wire = dm::json_support_view(&support, 0, &mut vec![]);
        assert_eq!(wire.id, label);
        assert_eq!(wire.stiffness, Some(("UZ", 4.0, "N/m")));
        support["stiffness"] = json!({"dof":"UY","value":{"value":2,"unit":"N/mm"}});
        assert_eq!(
            dm::json_support_view(&support, 0, &mut vec![]).stiffness,
            Some(("UY", 2.0, "N/mm"))
        );
        for (record, path, refs) in [
            (
                json!({"pipe_segments":[pipe]}),
                "pipe_segments[0].condition_set_ref",
                vec![label, "missing"],
            ),
            (
                json!({"load_cases":[case]}),
                "load_cases[0].condition_use",
                vec![label],
            ),
            (
                json!({"combinations":[combo]}),
                "combinations[0].terms[0].combination",
                vec![label, "missing"],
            ),
            (
                json!({"supports":[support]}),
                "supports[0].direction",
                vec![label],
            ),
        ] {
            let issues = findings(&record);
            assert_eq!(issues.len(), 1);
            assert_eq!(issues[0].path, path);
            assert_eq!(issues[0].refs, refs);
        }
    }
}

#[test]
fn elongation_diagnostics_distinguish_the_setting_from_its_case_list() {
    use model_settings::*;
    let cases = std::collections::HashSet::from(["A"]);
    let path = "model_settings.pressure_elongation";
    let list = "model_settings.pressure_elongation.operating_load_cases";
    let empty = pressure_elongation_refusals([], false, &cases);
    assert_eq!(empty.len(), 2);
    assert!(empty[0].message.contains(&format!(
        "{path} is set on a document without pressure_contract"
    )));
    assert!(empty[1].message.contains(&format!("{list} is empty")));
    let repeated = pressure_elongation_refusals(["A", "X", "A"], true, &cases);
    assert_eq!(repeated.len(), 2);
    assert!(repeated[0]
        .message
        .contains(&format!("{list} names `A` more than once")));
    assert!(repeated[1]
        .message
        .contains(&format!("{list} names `X`, which is not a load case")));
}

//! An invented IF-13 pack on two published readings. These fixtures record the real
//! IF-12 response through the store's public API until the session records explicit runs.
use super::*;
use swbpipe_rules::{
    pack_file::{self, Origin, Pack},
    rule_pack_lifecycle::sha256_hex,
};

pub fn pack(limit: f64) -> Pack {
    make_pack(limit, false)
}

pub fn many_rules() -> Pack {
    make_pack(100., true)
}

fn make_pack(limit: f64, many: bool) -> Pack {
    let mut formulas = vec![];
    let mut limits = vec![];
    let mut checks = vec![];
    if many {
        // Why: Include every reason from the language, then put the impossible reading beyond the first batch.
        let one = r#"{"node":"literal","quantity":{"value":1,"unit_ref":"1","dimension":"dimensionless"}}"#;
        formulas.push(format!(r#"{{"formula_id":"condition","declaration_payload":{{"expression_ast":{{"node":"compare","operator":"equal","left":{one},"right":{one}}}}}}}"#));
        checks.push(r#"{"check_id":"condition","category_ref":{"ref_type":"stress_category","ref_id":"all"},"formula_ref":{"ref_type":"formula","ref_id":"condition"}}"#.into());
        for i in 0..125 {
            let (n, limit, relation, unit, dimension) = match i {
                0 => (20., 0., "less_than", "degC", "temperature"),
                1 => (-50., -10., "less_than", "MPa", "stress"),
                2 => (-500., 100., "less_than", "MPa", "stress"),
                3 => (-5., 10., "greater_than", "MPa", "stress"),
                4 => (0., 10., "greater_than", "MPa", "stress"),
                5 => (1e300, 1e-10, "less_than", "MPa", "stress"),
                _ => (i as f64, 80., "less_than", "MPa", "stress"),
            };
            formulas.push(format!(r#"{{"formula_id":"fixed{i}","declaration_payload":{{"expression_ast":{{"node":"literal","quantity":{{"value":{n:e},"unit_ref":"{unit}","dimension":"{dimension}"}}}}}}}}"#));
            limits.push(format!(r#"{{"slot_id":"fixed{i}","quantity_intent":{{"dimension":"{dimension}","unit_ref":"{unit}"}},"supplied_value":{{"value":{limit:e},"unit_ref":"{unit}"}}}}"#));
            checks.push(format!(r#"{{"check_id":"fixed{i}","category_ref":{{"ref_type":"stress_category","ref_id":"all"}},
                "formula_ref":{{"ref_type":"formula","ref_id":"fixed{i}"}},
                "value_slot_refs":[{{"ref_type":"value_slot","ref_id":"fixed{i}"}}],"acceptability_relation":"{relation}"}}"#));
        }
    }
    for (id, input, bound, unit) in [
        ("upper", "stress", limit, "MPa"),
        ("near", "stress", 89.9999999, "MPa"),
        ("zero", "stress", 0., "MPa"),
        ("converted", "stress", 15., "ksi"),
        ("sum", "stress", 100., "MPa"),
        ("missing", "absent", 1., "MPa"),
        ("suspect", "magnitude", 1., "N"),
    ] {
        let mut refs = format!(r#"{{"ref_type":"required_input","ref_id":"{input}"}}"#);
        let mut expr = format!(r#"{{"node":"variable_ref","variable_id":"{input}"}}"#);
        if id == "sum" {
            refs.push_str(r#",{"ref_type":"required_input","ref_id":"extra"}"#);
            expr = format!(
                r#"{{"node":"binary","operator":"add","left":{expr},"right":{{"node":"variable_ref","variable_id":"extra"}}}}"#
            );
        }
        let dimension = if unit == "N" { "force" } else { "stress" };
        formulas.push(format!(r#"{{"formula_id":"{id}","input_refs":[{refs}],"declaration_payload":{{"expression_ast":{expr}}}}}"#));
        limits.push(format!(r#"{{"slot_id":"{id}","quantity_intent":{{"dimension":"{dimension}","unit_ref":"{unit}"}},"supplied_value":{{"value":{bound},"unit_ref":"{unit}"}}}}"#));
        checks.push(format!(r#"{{"check_id":"{id}","category_ref":{{"ref_type":"stress_category","ref_id":"all"}},
            "required_input_refs":[{refs}],"formula_ref":{{"ref_type":"formula","ref_id":"{id}"}},
            "value_slot_refs":[{{"ref_type":"value_slot","ref_id":"{id}"}}],"acceptability_relation":"less_than_or_equal"}}"#));
    }
    let document=r#"{"swbpipe_rule_pack_v1":{
        "grammar_version":"1.1.0","metadata":{"rule_pack_id":"blue","name":"Blue limits","rule_pack_version":"v1"},
        "required_load_cases":[{"required_load_case_id":"hot","basis_ref":{"ref_type":"load_case","ref_id":"HOT"}}],
        "load_case_mappings":[{"category_ref":{"ref_type":"stress_category","ref_id":"all"},"required_load_case_refs":[{"ref_type":"required_load_case","ref_id":"hot"}]}],
        "required_inputs":[
          {"input_id":"stress","source_kind":"solver_result","solver_result_ref":{"result_kind":"element_local_axial_normal_stress","entity_ref":"P1"},"quantity_intent":{"dimension":"stress","unit_ref":"MPa"}},
          {"input_id":"magnitude","source_kind":"solver_result","solver_result_ref":{"result_kind":"support_reaction_force_magnitude_v2","entity_ref":"S1"},"quantity_intent":{"dimension":"force","unit_ref":"N"}},
          {"input_id":"extra","source_kind":"private_library_value","quantity_intent":{"dimension":"stress","unit_ref":"ksi"}},
          {"input_id":"absent","source_kind":"private_library_value","quantity_intent":{"dimension":"stress","unit_ref":"MPa"}}],
        "formula_declarations":[FORMULAS],"value_slots":[SLOTS],"check_definitions":[CHECKS]}}"#
        .replace("FORMULAS",&formulas.join(",")).replace("SLOTS",&limits.join(",")).replace("CHECKS",&checks.join(","));
    pack_file::decode("limits.json", document.as_bytes()).unwrap()
}

pub fn evaluated(
    project: &Project,
    id: &Identity,
    pack: &Pack,
    extra: f64,
) -> (s::Run, Vec<s::Evaluation>, r::PackEvaluation) {
    let library = vec![s::LibraryInput {
        origin: None,
        input_id: "extra".into(),
        value: quantity(extra, "ksi"),
        source: s::Source::Saved {
            name: "Blue library".into(),
            file: "extra.json".into(),
            version: "v3".into(),
            content_sha256: sha256_hex(format!("extra {extra} ksi").as_bytes()),
        },
    }];
    with_library(project, id, pack, library)
}

pub fn with_library(
    project: &Project,
    id: &Identity,
    pack: &Pack,
    library: Vec<s::LibraryInput>,
) -> (s::Run, Vec<s::Evaluation>, r::PackEvaluation) {
    let model = project.model(&id.state, &Available).unwrap();
    let groups = [STRESS, FORCE].map(|kind| (Some(Basis::new("load_case", "HOT")), kind.into()));
    let inputs: Vec<_> = library
        .iter()
        .map(|input| r::LibraryValue {
            input_id: input.input_id.clone(),
            value: input.value.value,
            unit: input.value.unit.clone(),
        })
        .collect();
    let actual = project
        .table(&id.solve)
        .unwrap()
        .read(
            kinds(),
            id.revision,
            Need::Evaluation(groups.into()),
            &Available,
            |table| pack.evaluate(&model, table, &inputs),
        )
        .unwrap();
    let src = actual.source;
    let content_sha256 = src.content_sha256().to_owned();
    let name = src.name;
    let version = src.version.unwrap();
    let source = match src.origin {
        Origin::Saved(file) => s::Source::Saved {
            name,
            file: file.file,
            version,
            content_sha256,
        },
        Origin::Draft { opened_from } => s::Source::Draft {
            name,
            version,
            content_sha256,
            opened_from: opened_from.map(|f| (f.file, f.sha256)),
        },
    };
    let pe = actual.evaluation;
    assert_eq!(pe.solve, id.solve);
    assert_eq!(pe.model_state, id.state);
    assert_eq!(pe.evaluations.len(), pe.rules.len());
    let case = &pe.evaluations[0];
    let run = s::Run {
        source,
        pack_id: pe.rule_pack_id.clone(),
        pack: pe.rule_pack.clone(),
        language_version: pack.document()["grammar_version"].as_str().unwrap().into(),
        swbpipe_version: "invented-build".into(),
        library,
        rules: pe
            .rules
            .iter()
            .map(|rule| s::RunRule {
                id: rule.id.clone(),
                name: rule.name.clone(),
                relation: rule.relation.map(str::to_owned),
            })
            .collect(),
        cases: vec![s::RunCase {
            basis: "load_case".into(),
            id: "HOT".into(),
            name: case.case.clone().unwrap(),
            warnings: case
                .warnings
                .iter()
                .cloned()
                .map(|r::CaseWarning { case, code }| s::RunWarning { case, code })
                .collect(),
        }],
        warnings_of_no_case: pe.warnings_of_no_case.iter().cloned().collect(),
        rules_without_a_case: pe.rules_without_a_case.clone(),
    };
    let rows = pe
        .evaluations
        .iter()
        .enumerate()
        .map(|(rule, e)| {
            assert_eq!(e.rule_id, run.rules[rule].id);
            assert_eq!(e.basis.as_ref().unwrap().ref_id, "HOT");
            s::Evaluation {
                rule,
                case: Some(0),
                places: e
                    .places
                    .iter()
                    .map(|p| s::Place {
                        entity: p.entity_ref.clone(),
                        location: p.location.clone(),
                    })
                    .collect(),
                readings: e
                    .readings
                    .iter()
                    .map(|v| s::RowRead {
                        input_id: v.input_id.clone(),
                        ordinal: v.ordinal as u64,
                    })
                    .collect(),
                entered: e
                    .entered
                    .iter()
                    .map(|v| s::Entered {
                        input_id: v.input_id.clone(),
                        read: v.read.clone(),
                    })
                    .collect(),
                inputs_converted: e.inputs_converted,
                result: e
                    .result
                    .as_ref()
                    .map(|o| s::Outcome {
                        exceeds: o.standing == r::Standing::Exceeding,
                        value: o.value.clone(),
                        limit: o.limit.clone(),
                        value_in_limit_unit: o.value_in_limit_unit,
                        ratio: match o.ratio {
                            r::Ratio::Formed(n) => Ok(n),
                            r::Ratio::Missing(w) => Err(w.code().into()),
                        },
                    })
                    .map_err(|why| {
                        why.iter()
                            .cloned()
                            .map(
                                |r::Reason {
                                     code,
                                     subject,
                                     message,
                                 }| s::Reason {
                                    code,
                                    subject,
                                    message,
                                },
                            )
                            .collect()
                    }),
            }
        })
        .collect();
    (run, rows, pe)
}

fn quantity(value: f64, unit: &str) -> Quantity {
    Quantity {
        value,
        unit: unit.into(),
    }
}

pub fn keep(project: &Project, id: &Identity, run: &s::Run, rows: &[s::Evaluation]) -> String {
    project
        .record_run(
            run,
            || rows.iter().cloned(),
            &id.state,
            &id.solve,
            &Available,
        )
        .unwrap()
        .name
}

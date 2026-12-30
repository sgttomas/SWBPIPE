//! Each malformed entry must be named on both writing and reading an invented pack.

mod common;

use common::*;
use serde_json::{Value, json};
use swbpipe_rules::pack_file::{Unreadable, decode, encode};

fn invented(formula: Value) -> Value {
    let rule = Rule {
        formula,
        ..stress_rule("upper", 17.0, &[On::Case("Blue")])
    };
    pack("Clouds", vec![of_every_pipe()], &[rule])
}

type Fault = (&'static str, fn(&mut Value));

fn check(control: Value, path: &str, entry: &str, faults: &[Fault]) {
    let name = "clouds.json";
    // Why: A writer refusal must not prevent the same fault from reaching the reader.
    let wrap = |doc: &Value| serde_json::to_vec(&json!({"swbpipe_rule_pack_v1": doc})).unwrap();
    for bytes in [wrap(&control), encode(&control).unwrap()] {
        assert_eq!(decode(name, &bytes).unwrap().document(), &control);
    }

    let mut failures = Vec::new();
    for &(label, change) in faults {
        let mut document = control.clone();
        change(document.pointer_mut(path).unwrap());
        assert_ne!(document, control, "{label}");
        for (route, file, actual) in [
            ("encode", None, encode(&document).err()),
            (
                "decode",
                Some(name.to_owned()),
                decode(name, &wrap(&document)).err(),
            ),
        ] {
            let expected = Unreadable {
                file,
                entries: vec![entry.into()],
            };
            match actual {
                None => failures.push(format!("{route} accepted {entry} with {label}")),
                Some(error) if error != expected => failures.push(format!(
                    "{route} with {label}: expected {expected:?}, got {error:?}"
                )),
                _ => {}
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn misspell(entry: &mut Value, key: &str, typo: &str) {
    let value = entry.as_object_mut().unwrap().remove(key).unwrap();
    entry[typo] = value;
}

#[test]
fn a_check_names_its_relation_and_formula() {
    let mut control = invented(read("stress"));
    control["check_definitions"][0]["name"] = json!("Upper bound");
    check(
        control,
        "/check_definitions/0",
        "check_definitions: upper",
        &[
            ("numeric name", |c| c["name"] = json!(7)),
            ("misspelled relation", |c| {
                misspell(c, "acceptability_relation", "relation")
            }),
            ("privacy_class", |c| {
                c["privacy_class"] = json!("quarantined")
            }),
            ("extra formula reference key", |c| {
                c["formula_ref"]["alias"] = json!("other")
            }),
        ],
    );
}

#[test]
fn a_limit_cannot_silently_lose_its_value_or_change_its_dimension() {
    check(
        invented(read("stress")),
        "/value_slots/0",
        "value_slots: upper",
        &[
            ("misspelled limit", |s| {
                misspell(s, "supplied_value", "limit")
            }),
            ("TBD intent", |s| {
                s["quantity_intent"] = json!({"dimension":"TBD", "unit_ref":""})
            }),
            ("supplied_value.dimension", |s| {
                s["supplied_value"]["dimension"] = json!("length")
            }),
        ],
    );
}

#[test]
fn a_result_input_has_typed_fields_and_no_supplied_value() {
    let mut control = invented(read("stress"));
    let input = &mut control["required_inputs"][0];
    input["name"] = json!("Stress at i");
    input["provenance_required"] = json!(true);
    input["redistribution_status_required"] = json!(true);
    input["quantity_intent"]["unit_ref"] = json!("");
    check(
        control,
        "/required_inputs/0",
        "required_inputs: stress",
        &[
            ("numeric name", |i| i["name"] = json!(7)),
            ("string provenance_required", |i| {
                i["provenance_required"] = json!("true")
            }),
            ("string redistribution_status_required", |i| {
                i["redistribution_status_required"] = json!("true")
            }),
            ("privacy_class", |i| {
                i["privacy_class"] = json!("quarantined")
            }),
            ("supplied_value on solver_result", |i| {
                i["supplied_value"] = json!({"value": 4.0, "unit_ref": "MPa"})
            }),
            ("TBD intent with empty unit", |i| {
                i["quantity_intent"]["dimension"] = json!("TBD")
            }),
            ("extra intent key", |i| {
                i["quantity_intent"]["scale"] = json!(2)
            }),
        ],
    );
}

#[test]
fn a_mapping_cannot_repeat_a_case_reference() {
    check(
        invented(read("stress")),
        "/load_case_mappings/0",
        "load_case_mappings: upper",
        &[
            ("duplicate case reference", |m| {
                let refs = m["required_load_case_refs"].as_array_mut().unwrap();
                refs.push(refs[0].clone());
            }),
            ("extra case reference key", |m| {
                m["required_load_case_refs"][0]["weight"] = json!(2)
            }),
        ],
    );
}

fn check_formula(formula: Value, faults: &[Fault]) {
    check(
        invented(formula),
        "/formula_declarations/0/declaration_payload/expression_ast",
        "formula_declarations: upper",
        faults,
    );
}

#[test]
fn a_formula_checks_each_operand_and_its_quantity() {
    let formula = binary("add", read("stress"), literal(2.0, "MPa", "stress"));
    check_formula(
        formula,
        &[
            ("binary.factor", |f| f["factor"] = json!(2)),
            ("empty variable ID", |f| {
                f["left"]["variable_id"] = json!("")
            }),
            ("literal.quantity.scale", |f| {
                f["right"]["quantity"]["scale"] = json!(2)
            }),
            ("string unit_required", |f| {
                f["right"]["quantity"]["unit_required"] = json!("true")
            }),
            ("string dimension_check_required", |f| {
                f["right"]["quantity"]["dimension_check_required"] = json!("true")
            }),
            ("mm for stress", |f| {
                f["right"]["quantity"]["unit_ref"] = json!("mm")
            }),
            ("empty literal unit", |f| {
                f["right"]["quantity"]["unit_ref"] = json!("")
            }),
            ("TBD literal unit", |f| {
                f["right"]["quantity"]["unit_ref"] = json!("TBD")
            }),
            ("TBD literal dimension", |f| {
                f["right"]["quantity"]["dimension"] = json!("TBD")
            }),
        ],
    );
}

#[test]
fn a_root_and_an_aggregate_must_be_defined() {
    let root = json!({"node": "root", "degree": 64, "operand": literal(1.0, "1", "dimensionless")});
    let formula = json!({"node": "aggregate", "function": "max",
        "operands": [read("stress"), binary("multiply", read("stress"), root)]});
    check_formula(
        formula,
        &[
            ("degree 65", |f| {
                f["operands"][1]["right"]["degree"] = json!(65)
            }),
            ("empty aggregate", |f| f["operands"] = json!([])),
        ],
    );
}

#[test]
fn interpolation_checks_the_table_and_each_row() {
    let formula = json!({
        "node": "interpolate", "argument": read("stress"),
        "table": {
            "table_id": "clouds",
            "argument_dimension": "stress", "argument_unit_ref": "MPa",
            "result_dimension": "stress", "result_unit_ref": "MPa",
            "rows": [{"argument": 1.0, "result": 4.0}, {"argument": 8.0, "result": 6.0}]
        }
    });
    check_formula(
        formula,
        &[
            ("empty table ID", |f| f["table"]["table_id"] = json!("")),
            ("wrong argument unit", |f| {
                f["table"]["argument_unit_ref"] = json!("mm")
            }),
            ("empty result unit", |f| {
                f["table"]["result_unit_ref"] = json!("")
            }),
            ("empty rows", |f| f["table"]["rows"] = json!([])),
            ("extra table key", |f| f["table"]["scale"] = json!(2)),
            ("extra row key", |f| {
                f["table"]["rows"][1]["factor"] = json!(2)
            }),
        ],
    );
}

#[test]
fn declarations_and_sources_use_only_the_fields_they_can_read() {
    let mut document = invented(read("stress"));
    let mut boundary = mpa(15.5);
    boundary["input_id"] = json!("boundary");
    boundary["source_kind"] = json!("owner_design_basis");
    document["required_inputs"].as_array_mut().unwrap().extend([
        boundary,
        model_input("wall", "length", json!({"record_ref":"pipe","field":"wall_thickness"})),
        json!({"input_id":"external","source_kind":"private_library_value","quantity_intent":{"dimension":"stress","unit_ref":"MPa"}}),
    ]);
    check(
        document.clone(),
        "/required_inputs/1",
        "required_inputs: boundary",
        &[
            ("contradictory source", |i| {
                i["solver_result_ref"] = json!({})
            }),
            ("null optional flag", |i| {
                i["quantity_intent"]["unit_required"] = Value::Null
            }),
        ],
    );
    check(
        document.clone(),
        "/required_inputs/2",
        "required_inputs: wall",
        &[
            ("padded record", |i| {
                i["model_value_ref"]["record_ref"] = json!(" pipe")
            }),
            ("unknown model member", |i| {
                i["model_value_ref"]["extra"] = json!(true)
            }),
        ],
    );
    check(
        document.clone(),
        "/required_inputs/3",
        "required_inputs: external",
        &[("embedded value", |i| {
            i["supplied_value"] = json!({"value": 11, "unit_ref":"MPa"})
        })],
    );
    check(
        document.clone(),
        "/required_load_cases/0",
        "required_load_cases: upper-0",
        &[
            ("extra basis field", |c| c["basis_ref"]["factor"] = json!(2)),
            ("unknown case field", |c| c["class"] = json!("extra")),
        ],
    );
    check(
        document,
        "/formula_declarations/0",
        "formula_declarations: upper",
        &[
            ("extra payload field", |f| {
                f["declaration_payload"]["extra"] = json!(2)
            }),
            ("unknown formula field", |f| f["class"] = json!("extra")),
        ],
    );
}

#[test]
fn the_reader_checks_both_branches_of_a_condition_and_the_lookup_argument() {
    let variable = read("stress");
    let positive = json!({"node":"compare","operator":"greater_than","left":variable,"right":literal(0.0,"MPa","stress")});
    let condition = json!({"node":"logical","operator":"or","left":positive,"right":positive});
    let power = json!({"node":"power","base":variable,"exponent":literal(1.0,"1","dimensionless")});
    let lookup = json!({
        "node":"lookup","mode":"exact","argument":power,
        "table":{"table_id":"Blue","argument_dimension":"stress","argument_unit_ref":"MPa",
                 "result_dimension":"stress","result_unit_ref":"MPa","rows":[{"argument":1.0,"result":2.0}]}
    });
    let formula = json!({"node":"select","condition":condition,"then":lookup,
        "else":{"node":"unary","operator":"abs","operand":variable}});
    check_formula(
        formula,
        &[
            ("unknown comparison field", |f| {
                f["condition"]["left"]["scale"] = json!(2)
            }),
            ("bad lookup exponent", |f| {
                f["then"]["argument"]["exponent"]["quantity"]["value"] = Value::Null
            }),
            ("unused operand field", |f| {
                f["else"]["operand"]["scale"] = json!(2)
            }),
        ],
    );
}

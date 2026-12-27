//! Which cases and combinations a rule is evaluated on, and which values each evaluation has.

mod common;

use common::*;
use open_pipe_stress_canonical_json::model::Datum;
use serde_json::{json, Value};
use swbpipe_results::reader::Held;
use swbpipe_rules::rule_check_runner::{Evaluation, LibraryValue, Ratio, Standing};
use Standing::{Exceeding, Within};

#[test]
fn a_rule_is_evaluated_on_exactly_the_cases_it_names_or_whose_category_it_names() {
    let model = model(vec![
        case("case", "A", "Occasional"),
        case("case", "B", "Occasional wind"),
        case("case", "C", "my own name, typed"),
        case("case", "D", "occasional"),
        case("combination", "E", "Occasional"),
        case("combination", "F", "Sustained"),
        record("case", "G", &[]),
    ]);
    let mut found: Vec<Found> = ["A", "B", "C", "D", "G"].map(|id| stress(id, "pipe", 10.0)).to_vec();
    found.extend(["E", "F"].map(|id| on_combination(id, "pipe", 10.0)));
    let results = held(&model, &found);
    let on = |on: &[On]| {
        let pack = pack("Invented", vec![of_every_pipe()], &[stress_rule("rule", 20.0, on)]);
        let run = run(&pack, &model, &results);
        assert!(run.evaluations.iter().all(|evaluation| evaluation.result.is_ok()));
        assert_eq!(run.rules_without_a_case.is_empty(), !run.evaluations.is_empty());
        run.evaluations.iter().map(|one| one.basis.as_ref().unwrap().ref_id.clone()).collect::<Vec<_>>().concat()
    };
    assert_eq!(on(&[On::Category("Occasional")]), "AE");
    assert_eq!(on(&[On::Category("Occasional wind")]), "B");
    assert_eq!(on(&[On::Category("my own name, typed")]), "C");
    assert_eq!(on(&[On::Category("occasional")]), "D");
    assert_eq!(on(&[On::Category("Occ")]), "");
    assert_eq!(on(&[On::Case("G"), On::Combination("F")]), "GF");
    // Why: A case both named and chosen by its category is evaluated once.
    assert_eq!(on(&[On::Case("A"), On::Category("Occasional"), On::Category("Sustained")]), "AEF");
}

#[test]
fn every_record_of_the_kind_has_an_evaluation_at_each_station_the_rule_names() {
    let pipe = |id| record("pipe", id, &[]);
    let model = model(vec![case("case", "A", "x"), case("case", "B", "x"), pipe("pipe-1"), pipe("pipe-2"), record("tee", "tee", &[])]);
    let far = |found: Found| Found { location: "j", ..found };
    let shear = |found: Found| Found { component: "shear", ..found };
    let none = |found: Found| Found { value: None, ..found };
    let results = held(&model, &[
        stress("A", "pipe-1", 10.0),
        far(stress("A", "pipe-1", 30.0)),
        shear(stress("A", "pipe-2", 99.0)),
        far(stress("A", "pipe-2", 20.0)),
        stress("A", "pipe", 5.0),
        none(far(stress("A", "pipe", 0.0))),
        stress("A", "tee", 500.0),
        stress("A", "gone", 500.0),
        stress("B", "pipe-2", 21.0),
    ]);
    let rule = [stress_rule("rule", 20.0, &[On::Category("x")])];
    let both = run(&pack("Invented", vec![of_every("pipe", &["i", "j"])], &rule), &model, &results);
    let missing = None;
    assert_eq!(standings(&both).iter().map(|(label, standing)| (label.as_str(), *standing)).collect::<Vec<_>>(), [
        ("rule, Case A, pipe-1 at i", Some(Within)),
        ("rule, Case A, pipe-1 at j", Some(Exceeding)),
        ("rule, Case A, pipe-2 at i", missing),
        ("rule, Case A, pipe-2 at j", Some(Within)),
        ("rule, Case A, pipe at i", Some(Within)),
        ("rule, Case A, pipe at j", missing),
        ("rule, Case B, pipe-1 at i", missing),
        ("rule, Case B, pipe-1 at j", missing),
        ("rule, Case B, pipe-2 at i", Some(Exceeding)),
        ("rule, Case B, pipe-2 at j", missing),
        ("rule, Case B, pipe at i", missing),
        ("rule, Case B, pipe at j", missing),
    ]);
    // Why: Case B has the kind of result and no station j, which case A has.
    assert_eq!(reasons(&both.evaluations[2]), [("RULE_SOLVER_RESULT_ROW_MISSING", "stress")]);
    assert_eq!(reasons(&both.evaluations[7]), [("RULE_STATION_UNKNOWN", "stress")]);
    assert_eq!((both.solve.as_str(), &both.model_state), ("solve-1", &model.state_id()));

    let odd = |input| run(&pack("Invented", vec![input], &rule), &model, &results);
    for evaluation in odd(of_every("pipe", &["middle"])).evaluations {
        assert_eq!(reasons(&evaluation), [("RULE_STATION_UNKNOWN", "stress")]);
    }
    let bend = odd(of_every("bend", &["i"]));
    assert_eq!(bend.evaluations.len(), 2);
    for evaluation in &bend.evaluations {
        assert_eq!((reasons(evaluation), evaluation.places.len()), (vec![("RULE_PLACE_MISSING", "stress")], 0));
    }
    let tee = odd(of_every("tee", &["i"]));
    assert_eq!(tee.evaluations[0].readings[0].ordinal, 6);
}

#[test]
fn a_value_that_is_missing_withholds_its_own_evaluation_and_no_other() {
    // Why: 3 mm x 40 MPa / 2 mm is 60 MPa, and a table gives a limit of 100 MPa at 20 degC.
    let wall = |value| record("section", "wall", &[("wall_thickness", value)]);
    let whole = model(vec![case("case", "A", "x"), case("case", "B", "x"), wall(size(3.0, "mm"))]);
    let share = binary("divide", literal(2.0, "mm", "length"), read("wall"));
    let table = json!({
        "node": "lookup", "mode": "exact", "argument": read("temperature"),
        "table": {
            "table_id": "invented", "rows": [{"argument": 20.0, "result": 0.5}],
            "argument_dimension": "temperature", "argument_unit_ref": "degC",
            "result_dimension": "dimensionless", "result_unit_ref": "1"
        }
    });
    let formula = binary("multiply", binary("divide", read("stress"), share), table);
    let rule = Rule {
        formula,
        reads: vec!["stress", "wall", "temperature", "library"],
        ..stress_rule("rule", 100.0, &[On::Category("x")])
    };
    let temperature = |value| {
        let mut input = number(value, "degC", "temperature");
        input["input_id"] = json!("temperature");
        input["source_kind"] = json!("user_supplied_rule_value");
        input
    };
    let wall_input = model_input("wall", "length", json!({"record_ref": "wall", "field": "wall_thickness"}));
    let library = json!({
        "input_id": "library", "source_kind": "private_library_value",
        "quantity_intent": {"dimension": "stress", "unit_ref": "MPa"}
    });
    let inputs = vec![of_every_pipe(), wall_input, temperature(20.0), library];
    let from_library = [LibraryValue { input_id: "library".into(), value: 1.0, unit: "MPa".into() }];
    let found = [stress("A", "pipe", 80.0), stress("B", "pipe", 80.0)];
    let complete = pack("Invented", inputs.clone(), &[rule.clone()]);
    let run = |pack: &serde_json::Value, model: &_, found: &[Found], library: &[LibraryValue]| {
        run_with(pack, model, &held(model, found), library)
    };
    let whole_run = run(&complete, &whole, &found, &from_library);
    assert_eq!(whole_run.evaluations.len(), 2);
    for evaluation in &whole_run.evaluations {
        // Why: 80 MPa x 3 mm / 2 mm x 0.5 is 60 MPa.
        assert_eq!(outcome(evaluation).value.as_ref().unwrap().value, 60.0);
        assert_eq!(outcome(evaluation).ratio, Ratio::Formed(0.6));
    }

    let none = |found: Found| Found { value: None, ..found };
    for short in [vec![stress("B", "pipe", 80.0)], vec![none(stress("A", "pipe", 0.0)), stress("B", "pipe", 80.0)]] {
        let run = run(&complete, &whole, &short, &from_library);
        assert_eq!(reasons(&run.evaluations[0]), [("RULE_SOLVER_RESULT_ROW_MISSING", "stress")]);
        assert_eq!(outcome(&run.evaluations[1]).standing, Within);
    }
    let twice = [stress("A", "pipe", 80.0), stress("A", "pipe", 80.0), stress("B", "pipe", 80.0)];
    let doubled = run(&complete, &whole, &twice, &from_library);
    assert_eq!(reasons(&doubled.evaluations[0]), [("RULE_SOLVER_RESULT_ROW_AMBIGUOUS", "stress")]);
    assert_eq!(outcome(&doubled.evaluations[1]).standing, Within);

    let bare = model(vec![case("case", "A", "x"), case("case", "B", "x"), record("section", "wall", &[])]);
    let mut unlimited = complete.clone();
    unlimited["value_slots"][0].as_object_mut().unwrap().remove("supplied_value");
    let mut untabled = complete.clone();
    untabled["formula_declarations"][0]["declaration_payload"]["expression_ast"]["right"]["table"]["rows"] = json!([]);
    let unnamed = pack("Invented", inputs.iter().map(|input| {
        let mut input = input.clone();
        if input["input_id"] == "temperature" {
            input.as_object_mut().unwrap().remove("supplied_value");
        }
        input
    }).collect(), &[rule]);
    for (missing, code, subject) in [
        (run(&complete, &bare, &found, &from_library), "RULE_MODEL_VALUE_MISSING", "wall"),
        (run(&unlimited, &whole, &found, &from_library), "RULE_LIMIT_MISSING", "rule"),
        (run(&untabled, &whole, &found, &from_library), "TableMalformed", "invented (expression.right.table)"),
        (run(&unnamed, &whole, &found, &from_library), "RuleInputMissing", "temperature"),
        (run(&complete, &whole, &found, &[]), "RuleInputMissing", "library"),
    ] {
        assert_eq!(missing.evaluations.len(), 2);
        for evaluation in &missing.evaluations {
            assert_eq!(reasons(evaluation), [(code, subject)]);
        }
    }
}

#[test]
fn a_value_the_pack_does_not_name_is_not_read() {
    let model = model(vec![case("case", "A", "x"), record("section", "wall", &[("wall_thickness", size(3.0, "mm"))])]);
    let results = held(&model, &[stress("A", "pipe", 80.0)]);
    let wall = model_input("wall", "length", json!({"record_ref": "wall", "field": "wall_thickness"}));
    let mut named = number(3.0, "mm", "length");
    named["source_kind"] = json!("user_supplied_rule_value");
    named["input_id"] = json!("wall");
    for (input, result) in [(wall, false), (named, false), (of_every_pipe(), true)] {
        let id = if result { "stress" } else { "wall" };
        let formula = if result {
            read("stress")
        } else {
            binary("multiply", read("stress"), binary("divide", read("wall"), literal(3.0, "mm", "length")))
        };
        let reads = if result { vec!["stress"] } else { vec!["stress", "wall"] };
        let rule = Rule { formula, reads, ..stress_rule("rule", 100.0, &[On::Case("A")]) };
        let inputs = if result { vec![input] } else { vec![of_every_pipe(), input] };
        let complete = pack("Invented", inputs, &[rule]);
        assert_eq!(outcome(&run(&complete, &model, &results).evaluations[0]).standing, Within);
        let without = |list: &str, key: &str| {
            let mut pack = complete.clone();
            pack[list][0][key].as_array_mut().unwrap().retain(|input| input["ref_id"] != id);
            run(&pack, &model, &results)
        };
        // Why: The rule names it and its expression does not, then the other way round.
        let used_at = format!("{id} ({})", if result { "expression" } else { "expression.right.left" });
        let not_given = format!("{id} (inputs)");
        let unused = without("formula_declarations", "input_refs");
        assert_eq!(reasons(&unused.evaluations[0]), [("MissingVariable", used_at.as_str())]);
        let unnamed = without("check_definitions", "required_input_refs");
        let both = [("MissingRequiredValue", not_given.as_str()), ("MissingVariable", used_at.as_str())];
        assert_eq!(reasons(&unnamed.evaluations[0]), both);
        let mut undeclared = complete.clone();
        undeclared["required_inputs"].as_array_mut().unwrap().retain(|input| input["input_id"] != id);
        let run = run(&undeclared, &model, &results);
        assert_eq!(reasons(&run.evaluations[0]), [("INVALID_REFERENCE", id)]);
    }
}

#[test]
fn a_limit_or_a_library_value_the_rule_does_not_name_is_not_read() {
    use swbpipe_rules::rule_check_runner::LibraryValue;
    let model = model(vec![case("case", "A", "x")]);
    let results = held(&model, &[]);
    let input = json!({"input_id": "held", "source_kind": "private_library_value", "quantity_intent": {"dimension": "stress", "unit_ref": "MPa"}});
    let rule = Rule { formula: read("held"), reads: vec!["held"], ..stress_rule("rule", 100.0, &[On::Case("A")]) };
    let named = pack("Invented", vec![input], &[rule]);
    let given = |id: &str| [LibraryValue { input_id: id.into(), value: 50.0, unit: "MPa".into() }];
    let evaluated = |pack: &Value, id: &str| run_with(pack, &model, &results, &given(id)).evaluations.remove(0);
    assert_eq!(outcome(&evaluated(&named, "held")).standing, Within);
    assert_eq!(reasons(&evaluated(&named, "another")), [("RuleInputMissing", "held")]);
    let mut unnamed = named.clone();
    unnamed["check_definitions"][0]["value_slot_refs"] = json!([]);
    assert_eq!(reasons(&evaluated(&unnamed, "held")), [("RULE_LIMIT_MISSING", "value_slot_refs")]);
    let mut unnamed = named.clone();
    unnamed["check_definitions"][0]["required_input_refs"] = json!([]);
    let both = [("MissingRequiredValue", "held (inputs)"), ("MissingVariable", "held (expression)")];
    assert_eq!(reasons(&evaluated(&unnamed, "held")), both);
}

#[test]
fn a_value_of_the_model_is_read_from_the_model_as_it_stands() {
    let build = |wall: f64, temperature: f64| {
        model(vec![
            case("case", "A", "x"),
            record("section", "S1", &[("wall_thickness", size(wall, "mm"))]),
            record("section", "S2", &[("wall_thickness", size(4.0, "mm"))]),
            record("case", "B", &[("modulus_basis_temperature", size(temperature, "degC"))]),
        ])
    };
    let of_place = model_input("wall", "length", json!({"record_at": "place", "field": "wall_thickness"}));
    let of_case = model_input("hot", "temperature", json!({"record_at": "case", "field": "modulus_basis_temperature"}));
    let scaled = binary("multiply", read("stress"), binary("divide", literal(4.0, "mm", "length"), read("wall")));
    let rule = Rule { formula: scaled, reads: vec!["stress", "wall"], ..stress_rule("wall rule", 50.0, &[On::Case("A")]) };
    let hot = Rule {
        formula: read("hot"),
        reads: vec!["hot"],
        limit: Some(number(100.0, "degC", "temperature")),
        ..stress_rule("heat rule", 0.0, &[On::Case("B")])
    };
    let pack = pack("Invented", vec![of_every("section", &["i"]), of_place, of_case], &[rule, hot]);
    let values = |model: &_| {
        let run = run(&pack, model, &held(model, &[stress("A", "S1", 40.0), stress("A", "S2", 40.0)]));
        let value = |one| outcome(one).value.as_ref().unwrap().value;
        run.evaluations.iter().map(value).collect::<Vec<_>>()
    };
    assert_eq!(values(&build(4.0, 80.0)), [40.0, 40.0, 80.0]);
    assert_eq!(values(&build(2.0, 120.0)), [80.0, 40.0, 120.0]);

    let (old, new) = (build(4.0, 80.0), build(2.0, 80.0));
    let results = held(&old, &[]);
    let input = swbpipe_rules::rule_check_runner::RunInput { pack: &pack, model: &new, results: &results, library_values: &[] };
    let refused = swbpipe_rules::rule_check_runner::evaluate_rule_pack(input).unwrap_err();
    assert_eq!(refused, "These results come from another state of the model");
}

const A_GAUGE_PRESSURE: &str = "the model holds a gauge pressure and the rule must say it reads one";

fn message(evaluation: &Evaluation) -> &str {
    &evaluation.result.as_ref().unwrap_err()[0].message
}

#[test]
fn a_pressure_is_read_only_as_the_model_holds_it() {
    let region = |basis: Option<&str>| {
        let mut fields = vec![("pressure", size(2.0, "MPa"))];
        fields.extend(basis.map(|basis| ("pressure_basis", word(basis))));
        model(vec![case("case", "A", "x"), record("pressure_region", "R", &fields)])
    };
    let rule = Rule { formula: read("p"), reads: vec!["p"], limit: Some(number(3.0, "MPa", "pressure")), ..stress_rule("rule", 0.0, &[On::Case("A")]) };
    for named in [None, Some("gauge"), Some("absolute")] {
        let mut reference = json!({"record_ref": "R", "field": "pressure"});
        if let Some(basis) = named {
            reference["pressure_basis"] = json!(basis);
        }
        let pack = pack("Invented", vec![model_input("p", "pressure", reference)], &[rule.clone()]);
        for held_as in [None, Some("gauge"), Some("absolute")] {
            let model = region(held_as);
            let run = run(&pack, &model, &held(&model, &[]));
            // Why: Where either side does not say which pressure it is, there is no number to give.
            if named == held_as && named.is_some() {
                assert_eq!(outcome(&run.evaluations[0]).standing, Within);
            } else {
                let holds = match held_as {
                    None => "the model does not say whether this pressure is gauge or absolute",
                    Some("gauge") => A_GAUGE_PRESSURE,
                    _ => "the model holds an absolute pressure and the rule must say it reads one",
                };
                assert_eq!(reasons(&run.evaluations[0]), [("RULE_PRESSURE_BASIS_MISMATCH", "p")]);
                assert_eq!(message(&run.evaluations[0]), holds, "{named:?}");
            }
        }
    }
}

#[test]
fn a_reference_to_the_model_that_is_not_well_formed_is_not_read() {
    let region = record("pressure_region", "R", &[("pressure", size(2.0, "MPa")), ("pressure_basis", word("gauge"))]);
    let model = model(vec![case("case", "A", "x"), region]);
    let rule = Rule { formula: read("p"), reads: vec!["p"], limit: Some(number(3.0, "MPa", "pressure")), ..stress_rule("rule", 0.0, &[On::Case("A")]) };
    let evaluated = |reference: Value| {
        let pack = pack("Invented", vec![model_input("p", "pressure", reference)], &[rule.clone()]);
        run(&pack, &model, &held(&model, &[]))
    };
    let whole = json!({"record_ref": "R", "field": "pressure", "pressure_basis": "gauge"});
    assert_eq!(outcome(&evaluated(whole.clone()).evaluations[0]).standing, Within);
    for (member, value) in [
        ("pressure_basis", json!("")),
        ("pressure_basis", json!(123)),
        ("pressure_basis", json!(null)),
        ("basis", json!("gauge")),
        ("record_at", json!(123)),
        ("record_at", json!("place")),
        ("record_ref", json!(null)),
        ("field", json!(["pressure"])),
    ] {
        let mut changed = whole.clone();
        changed[member] = value.clone();
        assert_eq!(reasons(&evaluated(changed).evaluations[0]), [("RULE_INPUT_UNUSABLE", "p")], "{member}: {value}");
    }
}

#[test]
fn a_pressure_is_read_on_the_basis_the_definition_gives_it() {
    let fields = [
        ("operating_values", "pressure", Some("gauge")),
        ("test_values", "pressure", Some("gauge")),
        ("pressure_load", "pressure", Some("gauge")),
        ("wind_level", "pressure", None),
        ("wind_load", "uniform_pressure", None),
    ];
    let mut records: Vec<_> = fields.iter().map(|(kind, field, _)| record(kind, kind, &[(*field, size(2.0, "MPa"))])).collect();
    records.push(case("case", "A", "x"));
    let model = model(records);
    // Why: An invented hoop stress, the pressure times 100 mm over twice 5 mm.
    let hoop = binary("divide", binary("multiply", read("p"), literal(100.0, "mm", "length")), literal(10.0, "mm", "length"));
    let rule = Rule { formula: hoop, reads: vec!["p"], ..stress_rule("hoop", 30.0, &[On::Case("A")]) };
    for (kind, field, basis) in fields {
        for named in [None, Some("gauge"), Some("absolute")] {
            let mut reference = json!({"record_ref": kind, "field": field});
            if let Some(named) = named {
                reference["pressure_basis"] = json!(named);
            }
            let pack = pack("Invented", vec![model_input("p", "pressure", reference)], &[rule.clone()]);
            let run = run(&pack, &model, &held(&model, &[]));
            if named == basis {
                let outcome = outcome(&run.evaluations[0]);
                assert_eq!((outcome.standing, outcome.value.as_ref().unwrap().value), (Within, 20.0), "{kind}");
            } else {
                let holds = basis.map_or("this is a net pressure on a surface, neither gauge nor absolute", |_| A_GAUGE_PRESSURE);
                assert_eq!(reasons(&run.evaluations[0]), [("RULE_PRESSURE_BASIS_MISMATCH", "p")], "{kind}, {named:?}");
                assert_eq!(message(&run.evaluations[0]), holds, "{kind}, {named:?}");
            }
        }
    }
}

#[test]
fn a_value_that_is_no_pressure_is_not_read_as_one() {
    let model = model(vec![case("case", "A", "x"), record("section", "S", &[("wall_thickness", size(4.0, "mm"))])]);
    let rule = Rule { formula: read("wall"), reads: vec!["wall"], limit: Some(number(5.0, "mm", "length")), ..stress_rule("rule", 0.0, &[On::Case("A")]) };
    let evaluated = |basis: Option<&str>| {
        let mut reference = json!({"record_ref": "S", "field": "wall_thickness"});
        if let Some(basis) = basis {
            reference["pressure_basis"] = json!(basis);
        }
        run(&pack("Invented", vec![model_input("wall", "length", reference)], &[rule.clone()]), &model, &held(&model, &[]))
    };
    assert_eq!(outcome(&evaluated(None).evaluations[0]).standing, Within);
    for basis in ["gauge", "absolute"] {
        let refused = evaluated(Some(basis));
        assert_eq!(reasons(&refused.evaluations[0]), [("RULE_PRESSURE_BASIS_MISMATCH", "wall")]);
        assert_eq!(message(&refused.evaluations[0]), "the rule reads a pressure and this field holds none");
    }
}

#[test]
fn evaluating_a_pack_changes_neither_document_nor_the_results() {
    let section = |id, fields: &[(&str, Datum)]| record("section", id, fields);
    let model = model(vec![case("case", "A", "x"), section("S1", &[("wall_thickness", size(4.0, "mm"))]), section("S2", &[])]);
    let results = held(&model, &[stress("A", "S1", 40.0), stress("A", "S2", 40.0)]);
    let wall = model_input("wall", "length", json!({"record_at": "place", "field": "wall_thickness"}));
    let formula = binary("divide", read("stress"), binary("divide", read("wall"), literal(4.0, "mm", "length")));
    let rule = Rule { formula, reads: vec!["stress", "wall"], ..stress_rule("rule", 30.0, &[On::Case("A")]) };
    let pack = pack("Invented", vec![of_every("section", &["i"]), wall], &[rule]);
    let everything = || {
        let basis = swbpipe_results::reader::Basis::new("load_case", "A");
        let rows = serde_json::to_string(&results.array(&basis, "invented_stress").unwrap()).unwrap();
        (pack.to_string(), model.stored().to_string(), model.state_id(), results.identity().clone(), results.bytes(), rows)
    };
    let before = everything();
    let first = run(&pack, &model, &results);
    assert_eq!(standings(&first).iter().map(|(_, standing)| *standing).collect::<Vec<_>>(), [Some(Exceeding), None]);
    assert_eq!(everything(), before);
    assert_eq!(run(&pack, &model, &results), first);
}

#[test]
fn a_result_of_one_rod_is_read_only_where_its_row_names_that_rod_alone() {
    // Why: The solve writes ':' as '-' in a row's id, so 'rod:a' and 'rod-a' are spelled alike.
    let joint = |rods: &[&str]| {
        let mut records: Vec<_> = rods.iter().map(|rod| record("tie_rod", rod, &[])).collect();
        let rods = Datum::List(rods.iter().map(|rod| rod.to_string()).collect());
        records.push(record("expansion_joint", "joint:1", &[("rods", rods)]));
        records.extend([case("case", "load:A", "x"), case("case", "load:B", "x")]);
        model(records)
    };
    let row = |id, case| Found {
        id: Some(id), kind: "connector_tie_rod_force_v1", unit: "N", location: "tie_rod", component: "t_r", ..stress(case, "joint:1", 5.0)
    };
    let found = [
        row("result:connector:joint-1:tie-rod-force:tie_rod:rod-a:t_r", "load:A"),
        row("result:connector:joint-1:tie-rod-force:tie_rod:rod-b:t_r", "load:A"),
        row("result:loadcase:load-B:connector:joint-1:tie-rod-force:tie_rod:rod-a:t_r", "load:B"),
    ];
    let rod = |name: Option<&str>| {
        let mut reference = json!({
            "result_kind": "connector_tie_rod_force_v1", "entity_ref": "joint:1", "location": "tie_rod", "component": "t_r"
        });
        if let Some(name) = name {
            reference["tie_rod"] = json!(name);
        }
        let mut input = result_input("force", reference);
        input["quantity_intent"] = json!({"dimension": "force", "unit_ref": "N"});
        let rule = Rule { formula: read("force"), reads: vec!["force"], limit: Some(number(6.0, "N", "force")), ..stress_rule("rule", 0.0, &[On::Category("x")]) };
        pack("Invented", vec![input], &[rule])
    };
    let read = |rods: &[&str], name: Option<&str>| {
        let model = joint(rods);
        let run = run(&rod(name), &model, &held(&model, &found));
        let read = |one: &Evaluation| {
            let read = one.readings.first().map(|row| row.ordinal);
            if read.is_none() {
                assert_eq!(reasons(one), [("RULE_SOLVER_RESULT_ROW_MISSING", "force")], "{rods:?}, {name:?}");
            }
            read
        };
        run.evaluations.iter().map(read).collect::<Vec<_>>()
    };
    assert_eq!(read(&["rod:a", "rod:b"], Some("rod:a")), [Some(0), Some(2)]);
    assert_eq!(read(&["rod:a", "rod:b"], Some("rod:b")), [Some(1), None]);
    assert_eq!(read(&["rod:a", "rod:b"], Some("rod-a")), [None, None]);
    // Why: Each list leaves a row that belongs to no rod, or to either of two.
    for unclear in ["rod-a", "rod:zz"] {
        for name in [Some("rod:a"), Some(unclear), None] {
            let rods: &[&str] = if unclear == "rod-a" { &["rod:a", "rod-a"] } else { &["rod:zz"] };
            assert_eq!(read(rods, name), [None, None], "{rods:?}, {name:?}");
        }
    }
    assert_eq!(read(&["rod:zz", "rod:b"], Some("rod:b")), [Some(1), None]);
    assert_eq!(read(&["rod:a", "rod:b"], None), [None, None]);
}

#[test]
fn a_result_of_one_section_basis_is_never_read_as_the_other() {
    let model = model(vec![case("case", "A", "x")]);
    let on = |basis_text, value| Found { basis_text, ..stress("A", "pipe", value) };
    let (nominal, reduced) = (Some("nominal_section"), Some("reduced_section"));
    // Why: A row that names no basis is read by a rule that names none, and by no other.
    let rows = [
        (on("invented; section_basis=nominal_section", 10.0), Some(nominal)),
        (on("invented; section_basis=reduced_section", 20.0), Some(reduced)),
        (on("invented", 25.0), Some(None)),
        (on("invented; section_basis=unheard_of", 30.0), None),
        (on("section_basis=nominal_section", 35.0), None),
        (on("held_status_operand", 40.0), None),
    ];
    let all = held(&model, &rows.iter().map(|(row, _)| row.clone()).collect::<Vec<_>>());
    let read = |results: &Held, basis: Option<&str>, expected: Option<f64>| {
        for place in [json!({"record_kind": "pipe", "locations": ["i"]}), json!({"entity_ref": "pipe", "location": "i"})] {
            let mut reference = place;
            reference["result_kind"] = json!("invented_stress");
            reference["component"] = json!("total");
            if let Some(basis) = basis {
                reference["section_basis"] = json!(basis);
            }
            let pack = pack("Invented", vec![result_input("stress", reference)], &[stress_rule("rule", 100.0, &[On::Case("A")])]);
            let run = run(&pack, &model, results);
            assert_eq!(run.evaluations.len(), 1);
            let one = &run.evaluations[0];
            match expected {
                Some(value) => assert_eq!(outcome(one).value.as_ref().unwrap().value, value, "{basis:?}"),
                None => assert_eq!(reasons(one), [("RULE_SOLVER_RESULT_ROW_MISSING", "stress")], "{basis:?}"),
            }
        }
    };
    for (basis, value) in [(None, 25.0), (nominal, 10.0), (reduced, 20.0)] {
        read(&all, basis, Some(value));
        // Why: Two rows read by mistake refuse each other as ambiguous. Alone, one would give an outcome.
        for (row, own) in &rows {
            read(&held(&model, std::slice::from_ref(row)), basis, (*own == Some(basis)).then_some(value));
        }
    }
}

#[test]
fn a_row_is_read_by_its_names_whatever_the_order_of_the_rows() {
    let model = model(vec![case("case", "A", "x"), case("case", "B", "x"), case("combination", "AB", "x")]);
    let row = |id, basis, location, value| Found { id: Some(id), basis, location, ..stress("A", "pipe", value) };
    let mut found = [
        row("a-i", ("load_case", "A"), "end_i", 10.0), row("a-j", ("load_case", "A"), "end_j", 20.0),
        row("b-i", ("load_case", "B"), "end_i", 30.0), row("b-j", ("load_case", "B"), "end_j", 40.0),
        row("ab-i", ("combination", "AB"), "end_i", 50.0), row("ab-j", ("combination", "AB"), "end_j", 60.0),
    ];
    let evaluated = |found: &[Found], location: Option<&str>| {
        let mut reference = json!({"result_kind": "invented_stress", "entity_ref": "pipe", "component": "total"});
        if let Some(location) = location {
            reference["location"] = json!(location);
        }
        let pack = pack("Invented", vec![result_input("stress", reference)], &[stress_rule("rule", 100.0, &[On::Category("x")])]);
        run(&pack, &model, &held(&model, found))
    };
    let read = |found: &[Found]| {
        let run = evaluated(found, Some("end_j"));
        run.evaluations.iter().map(|one| (one.readings[0].row_id.clone(), outcome(one).value.as_ref().unwrap().value)).collect::<Vec<_>>()
    };
    let forward = read(&found);
    assert_eq!(forward, [("a-j", 20.0), ("b-j", 40.0), ("ab-j", 60.0)].map(|(id, value)| (id.to_string(), value)));
    // Why: Every row is at a station, so a rule that names none reads none of them, never the first.
    let nowhere = evaluated(&found, None);
    assert_eq!(nowhere.evaluations.len(), 3);
    for one in &nowhere.evaluations {
        assert_eq!(reasons(one), [("RULE_SOLVER_RESULT_ROW_MISSING", "stress")]);
    }
    found.reverse();
    assert_eq!(read(&found), forward);
}

#[test]
fn an_outcome_refers_to_the_warnings_of_its_case_and_never_copies_their_text() {
    let term = |id, combination, operand| record("term", id, &[("combination", word(combination)), ("operand", word(operand))]);
    let model = model(vec![
        case("case", "A", "x"),
        case("case", "B", "x"),
        case("combination", "C", "x"),
        case("combination", "D", "x"),
        term("t1", "C", "B"),
        term("t2", "D", "C"),
    ]);
    let named = |id, found: Found| Found { id: Some(id), ..found };
    let found = [
        named("result:a", stress("A", "pipe", 10.0)),
        named("result:b", stress("B", "pipe", 10.0)),
        on_combination("C", "pipe", 10.0),
        on_combination("D", "pipe", 10.0),
    ];
    let evaluated = |text: &str| {
        let give = |code: &str, severity: &str, refs: Value| json!({
            "id": code, "code": code, "severity": severity, "message": text, "affected_refs": refs
        });
        let mut silent = give("NAMES_NOTHING", "warning", json!([]));
        silent.as_object_mut().unwrap().remove("affected_refs");
        let results = held_with(&model, &found, json!([
            give("NAMES_THE_CASE", "warning", json!(["B"])),
            give("NAMES_THE_CASE", "warning", json!(["B", "elsewhere"])),
            give("NAMES_A_RESULT", "warning", json!(["result:b", "node"])),
            give("NAMES_A_NODE", "warning", json!(["node"])),
            silent,
            give("ONLY_NOTED", "info", json!(["A", "B"])),
        ]));
        run(&pack("Invented", vec![of_every_pipe()], &[stress_rule("rule", 20.0, &[On::Category("x")])]), &model, &results)
    };
    let short = evaluated("Unresolved.");
    let of_b = ["NAMES_A_RESULT", "NAMES_THE_CASE"].map(|code| ("Case B".to_string(), code.to_string()));
    for (evaluation, expected) in short.evaluations.iter().zip([&[][..], &of_b, &of_b, &of_b]) {
        let warnings = evaluation.warnings.iter().map(|one| (one.case.clone(), one.code.clone())).collect::<Vec<_>>();
        assert_eq!(warnings, expected, "{}", evaluation.label());
        assert_eq!(outcome(evaluation).standing, Within);
    }
    let summary = short.summary();
    assert!(summary.governing);
    let said = summary.statements();
    assert_eq!(said[1], "Solved with a warning: Case B (NAMES_A_RESULT, NAMES_THE_CASE)");
    assert_eq!(said[2], "Warnings of the solve that name no case: NAMES_A_NODE, NAMES_NOTHING");

    let long = evaluated(&"Unresolved. ".repeat(500_000));
    assert_eq!(serde_json::to_string(&long).unwrap(), serde_json::to_string(&short).unwrap());
    assert_eq!(long.summary(), summary);
}

#[test]
fn results_that_do_not_say_how_the_solve_went_are_refused() {
    use swbpipe_results::reader::{Builder, Frame, Held, Identity, Kinds};
    let model = model(vec![case("case", "A", "x")]);
    let kinds = held(&model, &[]).kinds().declarations().map(|kind| serde_json::to_string(kind).unwrap()).collect::<Vec<_>>();
    let frame = Frame::open(Builder::new(0).unwrap().finish().unwrap()).unwrap();
    let identity = Identity { solve: "S".into(), state: model.state_id(), revision: 1 };
    let results = Held::new(identity, frame, std::sync::Arc::new(Kinds::from_resources(kinds).unwrap())).unwrap();
    let pack = pack("Invented", vec![of_every_pipe()], &[stress_rule("rule", 20.0, &[On::Case("A")])]);
    let input = swbpipe_rules::rule_check_runner::RunInput { pack: &pack, model: &model, results: &results, library_values: &[] };
    assert_eq!(swbpipe_rules::rule_check_runner::evaluate_rule_pack(input).unwrap_err(), "Missing solve context");
}

#[test]
fn a_rule_forms_one_stress_from_parts_at_the_same_place() {
    let model = model(vec![case("case", "A", "x")]);
    let part = |component, location, value| Found { component, location, ..stress("A", "pipe", value) };
    let results = held(&model, &[
        part("first", "end_i", 30.0), part("first", "end_j", 60.0),
        part("second", "end_j", 80.0), part("second", "end_i", 40.0),
    ]);
    let every = |id: &str| result_input(id, json!({
        "result_kind": "invented_stress", "record_kind": "pipe", "locations": ["end_i", "end_j"], "component": id
    }));
    let square = |id: &str| binary("multiply", read(id), read(id));
    let formed = json!({"node": "root", "degree": 2, "operand": binary("add", square("first"), square("second"))});
    let rule = Rule { formula: formed, reads: vec!["first", "second"], ..stress_rule("formed", 60.0, &[On::Case("A")]) };
    let run = run(&pack("Invented", vec![every("first"), every("second")], &[rule]), &model, &results);
    assert_eq!(standings(&run), [("formed, Case A, pipe at end_i".into(), Some(Within)), ("formed, Case A, pipe at end_j".into(), Some(Exceeding))]);
    let values: Vec<f64> = run.evaluations.iter().map(|one| outcome(one).value.as_ref().unwrap().value).collect();
    assert_eq!(values, [50.0, 100.0]);
}

#[test]
fn an_evaluation_names_the_one_place_its_rule_reads() {
    let model = model(vec![case("case", "A", "x")]);
    let results = held(&model, &[stress("A", "pipe", 10.0), Found { location: "j", ..stress("A", "pipe", 30.0) }]);
    let at = |id, location| result_input(id, json!({
        "result_kind": "invented_stress", "entity_ref": "pipe", "location": location, "component": "total"
    }));
    let one = stress_rule("one", 100.0, &[On::Case("A")]);
    let both = Rule { formula: binary("add", read("stress"), read("far")), reads: vec!["stress", "far"], ..stress_rule("both", 100.0, &[On::Case("A")]) };
    let run = run(&pack("Invented", vec![at("stress", "i"), at("far", "j")], &[one, both]), &model, &results);
    assert_eq!(standings(&run), [("one, Case A, pipe at i".into(), Some(Within)), ("both, Case A, pipe at i and pipe at j".into(), Some(Within))]);
    assert_eq!(outcome(&run.evaluations[1]).value.as_ref().unwrap().value, 40.0);
}

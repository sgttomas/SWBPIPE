//! Read the same pack through the Engine, the window command and a new CSV file.
//! The negative magnitude is deliberately supplied. No real solve can emit a negative length.
#![cfg(feature = "native-smoke")]
mod support;
use serde_json::{Value, json};
use support::{Client, OperationNames, packet};
use swbpipe_assistant_tools::{Desktop, LiveHost};

fn pack() -> Value {
    let category = json!({"ref_id":"all","ref_type":"stress_category"});
    let mut rules = json!({
        "grammar_version":"1.1.0","metadata":{"name":"Invented limits","rule_pack_id":"trial"},
        "required_load_cases":[{"required_load_case_id":"case","model_category":"Invented static check"}],
        "load_case_mappings":[{"category_ref":category,
            "required_load_case_refs":[{"ref_id":"case","ref_type":"required_load_case"}]}],
        "required_inputs":[
            {"input_id":"length","source_kind":"solver_result","quantity_intent":{"unit_ref":"mm","dimension":"length"},
             "solver_result_ref":{"result_kind":"displacement_magnitude","entity_ref":"b"}},
            {"input_id":"base","source_kind":"owner_design_basis","quantity_intent":{"unit_ref":"MPa","dimension":"stress"},
             "supplied_value":{"value":100,"unit_ref":"MPa"}},
            {"input_id":"extra","source_kind":"owner_design_basis","quantity_intent":{"unit_ref":"ksi","dimension":"stress"},
             "supplied_value":{"value":10,"unit_ref":"ksi"}}
        ],
        "formula_declarations":[], "value_slots":[], "check_definitions":[]
    });
    let literal = |value: f64, unit: &str, dimension: &str| json!({"node":"literal",
        "quantity":{"value":value,"dimension":dimension,"unit_ref":unit}});
    let variable = |name: &str| json!({"node":"variable_ref","variable_id":name});
    let mut add = |name: &str, expr: Value, inputs: &[&str], relation: &str, limit: Option<(f64,&str,&str)>| {
        let refs = inputs.iter().map(|id| json!({"ref_id":id,"ref_type":"required_input"})).collect::<Vec<_>>();
        rules["formula_declarations"].as_array_mut().unwrap().push(json!({
            "formula_id":name,"input_refs":refs,"declaration_payload":{"expression_ast":expr}
        }));
        let mut check = json!({"check_id":name,"category_ref":category,"required_input_refs":refs,
            "formula_ref":{"ref_id":name,"ref_type":"formula"}});
        if !relation.is_empty() { check["acceptability_relation"] = json!(relation); }
        if let Some((value, unit, dimension)) = limit {
            rules["value_slots"].as_array_mut().unwrap().push(json!({"slot_id":name,
                "quantity_intent":{"dimension":dimension,"unit_ref":unit},"supplied_value":{"value":value,"unit_ref":unit}}));
            check["value_slot_refs"] = json!([{"ref_id":name,"ref_type":"value_slot"}]);
        }
        rules["check_definitions"].as_array_mut().unwrap().push(check);
    };
    let stress = |value| literal(value,"MPa","stress");
    let upper = "less_than";
    let lower = "greater_than";
    add("missing", stress(1.), &[], upper, None);
    add("impossible", variable("length"), &["length"], upper, Some((10., "mm","length")));
    let one = literal(1., "1", "dimensionless");
    add("condition", json!({"node":"compare","operator":"equal","left":one,"right":one}), &[], "", None);
    add("temperature", literal(20., "degC","temperature"), &[], upper, Some((0.,"degC","temperature")));
    for (name, value, relation, bound) in [
        ("zero_limit", 5., upper, 0.), ("negative_limit", -50., upper, -10.),
        ("below_zero", -500., upper, 100.), ("negative_lower", -5., lower, 10.),
        ("zero_lower", 0., lower, 10.), ("too_large", 1e300, upper, 1e-10), ("plain", 150., upper, 200.),
    ] {
        add(name, stress(value), &[], relation, Some((bound, "MPa","stress")));
    }
    for (name, value, relation) in [
        ("at_limit", 100., upper), ("almost", 99.99999, upper), ("inverted", 99.99999, lower),
    ] {
        add(name, stress(value), &[], relation, Some((100., "MPa","stress")));
    }
    add("converted", stress(200.), &[], upper, Some((30., "ksi","stress")));
    add("mixed", json!({"node":"binary","operator":"add","left":variable("base"),"right":variable("extra")}),
        &["base","extra"], upper, Some((200., "MPa","stress")));
    rules
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_engine_window_and_file_agree_on_every_reason_and_conversion() {
    let (session, id) = Desktop::native_smoke_impossible_magnitude().unwrap();
    let host = LiveHost::start(session.clone(), "rules", "trial").await.unwrap();
    let mut client = Client::connect(&host);
    let mut input = packet("draft", 1, json!({"target":"rule_pack","values":{"text":pack().to_string()}}));
    input["expected"]["pack"] = json!(1);
    client.call(session.window_commands().operation("write_rule_pack"), input);
    let read = packet("run", 1, json!({"solve":id,"revision":1,"query":{"limit":50}}));
    let shown = session.window("evaluate_rules", &read.to_string()).unwrap();
    assert_eq!(client.call("evaluate_rules", read), shown);
    assert_eq!(shown["rounding"], "6 significant digits, except inputs");
    let rows = shown["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 13 + 3);
    let cells = |rule: &str| &rows.iter().find(|row| row["rule_id"] == rule).unwrap()["cells"];
    assert_eq!(rows[0]["kind"], "looks_wrong");
    assert_eq!(rows.last().unwrap()["rule_id"], "missing");
    assert!(rows[0]["result"].get("outcome").is_none());
    let why = cells("impossible")[11].as_str().unwrap();
    for word in ["looks wrong", "Displacement magnitude", "-5 mm", "tip-load", "at b"] {
        assert!(why.contains(word), "{why}");
    }
    for (id, standing, reason) in [
        ("condition","Within","the rule is a condition"),
        ("temperature","Exceeding","a temperature on a scale"),
        ("zero_limit","Exceeding","limit of zero"),
        ("negative_limit","Within","negative limit"),
        ("below_zero","Within","negative value, upper limit"),
        ("negative_lower","Exceeding","negative value, lower limit"),
        ("zero_lower","Exceeding","value of zero, lower limit"),
        ("too_large","Exceeding","no one number can be given for it"),
    ] {
        assert_eq!(cells(id)[0], standing, "{}",cells(id));
        assert_eq!(cells(id)[1], format!("No ratio: {reason}"));
    }
    // Why: One ksi equals 1000 times 4.4482216152605 N divided by (0.0254 m)^2.
    let compared = cells("converted");
    assert_eq!(compared[1], "0.966918");
    assert_eq!(compared[5], "200.000");
    assert_eq!(compared[6], "MPa");
    assert_eq!(compared[8], "30.0000");
    assert_eq!(compared[9], "ksi");
    assert_eq!(compared[10], "Value compared as 29.0075 ksi");
    assert_eq!(cells("mixed")[5], "168.948");
    assert_eq!(cells("mixed")[10], "Inputs in different units were converted");
    assert_eq!(cells("mixed")[13], "base: 100 MPa; extra: 10 ksi");
    assert_eq!(cells("plain")[10], "");
    for (name, value, standing) in [
        ("at_limit", "1", "Exceeding"), ("almost", "just below 1", "Within"), ("inverted", "just above 1", "Exceeding"),
    ] {
        assert_eq!(cells(name)[1], value);
        assert_eq!(cells(name)[0], standing);
    }
    let export = packet("csv", 1, json!({"solve":id,"revision":1,"evaluated_pack":shown["pack"]["sha256"],"query":{}}));
    client.refused("save_rule_outcomes", export.clone());
    let file = std::env::temp_dir().join(format!("outcomes-{}.csv",std::process::id()));
    let receipt = session.native_smoke_save_outcomes(&export.to_string(), &|| Ok(Some(file.clone()))).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(file).unwrap();
    assert_eq!(receipt["rows"], rows.len());
    assert!(text.contains("\"Rounding\",\"6 significant digits, except inputs\""));
    let lines: Vec<_> = text.lines().collect();
    for (line, row) in lines[lines.len()-rows.len()..].iter().zip(rows) {
        let quoted = row["cells"].as_array().unwrap().iter()
            .map(|cell| format!("\"{}\"", cell.as_str().unwrap().replace('"', "\"\""))).collect::<Vec<_>>().join(",");
        assert_eq!(*line, quoted);
    }
    host.close("Done").await.unwrap();
}

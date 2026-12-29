//! Expected service values come from the model we built and its independent window readings.
use super::support::OperationNames;
use super::{Client, Desktop, packet, person, quantity};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) fn compare(client: &mut Client, session: &Desktop, name: &str, args: Value) -> Value {
    let revision = session.current().0;
    let through_tool = client.call(name, packet(name, revision, args.clone()));
    let window = person(session, name, revision, args);
    assert_eq!(through_tool, window, "{name}");
    assert_eq!(session.current().0, revision);
    through_tool
}

pub fn readings(client: &mut Client, session: &Desktop) -> BTreeSet<String> {
    let (revision, held) = session.current();
    let list = client.call("read_capabilities", packet("list", revision, json!({})));
    let commands = session.window_commands();
    for (name, entry) in list.as_object().unwrap() {
        assert_eq!(entry, &commands[name], "{name}");
    }
    let mut read = |name, args| compare(client, session, name, args);
    assert_eq!(read("read_history", json!({}))["model"], revision);
    assert_eq!(read("read_pack", json!({}))["revision"], 1);
    for (record, x) in [("a", 0.), ("b", 2.)] {
        let row = read("read_record", json!({"record":record,"revision":revision}));
        assert_eq!(row["record"]["id"], record);
        assert_eq!(
            row["record"]["fields"]["x"]["entered"]["value"],
            quantity(x, "m")
        );
        assert_eq!(row["state"], held.state_id());
    }
    let canonical = read("canonical_value", json!({"text":held.stored()}));
    assert_eq!(canonical["sha256"], held.state_id());
    assert_eq!(canonical["canonical"], held.stored());
    assert_eq!(
        read("display_numbers", json!({"numbers":[-0.0,1e-7,-123.25]})),
        json!(["0", "0.0000001", "-123.25"])
    );
    let converted = read(
        "convert_quantities",
        json!({"items":[
        {"id":"wall","value":10,"from_unit":"mm","to_unit":"m","dimension_id":"length"},
        {"id":"tip","value":-1,"from_unit":"kN","to_unit":"N","dimension_id":"force"}]}),
    );
    assert_eq!(
        converted["items"],
        json!([
        {"id":"wall","value":0.01,"unit":"m","status":"converted"},
        {"id":"tip","value":-1000.,"unit":"N","status":"converted"}])
    );
    for (e, nu, shear) in [(200., 0.25, 80e9), (210., 0.4, 75e9)] {
        let modulus = read(
            "derive_shear_modulus",
            json!({"unit":"GPa","elastic_modulus":e,"poisson_ratio":nu}),
        );
        assert_eq!(modulus["unit"], "Pa");
        assert!((modulus["value"].as_f64().unwrap() - shear).abs() < 1e-4);
    }
    let validation = read(
        "check_document",
        json!({"scope":"model","text":held.stored()}),
    );
    assert_eq!(validation["report"]["blocking"], false);
    let preview = read("preview_conditions", json!({}));
    assert_eq!(preview["revision"], revision);
    assert_eq!(preview["state"], held.state_id());
    let input = held.straight_static_input().unwrap();
    let reply = read(
        "preview_condition_source",
        json!({"text":input["model"].to_string()}),
    );
    assert_eq!(reply, preview["resolution"]);
    assert_eq!(held.stored(), session.current().1.stored());
    list.as_object()
        .unwrap()
        .iter()
        .filter(|(_, entry)| entry.get("handler").is_some())
        .map(|(name, _)| name.clone())
        .collect()
}

pub fn solved(client: &mut Client, session: &Desktop, job: &str) {
    let revision = session.current().0;
    let mut read = |name, args| compare(client, session, name, args);
    let result = read("read_results", json!({"solve":job,"revision":revision}));
    let history = read("read_project_history", json!({}));
    let recorded = &history["states"][0]["solves"][0];
    assert_eq!(recorded["solve"], job);
    assert_eq!(recorded["state"], result["state"]);
    assert_eq!(recorded["solver"], "assistant");
    let source = json!({"solve":job,"state":recorded["state"],"revision":revision});
    let warnings = read("read_project_warnings", source.clone());
    assert_eq!(warnings["identity"], source);
    assert_eq!(warnings["current"], false);
    assert_eq!(warnings["project_revision"], revision);
    assert!(warnings["warnings_of_no_case"].is_array());
    assert_eq!(result["current"], true);
    assert_eq!(result["revision"], revision);
    assert_eq!(result["state"], session.current().1.state_id());
    for (id, x) in [("a", 0.), ("b", 2.)] {
        let record = read(
            "read_solved_record",
            json!({"solve":job,"revision":revision,"record":id}),
        );
        assert_eq!(record["current"], true);
        assert_eq!(record["record"]["id"], id);
        assert_eq!(
            record["record"]["fields"]["x"]["entered"]["value"],
            quantity(x, "m")
        );
    }
    let kind = "global_nodal_displacement_y";
    let array = read(
        "read_result_array",
        json!({"solve":job,"revision":revision,"kind":kind,
        "basis":{"ref_type":"load_case","ref_id":"tip-load"}}),
    );
    assert_eq!(array["identity"]["solve"], job);
    assert_eq!(array["identity"]["revision"], revision);
    assert_eq!(array["entries"].as_array().unwrap().len(), 2);
    for entity in ["a", "b"] {
        let page = read(
            "read_result_page",
            json!({"solve":job,"revision":revision,
            "query":{"offset":0,"limit":1,"filter":{"kinds":[kind],"entities":[entity]}}}),
        );
        let saved = read("read_project_page", json!({"solve":job,"revision":revision,
            "state":result["state"],
            "query":{"offset":0,"limit":1,"filter":{"kinds":[kind],"entities":[entity]}}}));
        assert_eq!(saved["current"], false);
        assert_eq!(saved["identity"], page["identity"]);
        assert_eq!(saved["rows"], page["rows"]);
        assert_eq!(page["identity"], array["identity"]);
        assert_eq!(page["total"], 1);
        let entry = &page["rows"][0];
        assert_eq!(entry["row"]["entity_ref"], entity);
        assert_eq!(entry["row"]["basis_ref"]["ref_id"], "tip-load");
        assert_eq!(entry["row"]["unit"], "mm");
        assert!(array["entries"].as_array().unwrap().contains(entry));
        let value = entry["row"]["value"].as_f64().unwrap();
        if entity == "a" {
            assert_eq!(value, 0.);
        } else {
            assert!((value - 0.493647).abs() < 0.0000005);
        }
    }
}

pub fn discard(client: &mut Client, session: &Desktop, job: &str) {
    let revision = session.current().0;
    let discard = client.call(
        "discard_solve_preview",
        packet(
            "discard",
            revision,
            json!({"solve":job,"revision":revision}),
        ),
    );
    assert_eq!(discard["event"], "preview_discarded");
    assert_eq!(discard["solve"], job);
    client.refused(
        "read_solved_view",
        packet("gone", revision, json!({"solve":job,"revision":revision})),
    );
    let page = compare(client, session, "read_project_page", json!({"solve":job,"revision":revision,
        "state":session.current().1.state_id(),"query":{"offset":0,"limit":128}}));
    assert_eq!(page["identity"]["solve"], job);
    assert_eq!(page["current"], false);
    assert!(page.to_string().len() > 64 * 1024 / 3);

    let entry = page["rows"].as_array().unwrap().iter()
        .find(|entry| entry["row"]["id"] == "result:disp:b:uy").unwrap();
    let row = &entry["row"];
    let mut args = page["identity"].clone();
    args["ordinal"] = entry["ordinal"].clone();
    args["id"] = row["id"].clone();
    args["query"] = json!({"view":"group","kind":row["kind"],"basis":row["basis_ref"]});
    let group = compare(client, session, "read_project_drawing", args.clone());
    assert_eq!(group["identity"], page["identity"]);
    assert_eq!(group["current"], false);
    let shown = group["entries"].as_array().unwrap().iter()
        .find(|item| item["ordinal"] == entry["ordinal"]).unwrap();
    assert_eq!(shown["row"], *row);
    assert_eq!(shown["si_unit"], "m");
    assert_eq!(shown["si_shown"], "0.000493647 m");

    for offset in 0..2 {
        args["query"]["page"] = json!({"offset":offset,"limit":1});
        let part = compare(client, session, "read_project_drawing", args.clone());
        assert!(part.get("entries").is_none());
        assert_eq!(part["identity"], page["identity"]);
        assert_eq!(part["page"]["total"], 2);
        assert_eq!(
            part["page"]["array"]["entries"],
            json!([group["entries"][offset]])
        );
        assert_eq!(part["page"]["next"], json!((offset == 0).then_some(1)));
    }
    args["query"] = json!({"view":"geometry"});
    let view = compare(client, session, "read_project_drawing", args);
    assert_eq!(view["identity"], page["identity"]);
    assert_eq!(view["current"], false);
    assert_eq!(view["document"], json!(session.current().1.records()));
}

// Why: The small two-node solve fits in one answer. Add loads until its model needs a continuation.
pub fn drawing_cursor(client: &mut Client, session: &Desktop) -> Value {
    let loads: Vec<_> = (0..48).map(|i| {
        let id = format!("extra-{i}");
        json!({"id":id,"operation":"create_primitive_load","arguments":{
            "target":id,"position":8+i,"case":"tip-load",
            "values":{"node":"b","axes":"model","force_y":quantity(1.,"N")}}})
    }).collect();
    person(session, "apply_changes", session.current().0, json!({"changes":loads}));
    let revision = session.current().0;
    let (job, _) = super::solve(session, client);
    person(session, "discard_solve_preview", revision, json!({"solve":job,"revision":revision}));
    let mut args = json!({"solve":job,"state":session.current().1.state_id(),"revision":revision,
        "query":{"offset":0,"limit":1}});
    let page = person(session, "read_project_page", revision, args.clone());
    args["ordinal"] = page["rows"][0]["ordinal"].clone();
    args["id"] = page["rows"][0]["row"]["id"].clone();
    args["query"] = json!({"view":"geometry"});
    let name = "read_project_drawing";
    let view = compare(client, session, name, args.clone());
    assert_eq!(view["identity"], page["identity"]);
    assert_eq!(view["document"], json!(session.current().1.records()));
    let raw = packet("start", revision, args).to_string();
    let first = client.send(json!({"name":name,"raw":raw,"first":true}));
    let part: Value = serde_json::from_str(first["ok"].as_str().unwrap()).unwrap();
    json!({"next":part["swbpipe_page"]["next"].as_str().unwrap()})
}

pub fn historical_cursor(client: &mut Client, revision: u64, original: &Value) -> Value {
    let args = packet("historical", revision, original.clone());
    let first = client.send(json!({"name":"read_project_page","raw":args.to_string(),"first":true}));
    let reply: Value = serde_json::from_str(first["ok"].as_str().unwrap()).unwrap();
    json!({"next":reply["swbpipe_page"]["next"].as_str().unwrap()})
}

pub fn travel_and_weight(client: &mut Client, session: &Desktop) {
    let commands = session.window_commands();
    let (revision, model) = session.current();
    let change = client.call(
        commands.operation("set_field"),
        packet(
            "density",
            revision,
            json!({"record":"material","target":"material",
        "values":{"density":quantity(7850.,"kg/m^3")}}),
        ),
    );
    let heavy = session.current().1;
    let step = json!({"step":change["step"]});
    assert_ne!(model.state_id(), heavy.state_id());
    let args = json!({"case_id":"weight","label":"Invented gravity check","pipe_refs":["span"],
        "gravity":{"axis":"global_z","value":-7.0,"unit":"m/s^2"},"provenance":"Invented material"});
    let plan = compare(client, session, "generate_self_weight_operation_plan", args);
    assert_eq!(plan["status"], "ready", "{plan}");
    let source = &plan["plan"]["source_evidence"][0];
    let mass = 7850. * std::f64::consts::PI * (0.2f64.powi(2) - 0.18f64.powi(2)) / 4.;
    assert!((source["mass_kg_per_m"].as_f64().unwrap() - mass).abs() < 1e-10);
    let load = &source["generated_payload"]["magnitude"];
    assert_eq!(load["unit"], "N/m");
    assert!((load["value"].as_f64().unwrap() + 7. * mass).abs() < 1e-9);
    for (name, expected) in [("undo_change", model), ("redo_change", heavy)] {
        let at = session.current().0;
        let result = client.call(name, packet(name, at, step.clone()));
        assert_eq!(result["model"], at + 1);
        assert_eq!(session.current().1.stored(), expected.stored());
        assert_eq!(
            person(session, "read_model", at + 1, json!({}))["state"],
            expected.state_id()
        );
    }
    let at = session.current().0;
    assert_eq!(
        client.call("undo_request", packet("request", at, step))["model"],
        at + 1
    );
    let restored = person(session, "read_model", at + 1, json!({}));
    assert_eq!(restored["document"]["records"].as_array().unwrap().len(), 2);
    assert_eq!(restored["document"]["records"][0]["id"], "material");
    assert_eq!(restored["document"]["records"][1]["id"], "section");
}

// Why: Neither a changed label nor an edit to the model can explain this change of outcome.
pub fn limits(client: &mut Client, session: &Desktop, job: &str) {
    let commands = session.window_commands();
    let rule = json!({"grammar_version":"1.1.0","metadata":{"name":"Invented","rule_pack_id":"invented"},
        "required_inputs":[],"required_load_cases":[{"required_load_case_id":"case","model_category":"Invented static check"}],
        "load_case_mappings":[{"category_ref":{"ref_id":"one","ref_type":"stress_category"},
            "required_load_case_refs":[{"ref_id":"case","ref_type":"required_load_case"}]}],
        "formula_declarations":[{"formula_id":"number","input_refs":[],"declaration_payload":{"expression_ast":{
            "node":"literal","quantity":{"value":90,"dimension":"stress","unit_ref":"MPa"}}}}],
        "value_slots":[{"slot_id":"upper","quantity_intent":{"dimension":"stress","unit_ref":"MPa"},
            "supplied_value":{"value":100,"unit_ref":"MPa"}}],
        "check_definitions":[{"check_id":"limit","category_ref":{"ref_id":"one","ref_type":"stress_category"},
            "acceptability_relation":"less_than_or_equal","required_input_refs":[],
            "formula_ref":{"ref_id":"number","ref_type":"formula"},"value_slot_refs":[{"ref_id":"upper","ref_type":"value_slot"}]}]});
    let at = session.current().0;
    let edit = |pack, args| json!({"id":"change","request":"trial","expected":{"pack":pack},"arguments":args});
    let write = edit(1, json!({"target":"rule_pack","values":{"text":rule.to_string()}}));
    let step = session.window(commands.operation("write_rule_pack"), &write.to_string()).unwrap();
    let read = |client: &mut Client| {
        let before = person(session, "read_history", at, json!({}));
        let draft = person(session, "read_pack", at, json!({}));
        let result = compare(client, session, "evaluate_rules", json!({"solve":job,"revision":at,"query":{"limit":10}}));
        assert_eq!(before, person(session, "read_history", at, json!({})));
        assert_eq!(draft, compare(client, session, "read_pack", json!({})));
        assert_eq!(result["total"], 1);
        assert_eq!(result["rows"][0]["cells"][5], "90.0000");
        result
    };
    let wide = read(client);
    assert_eq!(wide["rows"][0]["kind"], "within");
    assert_eq!(wide["rows"][0]["cells"][1], "0.900000");
    client.call(commands.operation("set_rule_limit"), edit(2, json!({"target":"upper","values":{"limit":quantity(80., "MPa")}})));
    let narrow = read(client);
    assert_eq!(narrow["rows"][0]["kind"], "exceeding");
    assert_eq!(narrow["rows"][0]["cells"][1], "1.12500");
    assert_eq!(wide["identity"], narrow["identity"]);
    assert_eq!(wide["pack"]["name"], narrow["pack"]["name"]);
    assert_ne!(wide["pack"]["sha256"], narrow["pack"]["sha256"]);
    let confirm = edit(3, json!({"target":"upper","values":{"confirm":true}}));
    client.refused(commands.operation("set_rule_limit"), confirm.clone());
    let source = |client: &mut Client| compare(client, session, "read_pack", json!({}))["document"]["limits"]["upper"].clone();
    let pending = source(client);
    assert_eq!(pending["pending"], true);
    session.window(commands.operation("set_rule_limit"), &confirm.to_string()).unwrap();
    let confirmed = source(client);
    assert_eq!(confirmed["pending"], false);
    assert_eq!(confirmed["origin"], pending["origin"]);
    assert_eq!(confirmed["confirmation"]["by"], "person");
    for pack in 4..=6 {
        session.window("undo", &edit(pack, json!({})).to_string()).unwrap();
        if pack == 4 { assert_eq!(source(client), pending); }
    }
    assert_eq!(step["pack"], 2);
    assert_eq!(person(session, "read_pack", at, json!({}))["document"]["content"], Value::Null);
}

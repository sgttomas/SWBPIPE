//! Follow the same labelled load and readings through a personal rename and undo.
use super::services::compare as read;
use super::{Client, Desktop, OperationNames, packet, person, quantity};
use serde_json::{Value, json};

fn expected_names() -> Value {
    json!({
        "tip-load":{"kind":"case","name":"Main action"},
        "return-load":{"kind":"case","name":"Outlet action"},
        "a":{"kind":"node","name":"West end"},
        "b":{"kind":"node","name":"Main joint","number":"10"},
        "outlet":{"kind":"node","name":"Tail joint","number":"18"},
        "span":{"kind":"pipe","name":"Feed tube"},
        "extension":{"kind":"pipe","name":"Return tube"},
        "fixed":{"kind":"support","name":"West pedestal"}
    })
}

pub fn check(client: &mut Client, session: &Desktop, identity: &Value) {
    let job = &identity["solve"];
    let revision = identity["revision"].as_u64().unwrap();
    let names = expected_names();
    let load = json!({"return-force":{"kind":"point_load","name":"Return pull"},
        "return-load":names["return-load"],"outlet":names["outlet"]});
    let basis = json!({"ref_type":"load_case","ref_id":"return-load"});
    for current in [true, false] {
        if !current {
            let commands = session.window_commands();
            person(
                session,
                commands.operation("rename_node"),
                revision,
                json!({"target":"outlet","values":{"name":"Moved label","number":"81"}}),
            );
        }
        let at = session.current().0;
        let live = read(
            client,
            session,
            "read_record",
            json!({"revision":at,"record":"return-force"}),
        );
        let mut expected = load.clone();
        if !current {
            expected["outlet"] = json!({"kind":"node","name":"Moved label","number":"81"});
        }
        assert_eq!(live["names"], expected);
        let solved = read(
            client,
            session,
            "read_solved_record",
            json!({"solve":job,"revision":revision,"record":"return-force"}),
        );
        assert_eq!(solved["current"], current);
        assert_eq!(solved["solve"], *job);
        assert_eq!(solved["revision"], revision);
        assert_eq!(solved["state"], identity["state"]);
        assert_eq!(solved["names"], load);
        assert_eq!(solved["record"], live["record"]);
        assert_eq!(
            solved["record"]["fields"]["force_y"]["entered"]["value"],
            quantity(-750., "N")
        );

        readings(client, session, identity, current, &basis);
    }
    let absent = json!({"solve":job,"revision":revision,"kind":"variable_spring_hanger_applied_load","basis":basis});
    for tool in ["read_result_array", "read_view_array"] {
        let empty = read(client, session, tool, absent.clone());
        assert_eq!(empty["identity"], *identity);
        assert_eq!(empty["current"], false);
        assert_eq!(empty["entries"], json!([]));
        assert_eq!(empty["names"], json!({}));
    }
    person(session, "undo", revision + 1, json!({}));
}

fn readings(
    client: &mut Client,
    session: &Desktop,
    identity: &Value,
    current: bool,
    basis: &Value,
) {
    let job = &identity["solve"];
    let revision = &identity["revision"];
    let at = session.current().0;
    let names = expected_names();
    for (kind, place, component, location, unit) in [
        (
            "global_nodal_displacement_y",
            "outlet",
            "nodal_displacement_y",
            "node",
            "mm",
        ),
        (
            "element_local_bending_moment_z",
            "extension",
            "bending_moment_z",
            "midspan",
            "N*m",
        ),
        ("support_reaction_component_v2", "fixed", "Fy", "node", "N"),
    ] {
        let args = json!({"solve":job,"revision":revision,"kind":kind,"basis":basis});
        let array = read(client, session, "read_result_array", args.clone());
        let view = read(client, session, "read_view_array", args);
        let picked = view["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| {
                let row = &e["row"];
                row["entity_ref"] == place
                    && row["metadata"]["component"] == component
                    && row["metadata"]["location"] == location
            })
            .unwrap();
        let row = &picked["row"];
        assert_eq!(&row["basis_ref"], basis);
        assert_eq!(row["kind"], kind);
        assert_eq!(row["unit"], unit);
        let value = row["value"].as_f64().unwrap();
        if unit == "mm" {
            assert!(value < 0.);
            assert_eq!(picked["si_unit"], "m");
            assert_eq!(picked["si_value"], value * 0.001);
        } else {
            assert_eq!(picked["si_unit"], unit);
            assert_eq!(picked["si_value"], row["value"]);
            let expected = if unit == "N" { 750. } else { -750. * 0.5 };
            assert!((value - expected).abs() < 1e-6);
        }
        let mut query = json!({"solve":job,"revision":revision,
            "query":{"offset":0,"limit":1,"filter":{"ids":[row["id"]]}}});
        let page = read(client, session, "read_result_page", query.clone());
        query["units"] = json!("stored");
        let table = client.call("prepare_result_table", packet("table", at, query.clone()));
        let mut shown = person(session, "prepare_result_table", at, query);
        assert!(shown["selection"].is_u64());
        shown["selection"] = Value::Null;
        assert_eq!(table, shown);
        let mut all = json!({"return-load":names["return-load"]});
        for entry in array["entries"].as_array().unwrap() {
            let id = entry["row"]["entity_ref"].as_str().unwrap();
            assert_eq!(&entry["row"]["basis_ref"], basis);
            all[id] = names[id].clone();
        }
        for reply in [&array, &view, &page, &table] {
            assert_eq!(reply["identity"], *identity);
            assert_eq!(reply["current"], current);
        }
        assert_eq!(array["names"], all);
        assert_eq!(
            page["names"],
            json!({"return-load":names["return-load"], (place):names[place]})
        );
        assert_eq!(page["names"], table["names"]);
        assert_eq!(array["names"], view["names"]);
        assert_eq!(page["total"], 1);
        let entry = &page["rows"][0];
        assert!(array["entries"].as_array().unwrap().contains(entry));
        assert_eq!(entry["row"], *row);
        assert_eq!(entry["ordinal"], picked["ordinal"]);
        let printed = &table["rows"][0];
        assert_eq!(printed["ordinal"], picked["ordinal"]);
        assert_eq!(printed["value"], row["value"]);
        let cells = &printed["cells"];
        assert_eq!(cells[1], place);
        assert_eq!(cells[2], "load_case:return-load");
        assert_eq!(cells[7], unit);
        assert_eq!(
            picked["shown"],
            format!("{} {unit}", cells[6].as_str().unwrap())
        );
    }
}

pub fn paged(client: &mut Client, session: &Desktop, identity: &Value) {
    let at = session.current().0;
    let mut query = json!({"solve":identity["solve"],"revision":identity["revision"],
        "query":{"offset":0,"limit":128}});
    let mut invalid = query.clone();
    invalid["revision"] = json!(at);
    let request = packet("wrong-revision", at, invalid).to_string();
    let refusal = session.window("read_result_page", &request).unwrap_err();
    let bad = client.raw("read_result_page", &request);
    assert_eq!(bad["refused"], true);
    assert_eq!(bad["error"], refusal);

    // Why: Even a single native page can span several bounded Engine replies.
    for limit in [128, 1000] {
        query["query"]["limit"] = json!(limit);
        let answer = client.raw(
            "read_result_page",
            &packet("pages", at, query.clone()).to_string(),
        );
        let text = answer["ok"].as_str().unwrap();
        assert!(text.len() > 64 * 1024 && answer["pages"].as_u64().unwrap() > 1);
        let page: Value = serde_json::from_str(text).unwrap();
        assert_eq!(page, person(session, "read_result_page", at, query.clone()));
        assert_eq!(page["identity"], *identity);
        assert_eq!(page["current"], false);
        let total = page["total"].as_u64().unwrap() as usize;
        assert!(total > 128 && total <= 1000);
        assert_eq!(page["rows"].as_array().unwrap().len(), limit.min(total));
        assert_eq!(page["names"]["tip-load"]["name"], "Main action");
        assert_eq!(page["names"]["outlet"]["name"], "Tail joint");
        if limit == 1000 {
            assert_eq!(page["names"], expected_names());
        }
    }
}

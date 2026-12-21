//! A second member changes where the next load acts. Use support equilibrium to distinguish the cases.
use super::services::compare as read;
use super::support::OperationNames;
use super::{Client, Desktop, packet, quantity};
use serde_json::{Value, json};
use std::time::Duration;

fn addition(session: &Desktop) -> Value {
    let commands = session.window_commands();
    let mut steps = vec![];
    let mut add = |operation: &str, id: &str, args: Value| {
        steps.push(json!({"operation":operation,"id":id,"arguments":args}));
    };
    add(
        commands.operation("set_project_unit"),
        "forces",
        json!({"target":"study","values":{"display_force":"kN"}}),
    );
    add(
        commands.operation("rename_support"),
        "pedestal",
        json!({"target":"fixed","values":{"name":"West pedestal"}}),
    );
    for (id, kind, name) in [
        ("material", "material", "Main run metal"),
        ("section", "section", "Main run wall"),
        ("a", "node", "West end"),
        ("b", "node", "Main joint"),
        ("span", "pipe", "Feed tube"),
    ] {
        add(
            commands.operation("set_field"),
            id,
            json!({"target":id,"record":kind,"values":{"name":name}}),
        );
    }
    for (position,(operation,id,values)) in [
        (commands.operation("create_material"),"alloy",json!({"name":"Branch alloy","constitutive_basis":"homogeneous_isotropic_E_nu_v1",
            "elastic_modulus":quantity(120.,"GPa"),"poisson_ratio":quantity(0.27,"1")})),
        (commands.operation("create_section"),"slim",json!({"name":"Outlet wall","outside_diameter":quantity(170.,"mm"),
            "wall_thickness":quantity(8.,"mm"),"corrosion_allowance":quantity(0.,"mm")})),
        (commands.operation("create_node"),"outlet",json!({"name":"Tail joint","number":"18","x":quantity(3000.,"mm"),"y":quantity(0.,"m"),"z":quantity(0.,"m")})),
        (commands.operation("connect_pipe_run"),"extension",json!({"name":"Return tube","from_node":"b","to_node":"outlet","material":"alloy","section":"slim",
            "local_y_x":quantity(0.,"1"),"local_y_y":quantity(1.,"1"),"local_y_z":quantity(0.,"1")})),
        (commands.operation("create_load_case"),"return-load",json!({"category":"Return action","name":"Outlet action","loads":[],"pressure_regions":[]})),
        (commands.operation("create_primitive_load"),"return-force",json!({"name":"Return pull","node":"outlet","axes":"model","force_y":quantity(-750.,"N")})),
        (commands.operation("create_combination"),"difference",json!({"name":"Difference of actions","method":"algebraic"})),
        (commands.operation("create_combination_term"),"main-factor",json!({"combination":"difference","operand":"tip-load","factor":quantity(1.,"1")})),
        (commands.operation("create_combination_term"),"other-factor",json!({"combination":"difference","operand":"return-load","factor":quantity(-1.,"1")})),
    ].into_iter().enumerate() {
        let mut args=json!({"target":id,"position":position+8,"values":values});
        if operation==commands.operation("create_primitive_load") {args["case"]=json!("return-load");}
        add(operation,id,args);
    }
    json!({"changes":steps})
}

pub fn compare(client: &mut Client, session: &Desktop) -> Value {
    let (previous, first) = session.current();
    let more = packet("two-pipes", previous, addition(session));
    let preview = client.call("check_changes", more.clone());
    assert_eq!(preview["model"], previous);
    assert_eq!(session.current().1.stored(), first.stored());
    let added = client.call("apply_changes", more);
    let (revision, full) = session.current();
    assert_eq!(revision, previous + 1);
    assert_eq!(added["model"], revision);
    let visible = read(client, session, "read_model", json!({}));
    assert_eq!(
        visible["document"]["project"]["fields"]["display_force"]["entered"]["value"],
        "kN"
    );
    let record = |client: &mut Client, id: &str| {
        let found = read(
            client,
            session,
            "read_record",
            json!({"record":id,"revision":revision}),
        );
        assert_eq!(found["record"]["id"], id);
        assert_eq!(found["state"], full.state_id());
        assert_eq!(found["names"][id]["kind"], found["record"]["kind"]);
        assert_eq!(
            found["names"][id]["name"],
            found["record"]["fields"]["name"]["entered"]["value"]
        );
        assert!(
            visible["document"]["records"]
                .as_array()
                .unwrap()
                .contains(&found["record"])
        );
        found["record"].clone()
    };
    for (id, name, field, number, unit) in [
        ("material", "Main run metal", "elastic_modulus", 200., "GPa"),
        ("alloy", "Branch alloy", "elastic_modulus", 120., "GPa"),
        ("section", "Main run wall", "wall_thickness", 10., "mm"),
        ("slim", "Outlet wall", "wall_thickness", 8., "mm"),
    ] {
        let item = record(client, id);
        assert_eq!(item["fields"]["name"]["entered"]["value"], name);
        assert_eq!(
            item["fields"][field]["entered"]["value"],
            quantity(number, unit)
        );
    }
    for (id, x, unit) in [("a", 0., "m"), ("b", 2., "m"), ("outlet", 3000., "mm")] {
        assert_eq!(
            record(client, id)["fields"]["x"]["entered"]["value"],
            quantity(x, unit)
        );
    }
    for (case, load, node, force, unit) in [
        ("tip-load", "pull", "b", 1., "kN"),
        ("return-load", "return-force", "outlet", -750., "N"),
    ] {
        assert_eq!(
            record(client, case)["fields"]["loads"]["entered"]["value"],
            json!([load])
        );
        let row = record(client, load);
        assert_eq!(row["fields"]["node"]["entered"]["value"], node);
        assert_eq!(
            row["fields"]["force_y"]["entered"]["value"],
            quantity(force, unit)
        );
    }
    assert_eq!(
        record(client, "difference")["fields"]["name"]["entered"]["value"],
        "Difference of actions"
    );

    let events = session.subscribe();
    let solve = client.call(
        "solve",
        packet("second", revision, json!({"mode":"sparse_interactive"})),
    );
    let job = solve["job_id"].as_str().unwrap();
    let progress = events.recv_timeout(Duration::from_secs(40)).unwrap();
    assert_eq!(progress["event"], "progress");
    assert_eq!(progress["solve"], job);
    let result = events.recv_timeout(Duration::from_secs(40)).unwrap();
    assert_eq!(result["event"], "outcome");
    assert_eq!(result["report"]["job_id"], job);
    assert_eq!(result["report"]["state"], "completed", "{result}");
    let target = json!({"solve":job,"revision":revision});
    let at_solve = read(client, session, "read_solved_view", target.clone());
    assert_eq!(at_solve["document"], visible["document"]);
    assert_eq!(at_solve["current"], true);
    let kind = "support_reaction_component_v2";
    let mut actions = vec![];
    for (case, force, moment) in [("tip-load", -1000., -2000.), ("return-load", 750., 2250.)] {
        let basis = json!({"ref_type":"load_case","ref_id":case});
        let args = json!({"solve":job,"revision":revision,"basis":basis,"kind":kind});
        let raw = read(client, session, "read_result_array", args.clone());
        let view = read(client, session, "read_view_array", args);
        assert_eq!(
            view["identity"],
            json!({"solve":job,"revision":revision,"state":full.state_id()})
        );
        assert_eq!(view["identity"], raw["identity"]);
        let name = if case == "tip-load" {
            "Main action"
        } else {
            "Outlet action"
        };
        assert_eq!(
            view["names"],
            json!({
                (case):{"kind":"case","name":name},
                "fixed":{"kind":"support","name":"West pedestal"}
            })
        );
        assert_eq!(raw["names"], view["names"]);
        assert_eq!(view["current"], true);
        let entries = view["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 6);
        for (i, entry) in entries.iter().enumerate() {
            assert_eq!(entry["ordinal"], raw["entries"][i]["ordinal"]);
            assert_eq!(entry["row"], raw["entries"][i]["row"]);
            assert_eq!(entry["row"]["basis_ref"], basis);
            assert_eq!(entry["row"]["entity_ref"], "fixed");
            assert_eq!(entry["row"]["metadata"]["coordinate_system"], "global");
            assert_eq!(entry["row"]["metadata"]["location"], "node");
            assert!(
                entry["row"]["metadata"]["sign_convention"]
                    .as_str()
                    .unwrap()
                    .contains("support-on-pipe")
            );
        }
        for (component, amount, unit) in [("Fy", force, "N"), ("Mz", moment, "N*m")] {
            let picked = entries
                .iter()
                .find(|item| item["row"]["metadata"]["component"] == component)
                .unwrap();
            assert_eq!(picked["si_unit"], unit);
            assert!(
                (picked["si_value"].as_f64().unwrap() - amount).abs() < 1e-6,
                "{picked}"
            );
        }
        actions.push(view);
    }
    super::names::check(client, session, &actions[1]["identity"]);
    let restored = session.current().0;
    assert_eq!(restored, revision + 2);
    assert_eq!(session.current().1.stored(), full.stored());
    let old = client.call("undo", packet("restore", restored, json!({})));
    assert_eq!(old["model"], restored + 1);
    assert_eq!(session.current().1.stored(), first.stored());
    let archived = read(client, session, "read_solved_view", target.clone());
    assert_eq!(archived["current"], false);
    assert_eq!(archived["document"], visible["document"]);
    let case = &actions[1]["entries"][0]["row"]["basis_ref"]["ref_id"];
    let mut record = target.clone();
    record["record"] = case.clone();
    let original = read(client, session, "read_solved_record", record);
    assert_eq!(original["current"], false);
    assert_eq!(original["solve"], job);
    assert_eq!(original["state"], full.state_id());
    assert_eq!(original["revision"], revision);
    assert_eq!(&original["record"]["id"], case);
    assert_eq!(
        original["record"]["fields"]["name"]["entered"]["value"],
        "Outlet action"
    );
    client.refused(
        "read_record",
        packet(
            "removed",
            restored + 1,
            json!({"record":case,"revision":restored+1}),
        ),
    );
    let mut stale = actions[1].clone();
    stale["current"] = json!(false);
    let query = json!({"solve":job,"revision":revision,"kind":kind,
        "basis":{"ref_type":"load_case","ref_id":case}});
    assert_eq!(
        read(client, session, "read_view_array", query.clone()),
        stale
    );

    super::names::paged(client, session, &stale["identity"]);
    let discarded = client.call(
        "discard_solve_preview",
        packet("remove", restored + 1, target),
    );
    assert_eq!(discarded["current"], false);
    assert_eq!(discarded["solve"], job);
    client.refused("read_view_array", packet("gone", restored + 1, query));
    json!({"actions":actions,"before":revision,"after":restored+1})
}

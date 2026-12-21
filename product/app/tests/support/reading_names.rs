//! The caller must be able to name a reading without consulting a later document.
use super::{receive, support::*};

fn named_model(list: &Capabilities) -> Model {
    let session = start(list, properties());
    command(&session, None, "apply_changes", &construction()).unwrap();
    let mut model = json!(session.current().1.records());
    for row in model["records"].as_array_mut().unwrap() {
        let name = match row["id"].as_str().unwrap() {
            "case" => "Operating +Y",
            "tip" => "East outlet",
            "anchor" => "Fixed shoe",
            "pipe" => "Transfer line",
            "pull" => "Test force",
            "material" => "Alloy A",
            _ => continue,
        };
        row["fields"]["name"] = json!({"entered":{"source":row["source"], "value":name}});
    }
    Model::open(&model.to_string()).unwrap()
}

#[test]
fn a_single_load_names_its_node_and_every_case_that_uses_it() {
    let list = catalogue();
    let mut model = json!(named_model(&list).records());
    let records = model["records"].as_array_mut().unwrap();
    let mut second = records.iter().find(|r| r["id"] == "case").unwrap().clone();
    second["id"] = json!("second");
    second["fields"]["name"]["entered"]["value"] = json!("Second trial");
    records.push(second);
    let session = start(&list, Model::open(&model.to_string()).unwrap());
    let host = session.begin("client", "R").unwrap();
    for who in [None, Some(&host)] {
        let record = |id| {
            command(
                &session,
                who,
                "read_record",
                &request(json!({"record":id,"revision":1}), 1),
            )
            .unwrap()
        };
        let load = record("pull");
        assert_eq!(
            load["names"],
            json!({
                "pull":{"kind":"point_load","name":"Test force"},
                "tip":{"kind":"node","name":"East outlet"},
                "case":{"kind":"case","name":"Operating +Y"},
                "second":{"kind":"case","name":"Second trial"}
            })
        );
        assert_eq!(
            load["record"]["fields"]["force_y"]["entered"]["value"],
            q(1., "kN")
        );
        assert_eq!(
            record("material")["names"],
            json!({"material":{"kind":"material","name":"Alloy A"}})
        );
        assert_eq!(
            record("root")["names"],
            json!({"root":{"kind":"node","name":null}})
        );
    }
}

#[test]
fn pages_arrays_and_table_keep_the_names_at_solve_time_for_both_callers() {
    let list = catalogue();
    let session = start(&list, named_model(&list));
    let original = session.current().1.state_id();
    let events = session.subscribe();
    let job = command(
        &session,
        None,
        "solve",
        &request(json!({"mode":"sparse_interactive"}), 1),
    )
    .unwrap();
    let id = job["job_id"].as_str().unwrap();
    receive(&session, id, &events, "progress", 1);
    receive(&session, id, &events, "outcome", 1);
    let host = session.begin("client", "R").unwrap();
    let query = json!({"limit":1, "offset":0, "filter":{"entities":["tip"],"kinds":["global_nodal_displacement_y"]}});
    let basis = json!({"ref_type":"load_case","ref_id":"case"});
    let series = json!({"kind":"global_nodal_displacement_y","basis":basis});
    for current in [true, false] {
        if !current {
            let rename: Value = serde_json::from_str(include_str!(
                "../../../crates/operations/declarations/rename_node.json"
            ))
            .unwrap();
            command(
                &session,
                None,
                rename["name"].as_str().unwrap(),
                &request(json!({"target":"tip","values":{"name":"New outlet"}}), 1),
            )
            .unwrap();
        }
        let revision = if current { 1 } else { 2 };
        for who in [None, Some(&host)] {
            let read = |name, mut args: Value| {
                args["solve"] = json!(id);
                args["revision"] = json!(1);
                let answer = command(&session, who, name, &request(args, revision)).unwrap();
                assert_eq!(answer["current"], current, "{name}");
                assert_eq!(
                    answer.get("identity").unwrap_or(&answer)["state"],
                    original,
                    "{name}"
                );
                answer
            };
            let expected = json!({
                "tip":{"kind":"node","name":"East outlet"},
                "case":{"kind":"case","name":"Operating +Y"}
            });
            let page = read("read_result_page", json!({"query":query}));
            assert_eq!(page["names"], expected);
            let row = &page["rows"][0]["row"];
            assert_eq!(row["unit"], "mm");
            assert!(row["value"].as_f64().unwrap() > 0.);
            let table = read("prepare_result_table", json!({"query":query,"units":"si"}));
            assert_eq!(table["names"], expected);
            assert_eq!(table["rows"][0]["cells"][6], "0.000493647");
            for name in ["read_result_array", "read_view_array"] {
                let array = read(name, series.clone());
                let mut names = expected.clone();
                names["root"] = json!({"kind":"node","name":null});
                assert_eq!(array["names"], names, "{name}");
                assert!(
                    array["entries"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|e| &e["row"] == row)
                );
            }
            let force = read(
                "read_result_page",
                json!({"query":{"offset":0,"limit":1,
                "filter":{"entities":["anchor"],"family":"reaction"}}}),
            );
            assert_eq!(force["names"]["anchor"]["name"], "Fixed shoe");
            let old = read("read_solved_record", json!({"record":"pull"}));
            assert_eq!(old["names"]["tip"]["name"], "East outlet");
            let now = command(
                &session,
                who,
                "read_record",
                &request(json!({"revision":revision,"record":"pull"}), revision),
            )
            .unwrap();
            assert_eq!(
                now["names"]["tip"]["name"],
                if current { "East outlet" } else { "New outlet" }
            );
        }
    }
}

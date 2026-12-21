//! Keep the solve and every displayed reading fixed while its currency changes.
use crate::support::*;

pub fn readings(
    session: &Session<'_, ()>,
    host: &Assistant<'_, ()>,
    job: &str,
    solved: u64,
    source: &Model,
    action: &str,
    complete: bool,
) -> Value {
    let revision = session.current().0;
    let identity = json!({"solve":job,"revision":solved,"state":source.state_id()});
    let kind = "global_nodal_displacement_y";
    let query = json!({"offset":0,"limit":100,"filter":{"case":"load_case:case","kinds":[kind]}});
    let series = json!({"kind":kind,"basis":{"ref_type":"load_case","ref_id":"case"}});
    let [window, assistant] = [None, Some(host)].map(|actor| {
        let role = if actor.is_some() {
            "assistant"
        } else {
            "window"
        };
        let read = |name: &str, mut args: Value| {
            args["solve"] = json!(job);
            args["revision"] = json!(solved);
            let mut answer = command(session, actor, name, &request(args, revision))
                .unwrap_or_else(|e| panic!("{action} {role} {name}: {e}"));
            let current = answer.as_object_mut().unwrap().remove("current");
            assert_eq!(
                current,
                Some(json!(revision == solved)),
                "{action} {role} {name}"
            );
            if name == "read_solved_view" {
                assert_eq!(answer["solve"], job, "{action} {role} {name}");
                assert_eq!(answer["revision"], solved, "{action} {role} {name}");
                assert_eq!(answer["state"], source.state_id(), "{action} {role} {name}");
                assert_eq!(
                    answer["document"],
                    json!(source.records()),
                    "{action} {role} {name}"
                );
            } else {
                assert_eq!(answer["identity"], identity, "{action} {role} {name}");
            }
            answer
        };
        let shape = read("read_solved_view", json!({}));
        let page = read("read_result_page", json!({"query":query}));
        let array = read("read_result_array", series.clone());
        let view = read("read_view_array", series.clone());
        let rows = page["rows"].as_array().unwrap();
        assert_eq!(page["total"], rows.len(), "{action} {role} page");
        assert_eq!(!rows.is_empty(), complete, "{action} {role} mechanics");
        assert_eq!(page["rows"], array["entries"], "{action} {role} array");
        let drawn = view["entries"].as_array().unwrap();
        assert_eq!(drawn.len(), rows.len(), "{action} {role} drawing");
        let tables = ["stored", "si"].map(|units| {
            let mut data = read("prepare_result_table", json!({"units":units,"query":query}));
            let selection = data.as_object_mut().unwrap().remove("selection").unwrap();
            assert_eq!(
                selection.is_null(),
                actor.is_some(),
                "{action} {role} export"
            );
            let table = data["rows"].as_array().unwrap();
            assert_eq!(table.len(), rows.len(), "{action} {role} table");
            for ((item, overlay), shown) in rows.iter().zip(drawn).zip(table) {
                assert_eq!(item["ordinal"], overlay["ordinal"]);
                assert_eq!(item["ordinal"], shown["ordinal"]);
                assert_eq!(item["row"], overlay["row"]);
                assert_eq!(item["row"]["value"], shown["value"]);
                let cells = &shown["cells"];
                assert_eq!(cells[2], "load_case:case");
                assert_eq!(cells[9], kind);
                assert_eq!(cells[10], item["row"]["id"]);
                let label = if units == "si" { "si_shown" } else { "shown" };
                assert_eq!(
                    overlay[label],
                    format!(
                        "{} {}",
                        cells[6].as_str().unwrap(),
                        cells[7].as_str().unwrap()
                    )
                );
            }
            data
        });
        json!([shape, page, array, view, tables])
    });
    assert_eq!(window, assistant, "{action} callers disagree");
    window
}

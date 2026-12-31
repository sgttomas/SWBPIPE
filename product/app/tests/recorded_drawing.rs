//! A saved solve can share the new session's revision without describing its open model.
#![cfg(feature = "native-smoke")]
pub mod support;
use std::{fs, time::Duration};
use support::*;
use swbpipe_app::DocumentChoice;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Folder {
    fn choose(&self, session: &Session<'_, ()>, action: &str, expected: DocumentChoice) {
        let packet = request(json!({}), session.current().0);
        session
            .native_smoke_document(action, &packet.to_string(), &|choice| {
                assert_eq!(choice, expected);
                Ok(Some(self.0.join("Study.swbpipe")))
            })
            .unwrap();
    }
}

#[test]
fn both_callers_draw_the_recorded_support_after_it_is_deleted_and_the_project_reopens() {
    let mut token = [0; 16];
    getrandom::fill(&mut token).unwrap();
    let path = std::env::temp_dir().join(format!("drawing-{:x}", u128::from_ne_bytes(token)));
    fs::create_dir(&path).unwrap();
    let folder = Folder(path);
    let list = catalogue();
    let session = start(&list, properties());
    let mut setup = construction();
    setup["arguments"]["changes"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "id":"name", "operation":"rename_support",
            "arguments":{"target":"anchor","values":{"name":"Rack A","number":"A2"}}
        }));
    command(&session, None, "apply_changes", &setup).unwrap();
    let (revision, solved) = session.current();
    let events = session.subscribe();
    let live = |name, args| command(&session, None, name, &request(args, revision)).unwrap();
    let receipt = live("solve", json!({"mode":"sparse_interactive"}));
    let solve = receipt["job_id"].as_str().unwrap();
    let next = || wait_for_job(&session, solve, &events, Duration::from_secs(45));
    assert_eq!(next()["event"], "progress");
    assert_eq!(next()["report"]["state"], "completed");
    let basis = json!({"ref_type":"load_case","ref_id":"case"});
    let kind = "support_reaction_component_v2";
    let shape = live(
        "read_solved_view",
        json!({"solve":solve,"revision":revision}),
    );
    let group = live(
        "read_view_array",
        json!({"solve":solve,"revision":revision,"kind":kind,"basis":basis}),
    );
    assert_eq!(shape["document"], json!(solved.records()));
    assert!(
        shape["geometry"]["connections"]
            .as_array()
            .unwrap()
            .contains(&json!({"id":"anchor","kind":"support","nodes":{"node":"root"}}))
    );
    assert_eq!(group["names"]["anchor"]["name"], "Rack A");
    let id = "result:support-action:4:case:6:anchor:Fy";
    let entries = group["entries"].as_array().unwrap();
    let force = entries.iter().find(|e| e["row"]["id"] == id).unwrap();
    // Why: The only Y load is +1 kN at the tip. The anchor acts on the pipe.
    assert_eq!(force["shown"], "-1000.00 N");
    let ordinal = force["ordinal"].as_u64().unwrap();
    let other = entries.iter().find(|e| e["row"]["id"] != id).unwrap();
    let other_id = other["row"]["id"].clone();
    let other_ordinal = other["ordinal"].clone();
    live(
        &operations().operation("delete_support").unwrap().name,
        json!({"target":"anchor"}),
    );
    let edited = session.current().1;
    folder.choose(&session, "save_project", DocumentChoice::Save);
    drop(session);

    let reopened = start(&list, properties());
    folder.choose(
        &reopened,
        "open_project",
        DocumentChoice::Open { unsaved: false },
    );
    assert_eq!(reopened.current().0, revision);
    assert!(reopened.current().1.get("anchor").is_none());
    assert!(reopened.solved(solve, revision).is_err());
    let actor = reopened.begin("drawing", "R").unwrap();
    let source = json!({"solve":solve,"revision":revision,"state":solved.state_id()});
    let mut args = source.clone();
    args["query"] = json!({"offset":ordinal,"limit":1});
    let page = command(
        &reopened,
        None,
        "read_project_page",
        &request(args, revision),
    )
    .unwrap();
    assert_eq!(page["identity"], source);
    let selected = &page["rows"][0];
    assert_eq!(selected["ordinal"], ordinal);
    assert_eq!(selected["row"], force["row"]);
    let mut args = page["identity"].clone();
    args["ordinal"] = selected["ordinal"].clone();
    args["id"] = selected["row"]["id"].clone();
    for (query, mut expected) in [
        (json!({"view":"geometry"}), shape),
        (json!({"view":"group","kind":kind,"basis":basis}), group),
    ] {
        args["query"] = query;
        expected["identity"] = source.clone();
        expected["current"] = false.into();
        expected["project_revision"] = revision.into();
        expected["ordinal"] = ordinal.into();
        expected["id"] = id.into();
        for who in [None, Some(&actor)] {
            let draw = |input| {
                command(
                    &reopened,
                    who,
                    "read_project_drawing",
                    &request(input, revision),
                )
            };
            assert_eq!(draw(args.clone()).unwrap(), expected);
            if args["query"]["view"] == "group" {
                let mut part = args.clone();
                part["query"]["page"] = json!({"offset":1,"limit":2});
                let reply = draw(part.clone()).unwrap();
                assert_eq!(
                    reply["page"]["array"]["entries"],
                    json!(&expected["entries"].as_array().unwrap()[1..3])
                );
                assert_eq!(
                    reply["page"]["total"],
                    expected["entries"].as_array().unwrap().len()
                );
                assert_eq!(reply["page"]["next"], 3);
                part["ordinal"] = other_ordinal.clone();
                assert!(draw(part).is_err());
            }
            for (key, wrong) in [
                ("state", json!(edited.state_id())),
                ("revision", json!(revision + 1)),
                ("solve", json!("missing")),
                ("ordinal", other_ordinal.clone()),
                ("id", other_id.clone()),
            ] {
                let mut changed = args.clone();
                changed[key] = wrong;
                assert!(draw(changed).is_err(), "accepted mismatched {key}");
            }
        }
    }
    for query in [
        json!({"view":"geometry","path":"other"}),
        json!({"view":"group","kind":kind,"basis":{"model":false}}),
        json!({"view":"group","kind":kind,"basis":{"ref_type":"load_case","ref_id":" "}}),
        json!({"view":"group","kind":kind,"basis":{"ref_type":"","ref_id":"case"}}),
        json!({"view":"group","kind":kind,"basis":{"ref_type":"load_case","ref_id":"other"}}),
        json!({"view":"group","kind":kind,"basis":["load_case","case"]}),
        json!({"view":"group","kind":"absent","basis":basis}),
    ] {
        args["query"] = query;
        assert!(
            reopened
                .window(
                    "read_project_drawing",
                    &request(args.clone(), revision).to_string()
                )
                .is_err()
        );
    }
    assert_eq!(reopened.current().0, revision);
    assert_eq!(reopened.current().1.stored(), edited.stored());
    assert!(reopened.unsaved().is_empty());
    assert!(reopened.solved(solve, revision).is_err());
    args["query"] = json!({"view":"geometry"});
    let mut paged = args.clone();
    paged["query"] =
        json!({"view":"group","kind":kind,"basis":basis,"page":{"offset":1,"limit":2}});
    let previous = request(paged.clone(), revision).to_string();
    let stale = request(args.clone(), revision).to_string();
    folder.choose(
        &reopened,
        "open_project",
        DocumentChoice::Open { unsaved: false },
    );
    assert!(reopened.window("read_project_drawing", &stale).is_err());
    let again = request(args, revision + 1).to_string();
    assert!(actor.call("read_project_drawing", &again).is_err());
    assert!(reopened.window("read_project_drawing", &previous).is_err());
    let next = request(paged, revision + 1).to_string();
    assert!(actor.call("read_project_drawing", &next).is_err());
    let fresh = reopened.begin("drawing", "R").unwrap();
    let slice = fresh.call("read_project_drawing", &next).unwrap();
    assert_eq!(slice["project_revision"], revision + 1);
    assert_eq!(slice["identity"], source);
    assert_eq!(slice["current"], false);
    let view = fresh.call("read_project_drawing", &again).unwrap();
    assert_eq!(view["project_revision"], revision + 1);
    assert_eq!(view["identity"], source);
    assert_eq!(view["current"], false);
}

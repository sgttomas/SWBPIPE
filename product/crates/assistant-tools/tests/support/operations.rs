//! Independent input records for the examples published by the installed list.
use super::support::{numeric_values, OperationNames};
use super::{Client, packet, prepared::prepared};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use swbpipe_assistant_tools::LiveHost;

fn assistant_source(person: &Value) -> Value {
    assert_eq!(person["author"], "person");
    assert_eq!(person["pending"], false);
    let mut expected = person.clone();
    expected["author"] = json!("assistant");
    expected["pending"] = json!(true);
    if person["origin"]["kind"] == "entered" {
        expected["origin"]["kind"] = json!("entered_by_assistant");
    }
    expected
}

fn compare_documents(
    name: &str,
    effect: &Value,
    args: &Value,
    first: &Value,
    assistant: &Value,
    person: &Value,
) {
    let mut expected = person.clone();
    let check = |row: &mut Value| {
        let id = row["id"].clone();
        let previous = record(first, &id);
        let observed = record(assistant, &id).unwrap();
        if let Some(original) = previous {
            assert_eq!(
                original["source"], row["source"],
                "{name} record source {id}"
            );
        } else if observed["source"] != row["source"] {
            row["source"] = assistant_source(&row["source"]);
        }
        for (key, slot) in row["fields"].as_object_mut().unwrap() {
            let Some(entry) = slot.get_mut("entered") else {
                continue;
            };
            let before = previous.map(|r| &r["fields"][key]["entered"]);
            let after = &observed["fields"][key]["entered"];
            if effect["action"] == "confirm"
                && args["target"] == id
                && args["field"] == key.as_str()
            {
                let prior = before.unwrap();
                assert_eq!(prior["source"]["pending"], true);
                let mut confirmed = prior.clone();
                confirmed["source"]["pending"] = json!(false);
                confirmed["source"]["confirmation"] = json!({"by":"person","change":name});
                assert_eq!(*entry, confirmed);
                *entry = prior.clone();
            } else if before.is_some_and(|b| b["value"] == entry["value"]) {
                let mut prior = before.unwrap().clone();
                if args["target"] == id && args["field"] == key.as_str() {
                    match effect["action"].as_str().unwrap() {
                        "note" => prior["source"]["note"] = args["note"].clone(),
                        "remove_note" => {
                            prior["source"].as_object_mut().unwrap().remove("note");
                        }
                        _ => {}
                    }
                }
                assert_eq!(*entry, prior, "{name} unchanged {id} {key}");
            } else if after["source"] != entry["source"] {
                entry["source"] = assistant_source(&entry["source"]);
            }
        }
    };
    check(&mut expected["project"]);
    for row in expected["records"].as_array_mut().unwrap() {
        check(row);
    }
    assert_eq!(*assistant, expected, "{name}");
}

fn record<'a>(document: &'a Value, id: &Value) -> Option<&'a Value> {
    std::iter::once(&document["project"])
        .chain(document["records"].as_array().unwrap())
        .find(|r| &r["id"] == id)
}

pub async fn exercise() -> BTreeSet<String> {
    let app = prepared();
    let window = prepared();
    let direct = prepared();
    let original = app.current().1;
    assert_eq!(original.stored(), window.current().1.stored());
    let first: Value = serde_json::from_str(original.stored()).unwrap();
    let list = app.window_commands();
    let control = direct.begin("model", "trial").unwrap();
    let bridge = LiveHost::start(app.clone(), "model", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&bridge);
    let catalogue = client.call(
        "read_capabilities",
        packet("list", app.current().0, json!({})),
    );
    let expected: BTreeSet<_> = catalogue
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, entry)| entry.get("operation").is_some())
        .map(|(key, _)| key.clone())
        .collect();
    let mut observed = BTreeSet::new();
    for (name, item) in list
        .iter()
        .filter(|(_, item)| item.get("operation").is_some())
    {
        if item["operation"]["action"] == "other" {
            observed.insert(name.clone());
            continue;
        }
        let revision = app.current().0;
        let args = &item["example"];
        let call = packet(name, revision, args.clone());
        client.refused(name, packet(name, revision - 1, args.clone()));
        assert_eq!(app.current().0, revision);
        let actual = client.call(name, call.clone());
        let expected = control.call(name, &call.to_string()).unwrap();
        let local = window.window(name, &call.to_string()).unwrap();
        assert_eq!(actual, expected, "{name}");
        assert_eq!(actual["model"], revision + 1, "{name}");
        assert_eq!(local["model"], actual["model"]);
        assert_eq!(actual["changes"].as_array().unwrap().len(), 1);
        let change = &actual["changes"][0];
        assert_eq!(change["operation"], name.as_str());
        assert_eq!(change["author"], "assistant");
        assert_eq!(change["request"], "trial");
        assert_eq!(local["changes"][0]["author"], "person");
        let current = app.current().1;
        assert_eq!(current.stored(), direct.current().1.stored(), "{name}");
        let contents: Value = serde_json::from_str(current.stored()).unwrap();
        let other: Value = serde_json::from_str(window.current().1.stored()).unwrap();
        compare_documents(name, &item["operation"], args, &first, &contents, &other);
        let read = packet("read", revision + 1, json!({}));
        let visible = app.window("read_model", &read.to_string()).unwrap();
        assert_eq!(
            numeric_values(&visible["document"]),
            numeric_values(&contents),
            "{name}"
        );
        assert_eq!(client.call("read_model", read), visible, "{name}");
        let found = record(&contents, &args["target"]);
        if item["operation"]["action"] == "delete" {
            assert!(found.is_none(), "{name}");
        } else {
            let target = found.unwrap_or_else(|| panic!("missing target for {name}"));
            if let Some(values) = args["values"].as_object() {
                for (key, value) in values {
                    assert_eq!(
                        numeric_values(&target["fields"][key]["entered"]["value"]),
                        numeric_values(value),
                        "{name} {key}"
                    );
                }
            }
        }
        let rewind = packet("reset", revision + 1, json!({}));
        assert_eq!(
            client.call("undo", rewind.clone()),
            control.call("undo", &rewind.to_string()).unwrap()
        );
        window.window("undo", &rewind.to_string()).unwrap();
        for session in [&app, &direct, &window] {
            assert_eq!(session.current().0, revision + 2);
            assert_eq!(session.current().1.stored(), original.stored(), "{name}");
        }
        observed.insert(name.clone());
    }
    assert_eq!(observed, expected);
    // Why: An edit of the open pack counts the pack's own revision and leaves the model as it is.
    let model = app.current().0;
    let of_pack = |name: &str, pack: u64, args: &Value| {
        json!({"id":name,"request":"trial","expected":{"model":model,"pack":pack},"arguments":args})
    };
    let read = |session: &swbpipe_app::Session<'_, swbpipe_app::WorkingPack>| {
        session.window("read_pack", &json!({"id":"read","request":"trial","arguments":{}}).to_string()).unwrap()
    };
    let slot = json!({"value_slots":[{"slot_id":"limit-1","quantity_intent":{"dimension":"stress","unit_ref":"MPa"}}]});
    let begun = of_pack("begin", 1, &json!({"target":"rule_pack","values":{"text":slot.to_string()}})).to_string();
    for session in [&app, &direct, &window] {
        session.window(list.operation("write_rule_pack"), &begun).unwrap();
    }
    let mut pack = 2;
    for (name, item) in list.iter().filter(|(_, item)| item["operation"]["action"] == "other") {
        let before = read(&app);
        client.refused(name, of_pack(name, pack - 1, &item["example"]));
        let call = of_pack(name, pack, &item["example"]);
        let actual = client.call(name, call.clone());
        assert_eq!(actual, control.call(name, &call.to_string()).unwrap(), "{name}");
        let local = window.window(name, &call.to_string()).unwrap();
        assert_eq!((&actual["changes"][0]["author"], &local["changes"][0]["author"]), (&json!("assistant"), &json!("person")));
        assert_eq!(read(&app), read(&direct), "{name}");
        assert_eq!(read(&app)["document"]["content"], read(&window)["document"]["content"], "{name}");
        assert_ne!(read(&app)["document"], before["document"], "{name}");
        let rewind = of_pack("reset", pack + 1, &json!({}));
        client.call("undo", rewind.clone());
        control.call("undo", &rewind.to_string()).unwrap();
        window.window("undo", &rewind.to_string()).unwrap();
        pack += 2;
        for session in [&app, &direct, &window] {
            assert_eq!(read(session)["document"]["content"], before["document"]["content"], "{name}");
            assert_eq!((session.current().0, session.current().1.stored()), (model, original.stored()), "{name}");
        }
    }
    assert!(observed.len() >= 62);
    bridge.close("editor replay complete").await.unwrap();
    control.end("done").unwrap();
    observed
}

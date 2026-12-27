#[cfg(feature = "native-smoke")]
#[path = "support/attributes.rs"]
mod attributes;
#[path = "support/engineering.rs"]
mod engineering;
#[path = "support/operations.rs"]
mod operations;
#[path = "support/prepared.rs"]
mod prepared;
mod support;
use support::{Client, desktop, packet};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn advertised_operations_reach_the_held_model_via_engine() {
    let names = operations::exercise().await;
    println!("Exercised {} installed operations", names.len());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn both_callers_can_save_a_pair_and_answer_it_later() {
    use serde_json::{Value, json};
    use support::OperationNames;
    use swbpipe_assistant_tools::LiveHost;

    let app = prepared::prepared();
    let commands = app.window_commands();
    let create = commands.operation("create_support_choice");
    let use_offer = commands.operation("use_offered_value");
    let host = LiveHost::start(app.clone(), "model", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&host);
    let tools = client.send(json!({"list":true}));
    let schemas = tools["ok"].as_array().unwrap().iter();
    let args = schemas
        .filter_map(|tool| {
            let schema = &tool["inputSchema"];
            if tool["name"] == create {
                schema["properties"].get("arguments")
            } else {
                schema["oneOf"]
                    .as_array()?
                    .iter()
                    .find_map(|branch| branch["properties"].get(create))
            }
        })
        .collect::<Vec<_>>();
    let [schema] = args.as_slice() else {
        panic!("Expected one creation schema")
    };
    let offered = &schema["properties"]["unanswered"]["const"];
    assert_eq!(offered, "behaviour");
    assert_eq!(commands[create]["operation"]["unanswered"], *offered);
    let mut args =
        json!({"target":"chosen","position":1,"values":{"case":"case","support":"example-spring"}});
    let read = |client: &mut Client| {
        ["read_model", "read_history"]
            .map(|name| client.call(name, json!({"id":"read","request":"trial","arguments":{}})))
    };
    let before = read(&mut client);
    let revision = app.current().0;
    let blank = packet("blank", revision, args.clone());
    client.refused(create, blank.clone());
    assert!(app.window(create, &blank.to_string()).is_err());
    assert_eq!(read(&mut client), before);

    args["unanswered"] = offered.clone();
    let save = packet("save", revision, args);
    let answer = json!({"target":"chosen","field":offered});
    for assistant in [true, false] {
        let invoke = |client: &mut Client, name: &str, input: Value| {
            if assistant {
                client.call(name, input)
            } else {
                app.window(name, &input.to_string()).unwrap()
            }
        };
        let mut input = save.clone();
        input["expected"]["model"] = json!(app.current().0);
        let saved = invoke(&mut client, create, input);
        let actor = if assistant { "assistant" } else { "person" };
        assert_eq!(saved["changes"][0]["author"], actor);
        let pending = read(&mut client);
        let row = &pending[0]["document"]["records"][1];
        assert_eq!(row["id"], "chosen");
        assert_eq!(row["fields"]["behaviour"], json!({"offered":"as_designed"}));
        assert_eq!(
            row["fields"]["support"]["entered"]["source"]["pending"],
            assistant
        );
        let stale = packet("stale", app.current().0 - 1, answer.clone());
        client.refused(use_offer, stale.clone());
        assert!(app.window(use_offer, &stale.to_string()).is_err());
        assert_eq!(read(&mut client), pending);
        invoke(
            &mut client,
            use_offer,
            packet("choose", app.current().0, answer.clone()),
        );
        let entered =
            &read(&mut client)[0]["document"]["records"][1]["fields"]["behaviour"]["entered"];
        assert_eq!(entered["value"], "as_designed");
        assert_eq!(entered["source"]["origin"]["kind"], "proposed");
        assert_eq!(entered["source"]["author"], actor);
        assert_eq!(entered["source"]["pending"], assistant);
        for expected in [&pending, &before] {
            app.window(
                "undo",
                &packet("undo", app.current().0, json!({})).to_string(),
            )
            .unwrap();
            assert_eq!(read(&mut client)[0]["document"], expected[0]["document"]);
        }
    }
    host.close("complete").await.unwrap();
}

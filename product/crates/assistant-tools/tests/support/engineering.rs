//! Exercise original number tokens before the assistant and window turn them into typed quantities.
use super::support::OperationNames;
use super::{Client, desktop, packet, prepared};
use serde_json::{Value, json};
use swbpipe_assistant_tools::LiveHost;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn canonical_readings_have_the_engineering_bytes_and_hash_on_both_layers() {
    let session = desktop();
    let host = LiveHost::start(session.clone(), "numbers", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&host);
    for (raw, expected, hash) in [
        (
            r#" { "z" : 2.0, "a" : [ 0e999 , -0 , 1e20 , 1.0e80 ] } "#,
            r#"{"a":[0,-0.0,100000000000000000000,1e+80],"z":2}"#,
            "e866e9da46904692a4e5e21f66f94126d6224ee2749418d96d25989dda7fc11f",
        ),
        (
            "[9007199254740991,9007199254740992,9007199254740993,9.007199254740994e15,-9007199254740994,5e-324]",
            "[9007199254740991,9007199254740992,9007199254740992,9007199254740994,-9007199254740994,5e-324]",
            "e25a9ba6340692c89f4c8a1aa6534c82315da21a986d7fab1c49b7be6e9e298b",
        ),
    ] {
        let call = packet("canonical", 1, json!({"text":raw}));
        let value = client.call("canonical_value", call.clone());
        assert_eq!(
            value,
            session
                .window("canonical_value", &call.to_string())
                .unwrap()
        );
        assert_eq!(value["canonical"], expected);
        assert_eq!(value["sha256"], hash);
    }
    assert_eq!(session.current().0, 1);
    host.close("finished").await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn factors_round_once_and_equal_spellings_produce_the_same_model_hash() {
    let session = prepared::prepared();
    let host = LiveHost::start(session.clone(), "factors", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&host);
    let initial = session.current().1;
    let commands = session.window_commands();
    let name = commands.operation("create_combination_term");
    let mut args = commands[name]["example"].clone();
    args["values"]["factor"]["value"] = json!("NUMBER");
    for by_tool in [true, false] {
        for (expected, forms) in [
            ("1e+80", ["1e80", "10.0000e79"]),
            ("-1e+80", ["-0.1e81", "-1e80"]),
            (
                "9007199254740991",
                ["9007199254740991", "9007199254740991.0"],
            ),
            ("9007199254740992", ["9007199254740992", "9007199254740993"]),
            (
                "9007199254740994",
                ["9007199254740994", "9.007199254740994e15"],
            ),
            ("-0.0", ["-0", "-0e-300"]),
        ] {
            let mut previous = None;
            for token in forms {
                let at = session.current().0;
                let start = packet("hard-factor", at, args.clone())
                    .to_string()
                    .replace("\"NUMBER\"", token);
                if by_tool {
                    let reply = client.raw(name, &start);
                    assert!(reply.get("ok").is_some(), "{token}: {reply}");
                } else {
                    session.window(name, &start).unwrap();
                }
                let (now, held) = session.current();
                assert_eq!(now, at + 1);
                let read = packet(
                    "inspect",
                    now,
                    json!({"revision":now,"record":"second-term"}),
                );
                let actual = client.call("read_record", read.clone());
                assert_eq!(
                    actual,
                    session.window("read_record", &read.to_string()).unwrap()
                );
                let factor = &actual["record"]["fields"]["factor"]["entered"]["value"];
                assert_eq!(factor["unit"], "1");
                assert_eq!(
                    factor["value"].as_f64().unwrap().to_bits(),
                    token.parse::<f64>().unwrap().to_bits()
                );
                assert_eq!(actual["state"], held.state_id());
                let bytes = format!(r#""unit":"1","value":{expected}}}"#);
                assert!(
                    held.stored().contains(&bytes),
                    "{token} should be stored as {expected}"
                );
                if let Some((canonical, id)) = previous {
                    assert_eq!(held.stored(), canonical);
                    assert_eq!(held.state_id(), id);
                }
                previous = Some((held.stored().to_owned(), held.state_id().to_owned()));
                let undo = packet("reset", now, Value::Object(Default::default()));
                if by_tool {
                    client.call("undo", undo);
                } else {
                    session.window("undo", &undo.to_string()).unwrap();
                }
                assert_eq!(session.current().1.stored(), initial.stored());
            }
        }
    }
    host.close("finished").await.unwrap();
}

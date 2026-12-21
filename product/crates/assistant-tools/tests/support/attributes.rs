//! Opaque file bytes belong to the original fitting or pipe through both model interfaces.
use super::support::OperationNames;
use super::{Client, desktop, packet, prepared};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use swbpipe_app::{Desktop, DocumentChoice as ModelChoice};
use swbpipe_assistant_tools::LiveHost;

struct Specimen(PathBuf);

impl Drop for Specimen {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn attributes(id: &str) -> Value {
    json!([{"id":format!("{id}-drawing"),"kind":"numbered","file":"Example.pcf",
        "source_record":format!("PIPE {id}"),"key":"ATTRIBUTE3","bytes":b"\tATTRIBUTE3  16 \r\n"},
        {"id":format!("{id}-note"),"kind":"free_text","file":"Example.pcf",
        "source_record":format!("PIPE {id}"),"key":"NOTE","bytes":b"\t AS BUILT \0\xff\r\n"}])
}

fn from_file() -> (Specimen, Desktop) {
    let mut document: Value =
        serde_json::from_str(prepared::prepared().current().1.stored()).unwrap();
    for row in document["records"].as_array_mut().unwrap() {
        let id = row["id"].as_str().unwrap();
        if matches!(id, "leg-in" | "leg-out") {
            row["kept"] = attributes(id);
        }
    }
    let folder = std::env::temp_dir().join(format!("swbpipe-attributes-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    let specimen = Specimen(folder);
    let model = specimen.0.join("Example.json");
    fs::write(&model, document.to_string()).unwrap();
    let session = desktop();
    session
        .native_smoke_document(
            "open_model",
            &packet("open", 1, json!({})).to_string(),
            &|choice| {
                assert_eq!(choice, ModelChoice::Open { unsaved: false });
                Ok(Some(model.clone()))
            },
        )
        .unwrap();
    (specimen, session)
}

fn read(client: &mut Client, session: &Desktop) -> Value {
    let (revision, model) = session.current();
    let req = packet("read", revision, json!({}));
    let tool = client.call("read_model", req.clone());
    assert_eq!(
        tool,
        session.window("read_model", &req.to_string()).unwrap()
    );
    assert_eq!(tool["state"], model.state_id());
    let records = &tool["document"]["records"];
    for id in ["leg-in", "leg-out", "tail", "new-leg-in", "new-leg-out"] {
        let Some(row) = records
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == id)
        else {
            continue;
        };
        let single = packet("detail", revision, json!({"revision":revision,"record":id}));
        let found = client.call("read_record", single.clone());
        assert_eq!(
            found,
            session.window("read_record", &single.to_string()).unwrap()
        );
        assert_eq!(found["record"], *row);
    }
    records.clone()
}

fn act(session: &Desktop, client: &mut Client, by_tool: bool, name: &str, args: Value) {
    let at = session.current().0;
    let change = packet("edit", at, args);
    let answer = if by_tool {
        client.call(name, change)
    } else {
        session.window(name, &change.to_string()).unwrap()
    };
    assert_eq!(answer["model"], at + 1);
}

fn retained(records: &Value, id: &str) -> Value {
    records
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id)
        .unwrap()["kept"]
        .clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_two_layers_keep_original_source_associations_through_edits_and_undo() {
    let (folder, session) = from_file();
    let file = folder.0.join("Example.json");
    let original = fs::read(&file).unwrap();
    let bridge = LiveHost::start(session.clone(), "associations", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&bridge);
    let before = read(&mut client, &session);
    let initial = session.current().1;
    let commands = session.window_commands();
    for id in ["leg-in", "leg-out"] {
        assert_eq!(retained(&before, id), attributes(id));
    }
    for args in [
        json!({"record":"pipe","target":"leg-in","values":{"kept":"altered"}}),
        json!({"record":"pipe","target":"leg-in","remove":["kept"]}),
        json!({"record":"pipe","target":"leg-in","kept":attributes("leg-out"),"values":{"name":"new"}}),
    ] {
        let attempt = packet("forbidden", 2, args);
        client.refused(commands.operation("set_field"), attempt.clone());
        assert!(
            session
                .window(commands.operation("set_field"), &attempt.to_string())
                .is_err()
        );
        assert_eq!(session.current().0, 2);
        assert_eq!(session.current().1.stored(), initial.stored());
    }
    let ids = ["leg-in", "leg-out", "turn", "turn-far", "origin"];
    let mut copy = json!({"target":"leg-in","run":{"mode":"copy","pipes":["leg-in","leg-out"],
        "transform":{"kind":"translate","translation":{"x":0,"y":0,"z":5,"unit":"m"}}}});
    for id in ids {
        copy["run"]["identities"][id] = json!(format!("new-{id}"));
    }
    for by_tool in [true, false] {
        for (name, args) in [
            (
                commands.operation("set_field"),
                json!({"record":"pipe","target":"leg-in","values":{"name":"North leg"}}),
            ),
            (
                commands.operation("split_pipe_run"),
                commands[commands.operation("split_pipe_run")]["example"].clone(),
            ),
            (commands.operation("transform_pipe_run"), copy.clone()),
            (
                commands.operation("delete_pipe_run"),
                json!({"target":"leg-in"}),
            ),
        ] {
            act(&session, &mut client, by_tool, name, args);
            let after = read(&mut client, &session);
            assert_eq!(retained(&after, "leg-out"), attributes("leg-out"));
            if name == commands.operation("delete_pipe_run") {
                assert!(
                    after
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|r| r["id"] != "leg-in")
                );
                assert!(!after.to_string().contains("leg-in-drawing"));
            } else {
                assert_eq!(retained(&after, "leg-in"), attributes("leg-in"));
            }
            if name == commands.operation("split_pipe_run") {
                let mut tail = attributes("leg-in");
                for a in tail.as_array_mut().unwrap() {
                    a["id"] = json!(format!("tail:{}", a["id"].as_str().unwrap()));
                }
                assert_eq!(retained(&after, "tail"), tail);
                assert!(retained(&after, "join").is_null());
            }
            if name == commands.operation("transform_pipe_run") {
                for id in ids {
                    assert!(retained(&after, &format!("new-{id}")).is_null());
                }
            }
            act(&session, &mut client, by_tool, "undo", json!({}));
            assert_eq!(read(&mut client, &session), before);
            assert_eq!(session.current().1.stored(), initial.stored());
        }
    }
    bridge.close("finished").await.unwrap();
    assert_eq!(fs::read(file).unwrap(), original);
}

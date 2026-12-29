//! The actual contained client can read only the instances the person keeps open.
use super::{Client, LiveHost, Value, assert_listener_closed, desktop, json, packet};
use std::{fs, path::PathBuf};

const READ: &str = "read_open_library";
const OPEN: &str = "open_library_for_use";
const CLOSE: &str = "release_library";

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn read(query: Value) -> Value {
    packet("read", 1, json!({"query":query}))
}

fn first(client: &mut Client, query: Value) -> Value {
    let wire = client.send(json!({"name":READ,"raw":read(query).to_string(),"first":true}));
    let text = wire["ok"].as_str().unwrap_or_else(|| panic!("{wire}"));
    assert!(text.len() < 64 * 1024 / 3);
    let answer: Value = serde_json::from_str(text).unwrap();
    assert!(answer.get("swbpipe_page").is_none());
    answer
}

fn collect(client: &mut Client, mut query: Value) -> Value {
    let mut text = String::new();
    loop {
        let page = first(client, query.clone());
        assert_eq!(page["instance"], query["instance"]);
        assert_eq!(page["offset"], text.len());
        let part = page["text"].as_str().unwrap();
        assert!(!part.is_empty());
        text.push_str(part);
        if page["next"].is_null() {
            break;
        }
        assert_eq!(page["next"], text.len());
        query["offset"] = page["next"].clone();
    }
    serde_json::from_str(&text).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_tool_has_no_file_authority_and_no_cached_tail_after_release_or_stop() {
    let window = desktop();
    let old = LiveHost::start(window.clone(), "room", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&old);
    let offer = client.send(json!({"list":true}));
    let tools = offer["ok"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == READ));
    for name in [OPEN, CLOSE, "open_library"] {
        assert!(tools.iter().all(|t| t["name"] != name));
        client.refused(name, packet("file", 1, json!({})));
    }
    let dir = Folder(std::env::temp_dir().join(format!("library-engine-{}", std::process::id())));
    fs::create_dir(&dir.0).unwrap();
    let path = dir.0.join("Stock.json");
    let name = "🪶".repeat(18000);
    let note = "\"\\\0\n🪶".repeat(6000);
    let version = "\"\u{1b}".repeat(3500);
    let source = json!({"version":version,"records":{
       (name.clone()):{"kind":"section","values":{"wall_thickness":{"value":0.25,"unit":"in","source":note}}},
       "Plover":{"kind":"hanger","family":"variable_spring_hanger","values":{
           "spring_stiffness":{"value":7100,"unit":"N/m","source":"Invented spring","dof":"UY"}}},
       "Broken":null
    }});
    fs::write(&path, source.to_string()).unwrap();
    let choose = |command| {
        window
            .native_smoke_source(command, &packet("pick", 1, json!({})).to_string(), &|| {
                Ok(Some(path.clone()))
            })
            .unwrap()
    };
    let inspect = choose("open_library");
    assert!(first(&mut client, json!({})).is_null());
    let open = choose(OPEN);
    fs::remove_file(&path).unwrap();
    let id = &open["instance"];
    let summary = first(&mut client, json!({}));
    assert_eq!(summary["instance"], *id);
    assert_eq!(summary["records"], 2);
    assert_eq!(summary["unreadable"], 1);
    assert_eq!(summary["next"], Value::Null);
    let all = json!({"instance":id,"offset":0});
    let page = first(&mut client, all.clone());
    let next = page["next"].as_u64().unwrap();
    let joined = collect(&mut client, all.clone());
    assert_eq!(joined, open);
    assert_eq!(joined["records"], inspect["records"]);
    assert_eq!(joined["unreadable"][0]["name"], "Broken");
    assert_eq!(joined["version"], version);
    assert_eq!(joined["file"], "Stock.json");
    assert!(!joined.to_string().contains(dir.0.to_str().unwrap()));
    let long = collect(&mut client, json!({"instance":id,"offset":0,"ordinal":1}));
    assert_eq!(long["name"], name);
    assert_eq!(long["values"][0]["source"], note);
    assert_eq!(long["values"][0]["unit"], "in");
    let rate = collect(
        &mut client,
        json!({"instance":id,"offset":0,"record":"Plover"}),
    );
    assert_eq!(
        rate["values"][0],
        json!({"field":"spring_stiffness","value":7100.0,"unit":"N/m","source":"Invented spring","dof":"UY"})
    );
    client.refused(
        READ,
        read(json!({"instance":id,"record":"Broken","offset":0})),
    );
    let release = packet("release", 1, json!({"instance":id}));
    client.refused(CLOSE, release.clone());
    assert_eq!(first(&mut client, all.clone()), page);
    window.window(CLOSE, &release.to_string()).unwrap();
    client.refused(READ, read(json!({"instance":id,"offset":next})));
    client.refused(READ, read(all));
    assert!(first(&mut client, json!({})).is_null());
    fs::write(&path, source.to_string()).unwrap();
    let reopened = choose(OPEN);
    assert_ne!(reopened["instance"], *id);
    let page = first(
        &mut client,
        json!({"instance":reopened["instance"],"offset":0}),
    );
    window
        .window(
            "stop_request",
            &packet("stop", 1, json!(old.key())).to_string(),
        )
        .unwrap();
    client.refused(
        READ,
        read(json!({"instance":reopened["instance"],"offset":page["next"]})),
    );
    // Why: After a successful discovery the endpoint still reports it until asynchronous closure.
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while old.endpoint().wait_for_discovery().await.is_ok() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("Stop must close the discovered listener");
    assert_listener_closed(&old, &mut client).await;
    assert!(old.close("after stop").await.is_err());
}

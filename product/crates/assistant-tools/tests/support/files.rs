//! Personal file controls run in their own process after the tool-only trial has ended.
use super::{Client, Desktop, ModelChoice, Path, packet, person};
use serde_json::{Value, json};
use std::fs;

pub fn discard(client: &mut Client, session: &Desktop, solve: &str) {
    let revision = session.current().0;
    let target = json!({"solve":solve,"revision":revision});
    let mut args = target.clone();
    args["query"] = json!({"offset":0,"limit":128});
    let page = packet("results", revision, args);
    let first = client.send(json!({"name":"read_result_page","raw":page.to_string(),"first":true}));
    let reply: Value = serde_json::from_str(first["ok"].as_str().unwrap()).unwrap();
    let next = reply["swbpipe_page"]["next"].as_str().unwrap();
    let discarded = person(session, "discard_solve_preview", revision, target);
    assert_eq!(discarded["solve"], solve);
    assert!(session.solved(solve, revision).is_err());
    let late = client.raw("read_result_page", &json!({"next":next}).to_string());
    assert_eq!(late["refused"], true);
    assert_eq!(late["error"], "The solve is no longer held.");
    client.refused("read_result_page", page);
    assert_eq!(
        client.call("read_model", packet("still-open", revision, json!({})))["revision"],
        revision
    );
}

pub fn save(client: &mut Client, session: &Desktop, solve: &str, folder: &Path) -> Value {
    let (rev, held) = session.current();
    let model = folder.join("Prepared model.json");
    let table = folder.join("Selected displacements.csv");
    assert!(!model.exists() && !table.exists());
    let source = client.call("read_model", packet("model", rev, json!({})));
    let prepared = client.call(
        "canonical_value",
        packet(
            "prepare",
            rev,
            json!({"text":source["document"].to_string()}),
        ),
    );
    assert_eq!(prepared["canonical"], held.stored());
    assert_eq!(prepared["sha256"], source["state"]);
    let saving = packet("save", rev, json!({}));
    client.refused("save_model", saving.clone());
    assert!(!model.exists());
    let written = session
        .native_smoke_document("save_model", &saving.to_string(), &|choice| {
            assert_eq!(choice, ModelChoice::Save);
            Ok(Some(model.clone()))
        })
        .unwrap();
    assert_eq!(written["file"]["state"], source["state"]);
    assert_eq!(
        fs::read(&model).unwrap(),
        prepared["canonical"].as_str().unwrap().as_bytes()
    );

    let mut pages = Vec::new();
    let mut selection = None;
    for offset in [0, 2] {
        let args = json!({"solve":solve,"revision":rev,"units":"si","query":{
            "filter":{"kinds":["global_nodal_displacement_y","global_nodal_displacement_z"]},
            "sort":{"column":"value","direction":"descending"},"offset":offset,"limit":2}});
        let page = client.call(
            "prepare_result_table",
            packet("contents", rev, args.clone()),
        );
        assert_eq!(page["current"], true);
        assert_eq!(page["identity"]["state"], source["state"]);
        assert_eq!(page["offset"], offset);
        assert_eq!(page["total"], 4);
        assert_eq!(page["rows"].as_array().unwrap().len(), 2);
        assert!(page["selection"].is_null());
        let mut shown = person(session, "prepare_result_table", rev, args);
        selection = Some(shown["selection"].as_u64().unwrap());
        shown["selection"] = Value::Null;
        assert_eq!(page, shown);
        pages.push(page);
    }
    let export = packet(
        "export",
        rev,
        json!({"solve":solve,"revision":rev,"selection":selection.unwrap()}),
    );
    client.refused("save_result_table", export.clone());
    assert!(!table.exists());
    let result = session
        .native_smoke_save_table(&export.to_string(), &|| {
            Ok(Some(table.clone()))
        })
        .unwrap();
    assert_eq!(result["rows"], 4);
    assert_eq!(result["identity"], pages[0]["identity"]);
    assert_eq!(result["byte_count"], fs::metadata(table).unwrap().len());
    assert_eq!(session.current().0, rev);
    assert_eq!(session.current().1.stored(), held.stored());
    json!({"pages":pages,"prepared":prepared})
}

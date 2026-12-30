//! Exercise checked, concurrent edits and the state each native caller can actually observe.
pub mod support;
use open_pipe_stress_operation_applier::editor::Document;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::{Barrier, Mutex};
use support::*;
use swbpipe_app::{Binding, Handler};
use swbpipe_model_records::model::Entry;

#[derive(Clone, Default, Serialize)]
struct Pack {
    entry: Option<Entry>,
}
impl Document for Pack {
    fn write(
        &mut self,
        _: &str,
        target: &str,
        values: &BTreeMap<String, Entry>,
    ) -> Result<(), String> {
        if target != "item" {
            return Err("Unknown pack item".into());
        }
        self.entry = Some(values.get("limit").ok_or("Expected limit")?.clone());
        Ok(())
    }
    fn validate(&self) -> Result<(), String> {
        if let Some(entry) = &self.entry {
            if !matches!(&entry.value,swbpipe_model_records::model::Datum::Quantity(n) if n.unit=="MPa" && n.value>0.)
            {
                return Err("Positive stress required".into());
            }
        }
        Ok(())
    }
}

struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        let mut nonce = [0u8; 12];
        getrandom::fill(&mut nonce).unwrap();
        let path = std::env::temp_dir().join(format!("swbpipe-api-{:x?}", nonce));
        std::fs::create_dir(&path).unwrap();
        for folder in ["services", "declarations"] {
            let target = path.join(folder);
            std::fs::create_dir(&target).unwrap();
            let input = if folder == "services" {
                root().join(folder)
            } else {
                root().join("../crates/operations/declarations")
            };
            for file in std::fs::read_dir(input).unwrap() {
                let file = file.unwrap();
                std::fs::copy(file.path(), target.join(file.file_name())).unwrap();
            }
        }
        Self(path)
    }
    fn list(&self) -> Result<Capabilities, String> {
        Capabilities::discover(
            &self.0.join("declarations"),
            &self.0.join("services"),
            &root().join("../crates/results/kinds"),
        )
    }
    fn put(&self, path: &str, entry: &Value) {
        std::fs::write(self.0.join(path), entry.to_string()).unwrap();
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn sequential_and_racing_edits_check_and_commit_in_one_revision_step() {
    let list = catalogue();
    for i in 0..20 {
        let s = start(&list, properties());
        let assistant = s.begin("session", "R").unwrap();
        let events = s.subscribe();
        let request = construction();
        let rename = |id: &str| {
            json!({"id":format!("x-{i}"),"operation":request["arguments"]["changes"][0]["operation"],
            "arguments":{"target":id,"position":0,"values":{"x":q(1.,"m"),"y":q(2.,"m"),"z":q(3.,"m")}}})
        };
        let gate = Barrier::new(2);
        let (a, b) = std::thread::scope(|scope| {
            let a = scope.spawn(|| {
                gate.wait();
                apply(&s, None, rename("left"), 1)
            });
            let b = scope.spawn(|| {
                gate.wait();
                apply(&s, Some(&assistant), rename("right"), 1)
            });
            (a.join().unwrap(), b.join().unwrap())
        });
        assert_ne!(a.is_ok(), b.is_ok());
        let (revision, stored) = s.current();
        assert_eq!(revision, 2);
        let (winner, loser) = if a.is_ok() {
            ("left", "right")
        } else {
            ("right", "left")
        };
        assert!(stored.get(winner).is_some());
        assert!(stored.get(loser).is_none());
        assert_eq!(events.try_recv().unwrap()["change"]["target"], winner);
        let view = events.try_recv().unwrap();
        assert_eq!(view["view"]["revision"], 2);
        assert_eq!(
            view["view"]["geometry"]["points"][0]["metres"],
            json!([1., 2., 3.])
        );
        assert!(events.try_recv().is_err());
        let right = apply(&s, None, rename(loser), revision).unwrap();
        assert_eq!(right["model"], 3);
    }
}

#[test]
fn stopping_an_old_request_can_never_cancel_the_next_request() {
    let list = catalogue();
    let s = start(&list, properties());
    let events = s.subscribe();
    let first = s.begin("same", "R").unwrap();
    assert_eq!(events.try_recv().unwrap()["event"], "started");
    assert!(s.begin("other", "R").is_err());
    let mut build = construction();
    build["request"] = json!("other");
    assert!(first.call("apply_changes", &build.to_string()).is_err());
    first
        .call("apply_changes", &construction().to_string())
        .unwrap();
    for _ in 0..6 {
        let event = events.try_recv().unwrap();
        assert_eq!(event["change"]["request"], "R");
        assert_eq!(event["change"]["author"], "assistant");
    }
    let view = events.try_recv().unwrap();
    assert_eq!(view["event"], "view");
    let stop = request(json!(first.key()), 1);
    assert!(first.call("stop_request", &stop.to_string()).is_err());
    s.window("stop_request", &stop.to_string()).unwrap();
    let ended = events.try_recv().unwrap();
    assert_eq!(ended["reason"], "Stopped by the person");
    assert_eq!(ended["key"], json!(first.key()));
    let second = s.begin("same", "R").unwrap();
    assert_ne!(first.key(), second.key());
    let read = request(json!({}), 2);
    assert!(first.tools().is_err());
    assert!(first.call("read_model", &read.to_string()).is_err());
    assert!(apply(&s, Some(&first), change_force(-300.), 2).is_err());
    assert!(s.window("stop_request", &stop.to_string()).is_err());
    assert!(first.end("late").is_err());
    assert_eq!(
        second.call("read_model", &read.to_string()).unwrap()["document"],
        view["view"]["document"]
    );
    assert_eq!(s.current().0, 2);
    apply(&s, Some(&second), change_force(250.), 2).unwrap();
    assert!(second.end("").is_err());
    second.end("Finished").unwrap();
    assert_eq!(s.current().0, 3);
    assert_eq!(
        s.current()
            .1
            .get("pull")
            .unwrap()
            .quantity("force_y")
            .unwrap()
            .value,
        250.
    );
}

#[test]
fn separate_revisions_and_a_mixed_batch_cover_both_documents_or_neither() {
    let inputs = Temporary::new();
    let example: Value = serde_json::from_str(include_str!(
        "../../crates/operations/tests/fixtures/contributions/limit.json"
    ))
    .unwrap();
    inputs.put("declarations/limit.json", &example);
    let list = inputs.list().unwrap();
    let s = Session::open(
        &list,
        properties(),
        Pack::default(),
        Default::default(),
        jobs(),
        Bindings::new(),
    )
    .unwrap();
    let assistant = s.begin("analysis", "R").unwrap();
    let name = example["name"].as_str().unwrap();
    assert!(assistant.tools().unwrap().contains_key(name));
    let mut limit = json!({"operation":name,"id":"a","arguments":example["example"]});
    let mut pack_call = request(example["example"].clone(), 1);
    assert_eq!(
        assistant.call(name, &pack_call.to_string()).unwrap_err(),
        "Expected the current pack revision 1"
    );
    assert!(s.unsaved().is_empty());
    pack_call["expected"] = json!({"pack":1});
    let result = assistant.call(name, &pack_call.to_string()).unwrap();
    assert_eq!(result["model"], 1);
    assert_eq!(result["pack"], 2);
    assert_eq!(s.unsaved().keys().collect::<Vec<_>>(), [&Work::Pack]);
    let read = request(json!({}), 1);
    let pack = s.window("read_pack", &read.to_string()).unwrap();
    assert_eq!(pack["document"]["entry"]["source"]["author"], "assistant");
    assert_eq!(pack["document"]["entry"]["source"]["pending"], true);
    assert_eq!(pack["document"]["entry"]["value"], q(37., "MPa"));
    let events = s.subscribe();
    let node = construction()["arguments"]["changes"][0].clone();
    limit["arguments"]["values"]["limit"] = q(55., "MPa");
    let mut group = request(json!({"changes":[node,limit]}), 1);
    for invalid in [
        json!({"model":1}),
        json!({"pack":2}),
        json!({"model":1,"pack":1}),
        json!({"model":0,"pack":2}),
        json!({"model":2,"pack":2}),
        json!({"model":1,"pack":3}),
    ] {
        group["expected"] = invalid;
        assert!(assistant.call("apply_changes", &group.to_string()).is_err());
        assert_eq!(s.current().1.stored(), properties().stored());
        assert_eq!(s.window("read_pack", &read.to_string()).unwrap(), pack);
        assert!(events.try_recv().is_err());
    }
    group["expected"] = json!({"model":1,"pack":2});
    let mut bad = group.clone();
    bad["arguments"]["changes"][1]["arguments"]["values"]["limit"] = q(-1., "MPa");
    assert!(assistant.call("apply_changes", &bad.to_string()).is_err());
    assert!(events.try_recv().is_err());
    let preview = assistant.call("check_changes", &group.to_string()).unwrap();
    assert_eq!(s.current().0, 1);
    assert_eq!(s.window("read_pack", &read.to_string()).unwrap(), pack);
    assert!(events.try_recv().is_err());
    let published = assistant.call("apply_changes", &group.to_string()).unwrap();
    assert_eq!(published["changes"], preview["changes"]);
    assert_eq!(published["model"], 2);
    assert_eq!(published["pack"], 3);
    for kind in ["change", "change", "view", "pack"] {
        assert_eq!(events.try_recv().unwrap()["event"], kind);
    }
    assert_eq!(s.unsaved().len(), 2);
}

#[test]
fn all_unsaved_work_stays_guarded_and_a_clean_document_requires_no_prompt() {
    let list = catalogue();
    for kind in [CloseKind::Window, CloseKind::Quit] {
        for work in [
            Work::History,
            Work::Pack,
            Work::Import("I".into()),
            Work::Export("E".into()),
            Work::Solve("S".into()),
        ] {
            let session = start(&list, properties());
            let stamp = session.acknowledged(work.clone()).unwrap();
            let model = session.acknowledged(Work::Model).unwrap();
            assert!(session.saved(&Work::Model, model));
            let CloseDecision::Ask {
                request_id,
                attempt,
                ..
            } = session.request_close(kind)
            else {
                panic!()
            };
            assert!(session.resolve_close(request_id, attempt, false).is_none());
            assert!(session.saved(&work, stamp));
            assert_eq!(session.request_close(kind), CloseDecision::Proceed);
            assert!(session.acknowledged(Work::Model).is_err());
            assert!(session.begin("agent", "R").is_err());
            assert!(
                session
                    .window("apply_changes", &construction().to_string())
                    .is_err()
            );
        }
        let session = start(&list, properties());
        let assistant = session.begin("agent", "R").unwrap();
        assistant
            .call("apply_changes", &construction().to_string())
            .unwrap();
        assistant.end("Stop").unwrap();
        assert!(matches!(
            session.request_close(kind),
            CloseDecision::Ask { .. }
        ));
        let version = session.unsaved()[&Work::Model];
        assert!(!session.saved(&Work::Model, version + 1));
        assert!(session.saved(&Work::Model, version));
        assert_eq!(session.request_close(kind), CloseDecision::Proceed);
    }
}

struct Log(Handler, Arc<Mutex<Vec<Value>>>);
impl Binding for Log {
    fn handler(&self) -> Handler {
        self.0
    }
    fn call(&self, args: &Value) -> Result<Value, String> {
        self.1.lock().unwrap().push(args.clone());
        Ok(args.clone())
    }
}

#[test]
fn every_file_and_setup_action_is_personal_and_never_dispatched_for_a_tool() {
    for (kind, parameter) in [
        (Handler::OpenFile, "path"),
        (Handler::SaveFile, "path"),
        (Handler::DeleteFile, "path"),
        (Handler::PrintFile, "path"),
        (Handler::ImportFile, "path"),
        (Handler::ExportFile, "path"),
        (Handler::Key, "value"),
        (Handler::Provider, "value"),
    ] {
        let t = Temporary::new();
        let mut entry = json!({"name":"test_personal","description":"A test-only host action","layers":["window"],
            "handler":kind,"arguments":{(parameter):if parameter=="path"{"path"}else{"text"}}});
        let name = "services/personal.json";
        let args = json!({(parameter):"inside-test-folder"});
        let wire = request(args.clone(), 1).to_string();
        let without = t.list().unwrap();
        let original = start(&without, properties());
        assert!(original.window("test_personal", &wire).is_err());
        entry["layers"] = json!(["window", "assistant"]);
        t.put(name, &entry);
        assert!(t.list().is_err());
        entry["layers"] = json!(["window"]);
        t.put(name, &entry);
        let list = t.list().unwrap();
        let log = Arc::new(Mutex::new(vec![]));
        let mut bindings = Bindings::new();
        bindings.insert("test_personal".into(), Box::new(Log(kind, log.clone())));
        assert!(
            Session::open(
                &list,
                properties(),
                (),
                Default::default(),
                jobs(),
                Bindings::new()
            )
            .is_err()
        );
        let session = Session::open(
            &list,
            properties(),
            (),
            Default::default(),
            jobs(),
            bindings,
        )
        .unwrap();
        let a = session.begin("assistant", "R").unwrap();
        assert!(!a.tools().unwrap().contains_key("test_personal"));
        assert!(a.call("test_personal", &wire).is_err());
        assert!(log.lock().unwrap().is_empty());
        assert_eq!(session.window("test_personal", &wire).unwrap(), args);
        assert_eq!(log.lock().unwrap().len(), 1);
        std::fs::remove_file(t.0.join(name)).unwrap();
        assert!(
            !t.list()
                .unwrap()
                .descriptions(Layer::Window)
                .contains_key("test_personal")
        );
    }
}

#[test]
fn bend_connectivity_and_end_coordinates_follow_edits_through_both_callers() {
    let list = catalogue();
    let mut draft = json!(properties().records());
    let source = draft["project"]["source"].clone();
    let field = |value: Value| json!({"entered":{"value":value,"source":source}});
    let rows = draft["records"].as_array_mut().unwrap();
    for (id, x, y) in [
        ("a", 0, 0),
        ("b", 2, 0),
        ("c", 1, 0),
        ("d", 1, 1),
        ("e", 1, 2),
        ("f", 1, 3),
    ] {
        rows.push(json!({"kind":"node","id":id,"source":source,"fields":{
            "x":field(json!({"value":x,"unit":"m"})), "y":field(json!({"value":y,"unit":"m"})),
            "z":field(q(0.0,"mm"))}}));
    }
    rows.push(json!({"kind":"bend","id":"arc","source":source,"fields":{
        "from_node":field(json!("a")),"to_node":field(json!("b")),
        "geometry_source":field(json!("Invented semicircle")), "radius":field(q(1.0,"m")),
        "angle":field(q(180.0,"deg")), "modifier_source":field(json!("Trial factors")),
        "flexibility_in_plane":field(q(1.2,"1")), "flexibility_out_of_plane":field(q(1.4,"1")),
        "centre":field(json!("c")),"tangent":field(json!("d"))}}));
    rows.push(json!({"kind":"bend","id":"draft","source":source,"fields":{
        "centre":field(json!("c")),"tangent":field(json!("d"))}}));
    rows.push(json!({"kind":"end","id":"nozzle","source":source,"fields":{
        "node":field(json!("b")),"x":field(q(1250.0,"mm")),"y":field(q(-1.0,"ft"))}}));
    let s = start(&list, Model::open(&draft.to_string()).unwrap());
    let a = s.begin("edit", "R").unwrap();
    let check = |revision: u64, centre: &str, tangent: &str| {
        let expected = json!([
            {"id":"arc","kind":"bend","nodes":{"from_node":"a","to_node":"b","centre":centre,"tangent":tangent}},
            {"id":"draft","kind":"bend","nodes":{"centre":"c","tangent":"d"}},
            {"id":"nozzle","kind":"end","nodes":{"node":"b"}}
        ]);
        for actor in [None, Some(&a)] {
            let read = command(&s, actor, "read_model", &request(json!({}), revision)).unwrap();
            assert_eq!(read["revision"], revision);
            let geometry = &read["geometry"];
            assert_eq!(geometry["revision"], revision);
            assert_eq!(geometry["connections"], expected);
            assert_eq!(geometry["points"].as_array().unwrap().len(), 6);
            assert_eq!(
                geometry["ends"],
                json!([{"id":"nozzle","metres":[1.25,-0.3048,null]}])
            );
        }
    };
    check(1, "c", "d");
    let events = s.subscribe();
    let operation: Value = serde_json::from_str(include_str!(
        "../../crates/operations/declarations/set_field.json"
    ))
    .unwrap();
    for (rev, who, key, id) in [(1, None, "centre", "e"), (2, Some(&a), "tangent", "f")] {
        let call = request(
            json!({"target":"arc","record":"bend","values":{(key):id}}),
            rev,
        );
        command(&s, who, operation["name"].as_str().unwrap(), &call).unwrap();
        assert_eq!(events.try_recv().unwrap()["event"], "change");
        let event = events.try_recv().unwrap();
        assert_eq!(event["event"], "view");
        let (revision, model) = s.current();
        assert_eq!(revision, rev + 1);
        assert_eq!(model.get("arc").unwrap().text(key), Some(id));
        assert_eq!(
            event["view"]["geometry"]["connections"][0]["nodes"][key],
            id
        );
        let read = command(&s, None, "read_model", &request(json!({}), revision)).unwrap();
        assert_eq!(read, event["view"]);
        check(revision, "e", if rev == 1 { "d" } else { "f" });
    }
}

#[test]
fn selection_geometry_and_large_values_keep_native_identity_and_declared_integer_limits() {
    let list = catalogue();
    for use_tool in [false, true] {
        let s = start(&list, properties());
        let a = s.begin("session", "R").unwrap();
        let wire = |name: &str, text: &str| {
            if use_tool {
                a.call(name, text)
            } else {
                s.window(name, text)
            }
        };
        let mut input = construction();
        input["arguments"]["changes"][0]["arguments"]["position"] = json!("TOKEN");
        let raw = |x: &str| input.to_string().replace("\"TOKEN\"", x);
        for invalid in [
            "0.000000000000000000000001",
            "0.9999999999999999999999999999",
            "18446744073709551616",
            "-1",
        ] {
            assert!(wire("apply_changes", &raw(invalid)).is_err(), "{invalid}");
            assert_eq!(s.current().0, 1);
        }
        wire("apply_changes", &raw("0e10")).unwrap();
        let view = wire("read_model", &request(json!({}), 2).to_string()).unwrap();
        let geometry = &view["geometry"];
        let tip = geometry["points"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == "tip")
            .unwrap();
        assert_eq!(tip["metres"], json!([2., 0., 0.]));
        let pipe = geometry["connections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == "pipe")
            .unwrap();
        assert_eq!(pipe["nodes"], json!({"from_node":"root","to_node":"tip"}));
        for id in ["root", "tip", "anchor", "pipe", "case", "pull"] {
            let detail = wire(
                "read_record",
                &request(json!({"record":id,"revision":2}), 2).to_string(),
            )
            .unwrap();
            assert_eq!(detail["record"]["id"], id);
            assert_eq!(detail["state"], s.current().1.state_id());
        }
        let step = change_force(1.);
        let mut req = request(step["arguments"].clone(), 2);
        req["arguments"]["values"]["force_y"]["value"] = json!("TOKEN");
        let edit = step["operation"].as_str().unwrap();
        let mut at = 2;
        for number in [
            "1e80",
            "9007199254740991",
            "9007199254740992",
            "9007199254740993",
            "9.007199254740994e15",
            "-0.0",
        ] {
            req["expected"]["model"] = json!(at);
            let text = req.to_string().replace("\"TOKEN\"", number);
            wire(edit, &text).unwrap();
            at += 1;
            let (revision, current) = s.current();
            assert_eq!(revision, at);
            assert_eq!(
                current
                    .get("pull")
                    .unwrap()
                    .quantity("force_y")
                    .unwrap()
                    .value
                    .to_bits(),
                number.parse::<f64>().unwrap().to_bits()
            );
            assert_eq!(
                Model::open(current.stored()).unwrap().state_id(),
                current.state_id()
            );
            assert!(
                wire(
                    "read_record",
                    &request(json!({"record":"tip","revision":2}), 2).to_string()
                )
                .is_err()
            );
        }
    }
}

#[test]
fn the_catalogue_rejects_a_missing_or_ambiguous_source_and_non_json_files() {
    let t = Temporary::new();
    let forms = t.0.join("declarations");
    let services = t.0.join("services");
    let absent = t.0.join("absent");
    let kinds = root().join("../crates/results/kinds");
    assert!(Capabilities::discover(&absent, &services, &kinds).is_err());
    assert!(Capabilities::discover(&forms, &absent, &kinds).is_err());
    assert!(Capabilities::discover(&forms, &services, &absent).is_err());
    std::fs::create_dir(&absent).unwrap();
    assert_eq!(
        Capabilities::discover(&forms, &absent, &kinds).unwrap_err(),
        "No capabilities supplied"
    );
    let extra = services.join("extra.json");
    let valid = services.join("read_model.json");
    std::fs::copy(&valid, &extra).unwrap();
    assert!(
        t.list()
            .unwrap_err()
            .contains("Duplicate capability read_model")
    );
    std::fs::remove_file(&extra).unwrap();
    std::os::unix::fs::symlink(&valid, &extra).unwrap();
    assert!(
        t.list()
            .unwrap_err()
            .contains("Unexpected capability input")
    );
    std::fs::remove_file(&extra).unwrap();
    std::fs::create_dir(&extra).unwrap();
    assert!(
        t.list()
            .unwrap_err()
            .contains("Unexpected capability input")
    );
    std::fs::remove_dir(&extra).unwrap();
    for bad in ["wrong", "field.txt"] {
        let path = services.join(bad);
        std::fs::write(&path, b"{}").unwrap();
        assert!(
            t.list()
                .unwrap_err()
                .contains("Unexpected capability input")
        );
        std::fs::remove_file(&path).unwrap();
    }
    for content in [
        b"{".as_slice(),
        b"{}",
        br#"{"name":"a","name":"b"}"#,
        &[0xff],
    ] {
        std::fs::write(&extra, content).unwrap();
        assert!(t.list().is_err());
    }
    std::fs::remove_file(&extra).unwrap();
    std::fs::write(services.join(".DS_Store"), [0xff]).unwrap();
    assert_eq!(
        t.list().unwrap().descriptions(Layer::Window),
        catalogue().descriptions(Layer::Window)
    );
}

fn query() -> Value {
    json!({"name":"example-read","description":"Use all the scalar types","handler":"read",
    "layers":["window","assistant"],"arguments":{"key":"text","amount":"number","flag":"flag","index":"integer"}})
}

#[test]
fn invalid_names_layers_or_file_parameters_cannot_expand_the_assistant_authority() {
    let t = Temporary::new();
    let name = "services/contribution.json";
    let original = catalogue();
    let op = original
        .descriptions(Layer::Window)
        .into_values()
        .find(|row| row.get("operation").is_some())
        .unwrap();
    for (field, invalid) in [
        ("name", op["name"].clone()),
        ("name", json!("2wrong")),
        ("name", json!("wrong/key")),
        ("description", json!("  ")),
        ("layers", json!(["assistant"])),
        ("layers", json!(["window"])),
        ("layers", json!(["window", "assistant", "window"])),
        ("handler", json!("unknown")),
        ("arguments", json!({"path":"text"})),
        ("arguments", json!({"asset_path":"text"})),
        ("arguments", json!({"target":"path"})),
        ("arguments", json!({"b?":"text"})),
        ("arguments", json!({"pack":"object"})),
        ("arguments", json!({"model":"object"})),
        ("arguments", json!({"author":"text"})),
        ("arguments", json!({"document":"object"})),
        ("arguments", json!({"approval":"flag"})),
        ("arguments", json!({"acceptance":"flag"})),
    ] {
        let mut data = query();
        data[field] = invalid;
        t.put(name, &data);
        assert!(t.list().is_err(), "{data}");
    }
    t.put(name, &query());
    let list = t.list().unwrap();
    let journal = Arc::new(Mutex::new(Vec::new()));
    let mut bindings = Bindings::new();
    bindings.insert(
        "example-read".into(),
        Box::new(Log(Handler::Read, journal.clone())),
    );
    let ready = Session::open(
        &list,
        properties(),
        (),
        Default::default(),
        jobs(),
        bindings,
    )
    .unwrap();
    assert!(ready.begin("", "R").is_err());
    assert!(ready.begin("A", " ").is_err());
    let host = ready.begin("A", "R").unwrap();
    let valid = json!({"key":"entry","amount":5.25,"flag":true,"index":4});
    for actor in [None, Some(&host)] {
        for (field, value) in [
            ("key", json!(" ")),
            ("key", json!(2)),
            ("amount", json!(false)),
            ("flag", json!(3)),
            ("index", json!(2.5)),
            ("index", json!(-3)),
        ] {
            let mut bad = valid.clone();
            bad[field] = value;
            assert!(command(&ready, actor, "example-read", &request(bad, 1)).is_err());
        }
        let ans = command(&ready, actor, "example-read", &request(valid.clone(), 1)).unwrap();
        assert_eq!(ans, valid);
    }
    assert_eq!(*journal.lock().unwrap(), [valid.clone(), valid]);
    let mut extra = Bindings::new();
    extra.insert("unknown".into(), Box::new(Log(Handler::Read, journal)));
    assert!(
        Session::open(
            &original,
            properties(),
            (),
            Default::default(),
            jobs(),
            extra
        )
        .is_err()
    );
    assert_eq!(
        ready.request_close(CloseKind::Window),
        CloseDecision::Proceed
    );
    assert!(host.tools().is_err());
}

#[test]
fn untrusted_packets_and_bad_steps_cannot_emit_a_view_or_change_the_held_revision() {
    let list = catalogue();
    let session = start(&list, properties());
    let assistant = session.begin("S", "R").unwrap();
    let state = session.current();
    let events = session.subscribe();
    for actor in [None, Some(&assistant)] {
        for raw in [
            "",
            "[",
            "{\"id\":false}",
            "not JSON",
            "{}",
            "[]",
            r#"{"request":"R","id":"1","arguments":{},"arguments":{}}"#,
        ] {
            let result = match actor {
                Some(a) => a.call("read_model", raw),
                None => session.window("read_model", raw),
            };
            assert!(result.is_err(), "{raw}");
        }
        for (field, bad) in [
            ("id", json!("")),
            ("request", json!(" ")),
            ("request", json!(false)),
            ("arguments", json!([])),
            ("expected", json!([])),
            ("expected", json!({"extra":2})),
            ("expected", json!({"model":-1})),
            ("expected", json!({"model":1.2})),
            ("request", Value::Null),
            ("id", json!(1)),
            ("payload", json!({"weight":2})),
            ("payload", json!({"extra":[{"key":{"number":8}}]})),
        ] {
            let mut wire = request(json!({}), 1);
            wire[field] = bad;
            assert!(
                command(&session, actor, "read_model", &wire).is_err(),
                "{wire}"
            );
        }
        for steps in [
            json!([{}]),
            json!([{"operation":"absent"}]),
            json!([{"operation":"read_model"}]),
            json!([{"operation":"read_model","other":{"position":1}}]),
            json!([{"operation":"read_model","arguments":{"wrong":3}}]),
            json!([]),
        ] {
            for op in ["apply_changes", "check_changes"] {
                assert!(
                    command(&session, actor, op, &request(json!({"changes":steps}), 1)).is_err()
                );
            }
        }
        assert!(
            command(
                &session,
                actor,
                "solve",
                &request(json!({"mode":"dense_scrutiny"}), 0)
            )
            .is_err()
        );
        for (name, arguments) in [
            ("read_record", json!({"record":"unknown","revision":1})),
            ("read_results", json!({"solve":"absent","revision":1})),
            ("solve_status", json!({"solve":"absent"})),
            (
                "read_solved_record",
                json!({"solve":"absent","revision":1,"record":"material"}),
            ),
        ] {
            assert!(
                command(&session, actor, name, &request(arguments, 1)).is_err(),
                "{name}"
            );
        }
        for name in ["apply_changes", "check_changes"] {
            let sample = construction();
            let mut mixed = sample["arguments"]["changes"].clone();
            mixed[1]["id"] = mixed[0]["id"].clone();
            assert!(command(&session, actor, name, &request(json!({"changes":mixed}), 1)).is_err());
        }
    }
    assert!(session.solved("absent", 1).is_err());
    assert!(events.try_recv().is_err());
    assert_eq!(session.current().0, state.0);
    assert_eq!(session.current().1.stored(), state.1.stored());
    assert!(session.unsaved().is_empty());
}

#[test]
fn stale_answers_name_the_document_and_a_late_close_cannot_confirm_a_different_version() {
    let list = catalogue();
    let session = start(&list, properties());
    let ask = session.acknowledged(Work::Import("trial".into())).unwrap();
    let CloseDecision::Ask {
        request_id,
        attempt,
        ..
    } = session.request_close(CloseKind::Window)
    else {
        panic!()
    };
    assert!(session.saved(&Work::Import("trial".into()), ask));
    assert_eq!(session.resolve_close(request_id, attempt, true), None);
    let mut changes = construction();
    changes["expected"]["model"] = json!(2);
    for op in ["apply_changes", "check_changes"] {
        assert_eq!(
            session.window(op, &changes.to_string()).unwrap_err(),
            "Expected the current model revision 1"
        );
    }
    assert_eq!(
        session
            .window(
                "solve",
                &request(json!({"mode":"sparse_interactive"}), 2).to_string()
            )
            .unwrap_err(),
        "Expected the current model revision 1"
    );
    assert_eq!(
        session
            .window(
                "solve_status",
                &request(json!({"solve":"missing"}), 1).to_string()
            )
            .unwrap_err(),
        "Unknown solve"
    );
    session
        .window("apply_changes", &construction().to_string())
        .unwrap();
    let CloseDecision::Ask {
        request_id,
        attempt,
        ..
    } = session.request_close(CloseKind::Quit)
    else {
        panic!()
    };
    assert_eq!(
        session.resolve_close(request_id, attempt, true),
        Some(CloseKind::Quit)
    );
}

#[test]
fn single_commands_validate_revision_and_position_integers_before_conversion() {
    let list = catalogue();
    for auto in [false, true] {
        let session = start(&list, properties());
        let actor = session.begin("S", "R").unwrap();
        let wire = |name: &str, data: &str| {
            if auto {
                actor.call(name, data)
            } else {
                session.window(name, data)
            }
        };
        let node = construction()["arguments"]["changes"][0].clone();
        let name = node["operation"].as_str().unwrap();
        let mut call = request(node["arguments"].clone(), 1);
        call["arguments"]["position"] = json!("MARK");
        let raw = |token: &str| call.to_string().replace("\"MARK\"", token);
        for bad in [
            "0.99999999999999999999999999999999999",
            "1e-400",
            "1.00000000000000000001",
        ] {
            assert!(wire(name, &raw(bad)).is_err(), "{bad}");
        }
        wire(name, &raw("0e4")).unwrap();
        let bad = request(json!({"record":"root","revision":"MARK"}), 2)
            .to_string()
            .replace("\"MARK\"", "2.0000000000000000000000001");
        assert!(wire("read_record", &bad).is_err());
        let other = r#"{"id":"check","request":"R","expected":{"unknown":3.25},"arguments":{}}"#;
        assert!(
            wire("read_model", other)
                .unwrap_err()
                .contains("unknown field")
        );
        let missing = request(json!({"record":"root","revision":0}), 2);
        assert!(
            wire("read_record", &missing.to_string())
                .unwrap_err()
                .contains("different revision")
        );
        assert_eq!(session.current().0, 2);
    }
}

#[test]
fn neither_layer_accepts_a_positional_request_or_positional_revision_pair() {
    let list = catalogue();
    let s = start(&list, properties());
    let actor = s.begin("S", "R").unwrap();
    let rx = s.subscribe();
    let before = s.current();
    for input in [
        json!(["x","R",{"model":1,"pack":1},{}]),
        json!({"id":"x","request":"R","expected":[1,1],"arguments":{}}),
        json!({"id":"x","request":"R","expected":null,"arguments":{}}),
    ] {
        for client in [None, Some(&actor)] {
            assert_eq!(
                command(&s, client, "read_model", &input).unwrap_err(),
                "Use a named request and revisions"
            );
        }
    }
    assert!(rx.try_recv().is_err());
    assert_eq!(s.current().0, before.0);
    assert_eq!(s.current().1.stored(), before.1.stored());
}

fn state_of_both(session: &Session<'_, Pack>) -> Value {
    let read = |name: &str| {
        session
            .window(name, &request(json!({}), 1).to_string())
            .unwrap()
    };
    json!({"model":session.current().1.stored(),"pack":read("read_pack"),"history":read("read_history"),
        "dirty":session.unsaved().into_iter().collect::<Vec<_>>()})
}

#[test]
fn request_undo_preserves_independent_edits_after_stop_and_in_memory_reconstruction() {
    let mut draft = properties().records().clone();
    let section = draft
        .records
        .iter_mut()
        .find(|row| row.id == "section")
        .unwrap();
    for field in ["wall_thickness", "outside_diameter"] {
        let source = &mut section
            .fields
            .get_mut(field)
            .unwrap()
            .entered
            .as_mut()
            .unwrap()
            .source;
        source.author = Author::Assistant;
        source.origin = Origin::EnteredByAssistant {};
        source.pending = true;
        source.note = Some(format!("Invented {field}"));
    }
    let opening = Model::from_records(draft).unwrap();
    let check_section = |model: &Model| {
        let fields = &model.get("section").unwrap().fields;
        let wall = &fields["wall_thickness"].entered.as_ref().unwrap().source;
        let diameter = &fields["outside_diameter"].entered.as_ref().unwrap().source;
        assert_eq!(wall.author, Author::Assistant);
        assert_eq!(wall.origin, Origin::EnteredByAssistant {});
        assert_eq!(wall.note.as_deref(), Some("Invented wall_thickness"));
        assert!(!wall.pending);
        let confirmation = wall.confirmation.as_ref().unwrap();
        assert_eq!(confirmation.by, Author::Person);
        assert_eq!(confirmation.change, "checked-wall");
        assert_eq!(diameter.author, Author::Assistant);
        assert_eq!(diameter.origin, Origin::EnteredByAssistant {});
        assert!(diameter.pending);
        assert!(diameter.confirmation.is_none());
    };
    for conflict in [false, true] {
        let inputs = Temporary::new();
        let rule: Value = serde_json::from_str(include_str!(
            "../../crates/operations/tests/fixtures/contributions/limit.json"
        ))
        .unwrap();
        inputs.put("declarations/limit.json", &rule);
        let list = inputs.list().unwrap();
        let s = Session::open(
            &list,
            opening.clone(),
            Pack::default(),
            Default::default(),
            jobs(),
            Bindings::new(),
        )
        .unwrap();
        let initial = construction().to_string();
        s.window("apply_changes", &initial).unwrap();
        let direct = open_pipe_stress_operation_applier::editor::Catalogue::discover(
            &root().join("../crates/operations/declarations"),
        )
        .unwrap();
        let mut expected =
            open_pipe_stress_operation_applier::editor::Editor::new(&direct, opening.clone(), ())
                .unwrap();
        expected
            .apply(
                Author::Person,
                "R",
                &construction()["arguments"]["changes"].to_string(),
            )
            .unwrap();
        let active = s.begin("room", "R").unwrap();
        let send = |step: &Value, writer: Option<&Assistant<'_, Pack>>, revision: u64| {
            let input = request(step["arguments"].clone(), revision).to_string();
            let name = step["operation"].as_str().unwrap();
            match writer {
                Some(a) => a.call(name, &input),
                None => s.window(name, &input),
            }
            .unwrap()
        };
        let load = change_force(-2300.);
        let first = send(&load, Some(&active), 2);
        assert_eq!(first["step"], 2);
        let edit = if conflict {
            change_force(300.)
        } else {
            json!({"id":"edit","operation":"rename_node","arguments":{"target":"tip","values":{"name":"Outlet"}}})
        };
        assert_eq!(send(&edit, None, 3)["model"], 4);
        if !conflict {
            expected
                .apply(Author::Person, "R", &edit.to_string())
                .unwrap();
        }
        let limit = json!({"id":"rule","request":"R","expected":{"pack":1},
            "arguments":{"target":"item","values":{"limit":q(80.,"MPa")}}});
        let fourth = active
            .call(rule["name"].as_str().unwrap(), &limit.to_string())
            .unwrap();
        assert_eq!(
            (fourth["model"].as_u64(), fourth["pack"].as_u64()),
            (Some(4), Some(2))
        );
        let last = json!([
            {"id":"edit","operation":"rename_support","arguments":{"target":"anchor","values":{"name":"Base"}}},
            {"id":"checked-wall","operation":"confirm_value","arguments":{"target":"section","field":"wall_thickness"}}
        ]);
        let reply = s
            .window(
                "apply_changes",
                &request(json!({"changes":last}), 4).to_string(),
            )
            .unwrap();
        assert_eq!(reply["model"], 5);
        check_section(&s.current().1);
        expected
            .apply(Author::Person, "R", &last.to_string())
            .unwrap();
        let stop = request(json!(active.key()), 2).to_string();
        s.window("stop_request", &stop).unwrap();
        assert!(active.call("read_model", &initial).is_err());
        let saved = state_of_both(&s);
        assert_eq!(
            saved["pack"]["document"]["entry"]["source"]["pending"],
            true
        );
        assert_eq!(saved["history"]["steps"][1]["scope"]["sequence"], 1);
        assert_eq!(saved["history"]["steps"][3]["scope"]["session"], "room");
        let resumed = Session::resume(s.checkpoint(), jobs(), Bindings::new()).unwrap();
        assert_eq!(state_of_both(&resumed), saved);
        check_section(&resumed.current().1);
        let next = resumed.begin("room", "R").unwrap();
        assert_eq!(next.key().sequence, 2);
        assert!(resumed.window("stop_request", &stop).is_err());
        let events = resumed.subscribe();
        let packet = |expected: Value, args: Value| {
            json!({"id":"history","request":"R","expected":expected,"arguments":args}).to_string()
        };
        let anchor = json!({"step":4});
        let reverse = |m: u64, p: u64| packet(json!({"model":m,"pack":p}), anchor.clone());
        for expected in [
            json!({}),
            json!({"model":5}),
            json!({"pack":2}),
            json!({"model":4,"pack":2}),
            json!({"model":5,"pack":3}),
            json!({"model":6,"pack":2}),
            json!({"model":5,"pack":1}),
        ] {
            let invalid = packet(expected, anchor.clone());
            assert!(
                resumed
                    .window("undo_request", &invalid)
                    .unwrap_err()
                    .contains("revision")
            );
            assert!(
                next.call("undo_request", &invalid)
                    .unwrap_err()
                    .contains("revision")
            );
            assert_eq!(state_of_both(&resumed), saved);
            assert!(events.try_recv().is_err());
        }
        let mut m = 5;
        if conflict {
            let reason = next.call("undo_request", &reverse(m, 2)).unwrap_err();
            assert!(reason.contains("Step 3"), "{reason}");
            assert_eq!(state_of_both(&resumed), saved);
            assert!(events.try_recv().is_err());
            let ok = resumed
                .window(
                    "undo_change",
                    &packet(json!({"model":m}), json!({"step":3})),
                )
                .unwrap();
            m += 1;
            assert_eq!(ok["model"], m);
            assert_eq!(events.try_recv().unwrap()["event"], "history");
            assert_eq!(events.try_recv().unwrap()["event"], "view");
        }
        let prior = state_of_both(&resumed);
        let undo = next.call("undo_request", &reverse(m, 2)).unwrap();
        m += 1;
        assert_eq!(undo["movement"]["steps"], json!([2, 4]));
        assert_eq!(undo["movement"]["author"], "assistant");
        assert_eq!(undo["model"], m);
        assert_eq!(undo["pack"], 3);
        assert_eq!(events.try_recv().unwrap(), undo);
        assert_eq!(events.try_recv().unwrap()["view"]["revision"], m);
        let pack = events.try_recv().unwrap();
        assert_eq!(pack["revision"], 3);
        assert!(pack["document"]["entry"].is_null());
        assert!(events.try_recv().is_err());
        assert_eq!(resumed.current().1.stored(), expected.model().stored());
        check_section(&resumed.current().1);
        let redo = resumed
            .window("redo", &packet(json!({"model":m,"pack":3}), json!({})))
            .unwrap();
        assert_eq!(redo["model"], m + 1);
        assert_eq!(redo["pack"], 4);
        assert_eq!(redo["movement"]["author"], "person");
        assert_eq!(redo["movement"]["changes"][0], first["changes"][0]);
        assert_eq!(redo["movement"]["changes"][1], fourth["changes"][0]);
        let restored = state_of_both(&resumed);
        assert_eq!(restored["model"], prior["model"]);
        assert_eq!(restored["pack"]["document"], prior["pack"]["document"]);
        check_section(&resumed.current().1);
        assert_eq!(restored["history"]["steps"], prior["history"]["steps"]);
        let selected = next
            .call("undo_change", &packet(json!({"pack":4}), anchor.clone()))
            .unwrap();
        assert_eq!(selected["model"], m + 1);
        assert_eq!(selected["pack"], 5);
        let closed = Session::resume(resumed.checkpoint(), jobs(), Bindings::new()).unwrap();
        assert_eq!(state_of_both(&closed), state_of_both(&resumed));
        let back = closed
            .window("redo_change", &packet(json!({"pack":5}), anchor))
            .unwrap();
        assert_eq!(back["model"], m + 1);
        assert_eq!(back["pack"], 6);
        assert_eq!(
            state_of_both(&closed)["pack"]["document"],
            prior["pack"]["document"]
        );
        assert_eq!(state_of_both(&s), saved);
    }
}

#[test]
fn changing_only_the_pack_keeps_the_solved_model_current_and_undo_never_saves_a_document() {
    let inputs = Temporary::new();
    let rule: Value = serde_json::from_str(include_str!(
        "../../crates/operations/tests/fixtures/contributions/limit.json"
    ))
    .unwrap();
    inputs.put("declarations/limit.json", &rule);
    let list = inputs.list().unwrap();
    let s = Session::open(
        &list,
        properties(),
        Pack::default(),
        Default::default(),
        jobs(),
        Bindings::new(),
    )
    .unwrap();
    let host = s.begin("trial", "R").unwrap();
    s.window("apply_changes", &construction().to_string())
        .unwrap();
    let model = s.current().1;
    let saved = s.unsaved()[&Work::Model];
    assert!(s.saved(&Work::Model, saved));
    let events = s.subscribe();
    let solve = host
        .call(
            "solve",
            &request(json!({"mode":"sparse_interactive"}), 2).to_string(),
        )
        .unwrap();
    let job = solve["job_id"].as_str().unwrap();
    let event = || wait_for_job(&s, job, &events, std::time::Duration::from_secs(20));
    assert_eq!(event()["event"], "progress");
    let done = event();
    assert_eq!(done["report"]["job_id"], job);
    assert_eq!(done["report"]["state"], "completed", "{done}");
    let recorded = Work::Solve(job.to_owned());
    let solve_stamp = s.unsaved()[&recorded];
    let dirty = |keys: &[&Work]| {
        let actual = s.unsaved();
        assert_eq!(actual.keys().collect::<Vec<_>>(), keys);
        assert_eq!(actual[&recorded], solve_stamp);
    };
    dirty(&[&recorded]);
    let result = s.solved(job, 2).unwrap();
    let check = |current: bool| {
        let read = request(json!({"solve":job,"revision":2}), s.current().0).to_string();
        for answer in [
            s.window("read_results", &read),
            host.call("read_results", &read),
        ] {
            let answer = answer.unwrap();
            assert_eq!(answer["current"], current);
            assert_eq!(answer["state"], model.state_id());
            assert_eq!(answer["revision"], 2);
        }
        assert!(Arc::ptr_eq(&s.solved(job, 2).unwrap(), &result));
    };
    check(true);
    let previous = |revision: u64, args: Value| {
        json!({"request":"R","id":"pack","expected":{"pack":revision},"arguments":args}).to_string()
    };
    host.call(
        rule["name"].as_str().unwrap(),
        &previous(1, rule["example"].clone()),
    )
    .unwrap();
    assert_eq!(event()["event"], "change");
    assert_eq!(event()["event"], "pack");
    check(true);
    dirty(&[&Work::Pack, &recorded]);
    let first_stamp = s.unsaved()[&Work::Pack];
    for (action, revision) in [("undo", 2), ("redo", 3)] {
        let moved = s.window(action, &previous(revision, json!({}))).unwrap();
        assert_eq!(moved["pack"], revision + 1);
        assert_eq!(moved["model"], 2);
        assert_eq!(event(), moved);
        assert_eq!(event()["event"], "pack");
        assert!(events.try_recv().is_err());
        dirty(&[&Work::Pack, &recorded]);
        assert!(!s.saved(&Work::Pack, first_stamp));
        check(true);
    }
    let mixed = json!({"changes":[change_force(-1500.),{"operation":rule["name"],"id":"b","arguments":{
        "target":"item","values":{"limit":q(63.,"MPa")}}}]});
    let mut packet = request(mixed, 2);
    packet["expected"]["pack"] = json!(4);
    let applied = host.call("apply_changes", &packet.to_string()).unwrap();
    assert_eq!(applied["model"], 3);
    assert_eq!(applied["pack"], 5);
    dirty(&[&Work::Model, &Work::Pack, &recorded]);
    check(false);
    let committed = state_of_both(&s);
    let stale = previous(5, json!({}));
    assert!(
        s.window("undo", &stale)
            .unwrap_err()
            .contains("model revision")
    );
    assert_eq!(state_of_both(&s), committed);
    packet["arguments"] = json!({});
    packet["expected"] = json!({"model":3,"pack":5});
    let undone = host.call("undo", &packet.to_string()).unwrap();
    assert_eq!(undone["movement"]["steps"], json!([3]));
    assert_eq!(undone["model"], 4);
    assert_eq!(undone["pack"], 6);
    assert_eq!(s.current().1.stored(), model.stored());
    dirty(&[&Work::Model, &Work::Pack, &recorded]);
    check(false);
}

#[test]
fn the_file_service_schema_never_accepts_a_destination_or_a_tool_layer() {
    for handler in ["persist_document", "replace_document"] {
        for (arguments, layers, reason) in [
            (
                json!({"path":"path"}),
                json!(["window"]),
                "A document choice takes no arguments: replacement",
            ),
            (
                json!({}),
                json!(["window", "assistant"]),
                "Invalid layers for replacement",
            ),
        ] {
            let source = Temporary::new();
            let service = json!({"name":"replacement","description":"Test only","handler":handler,
                "layers":layers,"arguments":arguments});
            source.put("services/extra.json", &service);
            assert_eq!(source.list().err().unwrap(), reason);
        }
    }
}

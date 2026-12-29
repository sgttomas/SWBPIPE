//! A case owns the common choice. Each exception belongs to one case and support.
#[path = "support/native.rs"]
pub mod native;
use native::*;
use open_pipe_stress_operation_applier::editor::{History, Travel};

fn setting(kind: &str, target: &str, values: Value) -> Value {
    let mut edit = enter("set_case_friction", target, values);
    edit["arguments"]["record"] = json!(kind);
    edit
}

fn change_case(id: &str, active: bool) -> Value {
    setting("case", id, json!({"friction_active":active}))
}

fn override_for(id: &str, case: &str, support: &str, active: bool) -> Value {
    create(
        "create_friction_override",
        id,
        json!({"case":case,"support":support,"friction_override":active}),
    )
}

fn change_override(id: &str, active: Option<bool>) -> Value {
    match active {
        Some(flag) => setting("support_choice", id, json!({"friction_override":flag})),
        None => {
            let mut edit = setting("support_choice", id, json!({}));
            edit["arguments"]["remove"] = json!(["friction_override"]);
            edit
        }
    }
}

#[test]
fn explicit_case_choice_and_exceptions_are_independent_and_reversible() {
    trial(|t| {
        t.apply(create("create_support", "second", json!({"node":"end","family":"friction",
            "restraints":["UX"],"normal_support":"example-bearing","friction_coefficient":q(0.2,"1")})));
        t.apply(change_case("test-case", false));
        t.apply(override_for(
            "test-first",
            "test-case",
            "example-friction",
            true,
        ));
        t.apply(override_for("run-second", "case", "second", false));
        assert!(t.row("case").entered("friction_active").is_none());

        let mut unanswered = setting("case", "case", json!({}));
        unanswered["arguments"]["remove"] = json!(["friction_active"]);
        let mut remove_note = fields("support_choice", "run-first", json!({}));
        remove_note["arguments"]["remove"] = json!(["notes"]);
        let mut h = History::new(t.editor.clone());
        let mut states = vec![h.model().stored().to_owned()];
        for edit in [
            change_case("case", true),
            override_for("run-first", "case", "example-friction", false),
            fields(
                "support_choice",
                "run-first",
                json!({"name":"Outlet slide"}),
            ),
            fields(
                "support_choice",
                "run-first",
                json!({"tags":["outlet"],"notes":"During fill"}),
            ),
            change_case("case", false),
            change_override("run-first", Some(true)),
            change_override("run-first", None),
            remove_note,
            fields(
                "support_choice",
                "run-first",
                json!({"name":"Follows case"}),
            ),
            change_override("run-first", Some(false)),
            change_override("run-first", None),
            unanswered,
        ] {
            let args = &edit["arguments"];
            let id = args["target"].as_str().unwrap();
            let mut expected = json!(h.model().records());
            let rows = expected["records"].as_array_mut().unwrap();
            let source = match t.actor {
                Author::Person => {
                    json!({"author":"person","origin":{"kind":"entered"},"pending":false})
                }
                Author::Assistant => {
                    json!({"author":"assistant","origin":{"kind":"entered_by_assistant"},"pending":true})
                }
            };
            if args.get("position").is_some() {
                rows.insert(
                    0,
                    json!({"kind":"support_choice","id":id,"source":source,"fields":{}}),
                );
            }
            let row = rows.iter_mut().find(|r| r["id"] == id).unwrap();
            let values = args["values"].as_object().unwrap();
            for (key, value) in values {
                row["fields"][key] = json!({"entered":{"source":source,"value":value}});
            }
            if let Some(remove) = args.get("remove") {
                row["fields"]
                    .as_object_mut()
                    .unwrap()
                    .remove(remove[0].as_str().unwrap())
                    .unwrap();
            }
            let wire = edit.to_string();
            let preview = h.check(t.actor, "friction", &wire).unwrap();
            assert_eq!(h.model().stored(), states.last().unwrap());
            let receipt = h.apply(t.actor, "friction", &wire).unwrap();
            assert_eq!(receipt, preview);
            assert_eq!(receipt.len(), 1);
            let change = &receipt[0];
            assert_eq!(change.request, "friction");
            assert_eq!(change.author, t.actor);
            assert_eq!(change.target, id);
            assert_eq!(change.operation, edit["operation"]);
            assert_eq!(change.records.len(), 1);
            assert_eq!(change.entries.len(), values.len());
            for key in values.keys() {
                assert_eq!(json!(change.entries[key]), row["fields"][key]["entered"]);
            }
            assert_eq!(
                h.model().stored(),
                Model::open(&expected.to_string()).unwrap().stored()
            );
            states.push(h.model().stored().to_owned());
        }
        for state in states.iter().rev().skip(1) {
            h.travel(Author::Person, "undo", Travel::Undo).unwrap();
            assert_eq!(h.model().stored(), state);
        }
        for state in states.iter().skip(1) {
            h.travel(Author::Person, "redo", Travel::Redo).unwrap();
            assert_eq!(h.model().stored(), state);
        }
    });
}

#[test]
fn new_and_existing_choices_refuse_wrong_targets_and_unrelated_inputs_atomically() {
    trial(|t| {
        let make = t.example("create_friction_override");
        for (key, value) in [
            ("case", json!("node")),
            ("case", json!("missing")),
            ("support", json!("case")),
            ("support", json!("missing")),
            ("support", json!("example-spring")),
            ("support", json!("example-bearing")),
            ("support", json!("support")),
            ("behaviour", json!("locked")),
            ("notes", json!("unrelated")),
            ("friction_override", json!(0)),
            ("friction_override", Value::Null),
        ] {
            let mut bad = make.clone();
            bad["arguments"]["values"][key] = value;
            t.reject(json!([change_case("case", true), bad]));
        }
        for key in ["case", "support", "friction_override"] {
            let mut bad = make.clone();
            bad["arguments"]["values"]
                .as_object_mut()
                .unwrap()
                .remove(key);
            t.reject(bad);
        }
        t.apply(make);
        let mut extra = change_override("override", Some(true));
        extra["arguments"]["support"] = json!("second");
        let mut both = change_override("override", Some(true));
        both["arguments"]["remove"] = json!(["friction_override"]);
        let mut unlink = change_override("override", None);
        unlink["arguments"]["remove"] = json!(["support"]);
        for bad in [
            extra,
            both,
            unlink,
            override_for("again", "case", "example-friction", true),
            override_for("override", "test-case", "example-friction", false),
            change_override("case", Some(true)),
            change_override("spare-choice", Some(true)),
            change_case("override", true),
            setting("support_choice", "override", json!({"case":"test-case"})),
            setting(
                "support_choice",
                "override",
                json!({"support":"example-spring"}),
            ),
            setting("support_choice", "override", json!({"behaviour":"locked"})),
            setting(
                "support_choice",
                "override",
                json!({"friction_active":true}),
            ),
            setting("case", "case", json!({"friction_override":true})),
            setting("case", "case", json!({"friction_active":"false"})),
            setting("case", "case", json!({"snubbers_active":true})),
            enter("set_case_friction", "case", json!({"friction_active":true})),
        ] {
            t.reject(bad.clone());
            t.reject(json!([change_case("test-case", true), bad]));
        }
        t.apply(change_override("override", None));
        t.reject(change_override("override", None));
        let rename = fields("support_choice", "override", json!({"name":"Trial"}));
        let mut remove = fields("support_choice", "spare-choice", json!({"name":"Changed"}));
        remove["arguments"]["remove"] = json!(["behaviour"]);
        assert!(t
            .reject(json!([rename, remove]))
            .contains("spare-choice.behaviour"));
        let mut guide = t.example("update_support");
        guide["arguments"]["target"] = json!("example-friction");
        assert!(t
            .reject(json!([guide, rename]))
            .contains("example-friction"));
    })
}

#[test]
fn existing_mixed_choice_keeps_its_other_answer_and_source_after_clearing() {
    trial(|t| {
        let mut draft = json!(t.model().records());
        let imported = json!({"author":"person","origin":{"kind":"imported","file":"sample.pcf","record":"row"},"pending":false});
        let field = |v| json!({"entered":{"source":imported,"value":v}});
        let mut mixed = json!({"kind":"support_choice","id":"mixed","source":imported,
            "fields":{"case":field(json!("case")),"support":field(json!("example-friction")),
            "behaviour":field(json!("locked")),"notes":field(json!("keep"))}});
        mixed["fields"]["behaviour"]["entered"]["source"] = json!({"author":"assistant","origin":{"kind":"entered_by_assistant"},"pending":true,"note":"retain this answer"});
        draft["records"].as_array_mut().unwrap().push(mixed);
        let initial = Model::open(&draft.to_string()).unwrap();
        t.editor = Editor::new(t.operations, initial.clone(), ()).unwrap();
        t.apply(change_override("mixed", Some(true)));
        t.apply(change_override("mixed", None));
        assert_eq!(t.model().stored(), initial.stored());
    })
}

#[test]
fn creating_a_case_honours_only_explicit_friction() {
    trial(|t| {
        for (id, flag) in [("absent", None), ("on", Some(true)), ("off", Some(false))] {
            let mut make = t.example("create_load_case");
            make["arguments"]["target"] = json!(id);
            if let Some(flag) = flag {
                make["arguments"]["values"]["friction_active"] = json!(flag);
            }
            t.apply(make);
            assert_eq!(
                t.row(id).entered("friction_active"),
                flag.map(Datum::Flag).as_ref()
            );
        }
    });
}

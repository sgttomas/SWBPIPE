//! References carried by typed model operations, with no arithmetic on case results.
#[path = "support/editor.rs"]
mod fixture;
#[path = "support/requests.rs"]
mod requests;
use open_pipe_stress_canonical_json::model::{Author, Datum, Model};
use open_pipe_stress_operation_applier::editor::Editor;
use requests::*;
use serde_json::{json, Value};

fn line(id: &str, elements: &[&str]) -> Value {
    create(
        "create_line",
        id,
        0,
        json!({"elements":elements,"name":"Outlet"}),
    )
}

fn change_line(id: &str, values: Value) -> Value {
    let mut update = call("update_line", id);
    update["arguments"]["values"] = values;
    update
}

fn combination(id: &str, method: &str) -> Value {
    create("create_combination", id, 0, json!({"method":method}))
}

fn term(id: &str, parent: &str, operand: &str) -> Value {
    create(
        "create_combination_term",
        id,
        1,
        json!({"combination":parent,"operand":operand}),
    )
}

#[test]
fn a_line_keeps_order_and_clears_only_the_back_references_it_releases() {
    let list = catalogue();
    let initial = fixture::document();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, initial.clone(), ()).unwrap();
        let source = initial.get("line").unwrap();
        let before = initial.get("pipe").unwrap();
        let other = initial.get("spare-pipe").unwrap();
        let rename = change_line(
            "line",
            json!({"name":"Outlet", "notes":"Survey", "tags":["200"]}),
        );
        let receipt = apply(&mut editor, actor, &rename);
        assert_eq!(receipt[0].records.len(), 1);
        assert_eq!(editor.model().get("pipe").unwrap(), before);
        for members in [["spare-pipe", "pipe"], ["pipe", "spare-pipe"]] {
            let update = change_line("line", json!({"elements":members}));
            let changes = apply(&mut editor, actor, &update);
            let row = editor.model().get("line").unwrap();
            assert_eq!(row.kept, source.kept);
            assert_eq!(row.source, source.source);
            assert_eq!(row.text("notes"), Some("Survey"));
            assert_eq!(row.list("elements").unwrap(), members);
            assert_eq!(changes[0].entries["elements"].source.author, actor);
            assert_eq!(changes[0].records.len(), 1);
            assert_eq!(editor.model().get("pipe").unwrap(), before);
            assert_eq!(editor.model().get("spare-pipe").unwrap(), other);
        }
        for action in [
            change_line("line", json!({"elements":["spare-pipe"]})),
            call("delete_line", "line"),
        ] {
            let mut trial = editor.clone();
            let changes = apply(&mut trial, actor, &action);
            let effects = &changes[0].records;
            assert_eq!(effects.len(), 2);
            let pipe = trial.model().get("pipe").unwrap();
            assert!(pipe.entered("line").is_none());
            let mut without = before.clone();
            without.fields.remove("line");
            assert_eq!(pipe, &without);
            assert_eq!(&effects[1].before.as_ref().unwrap().record, before);
            assert_eq!(&effects[1].after.as_ref().unwrap().record, pipe);
            assert_eq!(trial.model().get("spare-pipe"), Some(other));
            assert_eq!(effects[0].before.as_ref().unwrap().record.kept, source.kept);
            if action["operation"] == "delete_line" {
                assert!(trial.model().get("line").is_none());
                assert!(effects[0].after.is_none());
            } else {
                assert_eq!(
                    trial.model().get("line").unwrap().list("elements").unwrap(),
                    ["spare-pipe"]
                );
            }
            apply(&mut trial, actor, &line("next", &["pipe"]));
            assert_eq!(
                trial.model().get("next").unwrap().list("elements").unwrap(),
                ["pipe"]
            );
        }
    }
}

#[test]
fn a_bad_line_edit_never_detaches_an_existing_member() {
    let list = catalogue();
    for author in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let good = line("second", &["spare-pipe"]);
        for bad in [
            line("line", &[]),
            line("another", &["pipe"]),
            line("missing", &["gone"]),
            line("wrong", &["node"]),
            line("repeat", &["spare-pipe", "spare-pipe"]),
            create("create_line", "only", 0, json!({"name":"no members field"})),
            change_line("line", json!({"elements":["gone"]})),
            change_line("line", json!({"elements":["missing"],"kept":[]})),
            change_line("line", json!({"elements":false})),
            change_line("pipe", json!({"elements":[]})),
        ] {
            reject(&mut editor, author, &bad);
        }
        let fail = change_line("line", json!({"elements":["spare-pipe"]}));
        reject(&mut editor, author, &json!([good, fail]));
        let retitle = change_line("line", json!({"elements":[]}));
        let missing = call("delete_line", "not-there");
        reject(&mut editor, author, &json!([retitle, missing]));
        let effect = apply(&mut editor, author, &retitle);
        assert_eq!(effect[0].records.len(), 2);
        apply(&mut editor, author, &line("empty", &[]));
        assert!(editor.model().get("empty").unwrap().kept.is_empty());
    }
}

#[test]
fn combinations_store_signed_factors_and_an_unanswered_factor_distinctly() {
    let list = catalogue();
    for actor in AUTHORS {
        for method in ["algebraic", "absolute", "srss"] {
            let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
            let make = combination("sum", method);
            let base = term("x", "sum", "case");
            let second = term("y", "sum", "total");
            let sequence = json!([make, base, second]);
            let changes = apply(&mut editor, actor, &sequence);
            assert_eq!(changes.len(), 3);
            let row = editor.model().get("sum").unwrap();
            assert_eq!(row.text("method"), Some(method));
            assert!(row.entered("category").is_none());
            assert!(!editor
                .model()
                .get("x")
                .unwrap()
                .fields
                .contains_key("factor"));
            assert_eq!(
                editor.model().get("y").unwrap().text("operand"),
                Some("total")
            );
            let mut prior = None;
            for token in [
                "9007199254740991",
                "9007199254740992",
                "9007199254740993",
                "9007199254740994",
                "1e80",
                "-1e80",
                "-0.0",
                "0.0",
            ] {
                let mut trial = editor.clone();
                let mut input = term("z", "sum", "case");
                input["arguments"]["values"]["factor"] = json!({"value":"TOKEN","unit":"1"});
                let wire = input.to_string().replace("\"TOKEN\"", token);
                let result = apply_wire(&mut trial, actor, &wire);
                let entry = &result[0].entries["factor"];
                assert_eq!(entry.source.author, actor);
                assert_eq!(entry.source.pending, actor == Author::Assistant);
                let read = trial.model().get("z").unwrap();
                let quantity = read.quantity("factor").unwrap();
                assert_eq!(quantity.unit, "1");
                let expected = token.parse::<f64>().unwrap();
                assert_eq!(quantity.value.to_bits(), expected.to_bits());
                assert_eq!(
                    read.entered("factor"),
                    Some(&Datum::Quantity(quantity.clone()))
                );
                let identity = trial.model().state_id();
                if let Some(previous) = prior {
                    assert_eq!(identity == previous, token == "9007199254740993");
                }
                prior = Some(identity);
                apply(&mut trial, actor, &call("delete_combination_term", "z"));
                assert_eq!(trial.model().stored(), editor.model().stored());
            }
        }
    }
}

#[test]
fn deleting_a_combination_removes_owned_terms_and_respects_incoming_references() {
    let list = catalogue();
    for actor in AUTHORS {
        let initial = fixture::document();
        let mut editor = Editor::new(&list, initial.clone(), ()).unwrap();
        let create = json!([
            combination("sum", "algebraic"),
            term("first", "sum", "case"),
            term("second", "sum", "total")
        ]);
        apply(&mut editor, actor, &create);
        let before = editor.model().clone();
        reject(&mut editor, actor, &call("delete_combination", "total"));
        reject(&mut editor, actor, &call("delete_load_case", "case"));
        let mut data: Value = serde_json::from_str(before.stored()).unwrap();
        let source = data["project"]["source"].clone();
        data["records"].as_array_mut().unwrap().push(json!({
            "kind":"envelope","id":"env","source":source,
            "fields":{"operands":{"entered":{"value":["sum"],"source":source}}}
        }));
        let mut linked = Editor::new(&list, Model::open(&data.to_string()).unwrap(), ()).unwrap();
        reject(&mut linked, actor, &call("delete_combination", "sum"));
        let operand = term("third", "sum", "env");
        apply(&mut linked, actor, &operand);
        assert_eq!(
            linked.model().get("third").unwrap().text("operand"),
            Some("env")
        );
        let changes = apply(&mut editor, actor, &call("delete_combination", "sum"));
        let originals = &changes[0].records;
        assert_eq!(originals.len(), 3);
        let mut restore = editor.model().records().clone();
        let mut removed: Vec<_> = originals
            .iter()
            .map(|effect| {
                assert!(effect.after.is_none());
                effect.before.as_ref().unwrap()
            })
            .collect();
        removed.sort_by_key(|v| v.position);
        for prior in removed {
            restore
                .records
                .insert(prior.position.unwrap(), prior.record.clone());
        }
        assert_eq!(
            Model::from_records(restore).unwrap().stored(),
            before.stored()
        );
        assert_eq!(editor.model().stored(), initial.stored());
    }
}

#[test]
fn a_refusal_on_a_term_preserves_the_group_and_all_of_its_operands() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let mut wrong = term("bad", "total", "case");
        wrong["arguments"]["values"]["factor"] = json!({"value":1,"unit":"N"});
        for bad in [
            wrong,
            combination("sum", "max"),
            combination("total", "absolute"),
            create("create_combination", "new", 0, json!({"name":"unknown"})),
            create(
                "create_combination_term",
                "blank",
                1,
                json!({"operand":"case"}),
            ),
            create(
                "create_combination_term",
                "unresolved",
                1,
                json!({"combination":"total"}),
            ),
            term("first-term", "total", "case"),
            term("z", "case", "total"),
            term("z", "total", "material"),
            term("z", "total", "missing"),
            call("delete_combination_term", "total"),
        ] {
            reject(&mut editor, actor, &bad);
        }
        reject(
            &mut editor,
            actor,
            &json!([combination("new", "srss"), term("z", "new", "missing")]),
        );
    }
}

#[test]
fn pack_references_hold_the_actual_identity_and_have_no_content_or_evaluation() {
    let list = catalogue();
    let data = json!({"version":"1.2","name":"Invented","checksum":"d".repeat(64),
        "redistribution_status":"invented_non_engineering_example","source_notice":"Invented example."});
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let initial = editor.model().stored().to_owned();
        let add = |v: &Value| create("add_rule_pack_ref", "pack", 1, v.clone());
        for key in ["name", "version", "checksum", "redistribution_status"] {
            let mut invalid = data.clone();
            invalid.as_object_mut().unwrap().remove(key);
            reject(&mut editor, actor, &add(&invalid));
        }
        for (key, value) in [
            ("checksum", json!("d".repeat(63))),
            ("checksum", json!("g".repeat(64))),
            ("redistribution_status", json!("unknown_class")),
            ("rules", json!("content")),
            ("source_notice", json!(" ")),
        ] {
            let mut invalid = data.clone();
            invalid[key] = value;
            reject(&mut editor, actor, &add(&invalid));
        }
        let actions = apply(&mut editor, actor, &add(&data));
        let entry = editor.model().get("pack").unwrap();
        assert_eq!(entry.kind, "rule_pack_ref");
        assert_eq!(entry.fields.len(), 5);
        for (key, expected) in data.as_object().unwrap() {
            assert_eq!(json!(entry.entered(key)), *expected);
            assert_eq!(actions[0].entries[key].source.author, actor);
        }
        reject(&mut editor, actor, &add(&data));
        reject(&mut editor, actor, &call("remove_rule_pack_ref", "missing"));
        apply(&mut editor, actor, &call("remove_rule_pack_ref", "pack"));
        assert_eq!(editor.model().stored(), initial);
    }
}

#[test]
fn an_unanswered_member_list_is_distinct_from_an_explicit_empty_line() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let unanswered = create("create_line", "L", 0, json!({"name":"Empty"}));
        assert_eq!(
            reject(&mut editor, actor, &unanswered),
            "Missing L.elements"
        );
        apply(&mut editor, actor, &line("L", &[]));
        assert_eq!(
            editor.model().get("L").unwrap().list("elements"),
            Some(&[] as &[String])
        );
    }
}

#[test]
fn first_stating_a_line_cannot_erase_its_preexisting_links() {
    let list = catalogue();
    let mut data = fixture::document().records().clone();
    let owner = data
        .records
        .iter_mut()
        .find(|row| row.id == "line")
        .unwrap();
    owner.fields.remove("elements");
    let original = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        reject(
            &mut editor,
            actor,
            &change_line("line", json!({"elements":[]})),
        );
        reject(
            &mut editor,
            actor,
            &change_line("line", json!({"elements":["spare-pipe"]})),
        );
        let first = change_line("line", json!({"elements":["pipe"]}));
        let change = apply(&mut editor, actor, &first);
        assert_eq!(change[0].records.len(), 1);
        assert_eq!(editor.model().get("pipe"), original.get("pipe"));
        let empty = change_line("line", json!({"elements":[]}));
        let release = apply(&mut editor, actor, &empty);
        assert_eq!(release[0].records.len(), 2);
        assert!(editor
            .model()
            .get("pipe")
            .unwrap()
            .entered("line")
            .is_none());
        let mut deleted = Editor::new(&list, original.clone(), ()).unwrap();
        let receipts = apply(&mut deleted, actor, &call("delete_line", "line"));
        assert_eq!(receipts[0].records.len(), 2);
        assert!(deleted
            .model()
            .get("pipe")
            .unwrap()
            .entered("line")
            .is_none());
    }
}

#[test]
fn updating_a_line_requires_a_real_change_and_preserves_any_equal_entries() {
    let list = catalogue();
    for author in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let same = change_line("line", json!({"elements":["pipe"]}));
        assert!(reject(&mut editor, author, &same).contains("Unchanged"));
        let update = change_line("line", json!({"elements":["pipe"],"name":"Outlet"}));
        let receipt = apply(&mut editor, author, &update);
        assert_eq!(receipt[0].entries["elements"].source.author, Author::Person);
        assert_eq!(receipt[0].entries["name"].source.author, author);
        reject(&mut editor, author, &update);
        reject(
            &mut editor,
            author,
            &change_line("line", json!({"name":"Outlet"})),
        );
        let changed = change_line("line", json!({"name":"Return"}));
        apply(&mut editor, author, &changed);
        assert_eq!(
            editor.model().get("line").unwrap().text("name"),
            Some("Return")
        );
    }
}

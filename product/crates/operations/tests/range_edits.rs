//! Range selection, numeric comparisons, primitive side effects and recorded history.
#[path = "support/editor.rs"]
mod fixture;
use fixture::document;
#[path = "support/example_model.rs"]
mod example_model;
use open_pipe_stress_canonical_json::model::{Author, Model, Origin};
use open_pipe_stress_operation_applier::editor::{Catalogue, Editor, History, Travel};
use serde_json::{json, Value};
use std::{fs, path::Path};

const BOTH: [Author; 2] = [Author::Person, Author::Assistant];

fn catalogue() -> Catalogue {
    Catalogue::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("declarations")).unwrap()
}

fn doc() -> Value {
    serde_json::from_str(fixture::document().stored()).unwrap()
}

fn row<'a>(m: &'a mut Value, id: &str) -> &'a mut Value {
    m["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == id)
        .unwrap()
}

fn put(m: &mut Value, id: &str, key: &str, value: Value) {
    let r = row(m, id);
    r["fields"][key] = json!({"entered":{"value":value,"source":{"author":"person","pending":false,"origin":{"kind":"entered"},"note":"old note"}}});
}

fn q(value: f64, unit: &str) -> Value {
    json!({"value":value,"unit":unit})
}

fn history<'a>(list: &'a Catalogue, m: &Value) -> History<'a, ()> {
    History::new(Editor::new(list, Model::open(&m.to_string()).unwrap(), ()).unwrap())
}

fn number(ids: &[&str], first: &str, step: &str) -> Value {
    json!({"id":"number","operation":"renumber_nodes","arguments":{"target":ids[0],"run":{"range":ids,"first":first,"step":step}}})
}

fn find(target: &str, range: Value, field: &str, sought: Value, replace: Value) -> Value {
    json!({"id":"replace","operation":"find_and_change","arguments":{"target":target,"run":{"range":range,"field":field,"find":sought,"replace":replace}}})
}

fn refused(h: &mut History<()>, actor: Author, input: &Value) -> String {
    let before = h.model().stored().to_owned();
    let steps = json!(h.steps().collect::<Vec<_>>());
    let raw = input.to_string();
    let reason = h.check(actor, "attempt", &raw).unwrap_err();
    assert_eq!(h.apply(actor, "attempt", &raw).unwrap_err(), reason);
    assert_eq!(h.model().stored(), before);
    assert_eq!(steps, json!(h.steps().collect::<Vec<_>>()));
    reason
}

fn run(h: &mut History<()>, actor: Author, input: &Value) -> Value {
    let before = h.model().stored().to_owned();
    let raw = input.to_string();
    let seen = h.check(actor, "edit", &raw).unwrap();
    assert_eq!(h.model().stored(), before);
    let len = h.steps().count();
    let applied = h.apply(actor, "edit", &raw).unwrap();
    assert_eq!(applied, seen);
    assert_eq!(h.steps().count(), len + 1);
    let edit = applied[0].expansion.as_ref().unwrap();
    assert_eq!(
        h.steps().last().unwrap().changes[0].values,
        Some(&edit.values)
    );
    for item in &edit.operations {
        let c = &item.change;
        assert_eq!(c.author, actor);
        assert_eq!(c.request, "edit");
        for (key, entry) in &c.entries {
            assert_eq!(entry.source.author, actor);
            assert_eq!(entry.source.pending, actor == Author::Assistant);
            assert_eq!(
                entry.source.origin,
                if actor == Author::Person {
                    Origin::Entered {}
                } else {
                    Origin::EnteredByAssistant {}
                }
            );
            assert!(entry.source.note.is_none() && entry.source.confirmation.is_none());
            assert_eq!(
                h.model().get(&c.target).unwrap().fields[key]
                    .entered
                    .as_ref()
                    .unwrap(),
                entry
            );
        }
    }
    let after = h.model().stored().to_owned();
    assert_ne!(before, after);
    assert_eq!(Model::open(&after).unwrap().stored(), after);
    assert_eq!(
        h.travel(actor, "back", Travel::Undo).unwrap().changes,
        applied
    );
    assert_eq!(h.model().stored(), before);
    assert_eq!(
        h.travel(actor, "again", Travel::Redo).unwrap().changes,
        applied
    );
    assert_eq!(h.model().stored(), after);
    json!(edit)
}

#[test]
fn numbers_follow_request_not_storage_and_diagnose_post_edit_duplicates() {
    let list = catalogue();
    for actor in BOTH {
        let mut m = doc();
        for (id, n) in [
            ("node", "10"),
            ("end", "20"),
            ("origin", "30"),
            ("bend-start", "70"),
            ("bend-end", "70"),
        ] {
            put(&mut m, id, "number", json!(n));
        }
        let mut h = history(&list, &m);
        let original = h.model().clone();
        let swap = run(&mut h, actor, &number(&["end", "node"], "10", "10"));
        assert_eq!(h.model().get("end").unwrap().text("number"), Some("10"));
        assert_eq!(h.model().get("node").unwrap().text("number"), Some("20"));
        assert_eq!(
            swap["selection"],
            json!([{"kind":"record","record":"end"},{"kind":"record","record":"node"},{"kind":"shared_number","number":"70","nodes":["bend-start","bend-end"]}])
        );
        let shared = run(&mut h, actor, &number(&["end", "node"], "30", "0"));
        assert_eq!(
            shared["selection"][2],
            json!({"kind":"shared_number","number":"30","nodes":["node","end","origin"]})
        );
        assert_eq!(shared["selection"][3], swap["selection"][2]);
        let precise = run(
            &mut h,
            actor,
            &number(&["end", "node"], "9007199254740993", "-1"),
        );
        assert_eq!(precise["values"]["first"], "9007199254740993");
        assert_eq!(
            h.model().get("node").unwrap().text("number"),
            Some("9007199254740992")
        );
        assert_eq!(
            h.model().get("end").unwrap().text("number"),
            Some("9007199254740993")
        );
        for old in &original.records().records {
            let new = h.model().get(&old.id).unwrap();
            if old.id == "end" || old.id == "node" {
                let mut expected = old.clone();
                expected
                    .fields
                    .insert("number".into(), new.fields["number"].clone());
                assert_eq!(new, &expected);
            } else {
                assert_eq!(old, new)
            }
        }
        let mut wrong_target = number(&["node", "end"], "4", "2");
        wrong_target["arguments"]["target"] = json!("end");
        let mut step = number(&["node"], "4", "1");
        step["arguments"]["run"]["step"] = json!(1);
        let mut numeric = number(&["node"], "3", "1");
        numeric["arguments"]["run"]["first"] = json!(3);
        for bad in [
            numeric,
            step,
            wrong_target,
            number(&["node", "node"], "1", "2"),
            number(&["node", "line"], "1", "2"),
            number(&["node", "end"], &i128::MAX.to_string(), "1"),
            number(&["node", "end"], &i128::MIN.to_string(), "-1"),
            number(&["node"], "170141183460469231731687303715884105728", "0"),
            number(&["node"], "4", "-170141183460469231731687303715884105729"),
            number(&["node"], "10.1", "-2"),
            number(&["node"], "1", "1e2"),
        ] {
            refused(&mut h, actor, &bad);
        }
        run(&mut h, actor, &number(&["node", "end"], "009", "2"));
        assert_eq!(h.model().get("end").unwrap().text("number"), Some("011"));
        run(
            &mut h,
            actor,
            &number(&["end", "node", "origin"], "+10", "-9"),
        );
        for (id, label) in [("end", "+10"), ("node", "+01"), ("origin", "-08")] {
            assert_eq!(h.model().get(id).unwrap().text("number"), Some(label));
        }
        run(
            &mut h,
            actor,
            &number(&["node", "end"], &i128::MIN.to_string(), "1"),
        );
        assert_eq!(
            h.model().get("end").unwrap().text("number"),
            Some("-170141183460469231731687303715884105727")
        );
    }
}

fn marked() -> Value {
    let mut m = doc();
    for (id, text) in [
        ("pipe", "07 A"),
        ("line", "07 A"),
        ("support", "07 A"),
        ("spare-pipe", "07 A "),
        ("bound-pipe", "7 A"),
        ("fitting", "07 a"),
    ] {
        let a = &mut row(&mut m, id)["kept"][0];
        a["key"] = json!("TAG");
        a["bytes"] = json!(text.as_bytes());
        put(&mut m, id, "name", json!("07 A"));
    }
    put(&mut m, "node", "name", json!("07 A"));
    m
}

#[test]
fn kept_selection_uses_raw_text_and_never_becomes_an_edit_or_history_expression() {
    let list = catalogue();
    for actor in BOTH {
        let mut h = history(&list, &marked());
        let old = h.model().clone();
        let range = json!({"kept":{"name":"TAG","text":"07 A"}});
        for sought in ["07 A", "nowhere"] {
            for key in ["kept", "kept.TAG", "kept[0].bytes"] {
                let input = find("pipe", range.clone(), key, json!(sought), json!("new"));
                assert_eq!(
                    refused(&mut h, actor, &input),
                    "Cannot change a kept attribute"
                );
                let batch = json!([number(&["end"], "90", "1"), input]);
                assert_eq!(
                    refused(&mut h, actor, &batch),
                    "Cannot change a kept attribute"
                );
            }
        }
        assert_eq!(
            refused(
                &mut h,
                actor,
                &find(
                    "pipe",
                    json!({"kept":{"name":"TAG","text":"absent"}}),
                    "kept",
                    json!("no"),
                    json!("yes")
                )
            ),
            "Cannot change a kept attribute"
        );
        let edit = run(
            &mut h,
            actor,
            &find("pipe", range, "name", json!("07 A"), json!("surveyed")),
        );
        assert_eq!(edit["values"]["range"], json!(["pipe", "line", "support"]));
        assert_eq!(
            edit["operations"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["operation"].as_str().unwrap())
                .collect::<Vec<_>>(),
            [
                list.operation("set_field").unwrap().name.as_str(),
                list.operation("rename_line").unwrap().name.as_str(),
                list.operation("rename_support").unwrap().name.as_str()
            ]
        );
        let step = json!(h.steps().last().unwrap());
        assert!(!step.to_string().contains("TAG"));
        for r in &old.records().records {
            let now = h.model().get(&r.id).unwrap();
            assert_eq!(r.kept, now.kept);
            if matches!(r.id.as_str(), "pipe" | "line" | "support") {
                assert_eq!(now.text("name"), Some("surveyed"))
            } else {
                assert_eq!(r, now)
            }
        }
        let explicit = run(
            &mut h,
            actor,
            &find(
                "support",
                json!(["support", "node", "pipe", "line"]),
                "name",
                json!("surveyed"),
                json!("east"),
            ),
        );
        assert_eq!(
            explicit["values"]["range"],
            json!(["support", "node", "pipe", "line"])
        );
        assert_eq!(explicit["selection"][4]["record"], "support");
        assert_eq!(explicit["selection"][5]["record"], "pipe");
        assert_eq!(explicit["selection"][6]["record"], "line");
    }
}

#[test]
fn exact_same_units_and_canonical_tolerance_boundaries_in_both_directions() {
    let list = catalogue();
    let mut m = doc();
    let force = row(&mut m, "load").clone();
    for (label, value, unit) in [
        ("exact", 1., "kN"),
        ("adjacent", 1.0000000000000002, "kN"),
        ("inside", 1000.0000000000008, "N"),
        ("outside", 1000.0000000000009, "N"),
        ("away", 1000., "N"),
    ] {
        let mut item = force.clone();
        item["id"] = json!(label);
        m["records"].as_array_mut().unwrap().push(item);
        put(&mut m, label, "force_y", q(value, unit));
        put(&mut m, label, "force_x", q(1., "kN"));
    }
    for actor in BOTH {
        let mut h = history(&list, &m);
        let old = h.model().clone();
        let range = json!(["inside", "adjacent", "exact", "outside", "load"]);
        let edit = run(
            &mut h,
            actor,
            &find(
                "inside",
                range.clone(),
                "force_y",
                q(1., "kN"),
                q(-2., "lbf"),
            ),
        );
        assert_eq!(edit["values"]["range"], range);
        let chosen = edit["selection"]
            .as_array()
            .unwrap()
            .iter()
            .skip(5)
            .map(|item| item["record"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(chosen, ["inside", "exact", "load"]);
        for id in ["inside", "exact", "load"] {
            let record = h.model().get(id).unwrap();
            assert_eq!(json!(record.quantity("force_y").unwrap()), q(-2., "lbf"));
            assert_eq!(
                record.fields.get("force_x"),
                old.get(id).unwrap().fields.get("force_x")
            );
        }
        for id in ["outside", "adjacent", "away"] {
            assert_eq!(h.model().get(id), old.get(id))
        }
        let reverse = run(
            &mut h,
            actor,
            &find(
                "away",
                json!(["away", "adjacent", "outside"]),
                "force_y",
                q(1000., "N"),
                q(2., "kN"),
            ),
        );
        assert_eq!(reverse["selection"][3]["record"], "away");
        assert_eq!(reverse["selection"][4]["record"], "adjacent");
        assert_eq!(reverse["operations"].as_array().unwrap().len(), 2);
    }
}

#[test]
fn temperatures_use_kelvin_in_both_directions() {
    let list = catalogue();
    let mut m = doc();
    put(&mut m, "pipe", "installation_temperature", q(-20., "degC"));
    put(
        &mut m,
        "spare-pipe",
        "installation_temperature",
        q(-4., "degF"),
    );
    put(&mut m, "node", "z", q(0., "m"));
    for id in ["pipe", "spare-pipe"] {
        put(&mut m, id, "local_y_x", q(0., "1"));
        put(&mut m, id, "local_y_y", q(0., "1"));
        put(&mut m, id, "local_y_z", q(1., "1"));
        put(&mut m, id, "section", json!("section"));
        put(&mut m, id, "material", json!("material"));
    }
    for actor in BOTH {
        let mut h = history(&list, &m);
        let single = find(
            "pipe",
            json!(["pipe"]),
            "installation_temperature",
            q(-20., "degC"),
            q(298., "K"),
        );
        h.check(actor, "control", &single.to_string()).unwrap();
        let late = find(
            "pipe",
            json!(["pipe", "spare-pipe"]),
            "installation_temperature",
            q(-20., "degC"),
            q(298., "K"),
        );
        assert!(refused(&mut h, actor, &late).contains("spare-pipe.from_node"));
    }
    put(&mut m, "spare-pipe", "from_node", json!("origin"));
    put(&mut m, "spare-pipe", "to_node", json!("node"));
    for actor in BOTH {
        for sought in [q(-20., "degC"), q(-4., "degF")] {
            let mut h = history(&list, &m);
            let edit = run(
                &mut h,
                actor,
                &find(
                    "spare-pipe",
                    json!(["spare-pipe", "pipe"]),
                    "installation_temperature",
                    sought,
                    q(298., "K"),
                ),
            );
            assert_eq!(edit["operations"].as_array().unwrap().len(), 2);
            for id in ["pipe", "spare-pipe"] {
                assert_eq!(
                    json!(h
                        .model()
                        .get(id)
                        .unwrap()
                        .quantity("installation_temperature")
                        .unwrap()),
                    q(298., "K")
                )
            }
        }
    }
}

#[test]
fn replay_does_not_add_another_match_and_offers_are_not_entered_values() {
    let list = catalogue();
    let mut m = doc();
    put(&mut m, "end", "number", json!("23"));
    for actor in BOTH {
        let mut h = history(&list, &m);
        let old = h.model().clone();
        let input = find(
            "node",
            json!(["node", "unused-node", "end"]),
            "number",
            json!("23"),
            json!("87"),
        );
        let edit = run(&mut h, actor, &input);
        assert_eq!(edit["operations"].as_array().unwrap().len(), 1);
        assert_eq!(edit["selection"][3]["record"], "end");
        assert_eq!(h.model().get("node"), old.get("node"));
        assert_eq!(h.model().get("unused-node"), old.get("unused-node"));
        let independent = json!({"id":"mark","operation":"rename_node","arguments":{"target":"origin","values":{"name":"still here"}}});
        h.apply(actor, "independent", &independent.to_string())
            .unwrap();
        h.travel(actor, "selective", Travel::UndoStep(1)).unwrap();
        assert_eq!(
            h.model().get("origin").unwrap().text("name"),
            Some("still here")
        );
        let offer = json!({"id":"take","operation":"use_offered_value","arguments":{"target":"node","field":"number"}});
        h.apply(actor, "choice", &offer.to_string()).unwrap();
        let proposed = h.model().get("node").unwrap().clone();
        assert!(matches!(
            proposed.fields["number"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .origin,
            Origin::Proposed { .. }
        ));
        let fresh = h.check(actor, "fresh", &input.to_string()).unwrap();
        assert_eq!(fresh[0].expansion.as_ref().unwrap().operations.len(), 2);
        let replay = h.travel(actor, "restore", Travel::RedoStep(1)).unwrap();
        assert_eq!(json!(replay.changes[0].expansion.as_ref().unwrap()), edit);
        assert_eq!(h.model().get("node"), Some(&proposed));
        assert_eq!(h.model().get("end").unwrap().text("number"), Some("87"));
        assert_eq!(
            h.model().get("origin").unwrap().text("name"),
            Some("still here")
        );
    }
}

// Why: This tests both installation states even after another contributor ships a cap label edit.
fn cap_catalogues() -> (Catalogue, Catalogue) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("declarations");
    let resources: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(Result::unwrap)
        .filter(|item| item.file_name() != ".DS_Store")
        .filter_map(|item| {
            let text = fs::read_to_string(item.path()).unwrap();
            let spec: Value = serde_json::from_str(&text).unwrap();
            let effect = &spec["effect"];
            let has_name = |values: &Value| {
                values
                    .as_array()
                    .is_some_and(|a| a.contains(&json!("name")))
            };
            let supplied = has_name(&effect["records"]["cap"])
                || effect["record"] == "cap"
                    && has_name(&effect["fields"])
                    && effect["action"] == "enter";
            (!supplied).then(|| (item.path(), text))
        })
        .collect();
    let without = Catalogue::from_resources(resources.clone()).unwrap();
    let extra = json!({"name":"trial_cap_label","description":"Name the selected cap",
        "effect":{"action":"modify","records":{"cap":["name"]}},
        "example":{"target":"cap","record":"cap","values":{"name":"Seal"}}});
    let with = Catalogue::from_resources(
        resources
            .into_iter()
            .chain([("trial_cap_label.json".into(), extra.to_string())]),
    )
    .unwrap();
    (without, with)
}

#[test]
fn unsupported_matching_fields_block_every_part_but_absences_do_not() {
    let (list, supplied) = cap_catalogues();
    let mut m = marked();
    let source = m["project"]["source"].clone();
    let mut cap = json!({"kind":"cap","id":"cap","source":source,"fields":{}});
    let mut kept = row(&mut m, "line")["kept"].clone();
    kept[0]["id"] = json!("cap-tag");
    cap["kept"] = kept;
    m["records"].as_array_mut().unwrap().push(cap);
    put(&mut m, "cap", "name", json!("07 A"));
    for actor in BOTH {
        let mut h = history(&list, &m);
        for range in [
            json!(["pipe", "cap"]),
            json!({"kept":{"name":"TAG","text":"07 A"}}),
        ] {
            let input = find("pipe", range, "name", json!("07 A"), json!("changed"));
            let reason = refused(&mut h, actor, &input);
            assert!(reason.contains("cap.name"), "{reason}");
            let mut available = history(&supplied, &m);
            let applied = run(&mut available, actor, &input);
            let last = applied["operations"].as_array().unwrap().last().unwrap();
            assert_eq!(
                last["operation"],
                supplied.operation("trial_cap_label").unwrap().name
            );
            assert_eq!(last["arguments"]["record"], "cap");
            assert_eq!(
                available.model().get("cap").unwrap().text("name"),
                Some("changed")
            );
        }
        let mut missing = m.clone();
        row(&mut missing, "cap")["fields"]
            .as_object_mut()
            .unwrap()
            .remove("name");
        let mut h = history(&list, &missing);
        let edit = run(
            &mut h,
            actor,
            &find(
                "pipe",
                json!(["pipe", "cap"]),
                "name",
                json!("07 A"),
                json!("done"),
            ),
        );
        assert_eq!(edit["values"]["range"], json!(["pipe", "cap"]));
        assert_eq!(edit["operations"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn specialized_edits_and_changed_sources() {
    let list = catalogue();
    let mut data = doc();
    put(&mut data, "pipe", "section", json!("section"));
    for actor in BOTH {
        let mut h = history(&list, &data);
        let stored = h.model().get("pipe").unwrap().fields["imported_weight"].clone();
        let command = find(
            "pipe",
            json!(["pipe"]),
            "section",
            json!("section"),
            json!("bound-size"),
        );
        let reason = refused(&mut h, actor, &command);
        assert!(
            reason.contains("pipe.section_weight")
                && reason.contains(&list.operation("assign_section").unwrap().name),
            "{reason}"
        );
        let direct = json!({"id":"direct","operation":"assign_section","arguments":{"target":"pipe","section":"bound-size"}});
        h.apply(actor, "dedicated", &direct.to_string()).unwrap();
        assert!(h
            .model()
            .get("pipe")
            .unwrap()
            .entered("section_weight")
            .is_none());
        let mut clean = data.clone();
        row(&mut clean, "pipe")["fields"]
            .as_object_mut()
            .unwrap()
            .remove("section_weight");
        let mut h = history(&list, &clean);
        let chosen = run(
            &mut h,
            actor,
            &find(
                "pipe",
                json!(["pipe"]),
                "section",
                json!("section"),
                json!("bound-size"),
            ),
        );
        assert_eq!(
            chosen["operations"][0]["operation"],
            list.operation("assign_section").unwrap().name.as_str()
        );
        let updated = h.model().get("pipe").unwrap();
        assert!(updated.entered("section_weight").is_none());
        assert_eq!(updated.fields["imported_weight"], stored);
        let setting = run(
            &mut h,
            actor,
            &find(
                "project",
                json!(["project"]),
                "up",
                json!("+Z"),
                json!("-Y"),
            ),
        );
        assert_eq!(
            setting["operations"][0]["operation"],
            list.operation("set_model_setting").unwrap().name.as_str()
        );
        let weight = find(
            "pipe",
            json!(["pipe"]),
            "imported_weight",
            q(6., "kg/m"),
            q(9., "kg/m"),
        );
        assert!(refused(&mut h, actor, &weight).contains("pipe.imported_weight"));
        let reconnect = find(
            "support",
            json!(["support"]),
            "node",
            json!("node"),
            json!("end"),
        );
        assert!(refused(&mut h, actor, &reconnect).contains("connectivity"));
        let only_offer = find(
            "node",
            json!(["node", "unused-node"]),
            "number",
            json!("23"),
            json!("24"),
        );
        assert!(refused(&mut h, actor, &only_offer).contains("No match"));
    }
}

#[test]
fn equal_values_keep_their_origins_and_confirmation_depends_on_the_actual_block() {
    let list = catalogue();
    let mut m = doc();
    put(&mut m, "node", "number", json!("001"));
    for actor in BOTH {
        let mut h = history(&list, &m);
        let first = h.model().get("node").unwrap().clone();
        let n = number(&["node", "end"], "001", "0");
        h.apply(actor, "entry", &n.to_string()).unwrap();
        assert_eq!(&first, h.model().get("node").unwrap());
        assert_eq!(h.model().get("end").unwrap().text("number"), Some("001"));
        if actor == Author::Assistant {
            let ok = json!({"id":"ok","operation":"confirm_value","arguments":{"target":"end","field":"number"}});
            h.apply(Author::Person, "seen", &ok.to_string()).unwrap();
            let now = h.model().stored().to_owned();
            let why = h
                .travel(Author::Assistant, "remove", Travel::UndoStep(1))
                .unwrap_err();
            assert!(why.contains("end.number"), "{why}");
            assert_eq!(now, h.model().stored());
            h.travel(Author::Person, "back", Travel::UndoStep(2))
                .unwrap();
            h.travel(Author::Assistant, "back", Travel::UndoStep(1))
                .unwrap();
            h.travel(Author::Person, "redo", Travel::RedoStep(1))
                .unwrap();
            h.travel(Author::Person, "redo", Travel::RedoStep(2))
                .unwrap();
            assert_eq!(now, h.model().stored());
        }
    }
}

#[test]
fn changes_on_linked_records_outside_the_range_block_only_when_they_occur() {
    let list = catalogue();
    for actor in BOTH {
        for (target, key, old, new) in [
            ("section", "wall_thickness", q(10., "mm"), q(12., "mm")),
            (
                "material",
                "density",
                q(7800., "kg/m^3"),
                q(8000., "kg/m^3"),
            ),
        ] {
            let mut m = doc();
            put(&mut m, "material", "density", q(7800., "kg/m^3"));
            put(&mut m, "pipe", "section", json!("section"));
            put(&mut m, "pipe", "material", json!("material"));
            put(&mut m, "pipe", "bare_basis", json!("from_section"));
            put(
                &mut m,
                "pipe",
                "conversion_basis",
                json!("force_per_length"),
            );
            put(&mut m, "pipe", "conversion_gravity", q(9.81, "m/s^2"));
            let mut h = history(&list, &m);
            let input = find(target, json!([target]), key, old.clone(), new.clone());
            let why = refused(&mut h, actor, &input);
            for field in ["pipe.section_weight", "pipe.conversion_basis"] {
                assert!(why.contains(field), "{why}")
            }
            assert!(why.contains(&list.operation("set_field").unwrap().name));
            let first = number(&["node", "end"], "40", "-10");
            let batch = json!([first, input]);
            assert_eq!(refused(&mut h, actor, &batch), why);
            let direct = json!({"id":"dedicated","operation":"set_field","arguments":{"target":target,"record":target,"values":{(key):new}}});
            h.apply(actor, "direct", &direct.to_string()).unwrap();
            for field in ["section_weight", "conversion_basis"] {
                assert!(h.model().get("pipe").unwrap().entered(field).is_none())
            }
            let mut harmless = m.clone();
            row(&mut harmless, "pipe")["fields"]
                .as_object_mut()
                .unwrap()
                .remove(target);
            let mut h = history(&list, &harmless);
            let old_pipe = h.model().get("pipe").unwrap().clone();
            run(&mut h, actor, &input);
            assert_eq!(h.model().get("pipe").unwrap(), &old_pipe);
            let mut clean = m.clone();
            for field in [
                "section_weight",
                "conversion_basis",
                "bare_basis",
                "conversion_gravity",
            ] {
                row(&mut clean, "pipe")["fields"]
                    .as_object_mut()
                    .unwrap()
                    .remove(field);
            }
            let mut h = history(&list, &clean);
            let old_pipe = h.model().get("pipe").unwrap().clone();
            run(&mut h, actor, &input);
            assert_eq!(h.model().get("pipe").unwrap(), &old_pipe);
        }
    }
}

#[test]
fn an_explicit_weight_edit_can_keep_the_active_conversion_basis() {
    let list = catalogue();
    let mut m = doc();
    put(&mut m, "node", "z", q(0., "m"));
    put(&mut m, "pipe", "section", json!("section"));
    put(&mut m, "pipe", "material", json!("material"));
    for (key, n) in [("local_y_x", 0.), ("local_y_y", 0.), ("local_y_z", 1.)] {
        put(&mut m, "pipe", key, q(n, "1"));
    }
    put(&mut m, "pipe", "bare_basis", json!("entered"));
    put(&mut m, "pipe", "entered_weight", q(15., "kg/m"));
    put(&mut m, "pipe", "conversion_gravity", q(9.81, "m/s^2"));
    put(&mut m, "pipe", "conversion_basis", json!("mass_per_length"));
    for actor in BOTH {
        let mut h = history(&list, &m);
        let before = h.model().get("pipe").unwrap().clone();
        let weight = |v| find("pipe", json!(["pipe"]), "entered_weight", q(15., "kg/m"), v);
        let why = refused(&mut h, actor, &weight(q(180., "N/m")));
        assert!(why.contains("pipe.conversion_basis"), "{why}");
        run(&mut h, actor, &weight(q(17., "kg/m")));
        let after = h.model().get("pipe").unwrap();
        for key in [
            "conversion_gravity",
            "conversion_basis",
            "bare_basis",
            "imported_weight",
            "section_weight",
        ] {
            assert_eq!(before.fields[key], after.fields[key]);
        }
    }
}

#[path = "../../model-records/tests/support/cantilever.rs"]
pub mod beam;
#[path = "support/weights.rs"]
pub mod weights;

#[test]
fn a_coordinate_change_must_not_restate_a_load_outside_the_selection() {
    let list = catalogue();
    let points = [[0., 0., 0.], [3., 0., 0.], [7., 0., 0.]];
    let load = weights::line("weight", "AB", [0., 0., -23.]);
    let opening =
        Model::from_records(weights::pair(points, [Some([0., 1., 0.]); 2], vec![load])).unwrap();
    for actor in BOTH {
        let mut h = History::new(Editor::new(&list, opening.clone(), ()).unwrap());
        let lift = find("A", json!(["A"]), "z", q(0., "m"), q(4., "m"));
        let reason = refused(&mut h, actor, &lift);
        assert!(
            reason.contains("A.z") && reason.contains("weight.z"),
            "{reason}"
        );
        let direct = json!({"id":"turn","operation":"set_field","arguments":{
            "target":"A","record":"node","values":{"z":q(4.,"m")}}});
        let control = h.check(actor, "direct", &direct.to_string()).unwrap();
        // Why: The new local X and Z point along (3,0,-4)/5 and (4,0,3)/5.
        let weight = control[0]
            .records
            .iter()
            .filter_map(|row| row.after.as_ref())
            .find(|r| r.record.id == "weight")
            .unwrap();
        for (key, expected) in [("x", 23. * 4. / 5.), ("z", -23. * 3. / 5.)] {
            let force = weight.record.quantity(key).unwrap();
            assert_eq!(force.unit, "N/m");
            assert!((force.value - expected).abs() <= 64. * f64::EPSILON * 23.);
        }
        let extend = find("A", json!(["A"]), "x", q(0., "m"), q(-1., "m"));
        run(&mut h, actor, &extend);
        assert_eq!(opening.get("weight"), h.model().get("weight"));
        assert_eq!(opening.get("AB"), h.model().get("AB"));
    }
}

#[test]
fn invalid_ranges_and_nonliteral_values_leave_the_previous_redo_intact() {
    let list = catalogue();
    for actor in BOTH {
        let mut h = history(&list, &marked());
        let valid = find(
            "line",
            json!(["line", "pipe"]),
            "name",
            json!("07 A"),
            json!("west"),
        );
        let edit = run(&mut h, actor, &valid);
        h.travel(actor, "back", Travel::Undo).unwrap();
        for range in [
            json!(["pipe", "line"]),
            json!(["line", "missing"]),
            json!(["line", "line"]),
            json!([]),
            json!({"kept":{"name":"tag","text":"07 A"}}),
            json!({"kept":{"name":"TAG","text":"07 a "}}),
        ] {
            let mut bad = valid.clone();
            bad["arguments"]["run"]["range"] = range;
            refused(&mut h, actor, &bad);
        }
        for key in ["find", "replace"] {
            let mut bad = find("load", json!(["load"]), "force_y", q(1., "kN"), q(5., "N"));
            bad["arguments"]["run"][key] = json!([1., "kN"]);
            refused(&mut h, actor, &bad);
        }
        let replay = h.travel(actor, "again", Travel::Redo).unwrap();
        assert_eq!(json!(replay.changes[0].expansion.as_ref().unwrap()), edit);
    }
}

fn assignments(kind: &str, key: &str, left: Value, right: Value) -> Value {
    let mut m = json!(example_model::example_document().records());
    let (owner, id) = match kind {
        "operating_values" => ("condition", "hot"),
        "test_values" => ("case", "test-case"),
        _ => unreachable!(),
    };
    for (target, element, value) in [("first", "pipe", left), ("second", "next-row", right)] {
        let item = json!({"kind":kind,"id":target,"fields":{},"source":m["project"]["source"]});
        m["records"].as_array_mut().unwrap().push(item);
        put(&mut m, target, owner, json!(id));
        put(&mut m, target, "element", json!(element));
        put(&mut m, target, key, value);
    }
    m
}

#[test]
fn standardizing_units_keeps_every_match_and_changes_only_different_assignments() {
    let list = catalogue();
    for actor in BOTH {
        for kind in ["operating_values", "test_values"] {
            for (key, desired, other) in [
                ("temperature", q(20., "degC"), q(68., "degF")),
                ("pressure", q(2., "bar"), q(200., "kPa")),
                (
                    "contents_density",
                    q(1000., "kg/m^3"),
                    q(0.03612729200008368, "lb/in^3"),
                ),
            ] {
                let m = assignments(kind, key, desired.clone(), other.clone());
                for ids in [["first", "second"], ["second", "first"]] {
                    let mut h = history(&list, &m);
                    let unchanged = h.model().get("first").unwrap().clone();
                    let input = find(ids[0], json!(ids), key, other.clone(), desired.clone());
                    let edit = run(&mut h, actor, &input);
                    assert_eq!(edit["values"]["range"], json!(ids));
                    assert_eq!(edit["selection"].as_array().unwrap().len(), 4);
                    for (i, id) in ids.iter().enumerate() {
                        let prior = if *id == "first" { &desired } else { &other };
                        assert_eq!(
                            edit["selection"][i + 2],
                            json!({"kind":"match","record":id,"field":key,"value":prior})
                        );
                    }
                    assert_eq!(edit["operations"].as_array().unwrap().len(), 1);
                    assert_eq!(edit["operations"][0]["target"], "second");
                    assert_eq!(h.model().get("first"), Some(&unchanged));
                    assert_eq!(
                        json!(h.model().get("second").unwrap().entered(key).unwrap()),
                        desired
                    );
                    assert_eq!(
                        refused(&mut h, actor, &input),
                        "All matches already hold the replacement"
                    );
                }
            }
        }
    }
}

#[test]
fn an_entirely_unchanged_range_refuses_without_losing_sources() {
    let list = catalogue();
    for actor in BOTH {
        let mut h = history(&list, &marked());
        let input = find(
            "pipe",
            json!(["pipe", "line", "support"]),
            "name",
            json!("07 A"),
            json!("07 A"),
        );
        assert_eq!(
            refused(&mut h, actor, &input),
            "All matches already hold the replacement"
        );
    }
}

#[test]
fn celsius_aliases_require_exact_values_but_preserve_requested_spelling() {
    let list = catalogue();
    for actor in BOTH {
        for (stored, searched) in [("C", "degC"), ("degC", "C")] {
            let m = assignments(
                "operating_values",
                "temperature",
                q(-20., stored),
                q(10., stored),
            );
            let mut h = history(&list, &m);
            let input = |n| {
                find(
                    "first",
                    json!(["first"]),
                    "temperature",
                    q(n, searched),
                    q(-20., searched),
                )
            };
            assert_eq!(
                refused(&mut h, actor, &input(-20.0000000000002)),
                "No match for temperature"
            );
            run(&mut h, actor, &input(-20.));
            assert_eq!(
                h.model()
                    .get("first")
                    .unwrap()
                    .quantity("temperature")
                    .unwrap()
                    .unit,
                searched
            );
        }
    }
}

#[test]
fn a_project_moment_reference_can_change_without_reconnecting_a_support() {
    let list = catalogue();
    let mut m = doc();
    m["project"]["fields"]["moment_reference"] =
        json!({"entered":{"source":m["project"]["source"],"value":"origin"}});
    for actor in BOTH {
        let mut h = history(&list, &m);
        let before = h.model().records().records.clone();
        let input = find(
            "project",
            json!(["project"]),
            "moment_reference",
            json!("origin"),
            json!("end"),
        );
        let edit = run(&mut h, actor, &input);
        assert_eq!(
            edit["operations"][0]["operation"],
            list.operation("set_model_setting").unwrap().name
        );
        assert_eq!(
            h.model().records().project.text("moment_reference"),
            Some("end")
        );
        assert_eq!(h.model().records().records, before);
        let reconnect = find(
            "support",
            json!(["support"]),
            "node",
            json!("node"),
            json!("origin"),
        );
        assert!(refused(&mut h, actor, &reconnect).contains("connectivity"));
    }
}

#[test]
fn an_explicit_pressure_search_preserves_the_basis_of_each_selected_record() {
    use open_pipe_stress_canonical_json::model::PressureBasis;
    let list = catalogue();
    let mut m = assignments("operating_values", "pressure", q(100., "kPa"), q(2., "bar"));
    put(&mut m, "spare-region", "pressure_basis", json!("absolute"));
    for actor in BOTH {
        let mut h = history(&list, &m);
        let input = find(
            "first",
            json!(["first", "spare-region"]),
            "pressure",
            q(1., "bar"),
            q(125., "kPa"),
        );
        let edit = run(&mut h, actor, &input);
        assert_eq!(edit["operations"].as_array().unwrap().len(), 2);
        for (id, basis) in [
            ("first", PressureBasis::Gauge),
            ("spare-region", PressureBasis::Absolute),
        ] {
            let rec = h.model().get(id).unwrap();
            assert_eq!(rec.pressure_basis("pressure"), Some(basis));
            assert_eq!(json!(rec.quantity("pressure").unwrap()), q(125., "kPa"));
        }
    }
}

#[test]
fn one_element_can_standardize_equal_temperatures_across_condition_sets() {
    let list = catalogue();
    let mut m = assignments(
        "operating_values",
        "temperature",
        q(20., "degC"),
        q(68., "degF"),
    );
    put(&mut m, "second", "condition", json!("unused-condition"));
    put(&mut m, "second", "element", json!("pipe"));
    for actor in BOTH {
        for ids in [["first", "second"], ["second", "first"]] {
            let mut h = history(&list, &m);
            let before = h.model().clone();
            let input = find(
                ids[0],
                json!(ids),
                "temperature",
                q(20., "degC"),
                q(68., "degF"),
            );
            let edit = run(&mut h, actor, &input);
            assert_eq!(edit["operations"].as_array().unwrap().len(), 1);
            assert_eq!(edit["operations"][0]["target"], "first");
            assert_eq!(h.model().get("second"), before.get("second"));
            let changed = h.model().get("first").unwrap();
            assert_eq!(
                json!(changed.quantity("temperature").unwrap()),
                q(68., "degF")
            );
            for key in ["element", "condition"] {
                assert_eq!(
                    changed.fields[key],
                    before.get("first").unwrap().fields[key]
                );
            }
            assert_eq!(
                refused(&mut h, actor, &input),
                "All matches already hold the replacement"
            );
        }
    }
}

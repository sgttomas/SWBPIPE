//! Exercise the actual selection routes and compare model and receipt after reopening.
#[path = "support/editor.rs"]
mod fixture;
#[path = "support/requests.rs"]
mod requests;
use open_pipe_stress_canonical_json::model::{Author, Model, Origin};
use open_pipe_stress_operation_applier::editor::{Editor, Sources};
use requests::*;
use serde_json::{json, Value};

fn select(name: &str, target: &str, field: &str) -> Value {
    json!({"id":format!("{name}-{field}"),"operation":name,"arguments":{"target":target,"field":field}})
}
fn carry(target: &str, key: &str) -> Value {
    select("carry_from_above", target, key)
}
fn offer(target: &str, key: &str) -> Value {
    select("use_offered_value", target, key)
}
fn confirm(target: &str, key: &str) -> Value {
    select("confirm_value", target, key)
}
fn q(value: f64, unit: &str) -> Value {
    json!({"value":value,"unit":unit})
}

#[test]
fn only_an_actual_proposal_can_supply_the_value_and_confirmation_preserves_it() {
    let list = catalogue();
    for actor in AUTHORS {
        let base = fixture::document();
        let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
        let put = offer("node", "number");
        let receipt = apply(&mut editor, actor, &put);
        let expected = Origin::Proposed {
            proposal: format!("{}:node.number", base.state_id()),
        };
        let record = editor.model().get("node").unwrap();
        assert_eq!(record.text("number"), Some("23"));
        assert_eq!(
            record.fields["number"].offered,
            base.get("node").unwrap().fields["number"].offered
        );
        let entry = &receipt[0].entries["number"];
        assert_eq!(&entry.source.origin, &expected);
        assert_eq!(entry.source.author, actor);
        assert_eq!(entry.source.pending, actor == Author::Assistant);
        assert_eq!(record.fields["number"].entered.as_ref(), Some(entry));
        let before = editor.model().stored().to_owned();
        apply(&mut editor, Author::Person, &put);
        apply(&mut editor, Author::Assistant, &confirm("node", "number"));
        assert_eq!(editor.model().stored(), before);
        apply(&mut editor, Author::Person, &confirm("node", "number"));
        let source = &editor.model().get("node").unwrap().fields["number"]
            .entered
            .as_ref()
            .unwrap()
            .source;
        assert_eq!(source.origin, expected);
        assert!(!source.pending);
        assert_eq!(source.author, actor);
        assert_eq!(source.confirmation.is_some(), actor == Author::Assistant);
        let mut forgery = put.clone();
        forgery["arguments"]["origin"] = json!({"kind":"imported","file":"fake","record":"fake"});
        for bad in [
            forgery,
            offer("node", "x"),
            offer("missing", "number"),
            offer("node", " "),
            offer("node", "kept"),
        ] {
            reject(&mut editor, actor, &bad);
        }
    }
}

fn layout() -> Model {
    let mut raw: Value = serde_json::from_str(fixture::document().stored()).unwrap();
    let by = raw["project"]["source"].clone();
    let field = |value: Value| json!({"entered":{"source":by,"value":value}});
    let rows = raw["records"].as_array_mut().unwrap();
    let a = rows
        .iter_mut()
        .find(|row| row["id"] == "bound-pipe")
        .unwrap();
    for (key, value) in [
        ("material", json!("material")),
        ("installation_temperature", q(45., "degC")),
        ("insulation_thickness", q(0.25, "in")),
        ("insulation_density", q(18., "kg/m^3")),
        ("lining_thickness", q(4., "mm")),
        ("lining_density", q(1350., "kg/m^3")),
        ("coating_thickness", q(1., "mm")),
        ("coating_density", q(920., "kg/m^3")),
        ("exposed_to_wind", json!(true)),
    ] {
        a["fields"][key] = field(value);
    }
    let b = rows.iter_mut().find(|row| row["id"] == "pipe").unwrap();
    for (key, value) in [
        ("from_node", json!("origin")),
        ("section", json!("section")),
        ("material", json!("material")),
        ("local_y_x", q(0., "1")),
        ("local_y_y", q(1., "1")),
        ("local_y_z", q(0., "1")),
    ] {
        b["fields"][key] = field(value);
    }
    rows.push(json!({"kind":"condition","id":"warm","source":by,"fields":{"name":field(json!("Operating"))}}));
    rows.push(
        json!({"kind":"operating_values","id":"values-b","source":by,"fields":{
        "condition":field(json!("warm")),"element":field(json!("pipe"))}}),
    );
    rows.push(
        json!({"kind":"operating_values","id":"values-a","source":by,"fields":{
        "condition":field(json!("warm")),"element":field(json!("bound-pipe")),
        "temperature":field(q(360.,"K")),"pressure":field(q(400.,"kPa")),
        "contents_name":field(json!("Water")),"contents_density":field(q(950.,"kg/m^3"))}}),
    );
    Model::open(&raw.to_string()).unwrap()
}

#[test]
fn carry_reads_the_preceding_layout_element_or_its_assignment_for_the_same_condition() {
    let list = catalogue();
    for actor in AUTHORS {
        let base = layout();
        let mut sources = Sources::default();
        sources.layout(&["bound-pipe", "pipe"]).unwrap();
        for rows in [["pipe", "pipe"], ["", "pipe"], ["pipe", " end"]] {
            assert!(sources.layout(&rows).is_err());
        }
        let mut editor = Editor::new(&list, base.clone(), ())
            .unwrap()
            .with_sources(sources);
        let mut steps = Vec::new();
        for field in [
            "section",
            "installation_temperature",
            "insulation_thickness",
            "insulation_density",
            "lining_thickness",
            "lining_density",
            "coating_thickness",
            "coating_density",
            "exposed_to_wind",
        ] {
            steps.push(carry("pipe", field));
        }
        for field in [
            "temperature",
            "pressure",
            "contents_name",
            "contents_density",
        ] {
            steps.push(carry("values-b", field));
        }
        let receipt = apply(&mut editor, actor, &json!(steps));
        for (step, change) in steps.iter().zip(&receipt) {
            let target = step["arguments"]["target"].as_str().unwrap();
            let key = step["arguments"]["field"].as_str().unwrap();
            let source = if target == "pipe" {
                "bound-pipe"
            } else {
                "values-a"
            };
            let selected = &change.entries[key];
            assert_eq!(
                Some(&selected.value),
                base.get(source).unwrap().entered(key)
            );
            assert_eq!(
                selected.source.origin,
                Origin::Carried {
                    record: source.into(),
                    field: key.into()
                }
            );
            assert_eq!(selected.source.author, actor);
            assert_eq!(selected.source.pending, actor == Author::Assistant);
            assert_eq!(
                editor.model().get(target).unwrap().fields[key]
                    .entered
                    .as_ref(),
                Some(selected)
            );
        }
        assert_eq!(editor.model().get("bound-pipe"), base.get("bound-pipe"));
        assert_eq!(editor.model().get("values-a"), base.get("values-a"));
        let pipe = editor.model().get("pipe").unwrap();
        assert_eq!(pipe.kept, base.get("pipe").unwrap().kept);
        assert!(pipe.entered("section_weight").is_none());
        assert_eq!(
            pipe.fields["imported_weight"],
            base.get("pipe").unwrap().fields["imported_weight"]
        );
        let prior = pipe.fields["installation_temperature"].clone();
        let note = json!({"id":"note","operation":"set_source_note","arguments":{
            "target":"pipe","field":"section","note":"Surveyed row"}});
        apply(&mut editor, Author::Person, &note);
        assert_eq!(
            editor.model().get("pipe").unwrap().fields["installation_temperature"],
            prior
        );
        let mut forged = carry("pipe", "section");
        forged["arguments"]["record"] = json!("other");
        for bad in [
            forged,
            carry("bound-pipe", "section"),
            carry("pipe", "kept"),
            carry("pipe", "from_node"),
            carry("node", "x"),
            carry("values-b", "condition"),
            carry("values-b", "section"),
        ] {
            reject(&mut editor, actor, &bad);
        }
    }
}

#[test]
fn only_the_personal_provider_can_import_and_an_ordinary_edit_cannot_claim_a_file() {
    let list = catalogue();
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/imported-row.json");
    let original = std::fs::read(&path).unwrap();
    let input: Value = serde_json::from_slice(&original).unwrap();
    let file = path.file_name().unwrap().to_str().unwrap();
    let source_row = input["record"].as_str().unwrap();
    let creation = input["creation"].to_string();
    let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
    let before = editor.model().stored().to_owned();
    let person = Author::Person;
    let assistant = Author::Assistant;
    for (actor, request, name, record, wire) in [
        (assistant, "read", file, source_row, creation.clone()),
        (person, " ", file, source_row, creation.clone()),
        (person, "read", "", source_row, creation.clone()),
        (person, "read", "/Users/person/rows.json", source_row, creation.clone()),
        (person, "read", r"work\rows.json", source_row, creation.clone()),
        (person, "read", file, " ", creation.clone()),
        (person, "read", file, source_row, input.to_string()),
        (
            person,
            "read",
            file,
            source_row,
            call("delete_node", "missing").to_string(),
        ),
        (
            person,
            "read",
            file,
            source_row,
            offer("absent", "number").to_string(),
        ),
        (
            person,
            "read",
            file,
            source_row,
            create("create_node", "bad", 0, json!({"x":q(1.,"N")})).to_string(),
        ),
        (
            person,
            "read",
            file,
            source_row,
            creation.replace("\"position\":1", "\"position\":1.0000000000000000001"),
        ),
    ] {
        let message = editor
            .check_import_record(actor, request, name, record, &wire)
            .unwrap_err();
        assert_eq!(
            editor
                .import_record(actor, request, name, record, &wire)
                .unwrap_err(),
            message
        );
        assert_eq!(editor.model().stored(), before);
    }
    let preview = editor
        .check_import_record(person, "read", file, source_row, &creation)
        .unwrap();
    assert_eq!(editor.model().stored(), before);
    let receipt = editor
        .import_record(person, "read", file, source_row, &creation)
        .unwrap();
    assert_eq!(json!(receipt), json!(preview));
    assert_eq!(receipt.author, person);
    assert_eq!(receipt.request, "read");
    assert_eq!(receipt.id, "read-7");
    let expected = Origin::Imported {
        file: file.into(),
        record: source_row.into(),
    };
    let reopened = Model::open(editor.model().stored()).unwrap();
    let imported = reopened.get("surveyed").unwrap();
    assert_eq!(imported.source.origin, expected);
    assert_eq!(
        imported.quantity("y").unwrap().value.to_bits(),
        (-0.0f64).to_bits()
    );
    for (key, value) in input["creation"]["arguments"]["values"]
        .as_object()
        .unwrap()
    {
        let entry = &receipt.entries[key];
        let expected_value = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(entry.value, expected_value);
        assert_eq!(entry.source.author, person);
        assert!(!entry.source.pending);
        assert_eq!(entry.source.origin, expected);
        assert_eq!(imported.fields[key].entered.as_ref(), Some(entry));
    }
    assert!(editor
        .import_record(person, "read", file, source_row, &creation)
        .is_err());
    assert_eq!(editor.model().stored(), reopened.stored());
    let update = json!({"id":"amend","operation":"set_field","arguments":{
        "target":"surveyed","record":"node","values":{"number":"N-07","x":q(1250.,"mm")}}});
    apply(&mut editor, assistant, &update);
    let changed = editor.model().get("surveyed").unwrap();
    assert_eq!(changed.source, imported.source);
    assert_eq!(changed.fields["number"], imported.fields["number"]);
    assert_eq!(changed.fields["y"], imported.fields["y"]);
    let next = &changed.fields["x"].entered.as_ref().unwrap().source;
    assert_eq!(next.origin, Origin::EnteredByAssistant {});
    assert!(next.pending);
    for actor in AUTHORS {
        let mut ordinary = Editor::new(&list, fixture::document(), ()).unwrap();
        let steps = apply(&mut ordinary, actor, &input["creation"]);
        let actual = &steps[0].entries["number"].source;
        assert_eq!(
            actual.origin,
            if actor == person {
                Origin::Entered {}
            } else {
                Origin::EnteredByAssistant {}
            }
        );
        assert_eq!(actual.author, actor);
        let mut claim = input["creation"].clone();
        claim["arguments"]["target"] = json!("attempt");
        for name in [
            "origin",
            "source",
            "file",
            "source_record",
            "imported",
            "confirmed",
            "acceptance",
        ] {
            let mut supplied = claim.clone();
            supplied["arguments"][name] = json!(expected);
            reject(&mut ordinary, actor, &supplied);
        }
        reject(&mut ordinary, actor, &input);
    }
}

#[test]
fn missing_or_incompatible_columns_cannot_supply_a_carried_value() {
    let list = catalogue();
    let base = layout();
    for actor in AUTHORS {
        for previous in ["absent", "material", "node"] {
            let mut order = Sources::default();
            order.layout(&[previous, "pipe"]).unwrap();
            let mut editor = Editor::new(&list, base.clone(), ())
                .unwrap()
                .with_sources(order);
            reject(&mut editor, actor, &carry("pipe", "material"));
            reject(&mut editor, actor, &carry("values-b", "pressure"));
        }
        let mut sources = Sources::default();
        sources.layout(&["pipe", "bound-pipe"]).unwrap();
        let mut editor = Editor::new(&list, base.clone(), ())
            .unwrap()
            .with_sources(sources);
        reject(
            &mut editor,
            actor,
            &carry("bound-pipe", "installation_temperature"),
        );
        reject(&mut editor, actor, &carry("values-a", "temperature"));
        let prior = offer("node", "number");
        reject(
            &mut editor,
            actor,
            &json!([prior, carry("bound-pipe", "exposed_to_wind")]),
        );
        let mut raw: Value = serde_json::from_str(base.stored()).unwrap();
        raw["project"]["fields"]["short_element_length"] = json!({"offered":q(0.,"mm")});
        let draft = Model::open(&raw.to_string()).unwrap();
        let mut editor = Editor::new(&list, draft, ()).unwrap();
        reject(
            &mut editor,
            actor,
            &offer("project", "short_element_length"),
        );
        raw["project"]["fields"]["short_element_length"] = json!({"offered":q(25.,"mm")});
        let mut editor = Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
        apply(
            &mut editor,
            actor,
            &offer("project", "short_element_length"),
        );
        let row = editor.model().get("project").unwrap();
        assert_eq!(row.quantity("short_element_length").unwrap().value, 25.);
    }
}

#[test]
fn neither_missing_links_nor_another_condition_can_supply_a_value_from_above() {
    let list = catalogue();
    for actor in AUTHORS {
        for missing in ["condition", "element", "unrelated"] {
            let mut data: Value = serde_json::from_str(layout().stored()).unwrap();
            let source = data["project"]["source"].clone();
            let rows = data["records"].as_array_mut().unwrap();
            let target = rows.iter_mut().find(|r| r["id"] == "values-b").unwrap();
            if missing == "unrelated" {
                target["fields"]["condition"]["entered"]["value"] = json!("cold");
                rows.push(json!({"kind":"condition","id":"cold","source":source,"fields":{}}));
            } else {
                target["fields"].as_object_mut().unwrap().remove(missing);
            }
            let model = Model::open(&data.to_string()).unwrap();
            let mut layout = Sources::default();
            layout.layout(&["bound-pipe", "pipe"]).unwrap();
            let mut editor = Editor::new(&list, model, ()).unwrap().with_sources(layout);
            let reason = reject(&mut editor, actor, &carry("values-b", "temperature"));
            if missing == "unrelated" {
                assert!(reason.contains("No matching row on bound-pipe"), "{reason}");
            } else {
                assert!(reason.contains(&format!("values-b.{missing}")), "{reason}");
            }
        }
        let mut editor = Editor::new(&list, layout(), ()).unwrap();
        reject(&mut editor, actor, &carry("pipe", " section"));
        reject(&mut editor, actor, &carry("pipe", ""));
    }
}

#[test]
fn imported_action_membership_records_the_import_while_existing_action_sources_stay_unchanged() {
    let list = catalogue();
    for (case, ids) in [
        ("base-case", vec!["imported"]),
        ("case", vec!["load", "imported"]),
    ] {
        let original = fixture::document();
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        let mut request = create(
            "create_primitive_load",
            "imported",
            0,
            json!({"node":"end","axes":"model","force_y":q(3.,"kN")}),
        );
        request["arguments"]["case"] = json!(case);
        let input = request.to_string();
        let actor = Author::Person;
        let expected = Origin::Imported {
            file: "loads.json".into(),
            record: "row-7".into(),
        };
        let preview = editor
            .check_import_record(actor, "load-import", "loads.json", "row-7", &input)
            .unwrap();
        assert_eq!(editor.model().stored(), original.stored());
        let receipt = editor
            .import_record(actor, "load-import", "loads.json", "row-7", &input)
            .unwrap();
        assert_eq!(json!(preview), json!(receipt));
        assert_eq!(receipt.records.len(), 2);
        let reopened = Model::open(editor.model().stored()).unwrap();
        let membership = &reopened.get(case).unwrap().fields["loads"]
            .entered
            .as_ref()
            .unwrap()
            .source;
        assert_eq!(membership.origin, expected);
        assert_eq!(membership.author, actor);
        assert!(!membership.pending);
        assert_eq!(reopened.get(case).unwrap().list("loads").unwrap(), ids);
        assert_eq!(reopened.get("load"), original.get("load"));
        assert_eq!(
            reopened.get(case).unwrap().source,
            original.get(case).unwrap().source
        );
        assert_eq!(reopened.get("imported").unwrap().source.origin, expected);
        assert_eq!(receipt.entries["force_y"].source.origin, expected);
        assert_eq!(
            &receipt.records[1].after.as_ref().unwrap().record,
            reopened.get(case).unwrap()
        );
        assert_eq!(
            &receipt.records[1].before.as_ref().unwrap().record,
            original.get(case).unwrap()
        );
    }
}

#[test]
fn material_and_section_carry_across_a_fitting_in_the_native_row_order() {
    let list = catalogue();
    let original = layout();
    for actor in AUTHORS {
        let mut order = Sources::default();
        order.layout(&["bound-pipe", "fitting", "pipe"]).unwrap();
        let mut editor = Editor::new(&list, original.clone(), ())
            .unwrap()
            .with_sources(order);
        for (to, from, key) in [
            ("fitting", "bound-pipe", "section"),
            ("fitting", "bound-pipe", "material"),
            ("pipe", "fitting", "section"),
        ] {
            let change = apply(&mut editor, actor, &carry(to, key));
            let actual = &change[0].entries[key];
            assert_eq!(
                actual.source.origin,
                Origin::Carried {
                    record: from.into(),
                    field: key.into()
                }
            );
            assert_eq!(actual.source.author, actor);
            assert_eq!(actual.source.pending, actor == Author::Assistant);
            assert_eq!(
                Some(&actual.value),
                editor.model().get(from).unwrap().entered(key)
            );
            assert_eq!(
                editor.model().get(to).unwrap().kept,
                original.get(to).unwrap().kept
            );
        }
        assert_eq!(
            editor.model().get("pipe").unwrap().text("section"),
            Some("bound-size")
        );
    }
}

#[test]
fn the_layout_can_supply_an_unfinished_run_one_column_at_a_time_and_checks_each_input() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut raw: Value = serde_json::from_str(layout().stored()).unwrap();
        let rows = raw["records"].as_array_mut().unwrap();
        let pipe = rows.iter_mut().find(|row| row["id"] == "pipe").unwrap();
        for field in ["material", "section", "local_y_x", "local_y_y", "local_y_z"] {
            pipe["fields"].as_object_mut().unwrap().remove(field);
        }
        let mut order = Sources::default();
        order.layout(&["bound-pipe", "pipe"]).unwrap();
        let start = Model::open(&raw.to_string()).unwrap();
        let mut editor = Editor::new(&list, start.clone(), ())
            .unwrap()
            .with_sources(order);
        let material = carry("pipe", "material");
        let section = carry("pipe", "section");
        apply(&mut editor, actor, &json!([material, section]));
        let after = editor.model().get("pipe").unwrap();
        assert_eq!(after.text("material"), Some("material"));
        assert_eq!(after.text("section"), Some("bound-size"));
        assert!(after.entered("local_y_x").is_none());
        let mut damaged = raw;
        let rows = damaged["records"].as_array_mut().unwrap();
        let previous = rows
            .iter_mut()
            .find(|row| row["id"] == "bound-pipe")
            .unwrap();
        previous["fields"]["coating_thickness"]["entered"]["value"] = q(-1., "mm");
        let values = rows.iter_mut().find(|row| row["id"] == "values-a").unwrap();
        values["fields"]["contents_density"]["entered"]["value"] = q(-1., "kg/m^3");
        let mut order = Sources::default();
        order.layout(&["bound-pipe", "pipe"]).unwrap();
        let mut invalid = Editor::new(&list, Model::open(&damaged.to_string()).unwrap(), ())
            .unwrap()
            .with_sources(order);
        for (row, key) in [
            ("pipe", "coating_thickness"),
            ("values-b", "contents_density"),
        ] {
            assert!(reject(&mut invalid, actor, &carry(row, key)).contains(key));
        }
    }
}

#[test]
fn a_present_neighbour_identity_label_or_basis_is_never_a_carried_column() {
    let list = catalogue();
    let mut raw: Value = serde_json::from_str(layout().stored()).unwrap();
    let by = raw["project"]["source"].clone();
    let first = raw["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|row| row["id"] == "bound-pipe")
        .unwrap();
    for (key, value) in [
        ("from_node", json!("end")),
        ("name", json!("Never my name")),
        ("bare_basis", json!("entered")),
        ("local_y_x", q(1., "1")),
        ("entered_weight", q(150., "N/m")),
    ] {
        first["fields"][key] = json!({"entered":{"source":by,"value":value}});
    }
    let original = Model::open(&raw.to_string()).unwrap();
    for actor in AUTHORS {
        let mut sources = Sources::default();
        sources.layout(&["bound-pipe", "pipe"]).unwrap();
        let mut editor = Editor::new(&list, original.clone(), ())
            .unwrap()
            .with_sources(sources);
        for column in [
            "from_node",
            "name",
            "bare_basis",
            "local_y_x",
            "entered_weight",
        ] {
            let reason = reject(&mut editor, actor, &carry("pipe", column));
            assert!(reason.contains("not a carried column"), "{reason}");
        }
        assert_eq!(editor.model().get("pipe"), original.get("pipe"));
    }
}

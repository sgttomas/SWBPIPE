//! A shared section is a reference. A detached section has a separate identity.
#[path = "support/editor.rs"]
mod fixture;
#[path = "support/requests.rs"]
mod requests;
use open_pipe_stress_canonical_json::model::{Author, Model, Origin};
use open_pipe_stress_operation_applier::editor::Editor;
use requests::*;
use serde_json::{json, Value};

fn q(n: f64, unit: &str) -> Value {
    json!({"value":n,"unit":unit})
}
fn change(kind: &str, target: &str, values: Value) -> Value {
    let name = if kind == "support" {
        "update_support"
    } else {
        "set_field"
    };
    json!({"id":"change","operation":name,"arguments":{"target":target,"record":kind,"values":values}})
}
fn remove(kind: &str, target: &str, fields: &[&str]) -> Value {
    let mut edit = change(kind, target, json!({}));
    edit["arguments"]["remove"] = json!(fields);
    edit
}
fn assign(id: &str, section: &str) -> Value {
    json!({"id":"bind","operation":"assign_section","arguments":{"target":id,"section":section}})
}
fn detach(id: &str, section: &str, copy: &str, position: usize) -> Value {
    json!({"id":"local","operation":"detach_section","arguments":{"target":id,"section":section,"copy":copy,"position":position}})
}
fn wall(m: &Model, member: &str) -> (f64, String) {
    let id = m.get(member).unwrap().text("section").unwrap();
    let q = m.get(id).unwrap().quantity("wall_thickness").unwrap();
    (q.value, q.unit.clone())
}

#[test]
fn binding_and_detachment_follow_the_link_and_preserve_the_original_values() {
    let list = catalogue();
    let start = fixture::document();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, start.clone(), ()).unwrap();
        let shared = assign("pipe", "bound-size");
        let edit = change(
            "section",
            "bound-size",
            json!({"wall_thickness":q(0.012,"m")}),
        );
        apply(&mut editor, actor, &json!([shared, edit]));
        for id in ["pipe", "bound-pipe"] {
            assert_eq!(wall(editor.model(), id), (0.012, "m".into()));
            assert_eq!(
                editor.model().get(id).unwrap().kept,
                start.get(id).unwrap().kept
            );
        }
        let section = editor.model().get("bound-size").unwrap().clone();
        let other = if actor == Author::Person {
            Author::Assistant
        } else {
            Author::Person
        };
        let separate = detach("pipe", "bound-size", "individual", 2);
        let receipt = apply(&mut editor, other, &separate);
        let created = editor.model().get("individual").unwrap();
        assert_eq!(receipt[0].records.len(), 2);
        let new_section = &receipt[0].records[1];
        assert!(new_section.before.is_none());
        assert_eq!(new_section.after.as_ref().unwrap().position, Some(2));
        assert_eq!(&new_section.after.as_ref().unwrap().record, created);
        assert_eq!(created.fields, section.fields);
        assert_eq!(created.source.author, other);
        assert_eq!(created.source.pending, other == Author::Assistant);
        assert!(created.kept.is_empty());
        assert_eq!(receipt[0].entries["section"].source.author, other);
        assert_eq!(
            receipt[0].entries["section"].source.pending,
            other == Author::Assistant
        );
        assert_eq!(editor.model().get("bound-size"), Some(&section));
        assert_eq!(
            editor.model().get("pipe").unwrap().text("section"),
            Some("individual")
        );
        apply(
            &mut editor,
            actor,
            &change(
                "section",
                "bound-size",
                json!({"wall_thickness":q(5.,"mm")}),
            ),
        );
        assert_eq!(wall(editor.model(), "pipe"), (0.012, "m".into()));
        assert_eq!(wall(editor.model(), "bound-pipe"), (5., "mm".into()));
        apply(
            &mut editor,
            other,
            &change(
                "section",
                "individual",
                json!({"wall_thickness":q(0.25,"in")}),
            ),
        );
        assert_eq!(wall(editor.model(), "pipe"), (0.25, "in".into()));
        assert_eq!(wall(editor.model(), "bound-pipe"), (5., "mm".into()));
        reject(&mut editor, actor, &call("delete_section", "individual"));
        reject(&mut editor, actor, &separate);
        let rebound = assign("pipe", "bound-size");
        apply(&mut editor, actor, &rebound);
        apply(&mut editor, actor, &call("delete_section", "individual"));
        assert_eq!(wall(editor.model(), "pipe"), (5., "mm".into()));
        assert!(editor.model().get("individual").is_none());
        assert_eq!(editor.model().get("line"), start.get("line"));
    }
}

#[test]
fn a_section_copy_requires_a_current_binding_a_distinct_identity_and_an_exact_position() {
    let list = catalogue();
    let original = fixture::document();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        for bad in [
            assign("node", "section"),
            assign("pipe", "missing"),
            assign("absent", "section"),
            assign("pipe", "material"),
            assign("pipe", " section"),
            detach("bound-pipe", "section", "local", 0),
            detach("pipe", "section", "local", 0),
            detach("bound-pipe", "bound-size", "pipe", 0),
            detach("bound-pipe", "bound-size", "bound-size", 1),
            detach("bound-pipe", "bound-size", "local", 900),
            detach("bound-pipe", "bound-size", " x", 0),
            detach("bound-pipe", " bound-size", "local", 0),
        ] {
            reject(&mut editor, actor, &bad);
        }
        let valid = detach("bound-pipe", "bound-size", "one", 1);
        let invalid = change("section", "one", json!({"wall_thickness":q(90.,"mm")}));
        reject(&mut editor, actor, &json!([valid, invalid]));
        let fraction = valid
            .to_string()
            .replace("\"position\":1", "\"position\":1.00000000000000000001");
        for text in [fraction.clone(), format!("[{fraction}]")] {
            let error = editor.check(actor, "bad", &text).unwrap_err();
            assert!(error.contains("EXACT-INTEGER-TOKEN"));
            assert_eq!(editor.apply(actor, "bad", &text).unwrap_err(), error);
            assert_eq!(editor.model().stored(), original.stored());
        }
        let mut broken: Value = serde_json::from_str(original.stored()).unwrap();
        let section = broken["records"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["id"] == "bound-size")
            .unwrap();
        section["fields"]["wall_thickness"]["entered"]["value"] = q(100., "mm");
        let draft = Model::open(&broken.to_string()).unwrap();
        let mut other = Editor::new(&list, draft, ()).unwrap();
        reject(&mut other, actor, &valid);
        reject(&mut other, actor, &assign("pipe", "bound-size"));
    }
}

#[test]
fn support_edits_keep_import_attributes_and_update_complete_configuration_atomically() {
    let list = catalogue();
    for author in AUTHORS {
        let mut raw: Value = serde_json::from_str(fixture::document().stored()).unwrap();
        let support = raw["records"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|row| row["id"] == "support")
            .unwrap();
        support["source"]["origin"] =
            json!({"kind":"imported","file":"invented.pcf","record":"S1"});
        for (name, value) in [
            ("family", json!("undefined")),
            ("source_name", json!("S1")),
            ("source_symbol", json!("PS")),
        ] {
            support["fields"][name] = json!({"entered":{"source":support["source"],"value":value}});
        }
        let original = Model::open(&raw.to_string()).unwrap();
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        let note = change(
            "support",
            "support",
            json!({"notes":"Review the support drawing"}),
        );
        apply(&mut editor, author, &note);
        assert_eq!(
            editor.model().get("support").unwrap().text("notes"),
            Some("Review the support drawing")
        );
        apply(
            &mut editor,
            author,
            &remove("support", "support", &["notes"]),
        );
        assert_eq!(editor.model().stored(), original.stored());
        let message = reject(
            &mut editor,
            author,
            &change("support", "support", json!({"restraints":[]})),
        );
        assert!(
            message.contains("support[support] needs a defined restraint"),
            "{message}"
        );
        let spring = change(
            "support",
            "support",
            json!({"family":"linear_spring","restraints":["UZ"],
            "stiffness_axis":"UZ","spring_stiffness":q(1200.,"N/m")}),
        );
        apply(&mut editor, author, &spring);
        let original_row = original.get("support").unwrap();
        let row = editor.model().get("support").unwrap();
        assert_eq!(row.text("family"), Some("linear_spring"));
        assert_eq!(
            row.fields["source_symbol"],
            original_row.fields["source_symbol"]
        );
        assert_eq!(
            row.fields["source_name"],
            original_row.fields["source_name"]
        );
        assert_eq!(row.kept, original_row.kept);
        assert_eq!(row.source, original_row.source);
        assert_eq!(
            row.fields["spring_stiffness"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .author,
            author
        );
        let before = row.clone();
        for values in [
            json!({"node":"absent"}),
            json!({"restraints":["UZ","UZ"]}),
            json!({"restraints":[]}),
            json!({"spring_stiffness":q(-1.,"N/m")}),
            json!({"hanger_type":"\u{feff}"}),
            json!({"kept":true}),
            json!({"source_symbol":"faked"}),
        ] {
            reject(&mut editor, author, &change("support", "support", values));
        }
        let mut convert = change(
            "support",
            "support",
            json!({"family":"guide","node":"end","restraints":["UY"]}),
        );
        let mut partial = editor.clone();
        apply(&mut partial, author, &convert);
        assert_eq!(
            partial.model().get("support").unwrap().fields["spring_stiffness"],
            before.fields["spring_stiffness"]
        );
        convert["arguments"]["remove"] = json!(["stiffness_axis", "spring_stiffness"]);
        let changes = apply(&mut editor, author, &convert);
        assert_eq!(
            changes[0].records[0].before.as_ref().unwrap().record,
            before
        );
        let row = editor.model().get("support").unwrap();
        assert!(row.entered("spring_stiffness").is_none());
        assert!(row.entered("stiffness_axis").is_none());
        assert_eq!(row.text("node"), Some("end"));
        assert_eq!(row.kept, original_row.kept);
        assert_eq!(row.source, original_row.source);
        assert_eq!(
            row.fields["node"].entered.as_ref().unwrap().source.pending,
            author == Author::Assistant
        );
        assert_eq!(row.id, original_row.id);
    }
}

fn connected() -> Model {
    let mut raw: Value = serde_json::from_str(fixture::document().stored()).unwrap();
    let by = raw["project"]["source"].clone();
    let field = |v: Value| json!({"entered":{"source":by,"value":v}});
    let records = raw["records"].as_array_mut().unwrap();
    for row in records.iter_mut() {
        match row["id"].as_str().unwrap() {
            "node" => row["fields"]["z"] = field(q(0., "m")),
            "pipe" => {
                for (key, v) in [
                    ("material", json!("material")),
                    ("section", json!("section")),
                    ("local_y_x", q(0., "1")),
                    ("local_y_y", q(0., "1")),
                    ("local_y_z", q(1., "1")),
                ] {
                    row["fields"][key] = field(v);
                }
            }
            "material" => row["fields"]["density"] = field(q(7800., "kg/m^3")),
            _ => {}
        }
    }
    let mut other = records
        .iter()
        .find(|r| r["id"] == "material")
        .unwrap()
        .clone();
    other["id"] = json!("second");
    records.push(other);
    records.push(
        json!({"kind":"point_load","id":"station","source":by,"fields":{
        "element":field(json!("pipe")),"distance":field(q(1.25,"m")),"axes":field(json!("model")),
        "force_x":field(q(1.,"kN"))}}),
    );
    Model::open(&raw.to_string()).unwrap()
}

fn choose(basis: &str) -> Value {
    json!({"id":"choose","operation":"choose_bare_weight",
        "arguments":{"target":"pipe","basis":basis,"gravity":q(9.81,"m/s^2")}})
}

#[test]
fn changes_to_section_geometry_or_density_cannot_keep_stale_section_weights() {
    let list = catalogue();
    let original = connected();
    for actor in AUTHORS {
        for choice in ["from_section", "imported"] {
            let mut source = Editor::new(&list, original.clone(), ()).unwrap();
            apply(&mut source, actor, &choose(choice));
            let prior = source.model().get("pipe").unwrap();
            for edit in [
                change("section", "section", json!({"wall_thickness":q(12.,"mm")})),
                change(
                    "section",
                    "section",
                    json!({"outside_diameter":q(219.1,"mm")}),
                ),
                change("section", "section", json!({"area":q(0.1,"m^2")})),
                change("material", "material", json!({"density":q(1500.,"kg/m^3")})),
                remove("material", "material", &["density"]),
                change("pipe", "pipe", json!({"material":"second"})),
                assign("pipe", "bound-size"),
            ] {
                let mut editor = source.clone();
                let updates = apply(&mut editor, actor, &edit);
                let next = editor.model().get("pipe").unwrap();
                assert!(next.entered("section_weight").is_none(), "{edit}");
                assert_eq!(
                    next.fields["imported_weight"],
                    prior.fields["imported_weight"]
                );
                assert_eq!(next.fields["bare_basis"], prior.fields["bare_basis"]);
                assert_eq!(
                    next.fields["conversion_gravity"],
                    prior.fields["conversion_gravity"]
                );
                if choice == "from_section" {
                    assert!(next.entered("conversion_basis").is_none());
                } else {
                    assert_eq!(
                        next.fields["conversion_basis"],
                        prior.fields["conversion_basis"]
                    );
                }
                assert_eq!(next.kept, prior.kept);
                let before = updates[0]
                    .records
                    .iter()
                    .find(|effect| effect.before.as_ref().unwrap().record.id == "pipe")
                    .unwrap();
                assert_eq!(&before.before.as_ref().unwrap().record, prior);
                assert_eq!(&before.after.as_ref().unwrap().record, next);
                reject(&mut editor, actor, &choose("from_section"));
            }
            for edit in [
                assign("pipe", "section"),
                detach("pipe", "section", "copy", 1),
                change("pipe", "pipe", json!({"entered_weight":q(50.,"kg/m")})),
                change("pipe", "pipe", json!({"entered_weight":q(490.5,"N/m")})),
                change("section", "section", json!({"wall_thickness":q(10.,"mm")})),
                change("section", "section", json!({"name":"Nominal section"})),
                change("material", "material", json!({"density":q(7800.,"kg/m^3")})),
                change(
                    "material",
                    "material",
                    json!({"elastic_modulus":q(199.,"GPa")}),
                ),
                change("material", "second", json!({"density":q(7000.,"kg/m^3")})),
                change("pipe", "pipe", json!({"material":"material"})),
            ] {
                let mut editor = source.clone();
                apply(&mut editor, actor, &edit);
                let after = editor.model().get("pipe").unwrap();
                assert_eq!(
                    after.fields["section_weight"], prior.fields["section_weight"],
                    "{edit}"
                );
                assert_eq!(
                    after.fields["conversion_basis"],
                    prior.fields["conversion_basis"]
                );
            }
        }
    }
}

#[test]
fn node_changes_must_leave_defined_spans_and_their_attached_stations_in_range() {
    let catalogue = catalogue();
    for author in AUTHORS {
        let mut editor = Editor::new(&catalogue, connected(), ()).unwrap();
        for invalid in [
            change("node", "end", json!({"x":q(1000.,"mm"),"y":q(1.,"m")})),
            change("node", "end", json!({"x":q(1.,"m")})),
            change(
                "node",
                "end",
                json!({"x":q(1.,"m"),"y":q(1.,"m"),"z":q(2.,"m")}),
            ),
            change("node", "end", json!({"z":q(2.,"N")})),
            remove("node", "end", &["y"]),
            change("pipe", "pipe", json!({"local_y_z":q(0.,"1")})),
            change("pipe", "pipe", json!({"coating_density":q(-1.,"kg/m^3")})),
            change(
                "material",
                "material",
                json!({"elastic_modulus":q(0.,"MPa")}),
            ),
            remove("material", "material", &["shear_modulus"]),
        ] {
            reject(&mut editor, author, &invalid);
        }
        let previous = editor.model().get("station").unwrap().clone();
        let motion = change("node", "end", json!({"x":q(3500.,"mm"),"z":q(0.5,"m")}));
        let edits = apply(&mut editor, author, &motion);
        assert_eq!(edits[0].entries["x"].source.author, author);
        assert_eq!(
            editor
                .model()
                .get("end")
                .unwrap()
                .quantity("x")
                .unwrap()
                .value,
            3500.
        );
        assert_eq!(editor.model().get("station"), Some(&previous));
        assert_eq!(
            editor.model().get("pipe").unwrap().text("to_node"),
            Some("end")
        );
    }
}

#[test]
fn fields_are_closed_and_removing_a_number_does_not_remove_its_offer() {
    let catalogue = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&catalogue, fixture::document(), ()).unwrap();
        let mut twice = change("node", "node", json!({"x":q(1.,"m")}));
        twice["arguments"]["remove"] = json!(["x"]);
        let mut wrong = change("support", "support", json!({"node":"end"}));
        wrong["operation"] = json!("set_field");
        for trial in [
            twice,
            wrong,
            change("section", "node", json!({"name":"mismatch"})),
            change("section", "section", json!({})),
            change("node", "node", json!({"id":"other"})),
            change("node", "node", json!({"pending":false})),
            change("node", "node", json!({"origin":"person"})),
            change("node", "node", json!({"temperature":q(100.,"degC")})),
            remove("node", "node", &["number"]),
            remove("node", "node", &["no-such-field"]),
            remove("node", "node", &["x", "x"]),
            remove("pipe", "pipe", &["kept"]),
            change("pipe", "pipe", json!({"section":"bound-size"})),
            change("pipe", "pipe", json!({"imported_weight":q(5.,"N/m")})),
            change("assumption", "node", json!({"tags":["x"]})),
            change("equipment_interface", "pipe", json!({"name":"x"})),
            change("constraint", "section", json!({"notes":"x"})),
        ] {
            reject(&mut editor, actor, &trial);
        }
        let name = change("node", "node", json!({"number":"101","tags":["supply"]}));
        let result = apply(&mut editor, actor, &name);
        assert_eq!(
            result[0].entries["number"].source.origin,
            if actor == Author::Assistant {
                Origin::EnteredByAssistant {}
            } else {
                Origin::Entered {}
            }
        );
        let clean = remove("node", "node", &["number", "tags"]);
        apply(&mut editor, actor, &clean);
        assert_eq!(editor.model().stored(), fixture::document().stored());
        let temporary = create(
            "create_node",
            "T",
            0,
            json!({"x":q(0.,"m"),"y":q(1.,"m"),"z":q(2.,"m")}),
        );
        let mut bad = change("node", "T", json!({"x":q(1.,"m")}));
        bad["arguments"]["kept"] = json!([]);
        reject(&mut editor, actor, &json!([temporary, bad]));
    }
}

#[test]
fn an_edit_cannot_disable_a_friction_supports_normal_source() {
    let list = catalogue();
    let rest = create(
        "create_support",
        "rest",
        0,
        json!({"node":"node","family":"rest","restraints":["UZ"],"sense":"positive"}),
    );
    let slide = create(
        "create_support",
        "slide",
        1,
        json!({"node":"node","family":"friction","restraints":["UY"],
        "normal_support":"rest","friction_coefficient":q(0.25,"1")}),
    );
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        apply(&mut editor, actor, &json!([rest, slide]));
        let previous = editor.model().get("slide").unwrap().clone();
        for values in [
            json!({"restraints":["RX"]}),
            json!({"family":"linear_spring","stiffness_axis":"UZ",
            "spring_stiffness":q(4000.,"N/m")}),
        ] {
            let invalid = change("support", "rest", values);
            let message = reject(&mut editor, actor, &invalid);
            assert!(
                message.contains("slide") && message.contains("rest"),
                "{message}"
            );
            let prior = assign("pipe", "section");
            reject(&mut editor, actor, &json!([prior, invalid]));
        }
        apply(
            &mut editor,
            actor,
            &change("support", "rest", json!({"restraints":["UX"]})),
        );
        assert_eq!(editor.model().get("slide"), Some(&previous));
        apply(
            &mut editor,
            actor,
            &change(
                "support",
                "slide",
                json!({"friction_coefficient":q(0.3,"1")}),
            ),
        );
        assert_eq!(
            editor
                .model()
                .get("slide")
                .unwrap()
                .quantity("friction_coefficient")
                .unwrap()
                .value,
            0.3
        );
    }
}

#[test]
fn an_entered_weight_can_change_dimension_without_a_stale_choice_or_an_inferred_replacement() {
    let list = catalogue();
    for actor in AUTHORS {
        for (first, second, next_basis) in [
            (q(50., "kg/m"), q(490.5, "N/m"), "force_per_length"),
            (q(490.5, "N/m"), q(50., "kg/m"), "mass_per_length"),
        ] {
            let mut raw: Value = serde_json::from_str(connected().stored()).unwrap();
            let pipe = raw["records"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|r| r["id"] == "pipe")
                .unwrap();
            pipe["fields"]
                .as_object_mut()
                .unwrap()
                .remove("section_weight");
            pipe["fields"]
                .as_object_mut()
                .unwrap()
                .remove("imported_weight");
            let mut editor =
                Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
            let entry = |value: &Value| change("pipe", "pipe", json!({"entered_weight":value}));
            let selection = choose("entered");
            apply(&mut editor, actor, &json!([entry(&first), selection]));
            let selected = editor.model().get("pipe").unwrap().clone();
            let mut retained = editor.clone();
            apply(&mut retained, actor, &entry(&first));
            assert_eq!(retained.model().stored(), editor.model().stored());
            apply(
                &mut retained,
                actor,
                &change("pipe", "pipe", json!({"added_weight":q(3.,"N/m")})),
            );
            assert_eq!(
                retained.model().get("pipe").unwrap().fields["conversion_basis"],
                selected.fields["conversion_basis"]
            );
            for invalid in [q(-1., "kg/m"), q(1e308, "kN/mm")] {
                reject(&mut editor, actor, &entry(&invalid));
            }
            let mut same = editor.clone();
            let same_unit = q(45., first["unit"].as_str().unwrap());
            apply(&mut same, actor, &entry(&same_unit));
            assert_eq!(
                same.model().get("pipe").unwrap().fields["conversion_basis"],
                selected.fields["conversion_basis"]
            );
            let mut direct = editor.clone();
            let step = apply(&mut direct, actor, &entry(&second));
            let updated = direct.model().get("pipe").unwrap();
            assert!(updated.entered("conversion_basis").is_none());
            assert_eq!(
                updated.fields["conversion_gravity"],
                selected.fields["conversion_gravity"]
            );
            assert_eq!(updated.fields["bare_basis"], selected.fields["bare_basis"]);
            assert_eq!(step[0].records[0].before.as_ref().unwrap().record, selected);
            let mut removed = editor.clone();
            apply(
                &mut removed,
                actor,
                &remove("pipe", "pipe", &["entered_weight"]),
            );
            assert!(removed
                .model()
                .get("pipe")
                .unwrap()
                .entered("conversion_basis")
                .is_none());
            reject(&mut removed, actor, &selection);
            let mut wrong = selection.clone();
            wrong["arguments"]["gravity"] = q(-1., "m/s^2");
            reject(&mut editor, actor, &json!([entry(&second), wrong]));
            for mut trial in [editor, removed] {
                apply(&mut trial, actor, &json!([entry(&second), selection]));
                let row = trial.model().get("pipe").unwrap();
                assert_eq!(row.text("conversion_basis"), Some(next_basis));
                assert_eq!(row.text("bare_basis"), Some("entered"));
                assert_eq!(json!(row.entered("entered_weight")), second);
                assert_eq!(
                    row.fields["conversion_basis"]
                        .entered
                        .as_ref()
                        .unwrap()
                        .source
                        .author,
                    actor
                );
            }
        }
    }
}

#[test]
fn unrelated_records_are_absent_from_the_receipt_and_a_section_can_be_appended() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut data: Value = serde_json::from_str(connected().stored()).unwrap();
        let records = data["records"].as_array_mut().unwrap();
        let mut spare = records.iter().find(|r| r["id"] == "pipe").unwrap().clone();
        spare["id"] = json!("other");
        spare.as_object_mut().unwrap().remove("kept");
        for key in ["section_weight", "imported_weight", "line"] {
            spare["fields"].as_object_mut().unwrap().remove(key);
        }
        records.push(spare);
        let mut editor = Editor::new(&list, Model::open(&data.to_string()).unwrap(), ()).unwrap();
        let other = editor.model().get("other").unwrap().clone();
        let changes = apply(
            &mut editor,
            actor,
            &change("section", "section", json!({"wall_thickness":q(8.,"mm")})),
        );
        assert_eq!(changes[0].records.len(), 2);
        assert_eq!(editor.model().get("other"), Some(&other));
        let count = editor.model().records().records.len();
        let receipt = apply(
            &mut editor,
            actor,
            &detach("other", "section", "extra", count),
        );
        assert_eq!(
            receipt[0].records[1].after.as_ref().unwrap().position,
            Some(count)
        );
        assert_eq!(editor.model().records().records.last().unwrap().id, "extra");
    }
}

#[test]
fn moving_a_node_does_not_require_choosing_the_transverse_axis_or_finishing_unrelated_actions() {
    let list = catalogue();
    let mut draft: Value = serde_json::from_str(connected().stored()).unwrap();
    let by = draft["project"]["source"].clone();
    let records = draft["records"].as_array_mut().unwrap();
    let pipe = records.iter_mut().find(|r| r["id"] == "pipe").unwrap();
    for key in ["local_y_x", "local_y_y", "local_y_z"] {
        pipe["fields"].as_object_mut().unwrap().remove(key);
    }
    records.push(json!({"kind":"point_load","id":"draft","source":by,"fields":{}}));
    let original = Model::open(&draft.to_string()).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        apply(
            &mut editor,
            actor,
            &change("node", "end", json!({"x":q(4.,"m")})),
        );
        assert_eq!(
            editor.model().get("pipe").unwrap(),
            original.get("pipe").unwrap()
        );
        assert_eq!(editor.model().get("draft"), original.get("draft"));
        reject(
            &mut editor,
            actor,
            &change("node", "end", json!({"x":q(1.,"m"),"y":q(1.,"m")})),
        );
    }
}

#[test]
fn a_weight_derived_from_a_branch_or_an_outlet_uses_its_own_section() {
    let list = catalogue();
    let mut data: Value = serde_json::from_str(connected().stored()).unwrap();
    let by = data["project"]["source"].clone();
    let field = |v: Value| json!({"entered":{"source":by,"value":v}});
    let records = data["records"].as_array_mut().unwrap();
    for (kind, link) in [
        ("reducer", "outlet_section"),
        ("branch", "branch_section"),
        ("tee", "branch_section"),
        ("olet", "branch_section"),
    ] {
        records.push(json!({"id":kind,"kind":kind,"source":by,"fields":{
            "section":field(json!("section")), (link):field(json!("bound-size")),
            "section_weight":field(q(50.,"N/m")), "bare_basis":field(json!("from_section")),
            "conversion_basis":field(json!("force_per_length")), "conversion_gravity":field(q(9.81,"m/s^2"))
        }}));
    }
    let original = Model::open(&data.to_string()).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        let step = change(
            "section",
            "bound-size",
            json!({"wall_thickness":q(9.,"mm")}),
        );
        let receipt = apply(&mut editor, actor, &step);
        assert_eq!(receipt[0].records.len(), 5);
        assert_eq!(editor.model().get("pipe"), original.get("pipe"));
        for id in ["reducer", "branch", "tee", "olet"] {
            let before = original.get(id).unwrap();
            let after = editor.model().get(id).unwrap();
            assert!(after.entered("section_weight").is_none());
            assert!(after.entered("conversion_basis").is_none());
            for field in ["conversion_gravity", "bare_basis", "section"] {
                assert_eq!(before.fields[field], after.fields[field]);
            }
            let change = receipt[0]
                .records
                .iter()
                .find(|s| s.before.as_ref().unwrap().record.id == id)
                .unwrap();
            assert_eq!(&change.before.as_ref().unwrap().record, before);
            assert_eq!(&change.after.as_ref().unwrap().record, after);
        }
    }
}

#[test]
fn entered_quantities_must_remain_representable_after_conversion() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, connected(), ()).unwrap();
        for (kind, key, value, unit) in [
            ("material", "expansion_coefficient", 1e308, "1/degF"),
            ("pipe", "added_weight", 1e308, "kN/mm"),
            ("section", "corrosion_allowance", 1e-322, "mm"),
            ("section", "mill_tolerance", 1e-322, "mm"),
            ("section", "mill_tolerance", 5e-324, "1"),
        ] {
            let edit = change(kind, kind, json!({(key):q(value,unit)}));
            let err = reject(&mut editor, actor, &edit);
            assert!(err.contains(key), "{err}");
            reject(
                &mut editor,
                actor,
                &json!([assign("pipe", "bound-size"), edit]),
            );
        }
        for (kind, key, value, unit) in [
            ("material", "expansion_coefficient", -1e-5, "1/degF"),
            ("pipe", "added_weight", -0.1, "kN/mm"),
            ("section", "corrosion_allowance", 0.1, "mm"),
            ("section", "mill_tolerance", 0., "mm"),
            ("section", "mill_tolerance", 0., "1"),
            ("section", "mill_tolerance", 0.1, "1"),
        ] {
            apply(
                &mut editor,
                actor,
                &change(kind, kind, json!({(key):q(value,unit)})),
            );
            assert_eq!(
                json!(editor.model().get(kind).unwrap().entered(key)),
                q(value, unit)
            );
        }
    }
}

#[test]
fn moving_a_pipe_end_respects_every_absolute_station_and_preserves_fractions() {
    let list = catalogue();
    for (kind, values) in [
        (
            "occasional_load",
            json!({"distance":q(1250.,"mm"), "axes":"model", "force_x":q(1.,"kN")}),
        ),
        (
            "distributed_load",
            json!({"start":q(0.,"ft"),"end":q(1250.,"mm"),"axes":"model","y":q(-50.,"N/m")}),
        ),
        ("distributed_load", json!({"start":q(1.25,"m")})),
        (
            "intensification",
            json!({"place":"along","distance":q(1250.,"mm"),"in_plane":q(2.,"1"),"out_of_plane":q(1.2,"1")}),
        ),
    ] {
        let mut raw: Value = serde_json::from_str(connected().stored()).unwrap();
        let by = raw["project"]["source"].clone();
        let field = |v: Value| json!({"entered":{"source":by,"value":v}});
        let records = raw["records"].as_array_mut().unwrap();
        let station = records.iter_mut().find(|r| r["id"] == "station").unwrap();
        station["kind"] = json!(kind);
        station["fields"] = json!({"element":field(json!("pipe"))});
        for (key, value) in values.as_object().unwrap() {
            station["fields"][key] = field(value.clone());
        }
        records.push(json!({"id":"wind","kind":"wind_span","source":by,"fields":{
            "element":field(json!("pipe")), "start_fraction":field(q(0.05,"1")), "end_fraction":field(q(1.,"1"))
        }}));
        let original = Model::open(&raw.to_string()).unwrap();
        for actor in AUTHORS {
            let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
            let to = |x| change("node", "end", json!({"x":q(x,"m"),"y":q(1.,"m")}));
            reject(&mut editor, actor, &to(2.24));
            reject(
                &mut editor,
                actor,
                &json!([assign("pipe", "bound-size"), to(2.24)]),
            );
            let changes = apply(&mut editor, actor, &to(2.25));
            assert_eq!(changes[0].records.len(), 1);
            for id in ["station", "wind"] {
                assert_eq!(editor.model().get(id), original.get(id));
            }
        }
    }
}

#[test]
fn a_partly_drawn_run_can_be_completed_before_choosing_its_axis() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let finish = change("node", "node", json!({"z":q(0.,"m")}));
        let mut axis = change(
            "pipe",
            "pipe",
            json!({"material":"material","local_y_x":q(0.,"1"),"local_y_y":q(0.,"1"),"local_y_z":q(1.,"1")}),
        );
        axis["id"] = json!("axis");
        apply(
            &mut editor,
            actor,
            &json!([finish, assign("pipe", "section"), axis]),
        );
        assert_eq!(
            editor
                .model()
                .get("pipe")
                .unwrap()
                .quantity("local_y_z")
                .unwrap()
                .value,
            1.
        );
    }
}

#[test]
fn both_unfinished_ends_can_be_answered_and_the_last_one_checks_existing_stations() {
    let list = catalogue();
    let mut raw: Value = serde_json::from_str(connected().stored()).unwrap();
    for row in raw["records"].as_array_mut().unwrap() {
        if row["id"] == "node" || row["id"] == "end" {
            row["fields"].as_object_mut().unwrap().remove("z");
        }
    }
    let draft = Model::open(&raw.to_string()).unwrap();
    for actor in AUTHORS {
        for (first, last) in [("node", "end"), ("end", "node")] {
            let mut editor = Editor::new(&list, draft.clone(), ()).unwrap();
            let complete = |id: &str| change("node", id, json!({"z":q(0.,"mm")}));
            apply(&mut editor, actor, &complete(first));
            assert_eq!(editor.model().get(last), draft.get(last));
            let within = if last == "end" { 1.1 } else { 1.9 };
            let short = change("node", last, json!({"z":q(0.,"m"),"x":q(within,"m")}));
            let message = reject(&mut editor, actor, &short);
            assert!(
                message.contains("station.distance is beyond the end of pipe"),
                "{message}"
            );
            apply(&mut editor, actor, &complete(last));
            assert_eq!(editor.model().get("station"), draft.get("station"));
            assert_eq!(editor.model().get("pipe"), draft.get("pipe"));
        }
    }
}

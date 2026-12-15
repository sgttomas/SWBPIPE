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

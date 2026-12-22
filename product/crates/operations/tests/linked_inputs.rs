//! Exercise the editable records and their references without invoking a solver.
#[path = "support/native.rs"]
mod native;
use native::*;
use open_pipe_stress_operation_applier::editor::{History, RequestScope, Travel};

fn remove(kind: &str, id: &str, key: &str) -> Value {
    let mut edit = fields(kind, id, json!({}));
    edit["arguments"]["remove"] = json!([key]);
    edit
}

#[test]
fn material_points_keep_named_bases_separate_from_interpolation() {
    trial(|t| {
        let mut point = t.example("create_material_point");
        point["arguments"]["values"]["basis"] = json!("running-basis");
        let edits = t.apply(json!([
            t.example("create_material_basis"),
            point,
            fields("case", "case", json!({"modulus_basis":"running-basis"}))
        ]));
        assert_eq!(edits.len(), 3);
        t.quantity("hot-point", "temperature", 175., "degC");
        t.quantity("hot-point", "elastic_modulus", 185., "GPa");
        assert_eq!(t.row("case").text("modulus_basis"), Some("running-basis"));
        let other = t.row("spare-point").clone();
        let temperature = t.row("hot-point").fields["temperature"].clone();
        for bad in [
            fields(
                "material_point",
                "hot-point",
                json!({"material":"layout-material"}),
            ),
            fields("material_point", "hot-point", json!({"basis":"material"})),
            fields(
                "material_point",
                "hot-point",
                json!({"poisson_ratio":q(0.5,"1")}),
            ),
            fields(
                "material_point",
                "hot-point",
                json!({"shear_modulus":q(-1.,"Pa")}),
            ),
            fields(
                "material_point",
                "hot-point",
                json!({"elastic_modulus":q(1.,"N")}),
            ),
            fields(
                "material_point",
                "hot-point",
                json!({"density":q(0.,"kg/m^3")}),
            ),
            fields(
                "material_point",
                "hot-point",
                json!({"temperature":q(-300.,"degC")}),
            ),
            fields(
                "case",
                "case",
                json!({"modulus_basis_temperature":q(30.,"degC")}),
            ),
            call("delete_material_basis", "running-basis"),
            call("delete_material", "material"),
            create(
                "create_material_point",
                "other",
                json!({"material":"material","basis":"running-basis"}),
            ),
            create(
                "create_material_point",
                "other",
                json!({"temperature":q(22.,"degC")}),
            ),
            create(
                "create_material_point",
                "other",
                json!({"material":"material"}),
            ),
        ] {
            t.reject(bad);
        }
        t.apply(fields(
            "material_point",
            "hot-point",
            json!({
                "shear_modulus":q(75.,"GPa"),"poisson_ratio":q(-0.25,"1"),
                "expansion_coefficient":q(-1.25e-5,"1/K"),"engineering_strain":q(-0.0,"1"),
                "notes":"Invented point"
            }),
        ));
        assert_eq!(t.row("hot-point").fields["temperature"], temperature);
        t.quantity("hot-point", "engineering_strain", -0.0, "1");
        t.quantity("hot-point", "expansion_coefficient", -1.25e-5, "1/K");
        assert_eq!(t.row("spare-point"), &other);
        t.apply(remove("material_point", "hot-point", "temperature"));
        t.reject(remove("material_point", "hot-point", "basis"));
        let mut switch = remove("case", "case", "modulus_basis");
        switch["arguments"]["values"]["modulus_basis_temperature"] = q(120., "degF");
        t.apply(switch);
        t.quantity("case", "modulus_basis_temperature", 120., "degF");
        assert!(t.row("case").entered("modulus_basis").is_none());
        t.apply(json!([
            call("delete_material_point", "hot-point"),
            call("delete_material_basis", "running-basis")
        ]));
    });
}

#[test]
fn editing_the_interpolation_temperature_checks_the_absolute_value() {
    trial(|t| {
        let edit = |q| fields("case", "case", json!({"modulus_basis_temperature": q}));
        t.apply(edit(q(20., "degC")));
        for invalid in [q(-300., "degC"), q(0., "K")] {
            t.reject(edit(invalid));
            t.quantity("case", "modulus_basis_temperature", 20., "degC");
        }
    });
}

#[test]
fn editing_a_selected_region_rechecks_member_overlap_in_every_case_that_uses_it() {
    trial(|t| {
        t.apply(json!([
            create(
                "create_end",
                "inlet",
                json!({"node":"origin","element":"next-row","kind":"open"})
            ),
            create(
                "create_pressure_region",
                "second",
                json!({
                    "members":["next-row"],"terminals":["inlet","spare-end"],
                    "pressure_basis":"gauge","pressure":q(1.,"bar")
                })
            ),
            fields("case", "case", json!({"pressure_regions":["second"]})),
            fields(
                "case",
                "base-case",
                json!({"pressure_regions":["spare-region","second"]})
            )
        ]));
        let overlap = fields(
            "pressure_region",
            "second",
            json!({"members":["next-row","pipe"]}),
        );
        let reason = t.reject(overlap.clone());
        assert!(
            reason.contains("pipe") && reason.contains("base-case"),
            "{reason}"
        );
        assert_eq!(t.row("second").list("members").unwrap(), ["next-row"]);
        t.apply(fields(
            "case",
            "base-case",
            json!({"pressure_regions":["spare-region"]}),
        ));
        t.apply(overlap);
        assert_eq!(
            t.row("second").list("members").unwrap(),
            ["next-row", "pipe"]
        );
    });
}

#[test]
fn a_choice_is_scoped_to_one_pair_and_cannot_silently_activate_another_input() {
    trial(|t| {
        let other = t.row("spare-choice").clone();
        let choice = t.example("create_support_choice");
        t.apply(choice.clone());
        assert_eq!(t.row("lock-spring").text("behaviour"), Some("locked"));
        for key in ["friction_active", "snubbers_active", "resisted_loads"] {
            assert!(t.row("case").entered(key).is_none());
        }
        for values in [
            json!({"friction_active":false}),
            json!({"snubbers_active":true}),
            json!({"resisted_loads":["load"]}),
        ] {
            t.reject(fields("case", "case", values));
        }
        for values in [
            json!({"case":"case","support":"support","friction_override":false}),
            json!({"case":"case","support":"support","behaviour":"locked","friction_override":true}),
        ] {
            t.reject(create("create_support_choice", "override", values));
        }
        t.reject(fields(
            "support_choice",
            "lock-spring",
            json!({"friction_override":true}),
        ));
        let mut duplicate = choice.clone();
        duplicate["arguments"]["target"] = json!("different-id");
        for bad in [
            duplicate,
            create(
                "create_support_choice",
                "empty",
                json!({"case":"case","support":"support"}),
            ),
            create(
                "create_support_choice",
                "wrong",
                json!({"case":"case","support":"node","behaviour":"locked"}),
            ),
            fields(
                "support_choice",
                "lock-spring",
                json!({"behaviour":"unknown"}),
            ),
            fields("support_choice", "lock-spring", json!({"case":"run-case"})),
            fields(
                "support_choice",
                "lock-spring",
                json!({"support":"support"}),
            ),
            fields("case", "base-case", json!({"resisted_loads":["load"]})),
            fields("case", "case", json!({"analysis_state":{}})),
            fields("project", "project", json!({"reference_configurations":[]})),
            remove("support_choice", "lock-spring", "behaviour"),
            call("delete_load_case", "case"),
        ] {
            t.reject(bad);
        }
        t.apply(fields(
            "support_choice",
            "lock-spring",
            json!({"behaviour":"left_out"}),
        ));
        assert_eq!(t.row("lock-spring").text("behaviour"), Some("left_out"));
        assert_eq!(t.row("spare-choice"), &other);
        t.apply(call("delete_support_choice", "lock-spring"));
    });
}

#[test]
fn behaviour_edits_preserve_existing_case_controls_and_friction_overrides() {
    trial(|t| {
        let mut data = json!(t.model().records());
        let entry = |value: Value| {
            json!({"entered":{"source":{
            "author":"assistant","origin":{"kind":"entered_by_assistant"},"pending":true,
            "note":"Invented stored choice"},"value":value}})
        };
        for row in data["records"].as_array_mut().unwrap() {
            if row["id"] == "case" {
                row["fields"]["friction_active"] = entry(json!(false));
                row["fields"]["snubbers_active"] = entry(json!(true));
                row["fields"]["resisted_loads"] = entry(json!(["load"]));
            }
            if row["id"] == "spare-choice" {
                row["fields"]["friction_override"] = entry(json!(false));
            }
        }
        let initial = Model::open(&data.to_string()).unwrap();
        t.editor = Editor::new(t.operations, initial.clone(), ()).unwrap();
        t.apply(json!([
            fields(
                "support_choice",
                "spare-choice",
                json!({"behaviour":"locked"})
            ),
            fields("case", "case", json!({"name":"Invented case"}))
        ]));
        assert_eq!(t.row("spare-choice").text("behaviour"), Some("locked"));
        for (kind, id, key) in [
            ("case", "case", "friction_active"),
            ("case", "case", "snubbers_active"),
            ("case", "case", "resisted_loads"),
            ("support_choice", "spare-choice", "friction_override"),
        ] {
            t.reject(remove(kind, id, key));
            assert_eq!(t.row(id).fields[key], initial.get(id).unwrap().fields[key]);
        }
    });
}

fn pressure() -> Value {
    json!([
        create(
            "create_end",
            "left",
            json!({"node":"node","element":"pipe","kind":"open"})
        ),
        create(
            "create_end",
            "right",
            json!({"node":"end","element":"pipe","kind":"closed"})
        ),
        create(
            "create_pressure_region",
            "zone",
            json!({"members":["pipe"],"terminals":["left","right"],
            "pressure_basis":"gauge","pressure":q(0.,"bar")})
        ),
        fields("case", "case", json!({"pressure_regions":["zone"]}))
    ])
}

#[test]
fn pressure_references_survive_edits_and_none_is_a_separate_answer() {
    trial(|t| {
        assert!(t.row("case").entered("pressure_regions").is_none());
        t.apply(pressure());
        assert_eq!(t.row("case").list("pressure_regions").unwrap(), ["zone"]);
        t.quantity("zone", "pressure", 0., "bar");
        t.apply(fields(
            "pressure_region",
            "zone",
            json!({
                "terminals":["right","left"],"pressure":q(-2.,"kPa"),"notes":"Invented differential"
            }),
        ));
        assert_eq!(t.row("zone").list("terminals").unwrap(), ["right", "left"]);
        t.quantity("zone", "pressure", -2., "kPa");
        t.apply(fields("end", "left", json!({"kind":"closed"})));
        assert_eq!(t.row("left").text("kind"), Some("closed"));
        for bad in [
            fields("pressure_region", "zone", json!({"terminals":["left"]})),
            fields(
                "pressure_region",
                "zone",
                json!({"terminals":["left","end"]}),
            ),
            fields("pressure_region", "zone", json!({"members":[]})),
            fields("pressure_region", "zone", json!({"pressure":q(12.,"kg")})),
            fields(
                "pressure_region",
                "zone",
                json!({"pressure_basis":"automatic"}),
            ),
            fields("end", "left", json!({"element":"next-row"})),
            fields("end", "right", json!({"node":"node"})),
            fields(
                "case",
                "case",
                json!({"pressure_regions":["spare-region","zone"]}),
            ),
            remove("pressure_region", "zone", "pressure"),
            remove("end", "left", "kind"),
            call("delete_end", "left"),
            call("delete_pressure_region", "zone"),
        ] {
            t.reject(bad);
        }
        t.apply(json!([
            fields("case", "case", json!({"pressure_regions":[]})),
            call("delete_pressure_region", "zone"),
            call("delete_end", "right"),
            call("delete_end", "left")
        ]));
        assert!(t.row("case").list("pressure_regions").unwrap().is_empty());
        t.apply(remove("case", "case", "pressure_regions"));
        assert!(t.row("case").entered("pressure_regions").is_none());
    });
}

#[test]
fn sums_keep_explicit_factors_and_envelopes_only_name_operands() {
    trial(|t| {
        t.apply(json!([
            fields(
                "case",
                "case",
                json!({"category":"My case","name":"Rain","tags":["roof"]})
            ),
            fields(
                "project",
                "project",
                json!({"tags":["review"],"notes":"Invented study"})
            ),
            fields(
                "combination",
                "total",
                json!({"method":"srss","name":"My sum","notes":"Invented"})
            ),
            fields(
                "term",
                "first-term",
                json!({"operand":"case","factor":q(-0.0,"1")})
            ),
            create(
                "create_envelope",
                "limits",
                json!({"operands":["case","total","spare-envelope"]})
            )
        ]));
        assert_eq!(t.row("case").text("category"), Some("My case"));
        assert_eq!(t.row("case").list("loads").unwrap(), ["load"]);
        assert_eq!(t.row("total").text("method"), Some("srss"));
        assert_eq!(t.row("first-term").text("combination"), Some("total"));
        assert_eq!(t.row("first-term").text("operand"), Some("case"));
        t.quantity("first-term", "factor", -0.0, "1");
        assert_eq!(
            t.row("limits").list("operands").unwrap(),
            ["case", "total", "spare-envelope"]
        );
        for bad in [
            fields("combination", "total", json!({"method":"range_envelope"})),
            fields("term", "first-term", json!({"factor":q(1.,"m")})),
            fields("term", "first-term", json!({"combination":"other"})),
            fields("envelope", "limits", json!({"operands":["pipe"]})),
            fields("envelope", "limits", json!({"factor":q(1.,"1")})),
            create("create_envelope", "empty", json!({"operands":[]})),
            remove("combination", "total", "method"),
            remove("term", "first-term", "operand"),
            call("delete_envelope", "spare-envelope"),
        ] {
            t.reject(bad);
        }
        t.apply(json!([
            remove("term", "first-term", "factor"),
            remove("project", "project", "tags"),
            remove("combination", "total", "notes"),
            remove("case", "case", "tags"),
            fields("envelope", "limits", json!({"operands":["total"]})),
            call("delete_envelope", "spare-envelope")
        ]));
        assert!(t.row("first-term").entered("factor").is_none());
        assert!(t.row("project").entered("tags").is_none());
        assert_eq!(t.row("project").text("notes"), Some("Invented study"));
        assert_eq!(t.row("limits").list("operands").unwrap(), ["total"]);
    });
}

#[test]
fn late_refusals_publish_nothing_and_one_form_commit_travels_as_one_step() {
    trial(|t| {
        let actor = t.actor;
        let mut history = History::new(t.editor.clone());
        let initial = history.model().stored().to_owned();
        let batch = pressure();
        let wire = batch.to_string();
        assert!(history.apply(actor, "   ", &wire).is_err());
        for (path, invalid) in [
            ("/3/arguments/values/pressure_regions", json!(["left"])),
            ("/3/id", batch[0]["id"].clone()),
            ("/2/arguments/position", json!(1.5)),
        ] {
            let mut bad = batch.clone();
            *bad.pointer_mut(path).unwrap() = invalid;
            let input = bad.to_string();
            let reason = history.check(actor, "draw", &input).unwrap_err();
            assert_eq!(history.apply(actor, "draw", &input).unwrap_err(), reason);
        }
        for key in ["request", "author", "origin", "expected", "kept"] {
            let mut forged = batch.clone();
            forged[3]["arguments"][key] = json!("claim");
            assert!(history.apply(actor, "draw", &forged.to_string()).is_err());
        }
        assert_eq!(history.steps().count(), 0);
        assert_eq!(history.model().stored(), initial);
        let preview = history.check(actor, "draw", &wire).unwrap();
        assert_eq!(history.model().stored(), initial);
        let receipt = history.apply(actor, "draw", &wire).unwrap();
        assert_eq!(receipt, preview);
        assert_eq!(receipt.len(), 4);
        assert_eq!(history.steps().count(), 1);
        for change in &receipt {
            assert_eq!(change.request, "draw");
            assert_eq!(change.author, actor);
            for (key, entry) in &change.entries {
                assert_eq!(entry.source.author, actor);
                assert_eq!(entry.source.pending, actor == Author::Assistant);
                assert_eq!(
                    entry.source.origin,
                    match actor {
                        Author::Person => Origin::Entered {},
                        Author::Assistant => Origin::EnteredByAssistant {},
                    }
                );
                assert_eq!(
                    history.model().get(&change.target).unwrap().fields[key]
                        .entered
                        .as_ref(),
                    Some(entry)
                );
            }
        }
        let after = history.model().stored().to_owned();
        let undo = history
            .travel(Author::Person, "undo", Travel::Undo)
            .unwrap();
        assert_eq!(undo.steps, [1]);
        assert_eq!(undo.changes, receipt);
        assert_eq!(history.model().stored(), initial);
        history
            .travel(Author::Person, "redo", Travel::Redo)
            .unwrap();
        assert_eq!(history.model().stored(), after);
    });
}

#[test]
fn equal_inputs_retain_pending_source_notes_and_request_undo_respects_scope() {
    trial(|t| {
        let mut history = History::new(t.editor.clone());
        let scope = |sequence| RequestScope {
            session: "editor".into(),
            sequence,
        };
        let make = t.example("create_material_point");
        let note = json!({"id":"cite","operation":"set_source_note",
            "arguments":{"target":"hot-point","field":"temperature","note":"Invented trial"}});
        history
            .apply_assistant(scope(1), "same", &make.to_string())
            .unwrap();
        history
            .apply_assistant(scope(1), "same", &note.to_string())
            .unwrap();
        let original = history.model().get("hot-point").unwrap().clone();
        let labels = fields("case", "case", json!({"name":"Separate"}));
        history
            .apply_assistant(scope(2), "same", &labels.to_string())
            .unwrap();
        let edit = fields(
            "material_point",
            "hot-point",
            json!({"temperature":q(175.,"degC"),"elastic_modulus":q(178.,"GPa")}),
        );
        history.apply(t.actor, "same", &edit.to_string()).unwrap();
        let point = history.model().get("hot-point").unwrap();
        let temp = &point.fields["temperature"];
        assert_eq!(temp, &original.fields["temperature"]);
        let source = &temp.entered.as_ref().unwrap().source;
        assert!(source.pending);
        assert_eq!(source.note.as_deref(), Some("Invented trial"));
        assert_eq!(
            point.fields["elastic_modulus"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .author,
            t.actor
        );
        assert!(history
            .travel(Author::Person, "blocked", Travel::UndoRequest(1))
            .is_err());
        history.travel(Author::Person, "one", Travel::Undo).unwrap();
        let before = history.model().stored().to_owned();
        let movement = history
            .travel(Author::Person, "first", Travel::UndoRequest(1))
            .unwrap();
        assert_eq!(movement.steps, [1, 2]);
        assert!(history.model().get("hot-point").is_none());
        assert_eq!(
            history.model().get("case").unwrap().text("name"),
            Some("Separate")
        );
        history
            .travel(Author::Person, "again", Travel::Redo)
            .unwrap();
        assert_eq!(history.model().stored(), before);
    });
}

#[test]
fn a_bulk_radius_edit_preserves_supplied_bend_geometry_without_realizing_a_marker() {
    trial(|t| {
        let mut data = json!(t.model().records());
        let source = data["project"]["source"].clone();
        let field = |value: Value| json!({"entered":{"source":source,"value":value}});
        let rows = data["records"].as_array_mut().unwrap();
        for (id, chord, angle, radius) in [
            ("half", 24., 180., q(12., "in")),
            ("sixth", 12., 60., q(1., "ft")),
        ] {
            let node = format!("to-{id}");
            rows.push(json!({"id":node,"kind":"node","source":source,"fields":{
                "x":field(q(chord,"in")),"y":field(q(0.,"m")),"z":field(q(0.,"m"))}}));
            rows.push(json!({"id":id,"kind":"bend","source":source,"fields":{
                "from_node":field(json!("origin")),"to_node":field(json!(node)),
                "geometry_source":field(json!("Invented geometry")),"angle":field(q(angle,"deg")),
                "radius":field(radius)}}));
        }
        let start = Model::open(&data.to_string()).unwrap();
        let mut history = History::new(Editor::new(t.operations, start.clone(), ()).unwrap());
        let radius = |id, value| fields("bend", id, json!({"radius":value}));
        let first = radius("half", q(304.8, "mm"));
        let second = radius("sixth", q(304.8, "mm"));
        for bad in [
            q(-1., "m"),
            q(0., "mm"),
            q(1e-322, "mm"),
            q(12., "N"),
            q(11., "in"),
            q(1., "in"),
        ] {
            let wire = json!([first, radius("sixth", bad)]).to_string();
            assert!(history.apply(t.actor, "bad", &wire).is_err());
            assert_eq!(history.model().stored(), start.stored());
        }
        for bad in [
            fields(
                "bend",
                "sixth",
                json!({"radius":q(12.,"in"),"angle":q(60.,"deg")}),
            ),
            fields(
                "bend",
                "sixth",
                json!({"radius":q(12.,"in"),"modifier_source":"claimed"}),
            ),
            remove("bend", "sixth", "radius"),
        ] {
            assert!(history.apply(t.actor, "bad", &bad.to_string()).is_err());
        }
        let mut insert = t.example("insert_component_symbol");
        for key in [
            "modifier_source",
            "flexibility_in_plane",
            "flexibility_out_of_plane",
        ] {
            insert["arguments"]["values"]
                .as_object_mut()
                .unwrap()
                .remove(key);
        }
        t.reject(insert);
        assert_eq!(history.steps().count(), 0);
        let wire = json!([first, second]).to_string();
        let preview = history.check(t.actor, "replace", &wire).unwrap();
        assert_eq!(history.model().stored(), start.stored());
        assert_eq!(history.apply(t.actor, "replace", &wire).unwrap(), preview);
        assert_eq!(history.steps().count(), 1);
        for id in ["half", "sixth"] {
            let mut restored = history.model().get(id).unwrap().clone();
            let quantity = restored.quantity("radius").unwrap();
            assert_eq!((quantity.value, quantity.unit.as_str()), (304.8, "mm"));
            let prior = start.get(id).unwrap();
            restored
                .fields
                .insert("radius".into(), prior.fields["radius"].clone());
            assert_eq!(&restored, prior);
        }
        let changed = history.model().stored().to_owned();
        history.travel(t.actor, "one", Travel::Undo).unwrap();
        assert_eq!(history.model().stored(), start.stored());
        history.travel(t.actor, "again", Travel::Redo).unwrap();
        assert_eq!(history.model().stored(), changed);
        for key in ["flexibility_in_plane", "flexibility_out_of_plane"] {
            let mut partial = data.clone();
            partial["records"]
                .as_array_mut()
                .unwrap()
                .last_mut()
                .unwrap()["fields"][key] = field(q(1.2, "1"));
            let mut editor =
                Editor::new(t.operations, Model::open(&partial.to_string()).unwrap(), ()).unwrap();
            assert!(editor
                .apply(t.actor, "partial", &second.to_string())
                .is_err());
        }
        data["records"].as_array_mut().unwrap().push(json!({"id":"along","kind":"intensification","source":source,"fields":{
            "element":field(json!("sixth")),"place":field(json!("along")),"distance":field(q(13.,"in"))}}));
        let mut editor =
            Editor::new(t.operations, Model::open(&data.to_string()).unwrap(), ()).unwrap();
        let refusal = editor.apply(t.actor, "station", &wire).unwrap_err();
        assert!(refusal.contains("beyond the end"), "{refusal}");
    });
}

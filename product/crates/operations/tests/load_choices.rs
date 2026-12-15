//! Project choices and their consequences, observed through the native calls.
#[path = "support/editor.rs"]
mod fixture;
use open_pipe_stress_canonical_json::model::{Author, Datum, Model, Origin};
use open_pipe_stress_operation_applier::editor::{Catalogue, Change, Editor};
use serde_json::{json, Value};
use std::path::Path;

const AUTHORS: [Author; 2] = [Author::Person, Author::Assistant];

fn catalogue() -> Catalogue {
    Catalogue::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("declarations")).unwrap()
}

fn q(number: f64, unit: &str) -> Value {
    json!({"value":number, "unit":unit})
}

fn loaded() -> Model {
    let mut data: Value = serde_json::from_str(fixture::document().stored()).unwrap();
    let source = data["project"]["source"].clone();
    let field = |value: Value| json!({"entered":{"value":value,"source":source}});
    data["project"]["fields"]["near_node_distance"]["offered"] = q(5., "mm");
    let records = data["records"].as_array_mut().unwrap();
    for (kind, id, values) in [
        (
            "wind_profile",
            "wind-table",
            json!({"datum_elevation":q(12.,"m")}),
        ),
        (
            "weight_load",
            "weight",
            json!({"parts":["pipe","contents"],"gravity":q(9.8,"m/s^2")}),
        ),
        ("wind_load", "profiled", json!({"profile":"wind-table"})),
        (
            "wind_load",
            "uniform",
            json!({"uniform_pressure":q(300.,"Pa")}),
        ),
        (
            "seismic_load",
            "fixed-inertia",
            json!({"acceleration_x":q(2.,"m/s^2")}),
        ),
        ("weight_load", "jacket", json!({"parts":["insulation"]})),
    ] {
        let fields: Value = values
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), field(v.clone())))
            .collect();
        records.push(json!({"kind":kind,"id":id,"fields":fields,"source":source}));
    }
    let case = records.iter_mut().find(|r| r["id"] == "case").unwrap();
    case["fields"]["loads"] = field(json!([
        "weight",
        "profiled",
        "uniform",
        "fixed-inertia",
        "jacket",
        "load"
    ]));
    Model::open(&data.to_string()).unwrap()
}

fn call(op: &str, args: Value) -> Value {
    json!({"operation":op,"id":op,"arguments":args})
}

fn set(key: &str, value: Value) -> Value {
    call(
        "set_model_setting",
        json!({"target":"project","values":{(key):value}}),
    )
}

fn clear(target: &str, key: &str) -> Value {
    call("clear_model_setting", json!({"target":target,"field":key}))
}

fn choose(basis: &str, g: f64) -> Value {
    call(
        "choose_bare_weight",
        json!({"target":"pipe","basis":basis,"gravity":q(g,"m/s^2")}),
    )
}

fn run(editor: &mut Editor<()>, author: Author, input: &Value) -> Vec<Change> {
    let wire = input.to_string();
    let before = editor.model().clone();
    let predicted = editor.check(author, "settings", &wire).unwrap();
    assert_eq!(editor.model().stored(), before.stored());
    let changes = editor.apply(author, "settings", &wire).unwrap();
    assert_eq!(
        serde_json::to_vec(&changes).unwrap(),
        serde_json::to_vec(&predicted).unwrap()
    );
    assert_eq!(changes.len(), input.as_array().map_or(1, Vec::len));
    for change in &changes {
        assert_eq!(change.author, author);
        assert_eq!(change.request, "settings");
        assert_eq!(change.records.len(), 1);
        let after = change.records[0].after.as_ref().unwrap();
        assert_eq!(&after.record, editor.model().get(&change.target).unwrap());
        for (field, entry) in &change.entries {
            assert_eq!(after.record.fields[field].entered.as_ref(), Some(entry));
        }
    }
    let reopened = Model::open(editor.model().stored()).unwrap();
    assert_eq!(editor.model().stored(), reopened.stored());
    assert_eq!(editor.model().state_id(), reopened.state_id());
    changes
}

fn refuse(editor: &mut Editor<()>, author: Author, input: &Value) -> String {
    let wire = input.to_string();
    let before = editor.model().clone();
    let reason = editor.check(author, "bad", &wire).unwrap_err();
    assert_eq!(editor.apply(author, "bad", &wire).unwrap_err(), reason);
    assert_eq!(before.stored(), editor.model().stored());
    reason
}

#[test]
fn each_signed_axis_lists_only_weight_and_profiled_wind_and_keeps_the_geometry() {
    let list = catalogue();
    let original = loaded();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        for axis in ["-Z", "+Y", "-Y", "+X", "-X", "+Z"] {
            let call = set("up", json!(axis));
            let changes = run(&mut editor, actor, &call);
            let changed = &changes[0];
            assert_eq!(changed.affected_loads, ["weight", "profiled", "jacket"]);
            assert_eq!(changed.records[0].before.as_ref().unwrap().position, None);
            assert_eq!(changed.records[0].after.as_ref().unwrap().position, None);
            assert_eq!(editor.model().records().project.text("up"), Some(axis));
            assert_eq!(changed.entries["up"].source.author, actor);
            assert_eq!(
                changed.entries["up"].source.pending,
                actor == Author::Assistant
            );
            assert_eq!(editor.model().records().records, original.records().records);
            assert!(refuse(&mut editor, actor, &call).contains("Unchanged setting"));
        }
        let unset = clear("project", "up");
        assert_eq!(
            run(&mut editor, actor, &unset)[0].affected_loads,
            ["weight", "profiled", "jacket"]
        );
        assert!(editor.model().records().project.text("up").is_none());
        assert!(refuse(&mut editor, actor, &unset).contains("No entered setting"));
        let change = run(&mut editor, actor, &set("up", json!("-Y")));
        assert_eq!(change[0].affected_loads, ["weight", "profiled", "jacket"]);
        let note = call(
            "set_source_note",
            json!({"target":"project","field":"up","note":"Check drawing"}),
        );
        assert!(run(&mut editor, actor, &note)[0].affected_loads.is_empty());
        assert_eq!(editor.model().records().records, original.records().records);
    }
}

#[test]
fn a_conflict_stays_unanswered_until_selection_and_both_inputs_survive() {
    let list = catalogue();
    let original = loaded();
    let pipe = original.get("pipe").unwrap();
    assert!(pipe.entered("bare_basis").is_none());
    assert!(pipe.entered("conversion_gravity").is_none());
    let imported = &pipe.fields["imported_weight"]
        .entered
        .as_ref()
        .unwrap()
        .source;
    assert_eq!(
        imported.origin,
        Origin::Imported {
            file: "trial.pcf".into(),
            record: "pipe:1".into()
        }
    );
    for who in AUTHORS {
        for (basis, field, units, g, force, mass) in [
            (
                "imported",
                "imported_weight",
                "mass_per_length",
                9.81,
                58.86,
                6.,
            ),
            (
                "from_section",
                "section_weight",
                "force_per_length",
                10.,
                70.,
                7.,
            ),
        ] {
            let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
            let choice = choose(basis, g);
            let receipt = run(&mut editor, who, &choice);
            assert_eq!(receipt[0].entries.len(), 3);
            assert!(receipt[0].affected_loads.is_empty());
            let current = editor.model().get("pipe").unwrap();
            assert_eq!(current.kept, pipe.kept);
            assert_eq!(current.source, pipe.source);
            assert_eq!(current.text("bare_basis"), Some(basis));
            assert_eq!(current.text("conversion_basis"), Some(units));
            for (name, old) in &pipe.fields {
                assert_eq!(&current.fields[name], old);
            }
            for entry in receipt[0].entries.values() {
                assert_eq!(entry.source.pending, who == Author::Assistant);
                assert_eq!(entry.source.author, who);
                assert_eq!(
                    entry.source.origin,
                    if who == Author::Assistant {
                        Origin::EnteredByAssistant {}
                    } else {
                        Origin::Entered {}
                    }
                );
            }
            let gravity = current.quantity("conversion_gravity").unwrap();
            assert_eq!((gravity.value, gravity.unit.as_str()), (g, "m/s^2"));
            let value = current.quantity(field).unwrap();
            let (newton_per_m, kg_per_m) = match value.unit.as_str() {
                "kg/m" => (value.value * gravity.value, value.value),
                "N/m" => (value.value, value.value / gravity.value),
                other => panic!("unexpected unit {other}"),
            };
            assert!((newton_per_m - force).abs() < 1e-12);
            assert_eq!(kg_per_m, mass);
            assert_eq!(editor.model().get("section"), original.get("section"));
            assert_eq!(editor.model().records().project, original.records().project);
            let same = editor.model().stored().to_owned();
            run(&mut editor, Author::Person, &choice);
            assert_eq!(editor.model().stored(), same);
        }
    }
}

#[test]
fn display_changes_use_the_seven_catalog_dimensions_and_leave_values_in_place() {
    let list = catalogue();
    let initial = loaded();
    let unit = |name: &str, symbol: &str| {
        call(
            "set_project_unit",
            json!({"target":"project","values":{(name):symbol}}),
        )
    };
    for author in AUTHORS {
        let mut editor = Editor::new(&list, initial.clone(), ()).unwrap();
        for (field, symbol) in [
            ("display_length", "in"),
            ("display_pressure", "psi"),
            ("display_force", "N"),
            ("display_stress", "MPa"),
            ("display_moment", "N*m"),
            ("display_temperature", "degC"),
            ("display_angle", "deg"),
        ] {
            let input = unit(field, symbol);
            let output = run(&mut editor, author, &input);
            assert_eq!(editor.model().records().project.text(field), Some(symbol));
            assert!(output[0].affected_loads.is_empty());
            assert_eq!(editor.model().records().records, initial.records().records);
            assert!(refuse(&mut editor, author, &input).contains("Unchanged"));
            refuse(&mut editor, author, &clear("project", field));
        }
        for (key, symbol) in [
            ("display_force", "Pa"),
            ("display_temperature", "C"),
            ("display_length", " m"),
            ("bad", "m"),
            ("display_mass", "kg"),
        ] {
            refuse(&mut editor, author, &unit(key, symbol));
        }
        for values in [
            json!({}),
            json!({"display_length":false}),
            json!({"display_force":"kN","display_stress":"Pa"}),
        ] {
            refuse(
                &mut editor,
                author,
                &call(
                    "set_project_unit",
                    json!({"target":"project","values":values}),
                ),
            );
        }
    }
}

#[test]
fn clearing_an_entry_never_accepts_a_visible_offer_or_alters_a_different_case() {
    let list = catalogue();
    let initial = loaded();
    for author in AUTHORS {
        let mut editor = Editor::new(&list, initial.clone(), ()).unwrap();
        let remove = clear("project", "near_node_distance");
        let change = run(&mut editor, author, &remove);
        assert!(change[0].entries.is_empty());
        let field = &editor.model().records().project.fields["near_node_distance"];
        assert_eq!(field.entered, None);
        assert_eq!(json!(field.offered), q(5., "mm"));
        assert!(refuse(&mut editor, author, &remove).contains("No entered setting"));
        for (field, value) in [
            ("near_node_distance", q(1., "in")),
            ("short_element_length", q(0.2, "m")),
            ("shear_model", json!("euler_bernoulli")),
            ("gravity", q(9.81, "m/s^2")),
            ("pressure_treatment", json!("exact_pressure_v3")),
            ("moment_reference", json!("origin")),
        ] {
            let output = run(&mut editor, author, &set(field, value.clone()));
            assert_eq!(json!(output[0].entries[field].value), value);
            assert!(output[0].affected_loads.is_empty());
            assert_eq!(output[0].entries[field].source.author, author);
            run(&mut editor, author, &clear("project", field));
            assert!(editor.model().records().project.entered(field).is_none());
        }
        let option = call(
            "set_model_setting",
            json!({"target":"case","values":{"pressure_elongation":false}}),
        );
        run(&mut editor, author, &option);
        assert_eq!(
            editor
                .model()
                .get("case")
                .unwrap()
                .entered("pressure_elongation"),
            Some(&Datum::Flag(false))
        );
        assert!(editor
            .model()
            .records()
            .project
            .entered("pressure_elongation")
            .is_none());
        run(&mut editor, author, &clear("case", "pressure_elongation"));
        assert_eq!(editor.model().get("case"), initial.get("case"));
    }
}

#[test]
fn invalid_settings_and_weight_selections_roll_back_all_prior_steps() {
    let list = catalogue();
    let initial = loaded();
    for author in AUTHORS {
        let mut editor = Editor::new(&list, initial.clone(), ()).unwrap();
        let mut wrong = choose("imported", 9.81);
        wrong["arguments"]["gravity"] = q(1., "N");
        let mut bad_target = choose("imported", 9.81);
        bad_target["arguments"]["target"] = json!("missing");
        let mut missing = choose("imported", 9.81);
        missing["arguments"]
            .as_object_mut()
            .unwrap()
            .remove("gravity");
        let mut assumed = choose("imported", 9.81);
        assumed["arguments"]["conversion_basis"] = json!("force_per_length");
        let mut before = set("up", json!("-X"));
        before["id"] = json!("earlier");
        for bad in [
            set("up", json!("Y")),
            set("near_node_distance", q(0., "m")),
            set("short_element_length", q(-0.2, "in")),
            set("short_element_length", q(2., "Pa")),
            set("gravity", q(0., "m/s^2")),
            set("gravity", q(20., "m")),
            set("open", json!("replacement")),
            set("moment_reference", json!("unknown")),
            set("pressure_elongation", json!(false)),
            set("up", json!(true)),
            set("near_node_distance", json!("4")),
            clear("case", "gravity"),
            clear("absent", "short_element_length"),
            clear("project", "kept"),
            call(
                "set_model_setting",
                json!({"target":"project","values":{"up":"+Y","gravity":q(1.,"m/s^2")}}),
            ),
            call(
                "set_model_setting",
                json!({"target":"unknown","values":{"up":"+Y"}}),
            ),
            call(
                "set_project_unit",
                json!({"target":"node","values":{"display_length":"mm"}}),
            ),
            choose("invented", 9.81),
            choose("entered", 9.81),
            choose("imported", 0.0),
            choose("from_section", -9.81),
            wrong,
            bad_target,
            missing,
            assumed,
        ] {
            refuse(&mut editor, author, &bad);
            refuse(&mut editor, author, &json!([before, bad]));
        }
        let both = json!([before, choose("from_section", 9.81)]);
        let edits = run(&mut editor, author, &both);
        assert_eq!(edits[0].affected_loads, ["weight", "profiled", "jacket"]);
        assert!(edits[1].affected_loads.is_empty());
        assert_eq!(editor.model().records().project.text("up"), Some("-X"));
        assert_eq!(
            editor.model().get("pipe").unwrap().text("bare_basis"),
            Some("from_section")
        );
    }
}

#[test]
fn the_basis_follows_the_source_unit_and_cannot_be_guessed_from_the_source_name() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut data: Value = serde_json::from_str(loaded().stored()).unwrap();
        let row = data["records"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|row| row["id"] == "pipe")
            .unwrap();
        let fields = &mut row["fields"];
        fields["imported_weight"]["entered"]["value"] = q(0.25, "kN/m");
        fields["section_weight"]["entered"]["value"] = q(22., "lb/ft");
        fields["entered_weight"] = fields["section_weight"].clone();
        fields["entered_weight"]["entered"]["value"] = q(333., "N/m");
        let model = Model::open(&data.to_string()).unwrap();
        let mut editor = Editor::new(&list, model.clone(), ()).unwrap();
        for (choice, kind) in [
            ("imported", "force_per_length"),
            ("from_section", "mass_per_length"),
            ("entered", "force_per_length"),
        ] {
            run(&mut editor, actor, &choose(choice, 9.795));
            let r = editor.model().get("pipe").unwrap();
            assert_eq!(r.text("bare_basis"), Some(choice));
            assert_eq!(r.text("conversion_basis"), Some(kind));
            for input in ["imported_weight", "section_weight", "entered_weight"] {
                assert_eq!(r.fields[input], model.get("pipe").unwrap().fields[input]);
            }
        }
        let mut invalid = data;
        let row = invalid["records"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|row| row["id"] == "pipe")
            .unwrap();
        row["fields"]["imported_weight"]["entered"]["value"] = q(-2., "kg/m");
        let mut editor =
            Editor::new(&list, Model::open(&invalid.to_string()).unwrap(), ()).unwrap();
        assert!(
            refuse(&mut editor, actor, &choose("imported", 9.81)).contains("Negative bare weight")
        );
    }
}

#[test]
fn a_new_pipe_can_receive_an_entered_weight_before_selecting_it() {
    let list = catalogue();
    let original = fixture::document();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        let mut connect = call(
            "connect_pipe_run",
            json!(list.operation("connect_pipe_run").unwrap().example),
        );
        connect["arguments"]["values"]["entered_weight"] = q(15., "kg/m");
        let added = run(&mut editor, actor, &connect);
        let id = &added[0].target;
        let row = editor.model().get(id).unwrap();
        assert!(row.entered("bare_basis").is_none());
        assert!(row.entered("imported_weight").is_none());
        assert!(row.entered("section_weight").is_none());
        let mut select = choose("entered", 9.8);
        select["arguments"]["target"] = json!(id);
        run(&mut editor, actor, &select);
        let row = editor.model().get(id).unwrap();
        assert_eq!(row.text("bare_basis"), Some("entered"));
        assert_eq!(row.text("conversion_basis"), Some("mass_per_length"));
        assert_eq!(row.quantity("entered_weight").unwrap().value, 15.);
        assert_eq!(editor.model().get("pipe"), original.get("pipe"));
    }
}

#[test]
fn an_explicit_zero_weight_and_an_acceleration_smaller_than_one_stay_as_entered() {
    let list = catalogue();
    let mut data: Value = serde_json::from_str(fixture::document().stored()).unwrap();
    let pipe = data["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == "pipe")
        .unwrap();
    pipe["fields"]["entered_weight"] = pipe["fields"]["section_weight"].clone();
    pipe["fields"]["entered_weight"]["entered"]["value"] = q(0., "kg/m");
    let initial = Model::open(&data.to_string()).unwrap();
    for author in AUTHORS {
        let mut editor = Editor::new(&list, initial.clone(), ()).unwrap();
        run(&mut editor, author, &choose("entered", 0.225));
        let row = editor.model().get("pipe").unwrap();
        assert_eq!(row.quantity("entered_weight").unwrap().value, 0.);
        assert_eq!(row.quantity("conversion_gravity").unwrap().value, 0.225);
        assert_eq!(row.text("conversion_basis"), Some("mass_per_length"));
        assert_eq!(row.text("bare_basis"), Some("entered"));
    }
}

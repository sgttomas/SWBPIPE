//! Construct and change the invented cantilever with operation calls alone.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod cantilever;
#[path = "support/editor.rs"]
mod fixture;
use open_pipe_stress_canonical_json::model::{Author, Datum, Draft, Model, Origin};
use open_pipe_stress_operation_applier::editor::{Catalogue, Change, Editor};
use open_pipe_stress_product_physics::{solve_straight_model, PreviewSolverMode};
use serde_json::{json, Value};
use std::path::Path;

const AUTHORS: [Author; 2] = [Author::Person, Author::Assistant];
const MODES: [PreviewSolverMode; 2] = [
    PreviewSolverMode::SparseInteractive,
    PreviewSolverMode::DenseScrutiny,
];

fn catalogue() -> Catalogue {
    Catalogue::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("declarations")).unwrap()
}

fn start() -> Model {
    Model::from_records(Draft {
        records: Vec::new(),
        ..cantilever::properties()
    })
    .unwrap()
}

fn q(value: f64, unit: &str) -> Value {
    json!({"value":value,"unit":unit})
}

fn create(op: &str, target: &str, position: usize, values: Value) -> Value {
    json!({"operation":op,"id":target,
        "arguments":{"target":target,"position":position,"values":values}})
}

fn cantilever() -> Value {
    let node = |id, at, x| {
        create(
            "create_node",
            id,
            at,
            json!({"x":q(x,"mm"),"y":q(0.,"in"),"z":q(0.,"m")}),
        )
    };
    let mut load = create(
        "create_primitive_load",
        "tip-action",
        7,
        json!({"node":"tip","axes":"model","force_y":q(1.,"kN"),"force_z":q(-400.,"N")}),
    );
    load["arguments"]["case"] = json!("case");
    json!([
        create(
            "create_material",
            "material",
            0,
            json!({"constitutive_basis":"homogeneous_isotropic_E_nu_v1",
          "elastic_modulus":q(200.,"GPa"),"poisson_ratio":q(0.3,"1")})
        ),
        create(
            "create_section",
            "section",
            1,
            json!({"outside_diameter":q(0.2,"m"),
          "wall_thickness":q(10.,"mm"),"corrosion_allowance":q(0.,"m")})
        ),
        node("root", 2, 0.),
        node("tip", 3, 2000.),
        create(
            "connect_pipe_run",
            "pipe",
            4,
            json!({"from_node":"root","to_node":"tip","section":"section",
          "material":"material","local_y_x":q(0.,"1"),"local_y_y":q(1.,"1"),"local_y_z":q(0.,"1")})
        ),
        create(
            "create_support",
            "anchor",
            5,
            json!({"node":"root","family":"anchor",
          "restraints":["UX","UY","UZ","RX","RY","RZ"]})
        ),
        create(
            "create_load_case",
            "case",
            6,
            json!({"category":"Cantilever check","loads":[],"pressure_regions":[]})
        ),
        load
    ])
}

fn apply(editor: &mut Editor<()>, author: Author, calls: &Value) -> Vec<Change> {
    let old = editor.model().stored().to_owned();
    let wire = calls.to_string();
    let check = editor.check(author, "draw", &wire).unwrap();
    assert_eq!(editor.model().stored(), old);
    let edits = editor.apply(author, "draw", &wire).unwrap();
    assert_eq!(
        serde_json::to_vec(&edits).unwrap(),
        serde_json::to_vec(&check).unwrap()
    );
    let fresh = Model::open(editor.model().stored()).unwrap();
    assert_eq!(fresh.stored(), editor.model().stored());
    assert_eq!(fresh.state_id(), editor.model().state_id());
    for edit in &edits {
        assert_eq!(edit.author, author);
        assert_eq!(edit.request, "draw");
    }
    edits
}

fn refused(editor: &mut Editor<()>, author: Author, wire: &str) -> String {
    let old = editor.model().stored().to_owned();
    let error = editor.check(author, "trial", wire).unwrap_err();
    assert_eq!(editor.apply(author, "trial", wire).unwrap_err(), error);
    assert_eq!(editor.model().stored(), old);
    error
}

fn readings(model: &Model, mode: PreviewSolverMode, sign: f64) {
    let out = serde_json::to_value(solve_straight_model(model, mode).unwrap()).unwrap();
    let reference = Model::from_records(cantilever::loaded(1000. * sign)).unwrap();
    let expected = serde_json::to_value(solve_straight_model(&reference, mode).unwrap()).unwrap();
    assert_eq!(out["status"]["mechanics"], "MECHANICS_SOLVED");
    assert_eq!(out["results"], expected["results"]);
    let rows = out["results"].as_array().unwrap();
    for (key, unit, want) in [
        ("result:disp:tip:uy", "mm", 0.49364720160324205 * sign),
        ("result:disp:tip:uz", "mm", -0.19745888064129685),
        (
            "result:support-action:4:case:6:anchor:Fy",
            "N",
            -1000. * sign,
        ),
        ("result:support-action:4:case:6:anchor:Fz", "N", 400.),
        ("result:support-action:4:case:6:anchor:My", "N*m", -800.),
        (
            "result:support-action:4:case:6:anchor:Mz",
            "N*m",
            -2000. * sign,
        ),
    ] {
        let found: Vec<_> = rows.iter().filter(|row| row["id"] == key).collect();
        assert_eq!(found.len(), 1, "{key}");
        assert_eq!(found[0]["unit"], unit);
        let given = found[0]["value"].as_f64().unwrap();
        assert!(
            (given - want).abs() <= 1e-12 * want.abs(),
            "{key} got {given} expected {want}"
        );
    }
}

#[test]
fn build_reopen_solve_and_reverse_only_the_horizontal_force() {
    let catalogue = catalogue();
    let calls = cantilever();
    for actor in AUTHORS {
        let mut editor = Editor::new(&catalogue, start(), ()).unwrap();
        let edits = apply(&mut editor, actor, &calls);
        assert_eq!(edits.len(), 8);
        assert_eq!(editor.model().records().project, start().records().project);
        let mut singles = Editor::new(&catalogue, start(), ()).unwrap();
        for (index, edit) in edits.iter().enumerate() {
            let call = &calls[index];
            let step = apply(&mut singles, actor, call);
            assert_eq!(step[0], *edit);
            assert_eq!(edit.records.len(), if index == 7 { 2 } else { 1 });
            let effect = &edit.records[0];
            assert!(effect.before.is_none());
            let saved = effect.after.as_ref().unwrap();
            assert_eq!(saved.position, Some(index));
            let row = &saved.record;
            assert_eq!(row, &singles.model().records().records[index]);
            assert_eq!(row.id, edit.target);
            assert!(row.kept.is_empty());
            assert_eq!(row.source.pending, actor == Author::Assistant);
            assert_eq!(row.source.author, actor);
            assert_eq!(
                row.source.origin,
                if actor == Author::Assistant {
                    Origin::EnteredByAssistant {}
                } else {
                    Origin::Entered {}
                }
            );
            let values = call["arguments"]["values"].as_object().unwrap();
            assert_eq!(row.fields.len(), values.len());
            assert_eq!(edit.entries.len(), values.len());
            for (key, value) in values {
                let entry = row.fields[key].entered.as_ref().unwrap();
                assert_eq!(entry.source, row.source);
                assert_eq!(entry, &edit.entries[key]);
                assert_eq!(json!(entry.value), *value);
            }
        }
        assert_eq!(editor.model().stored(), singles.model().stored());
        let link = &edits[7].records[1];
        assert_eq!(
            link.before.as_ref().unwrap().record.list("loads").unwrap(),
            &[] as &[String]
        );
        assert_eq!(
            link.after.as_ref().unwrap().record.list("loads").unwrap(),
            ["tip-action"]
        );
        let original = Model::open(editor.model().stored()).unwrap();
        let reverse = json!({"id":"reverse","operation":"update_load","arguments":{
            "target":"tip-action","values":{"force_y":q(-1000.,"N")}}});
        let edit = apply(&mut editor, actor, &reverse);
        assert_eq!(edit.len(), 1);
        let reversed = Model::open(editor.model().stored()).unwrap();
        assert_eq!(reversed.get("case").unwrap(), original.get("case").unwrap());
        assert_ne!(original.state_id(), reversed.state_id());
        assert_eq!(
            reversed.get("tip-action").unwrap().fields["force_z"],
            original.get("tip-action").unwrap().fields["force_z"]
        );
        for mode in MODES {
            readings(&original, mode, 1.);
            readings(&reversed, mode, -1.);
        }
    }
}

#[test]
fn only_a_stated_empty_pressure_list_answers_the_case_question() {
    let catalogue = catalogue();
    let mut unanswered = cantilever();
    unanswered[6]["arguments"]["values"]
        .as_object_mut()
        .unwrap()
        .remove("pressure_regions");
    for author in AUTHORS {
        let build = |calls: &Value| {
            let mut editor = Editor::new(&catalogue, start(), ()).unwrap();
            let edits = apply(&mut editor, author, calls);
            let saved = Model::open(editor.model().stored()).unwrap();
            assert_eq!(saved.records().project, start().records().project);
            let case = saved.get("case").unwrap();
            assert_eq!(case.source.author, author);
            assert_eq!(case.source.pending, author == Author::Assistant);
            assert_eq!(
                case.source.origin,
                match author {
                    Author::Person => Origin::Entered {},
                    Author::Assistant => Origin::EnteredByAssistant {},
                }
            );
            assert_eq!(
                edits[6].entries.get("pressure_regions"),
                case.fields
                    .get("pressure_regions")
                    .and_then(|f| f.entered.as_ref())
            );
            saved
        };
        let omitted = build(&unanswered);
        let stated = build(&cantilever());
        assert_ne!(omitted.state_id(), stated.state_id());
        assert!(omitted
            .get("case")
            .unwrap()
            .entered("pressure_regions")
            .is_none());
        let case = stated.get("case").unwrap();
        let entry = case.fields["pressure_regions"].entered.as_ref().unwrap();
        assert_eq!(entry.value, Datum::List(vec![]));
        assert_eq!(entry.source, case.source);
        let absent = omitted.straight_static_input().unwrap();
        let mut explicit = stated.straight_static_input().unwrap();
        assert_eq!(
            explicit["model"]["load_cases"][0]
                .as_object_mut()
                .unwrap()
                .remove("pressure_regions"),
            Some(json!([]))
        );
        assert_eq!(absent, explicit);
        for mode in MODES {
            readings(&omitted, mode, 1.);
            readings(&stated, mode, 1.);
        }
    }
}

#[test]
fn exact_positions_and_floating_loads_use_different_admission_rules() {
    let catalogue = catalogue();
    let mut second = cantilever()[1].clone();
    second["arguments"]["position"] = json!(1);
    let original = second.to_string();
    let raw = |number: &str| original.replace("\"position\":1", &format!("\"position\":{number}"));
    let mut base = start().records().clone();
    base.records.push(cantilever::row("node", "marker"));
    let base = Model::from_records(base).unwrap();
    for author in AUTHORS {
        let mut editor = Editor::new(&catalogue, base.clone(), ()).unwrap();
        for (input, why) in [
            ("1.00000000000000000001", "EXACT-INTEGER-TOKEN"),
            ("0.9999999999999999999999", "EXACT-INTEGER-TOKEN"),
            ("-1", "EXACT-INTEGER-RANGE"),
            ("18446744073709551616", "EXACT-INTEGER-RANGE"),
            ("1e80", "EXACT-INTEGER-RANGE"),
            ("2", "past the end"),
        ] {
            let wire = raw(input);
            let before = cantilever()[0].to_string();
            for (attempt, expected) in [(wire.clone(), why), (format!("[{wire}]"), why)] {
                let error = refused(&mut editor, author, &attempt);
                assert!(error.contains(expected), "{error} on {input}");
            }
            if input != "2" {
                let error = refused(&mut editor, author, &format!("[{before},{wire}]"));
                assert!(error.contains(why), "{error}");
            }
        }
        for good in ["1.0", "1.00e0", "100e-2"] {
            let mut editor = editor.clone();
            editor.apply(author, "point", &raw(good)).unwrap();
            assert_eq!(editor.model().records().records[1].id, "section");
        }
        let mut editor = Editor::new(&catalogue, fixture::document(), ()).unwrap();
        for token in [
            "9007199254740991",
            "9007199254740992",
            "9007199254740993",
            "9007199254740994",
            "1e80",
            "-1e80",
            "-0.0",
            "0",
        ] {
            let wire = format!(
                r#"{{"operation":"update_load","id":"trial","arguments":{{"target":"load","values":{{"force_y":{{"value":{token},"unit":"N"}}}}}}}}"#
            );
            let mut expected = editor.model().records().clone();
            let mut row = cantilever::get(&mut expected, "load").clone();
            let next = token.parse::<f64>().unwrap();
            let same = row.quantity("force_y").unwrap().value.to_bits() == next.to_bits();
            let wanted = editor.check(author, "value", &wire).unwrap();
            let actual = editor.apply(author, "value", &wire).unwrap();
            assert_eq!(wanted, actual);
            if !same {
                let mut entry = row.fields["force_y"].entered.clone().unwrap();
                entry.value = Datum::Quantity(open_pipe_stress_canonical_json::model::Quantity {
                    value: next,
                    unit: "N".into(),
                });
                entry.source.author = author;
                entry.source.pending = author == Author::Assistant;
                entry.source.origin = if author == Author::Assistant {
                    Origin::EnteredByAssistant {}
                } else {
                    Origin::Entered {}
                };
                row.fields.get_mut("force_y").unwrap().entered = Some(entry);
            }
            *cantilever::get(&mut expected, "load") = row;
            let expected = Model::from_records(expected).unwrap();
            assert_eq!(expected.stored(), editor.model().stored());
            assert_eq!(expected.state_id(), editor.model().state_id());
        }
    }
}

#[test]
fn deletions_preserve_the_removed_record_and_refuse_dangling_references() {
    let catalogue = catalogue();
    let delete = |name: &str, target: &str| json!({"id":target,"operation":name,"arguments":{"target":target}});
    for who in AUTHORS {
        let mut data = fixture::document().records().clone();
        let mut point = cantilever::row("point_load", "on-pipe");
        cantilever::text(&mut point, "element", "pipe");
        cantilever::q(&mut point, "distance", 0.0, "m");
        cantilever::q(&mut point, "force_y", 1.0, "N");
        data.records.push(point);
        let mut editor = Editor::new(&catalogue, Model::from_records(data).unwrap(), ()).unwrap();
        for (kind, target) in [
            ("delete_node", "node"),
            ("delete_node", "end"),
            ("delete_node", "missing"),
            ("delete_pipe_run", "pipe"),
            ("delete_material", "section"),
            ("delete_support", "case"),
            ("delete_primitive_load", "load"),
        ] {
            refused(&mut editor, who, &delete(kind, target).to_string());
        }
        for target in ["node", "missing", "support"] {
            let mut call = delete("delete_primitive_load", "load");
            call["arguments"]["case"] = json!(target);
            refused(&mut editor, who, &call.to_string());
        }
        for kind in ["delete_support", "delete_pipe_run"] {
            let target = if kind == "delete_support" {
                "support"
            } else {
                "spare-pipe"
            };
            let call = delete(kind, target);
            let original = editor.model().clone();
            let mut bad = delete("delete_node", "node");
            bad["id"] = json!("bad");
            refused(&mut editor, who, &json!([call, bad]).to_string());
            let change = apply(&mut editor, who, &call);
            let removed = &change[0].records[0];
            assert!(removed.after.is_none());
            assert!(change[0].entries.is_empty());
            let before = removed.before.as_ref().unwrap();
            assert_eq!(&before.record, original.get(target).unwrap());
            assert_eq!(before.record.kept[0].bytes, [32, 0, 255, 9, 13, 10]);
            let mut restored = editor.model().records().clone();
            restored
                .records
                .insert(before.position.unwrap(), before.record.clone());
            assert_eq!(
                Model::from_records(restored).unwrap().stored(),
                original.stored()
            );
        }
        let mut action = delete("delete_primitive_load", "load");
        action["arguments"]["case"] = json!("case");
        let original = editor.model().clone();
        let changes = apply(&mut editor, who, &action);
        assert_eq!(changes[0].records.len(), 2);
        let affected = &changes[0].records[1];
        assert_eq!(
            &affected.before.as_ref().unwrap().record,
            original.get("case").unwrap()
        );
        assert_eq!(
            &affected.after.as_ref().unwrap().record,
            editor.model().get("case").unwrap()
        );
        let case = editor.model().get("case").unwrap();
        assert_eq!(case.list("loads"), Some(&[] as &[String]));
        assert_eq!(
            case.fields["loads"].entered.as_ref().unwrap().source.author,
            who
        );
        assert!(editor.model().get("load").is_none());
        let mut shared = original.records().clone();
        let mut other = cantilever::row("case", "other");
        cantilever::list(&mut other, "loads", &["load"]);
        shared.records.push(other);
        let mut both = Editor::new(&catalogue, Model::from_records(shared).unwrap(), ()).unwrap();
        refused(&mut both, who, &action.to_string());
        apply(&mut both, who, &delete("delete_load_case", "case"));
        assert!(both.model().get("case").is_none());
        assert!(both.model().get("load").is_some());
        assert_eq!(
            both.model().get("other").unwrap().list("loads").unwrap(),
            ["load"]
        );
        apply(&mut both, who, &delete("delete_load_case", "other"));
        apply(&mut both, who, &delete("delete_primitive_load", "load"));
        assert!(both.model().get("load").is_none());
    }
}

#[test]
fn a_choice_prevents_removal_of_the_support_and_the_case_it_answers() {
    let catalogue = catalogue();
    let mut data = cantilever::suspended("spring_hanger");
    data.records.push(cantilever::behaviour(
        "setting",
        "case",
        "hanger",
        "as_designed",
    ));
    let original = Model::from_records(data).unwrap();
    for who in AUTHORS {
        let mut editor = Editor::new(&catalogue, original.clone(), ()).unwrap();
        for (op, target) in [
            ("delete_support", "hanger"),
            ("delete_load_case", "case"),
            ("delete_node", "tip"),
            ("delete_material", "material"),
            ("delete_section", "section"),
        ] {
            let call = json!({"id":"one","operation":op,"arguments":{"target":target}});
            refused(&mut editor, who, &call.to_string());
        }
    }
}

fn bad_record(script: &Value, index: usize, key: &str, change: Option<Value>) -> Value {
    let mut trial = script.clone();
    let v = trial[index]["arguments"]["values"].as_object_mut().unwrap();
    if let Some(new) = change {
        v.insert(key.to_string(), new);
    } else {
        assert!(v.remove(key).is_some());
    }
    trial
}

#[test]
fn creation_checks_each_entered_value_before_publishing_the_batch() {
    let catalogue = catalogue();
    let original = cantilever();
    let mut invalid = Vec::new();
    for (i, keys) in [
        (
            0,
            &["elastic_modulus", "poisson_ratio", "constitutive_basis"][..],
        ),
        (1, &["outside_diameter", "wall_thickness"]),
        (3, &["x", "y", "z"]),
        (
            4,
            &[
                "from_node",
                "to_node",
                "local_y_x",
                "local_y_y",
                "local_y_z",
                "material",
                "section",
            ],
        ),
        (5, &["node", "family", "restraints"]),
        (7, &["axes", "node"]),
    ] {
        for key in keys {
            invalid.push(bad_record(&original, i, key, None));
        }
    }
    for (index, key, entry) in [
        (0, "elastic_modulus", q(-1., "Pa")),
        (0, "elastic_modulus", q(1., "N")),
        (0, "poisson_ratio", q(0.5, "1")),
        (0, "shear_modulus", q(0., "GPa")),
        (1, "wall_thickness", q(-1., "mm")),
        (1, "wall_thickness", q(100., "mm")),
        (1, "mill_tolerance", q(1., "1")),
        (1, "corrosion_allowance", q(0.01, "m")),
        (1, "mill_tolerance", q(11., "mm")),
        (3, "x", q(0., "m")),
        (3, "x", q(3., "Pa")),
        (4, "from_node", json!("not-a-node")),
        (4, "from_node", json!("tip")),
        (4, "local_y_y", q(0., "1")),
        (4, "material", json!("section")),
        (4, "section", json!("tip")),
        (5, "restraints", json!([])),
        (5, "restraints", json!(["UX", "UX"])),
        (5, "restraints", json!(["bogus"])),
        (5, "family", json!("unknown")),
        (5, "node", json!("section")),
        (6, "pressure_regions", json!(["missing"])),
        (7, "force_z", q(1., "m")),
        (7, "node", json!("material")),
        (7, "kept", json!(["attempt"])),
        (7, "origin", json!("imported")),
    ] {
        invalid.push(bad_record(&original, index, key, Some(entry)));
    }
    let parallel = bad_record(&original, 4, "local_y_y", Some(q(0., "1")));
    invalid.push(bad_record(&parallel, 4, "local_y_x", Some(q(1., "1"))));
    let no_force = bad_record(&original, 7, "force_y", None);
    invalid.push(bad_record(&no_force, 7, "force_z", None));
    let k18 = bad_record(&original, 5, "family", Some(json!("spring_hanger")));
    let invalid_type = bad_record(&k18, 5, "hanger_type", Some(json!("\u{feff}")));
    invalid.push(invalid_type.clone());
    invalid.push(bad_record(
        &invalid_type,
        5,
        "restraints",
        Some(json!(["UZ"])),
    ));
    for (index, key, entry) in [
        (0, "target", json!("cantilever")),
        (2, "case", json!("case")),
        (3, "target", json!("root")),
        (3, "target", json!(" padded ")),
        (4, "position", json!(10)),
        (7, "case", json!("tip")),
        (7, "case", json!("missing")),
        (7, "case", json!(" ")),
        (7, "case", Value::Null),
        (7, "target", json!("case")),
    ] {
        let mut trial = original.clone();
        trial[index]["arguments"][key] = entry;
        invalid.push(trial);
    }
    let mut missing = original.clone();
    missing[7]["arguments"]
        .as_object_mut()
        .unwrap()
        .remove("case");
    invalid.push(missing);
    for who in AUTHORS {
        let mut editor = Editor::new(&catalogue, start(), ()).unwrap();
        for attempt in &invalid {
            refused(&mut editor, who, &attempt.to_string());
        }
        assert_eq!(editor.model().records().records.len(), 0);
        apply(&mut editor, who, &original);
    }
}

#[test]
fn station_location_and_wall_allowances_retain_their_entered_units() {
    let catalogue = catalogue();
    let no_node = bad_record(&cantilever(), 7, "node", None);
    let station = bad_record(&no_node, 7, "element", Some(json!("pipe")));
    for who in AUTHORS {
        let mut editor = Editor::new(&catalogue, start(), ()).unwrap();
        refused(&mut editor, who, &station.to_string());
        let outside = bad_record(&station, 7, "distance", Some(q(-1., "mm")));
        refused(&mut editor, who, &outside.to_string());
        let inside = bad_record(&station, 7, "distance", Some(q(500., "mm")));
        for (unit, n) in [("mm", 1.25), ("1", 0.125)] {
            let mut trial = editor.clone();
            let input = bad_record(&inside, 1, "mill_tolerance", Some(q(n, unit)));
            apply(&mut trial, who, &input);
            let model = trial.model();
            let qty = model
                .get("section")
                .unwrap()
                .quantity("mill_tolerance")
                .unwrap();
            assert_eq!((qty.value, qty.unit.as_str()), (n, unit));
            let at = model.get("tip-action").unwrap();
            assert!(at.text("node").is_none());
            assert_eq!(at.text("element"), Some("pipe"));
            let offset = at.quantity("distance").unwrap();
            assert_eq!((offset.value, offset.unit.as_str()), (500., "mm"));
        }
    }
}

#[test]
fn new_records_never_supply_original_file_bytes_or_claim_another_source() {
    let catalogue = catalogue();
    let data = fixture::document();
    let mut data = data.records().clone();
    data.records.push(cantilever::row("case", "other"));
    let initial = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&catalogue, initial.clone(), ()).unwrap();
        for name in [
            "create_node",
            "create_support",
            "connect_pipe_run",
            "create_primitive_load",
        ] {
            let mut call = json!({"id":"one","operation":name,"arguments":catalogue.operation(name).unwrap().example});
            let valid = call["arguments"].clone();
            for (field, forged) in [
                ("source", json!("user")),
                ("origin", json!("imported")),
                ("kept", json!(initial.get("pipe").unwrap().kept)),
                ("confirmation", json!("one")),
            ] {
                call["arguments"] = valid.clone();
                call["arguments"][field] = forged;
                refused(&mut editor, actor, &call.to_string());
            }
        }
        let mut trial = json!({"id":"change","operation":"delete_primitive_load","arguments":{"target":"load","case":"other"}});
        assert!(refused(&mut editor, actor, &trial.to_string()).contains("does not contain"));
        trial["operation"] = json!("delete_support");
        trial["arguments"]["target"] = json!("support");
        refused(&mut editor, actor, &trial.to_string());
        for action in ["confirm_value", "set_source_note", "remove_source_note"] {
            let mut call = json!({"id":"change","operation":action,"arguments":catalogue.operation(action).unwrap().example});
            call["arguments"]["target"] = json!("not-here");
            assert_eq!(
                refused(&mut editor, actor, &call.to_string()),
                "Unknown record not-here"
            );
        }
        let filled = create("create_load_case", "filled", 1, json!({"loads":["load"]}));
        assert!(refused(&mut editor, actor, &filled.to_string()).contains("empty case"));
        let bad = create(
            "connect_pipe_run",
            "wrong",
            0,
            json!({"from_node":"node","to_node":"end"}),
        );
        assert!(refused(&mut editor, actor, &bad.to_string()).contains("node.z"));
    }
}

#[test]
fn the_load_and_case_snapshots_follow_each_change_of_position() {
    let catalogue = catalogue();
    for who in AUTHORS {
        let initial = fixture::document();
        let mut editor = Editor::new(&catalogue, initial.clone(), ()).unwrap();
        let add = json!({"operation":"create_primitive_load","id":"new",
            "arguments":catalogue.operation("create_primitive_load").unwrap().example});
        let old_case = initial.get("case").unwrap();
        let before = initial
            .records()
            .records
            .iter()
            .position(|r| r.id == "case")
            .unwrap();
        let effects = apply(&mut editor, who, &add);
        let attached = &effects[0].records[1];
        assert_eq!(attached.before.as_ref().unwrap().position, Some(before));
        assert_eq!(attached.after.as_ref().unwrap().position, Some(before + 1));
        assert_eq!(attached.before.as_ref().unwrap().record, *old_case);
        let target = &effects[0].target;
        let old = editor.model().get(target).unwrap().clone();
        assert_eq!(
            editor.model().get("case").unwrap().list("loads").unwrap(),
            ["load", target]
        );
        let duplicate = refused(&mut editor, who, &add.to_string());
        assert!(!duplicate.is_empty());
        let remove = json!({"operation":"delete_primitive_load","id":"remove",
            "arguments":{"target":target,"case":"case"}});
        let effects = apply(&mut editor, who, &remove);
        assert_eq!(effects[0].records[0].before.as_ref().unwrap().record, old);
        assert!(effects[0].records[0].after.is_none());
        assert_eq!(effects[0].records[1].before, attached.after);
        assert_eq!(
            effects[0].records[1].after.as_ref().unwrap().position,
            Some(before)
        );
        assert_eq!(
            editor.model().get("case").unwrap().list("loads"),
            old_case.list("loads")
        );
        assert_eq!(editor.model().get("pipe"), initial.get("pipe"));
    }
}

#[test]
fn incomplete_or_impossible_existing_records_cannot_supply_a_connection() {
    let catalogue = catalogue();
    let mut call = json!({"operation":"connect_pipe_run","id":"add",
        "arguments":catalogue.operation("connect_pipe_run").unwrap().example});
    for author in AUTHORS {
        let mut editor = Editor::new(&catalogue, fixture::document(), ()).unwrap();
        call["arguments"]["values"]["to_node"] = json!("node");
        assert!(refused(&mut editor, author, &call.to_string()).contains("node.z"));
        call["arguments"]["values"]["to_node"] = json!("end");
        let mut data = fixture::document().records().clone();
        cantilever::q(
            cantilever::get(&mut data, "section"),
            "wall_thickness",
            100.,
            "mm",
        );
        let mut too_thick =
            Editor::new(&catalogue, Model::from_records(data).unwrap(), ()).unwrap();
        assert!(refused(&mut too_thick, author, &call.to_string()).contains("outside radius"));
        apply(&mut editor, author, &call);
    }
}

#[test]
fn explicit_zero_station_and_spring_with_no_rigid_restraints_are_preserved() {
    let catalogue = catalogue();
    let mut calls = cantilever();
    let values = calls[7]["arguments"]["values"].as_object_mut().unwrap();
    values.remove("node");
    values.insert("element".into(), json!("pipe"));
    values.insert("distance".into(), q(0., "mm"));
    let spring = create(
        "create_support",
        "spring",
        8,
        json!({
        "node":"tip","family":"variable_spring_hanger","hanger_type":"variable_spring_hanger",
        "restraints":[],"stiffness_axis":"UZ","spring_stiffness":q(14200.,"N/m"),
        "installed_load":q(250.,"N"),"cold_load":q(220.,"N"),"hot_load":q(190.,"N"),
        "travel":q(0.25,"m"),"source_reference":"invented suspension"}),
    );
    calls.as_array_mut().unwrap().push(spring);
    for author in AUTHORS {
        let mut editor = Editor::new(&catalogue, start(), ()).unwrap();
        apply(&mut editor, author, &calls);
        let point = editor.model().get("tip-action").unwrap();
        assert_eq!(point.quantity("distance").unwrap().value, 0.);
        assert_eq!(point.text("element"), Some("pipe"));
        let spring = editor.model().get("spring").unwrap();
        assert!(spring.list("restraints").unwrap().is_empty());
        assert_eq!(spring.quantity("spring_stiffness").unwrap().value, 14200.);
    }
}

#[test]
fn ordinary_connections_cannot_supply_imported_or_derived_weight_evidence() {
    let catalogue = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&catalogue, fixture::document(), ()).unwrap();
        let connect = json!({"id":"add","operation":"connect_pipe_run","arguments":catalogue.operation("connect_pipe_run").unwrap().example});
        let earlier = json!({"id":"edit","operation":"rename_line","arguments":{"target":"line","values":{"name":"provisional"}}});
        for (key, attempt) in [
            ("bare_basis", json!("imported")),
            ("conversion_basis", json!("mass_per_length")),
            ("conversion_gravity", q(9.81, "m/s^2")),
            ("imported_weight", q(13., "kg/m")),
            ("section_weight", q(200., "N/m")),
        ] {
            let mut forged = connect.clone();
            forged["arguments"]["values"][key] = attempt;
            refused(&mut editor, actor, &forged.to_string());
            refused(&mut editor, actor, &json!([earlier, forged]).to_string());
        }
    }
}

#[test]
fn the_diagnostic_identifies_the_unanswered_restraints() {
    let catalogue = catalogue();
    let missing = bad_record(&cantilever(), 5, "restraints", None);
    for who in AUTHORS {
        let mut editor = Editor::new(&catalogue, start(), ()).unwrap();
        assert_eq!(
            refused(&mut editor, who, &missing.to_string()),
            "Missing anchor.restraints"
        );
    }
}

#[test]
fn an_action_cannot_lie_beyond_the_end_of_a_straight_pipe() {
    let catalogue = catalogue();
    let action = bad_record(&cantilever(), 7, "node", None);
    let action = bad_record(&action, 7, "element", Some(json!("pipe")));
    for who in AUTHORS {
        let mut editor = Editor::new(&catalogue, start(), ()).unwrap();
        for station in [q(2001., "mm"), q(5., "m"), q(7., "ft")] {
            let invalid = bad_record(&action, 7, "distance", Some(station));
            assert!(refused(&mut editor, who, &invalid.to_string()).contains("beyond the end"));
        }
        let end = bad_record(&action, 7, "distance", Some(q(2., "m")));
        apply(&mut editor, who, &end);
        assert_eq!(
            editor
                .model()
                .get("tip-action")
                .unwrap()
                .quantity("distance")
                .unwrap()
                .value,
            2.
        );
    }
}

#[test]
fn a_station_uses_the_straight_chord_only_on_a_pipe_with_known_endpoints() {
    let list = catalogue();
    let mut original = fixture::document().records().clone();
    let mut bend = cantilever::row("bend", "elbow");
    cantilever::text(&mut bend, "from_node", "origin");
    cantilever::text(&mut bend, "to_node", "end");
    original.records.push(bend);
    let model = Model::from_records(original).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, model.clone(), ()).unwrap();
        let mut load = create(
            "create_primitive_load",
            "station",
            0,
            json!({
                "axes":"model","element":"spare-pipe","distance":q(1.,"m"),"moment_x":q(2.,"N*m")
            }),
        );
        load["arguments"]["case"] = json!("case");
        assert!(refused(&mut editor, actor, &load.to_string()).contains("spare-pipe.from_node"));
        load["arguments"]["values"]["element"] = json!("elbow");
        apply(&mut editor, actor, &load);
        let entered = editor.model().get("station").unwrap();
        assert_eq!(entered.text("element"), Some("elbow"));
        assert_eq!(entered.quantity("distance").unwrap().value, 1.);
    }
}

#[test]
fn deleting_a_pipe_removes_only_its_own_membership_and_preserves_both_originals() {
    let list = catalogue();
    let delete = json!({"id":"retire","operation":"delete_pipe_run","arguments":{"target":"pipe"}});
    let unavailable =
        json!({"id":"blocked","operation":"delete_node","arguments":{"target":"node"}});
    for actor in AUTHORS {
        for others in [false, true] {
            let mut original = fixture::document().records().clone();
            if others {
                original.records.push(cantilever::row("pipe", "tail"));
                cantilever::list(
                    cantilever::get(&mut original, "line"),
                    "elements",
                    &["spare-pipe", "pipe", "tail"],
                );
            }
            let before = Model::from_records(original).unwrap();
            let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
            refused(
                &mut editor,
                actor,
                &json!([delete, unavailable]).to_string(),
            );
            let changes = apply(&mut editor, actor, &delete);
            assert!(editor.model().get("pipe").is_none());
            let line = editor.model().get("line").unwrap();
            let remaining = if others {
                vec!["spare-pipe", "tail"]
            } else {
                Vec::new()
            };
            assert_eq!(line.list("elements").unwrap(), remaining);
            let entry = line.fields["elements"].entered.as_ref().unwrap();
            assert_eq!(entry.source.author, actor);
            assert_eq!(entry.source.pending, actor == Author::Assistant);
            assert_eq!(line.kept, before.get("line").unwrap().kept);
            assert_eq!(line.source, before.get("line").unwrap().source);
            let effects = &changes[0].records;
            assert_eq!(effects.len(), 2);
            let deleted = effects[0].before.as_ref().unwrap();
            assert_eq!(deleted.record.kept, before.get("pipe").unwrap().kept);
            assert!(effects[0].after.is_none());
            let old_line = effects[1].before.as_ref().unwrap();
            assert_eq!(&old_line.record, before.get("line").unwrap());
            assert_eq!(&effects[1].after.as_ref().unwrap().record, line);
            let mut restore = editor.model().records().clone();
            restore
                .records
                .insert(deleted.position.unwrap(), deleted.record.clone());
            restore.records[old_line.position.unwrap()] = old_line.record.clone();
            assert_eq!(
                Model::from_records(restore).unwrap().stored(),
                before.stored()
            );
        }
    }
}

#[test]
fn a_known_pipe_length_locates_the_station_even_before_local_y_is_chosen() {
    let list = catalogue();
    let mut initial = cantilever::loaded(1000.);
    let pipe = cantilever::get(&mut initial, "pipe");
    for axis in ["local_y_x", "local_y_y", "local_y_z"] {
        pipe.fields.remove(axis).unwrap();
    }
    let before = Model::from_records(initial).unwrap();
    for author in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        let mut load = create(
            "create_primitive_load",
            "first",
            0,
            json!({
            "element":"pipe","distance":q(2000.,"mm"),"axes":"model","force_x":q(-10.,"N")}),
        );
        load["arguments"]["case"] = json!("case");
        apply(&mut editor, author, &load);
        assert_eq!(editor.model().get("pipe"), before.get("pipe"));
        assert_eq!(
            editor
                .model()
                .get("first")
                .unwrap()
                .quantity("distance")
                .unwrap()
                .value,
            2000.
        );
        load["arguments"]["target"] = json!("past");
        load["arguments"]["values"]["distance"] = q(2001., "mm");
        assert!(refused(&mut editor, author, &load.to_string()).contains("beyond the end"));
    }
}

#[test]
fn a_created_constant_effort_support_carries_its_load_after_the_case_is_answered() {
    let list = catalogue();
    let mut input = cantilever();
    let hanger = create(
        "create_support",
        "hanger",
        8,
        json!({"node":"tip","family":"constant_effort_support",
        "hanger_type":"constant_effort_support","constant_load":q(0.2,"kN"),"restraints":["UZ"],
        "travel":q(50.,"mm"),"source_reference":"Invented hanger"}),
    );
    input.as_array_mut().unwrap().push(hanger);
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, start(), ()).unwrap();
        apply(&mut editor, actor, &input);
        let created = editor.model();
        let mut data = created.records().clone();
        data.records.push(cantilever::behaviour(
            "answer",
            "case",
            "hanger",
            "as_designed",
        ));
        let chosen = created.changed(data).unwrap();
        let saved = Model::open(chosen.stored()).unwrap();
        let force = saved.get("hanger").unwrap().constant_effort_load().unwrap();
        assert_eq!((force.value, force.unit.as_str()), (0.2, "kN"));
        for mode in MODES {
            assert!(solve_straight_model(created, mode)
                .unwrap_err()
                .contains("behaviour is missing"));
            let result = serde_json::to_value(solve_straight_model(&saved, mode).unwrap()).unwrap();
            assert_eq!(result["status"]["mechanics"], "MECHANICS_SOLVED");
            let rows = result["results"].as_array().unwrap();
            for id in [
                "result:support-action:4:case:6:anchor:Fz",
                "result:support-action:4:case:6:hanger:Fz",
            ] {
                let values: Vec<_> = rows.iter().filter(|row| row["id"] == id).collect();
                assert_eq!(values.len(), 1);
                assert_eq!(values[0]["unit"], "N");
                assert!((values[0]["value"].as_f64().unwrap() - 200.).abs() < 1e-9);
            }
        }
    }
}

#[test]
fn an_inclined_pipe_accepts_the_exact_end_but_not_the_next_larger_station() {
    let list = catalogue();
    let mut failures = Vec::new();
    for actor in AUTHORS {
        for unit in ["m", "mm", "in", "ft"] {
            for (a, b, c) in [
                (3., 4., 5_f64),
                (5., 12., 13.),
                (7., 24., 25.),
                (8., 15., 17.),
                (9., 40., 41.),
                (12., 35., 37.),
                (20., 21., 29.),
            ] {
                let mut model = cantilever::loaded(1000.);
                for (name, x, y) in [("root", 2., -5.), ("tip", 2. + a, -5. + b)] {
                    let node = cantilever::get(&mut model, name);
                    cantilever::q(node, "x", x, unit);
                    cantilever::q(node, "y", y, unit);
                    cantilever::q(node, "z", 0., unit);
                }
                for origin in [false, true] {
                    if origin {
                        for (name, x, y) in [("root", 0., 0.), ("tip", a, b)] {
                            let node = cantilever::get(&mut model, name);
                            cantilever::q(node, "x", x, unit);
                            cantilever::q(node, "y", y, unit);
                        }
                    }
                    let base = Model::from_records(model.clone()).unwrap();
                    let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
                    let mut action = create(
                        "create_primitive_load",
                        "here",
                        0,
                        json!({
                        "element":"pipe","distance":q(c,unit),"axes":"local","force_z":q(2.,"N")}),
                    );
                    action["arguments"]["case"] = json!("case");
                    let beyond =
                        bad_record(&json!([action]), 0, "distance", Some(q(c.next_up(), unit)));
                    if editor.check(actor, "beyond", &beyond.to_string()).is_ok() {
                        failures.push((a, b, c, unit, origin, "beyond admitted"));
                    } else {
                        refused(&mut editor, actor, &beyond.to_string());
                    }
                    if editor.check(actor, "here", &action.to_string()).is_err() {
                        failures.push((a, b, c, unit, origin, "endpoint refused"));
                    } else {
                        apply(&mut editor, actor, &action);
                        let station = editor
                            .model()
                            .get("here")
                            .unwrap()
                            .quantity("distance")
                            .unwrap();
                        assert_eq!((station.value, station.unit.as_str()), (c, unit));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn editing_a_shared_section_changes_the_solve_until_the_pipe_is_detached() {
    let list = catalogue();
    let initial = Model::from_records(cantilever::loaded(1000.)).unwrap();
    let update = |section: &str, wall: f64| {
        json!({"operation":"set_field","id":"revise","arguments":{
        "target":section,"record":"section","values":{"wall_thickness":q(wall,"m")}}})
    };
    let at_tip = |editor: &Editor<()>, mode: PreviewSolverMode| {
        let reopened = Model::open(editor.model().stored()).unwrap();
        let out = serde_json::to_value(solve_straight_model(&reopened, mode).unwrap()).unwrap();
        assert_eq!(out["status"]["mechanics"], "MECHANICS_SOLVED");
        let rows = out["results"].as_array().unwrap();
        let get = |name: &str, unit: &str| {
            let row = rows.iter().find(|row| row["id"] == name).unwrap();
            assert_eq!(row["unit"], unit);
            row["value"].as_f64().unwrap()
        };
        assert!((get("result:support-action:4:case:6:anchor:Mz", "N*m") + 2000.).abs() < 1e-8);
        get("result:disp:tip:uy", "mm")
    };
    let bending = |wall: f64| {
        let inertia = std::f64::consts::PI * (0.2_f64.powi(4) - (0.2 - 2. * wall).powi(4)) / 64.;
        1000. * 2.0_f64.powi(3) / (3. * 200e9 * inertia) * 1000.
    };
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, initial.clone(), ()).unwrap();
        for mode in MODES {
            assert!((at_tip(&editor, mode) - bending(0.01)).abs() < 1e-12);
        }
        apply(&mut editor, actor, &update("section", 0.02));
        for mode in MODES {
            assert!((at_tip(&editor, mode) - bending(0.02)).abs() < 1e-12);
        }
        let local = json!({"id":"private","operation":"detach_section","arguments":{
            "target":"pipe","section":"section","copy":"private","position":2}});
        apply(&mut editor, actor, &local);
        apply(&mut editor, actor, &update("section", 0.015));
        for mode in MODES {
            assert!((at_tip(&editor, mode) - bending(0.02)).abs() < 1e-12);
        }
        apply(&mut editor, actor, &update("private", 0.005));
        for mode in MODES {
            assert!((at_tip(&editor, mode) - bending(0.005)).abs() < 1e-12);
        }
        let bind = json!({"id":"reassign","operation":"assign_section","arguments":{
            "target":"pipe","section":"section"}});
        apply(&mut editor, actor, &bind);
        for mode in MODES {
            assert!((at_tip(&editor, mode) - bending(0.015)).abs() < 1e-12);
        }
    }
}

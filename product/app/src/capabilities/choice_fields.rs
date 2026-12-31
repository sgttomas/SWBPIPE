//! The installed catalogue must describe edits the same session actually admits.
use super::*;
use crate::{Bindings, Session, SolveJobRegistry};
use serde_json::json;
use swbpipe_model_records::model::Model;

fn open(list: &Capabilities) -> Session<'_, ()> {
    let fixture = include_str!("../../tests/fixtures/entry-choices.json");
    let mut draft = Model::open(fixture).unwrap().records().clone();
    draft.project.fields.remove("pressure_treatment");
    draft.project.fields.remove("shear_model");
    Session::open(
        list,
        Model::from_records(draft).unwrap(),
        (),
        Default::default(),
        SolveJobRegistry::native().unwrap(),
        Bindings::new(),
    )
    .unwrap()
}

fn read(session: &Session<'_, ()>) -> Value {
    let before = session.current();
    let input = r#"{"id":"list","request":"R","arguments":{}}"#;
    let window = session.window("read_capabilities", input).unwrap();
    let actor = session.begin("session", "R").unwrap();
    let tools = actor.call("read_capabilities", input).unwrap();
    actor.end("read").unwrap();
    for (name, item) in tools.as_object().unwrap() {
        assert_eq!(item, &window[name], "{name}");
    }
    assert!(window.get("stop_request").is_some());
    assert!(tools.get("stop_request").is_none());
    assert_eq!(session.current().0, before.0);
    assert_eq!(session.current().1.stored(), before.1.stored());
    assert!(session.unsaved().is_empty());
    tools
}

#[test]
fn only_the_two_choice_effects_extend_the_installed_descriptions() {
    let list = Capabilities::installed().unwrap();
    let tools = read(&open(&list));
    let mut pairs = 0;
    for op in list.operations.operations() {
        let mut entry = tools[&op.name].clone();
        match &op.effect {
            Action::Setting {} | Action::DisplayUnit {} => {
                assert!(
                    entry
                        .as_object_mut()
                        .unwrap()
                        .remove("choice_fields")
                        .unwrap()
                        .is_object()
                );
            }
            Action::Modify { records, .. } => {
                pairs += records.values().map(Vec::len).sum::<usize>()
            }
            _ => {}
        }
        assert_eq!(
            entry,
            json!({
                "name":op.name, "description":op.description, "layers":["window","assistant"],
                "operation":op.effect, "example":op.example
            })
        );
    }
    println!(
        "{pairs} record-field pairs, {} bytes in the assistant read",
        tools.to_string().len()
    );
}

#[test]
fn discovery_follows_the_effect_when_a_declaration_is_renamed_or_removed() {
    let mut list = Capabilities::installed().unwrap();
    let original = read(&open(&list));
    let mut files: Files = serde_json::from_slice(OPERATIONS).unwrap();
    let mut visited = BTreeSet::new();
    for (path, text) in files.clone() {
        let mut op: Definition = serde_json::from_str(&text).unwrap();
        visited.insert(match op.effect {
            Action::Setting {} => "setting",
            Action::DisplayUnit {} => "display_unit",
            _ => continue,
        });
        let old = std::mem::replace(&mut op.name, "renamed_choice".into());
        files.insert(path.clone(), serde_json::to_string(&op).unwrap());
        list.operations = Catalogue::from_resources(files.clone()).unwrap();
        let renamed = read(&open(&list));
        assert!(renamed.get(&old).is_none());
        assert_eq!(
            renamed[&op.name]["choice_fields"],
            original[&old]["choice_fields"]
        );
        files.remove(&path);
        list.operations = Catalogue::from_resources(files.clone()).unwrap();
        let absent = read(&open(&list));
        assert!(absent.get(&old).is_none() && absent.get(&op.name).is_none());
    }
    assert_eq!(visited, BTreeSet::from(["setting", "display_unit"]));
}

#[test]
fn every_advertised_choice_applies_to_its_owner_for_both_callers() {
    let list = Capabilities::installed().unwrap();
    let settings = &list.operations.operation("set_model_setting").unwrap().name;
    let units = &list.operations.operation("set_project_unit").unwrap().name;
    for assistant in [false, true] {
        let session = open(&list);
        let tools = read(&session);
        let actor = assistant.then(|| session.begin("edits", "R").unwrap());
        let edit = |name: &str, target: &str, values: Value| {
            let input = json!({"id":"edit","request":"R","expected":{"model":session.current().0},
                "arguments":{"target":target,"values":values}})
            .to_string();
            match &actor {
                Some(who) => who.call(name, &input),
                None => session.window(name, &input),
            }
        };
        let enter = |name: &str, target: &str, key: &str, value: &Value| {
            let revision = session.current().0;
            edit(name, target, json!({key:value})).unwrap_or_else(|e| panic!("{key} {value}: {e}"));
            let (next, model) = session.current();
            assert_eq!(next, revision + 1);
            let row = model.get(target).unwrap();
            assert_eq!(json!(row.entered(key).unwrap()), *value);
            assert_eq!(
                row.fields[key].entered.as_ref().unwrap().source.pending,
                assistant
            );
        };

        let before = session.current();
        let refusal = edit(settings, "hot", json!({"pressure_elongation":true})).unwrap_err();
        assert!(
            refusal.contains("requires a pressure treatment"),
            "{refusal}"
        );
        assert_eq!(session.current().0, before.0);
        assert_eq!(session.current().1.stored(), before.1.stored());

        let fields = &tools[settings]["choice_fields"];
        assert_eq!(fields.as_object().unwrap().len(), 2);
        assert_eq!(
            fields["case"],
            json!({"pressure_elongation":{"type":"boolean"}})
        );
        let project = &fields["project"];
        assert_eq!(project.as_object().unwrap().len(), 7);
        for (key, expected) in [
            ("up", json!(["+X", "-X", "+Y", "-Y", "+Z", "-Z"])),
            ("pressure_treatment", json!(["exact_pressure_v3"])),
            (
                "shear_model",
                json!(["euler_bernoulli", "timoshenko_annulus_energy_v1"]),
            ),
        ] {
            assert_eq!(project[key]["enum"], expected);
            let options = project[key]["enum"].as_array().unwrap();
            for value in options {
                enter(settings, "study", key, value);
            }
        }
        for key in ["gravity", "near_node_distance", "short_element_length"] {
            let symbols = project[key]["properties"]["unit"]["enum"]
                .as_array()
                .unwrap();
            let expected = if key == "gravity" {
                json!(["m/s^2"])
            } else {
                json!(["ft", "in", "m", "mm"])
            };
            assert_eq!(json!(symbols), expected);
            for unit in symbols {
                enter(settings, "study", key, &json!({"value":1.0,"unit":unit}));
            }
        }
        assert_eq!(
            project["moment_reference"]["x-record-kinds"],
            json!(["node"])
        );
        enter(settings, "study", "moment_reference", &json!("a"));
        for flag in [true, false] {
            enter(settings, "hot", "pressure_elongation", &json!(flag));
        }

        let display = &tools[units]["choice_fields"];
        let pressure = ["GPa", "MPa", "Pa", "bar", "kPa", "ksi", "psi"];
        assert_eq!(
            display,
            &json!({"project":{
                "display_length":{"enum":["ft","in","m","mm"]},
                "display_force":{"enum":["N","kN","lbf"]},
                "display_moment":{"enum":["N*m","kN*m","lbf*ft","lbf*in"]},
                "display_pressure":{"enum":pressure}, "display_stress":{"enum":pressure},
                "display_temperature":{"enum":["K","degC","degF","degR"]},
                "display_angle":{"enum":["deg","rad"]}
            }})
        );
        for (key, field) in display["project"].as_object().unwrap() {
            for symbol in field["enum"].as_array().unwrap() {
                enter(units, "study", key, symbol);
            }
        }

        let before = session.current();
        for (name, target, values) in [
            (units, "study", json!({"display_temperature":"C"})),
            (units, "study", json!({"display_length":"kN"})),
            (units, "study", json!({"display_unknown":"mm"})),
            (units, "hot", json!({"display_force":"kN"})),
            (
                settings,
                "study",
                json!({"gravity":{"value":0,"unit":"m/s^2"}}),
            ),
            (
                settings,
                "study",
                json!({"near_node_distance":{"value":-1,"unit":"mm"}}),
            ),
            (
                settings,
                "study",
                json!({"short_element_length":{"value":f64::from_bits(1),"unit":"mm"}}),
            ),
            (settings, "study", json!({"moment_reference":"a"})),
            (settings, "study", json!({"unknown":true})),
            (settings, "study", json!({"pressure_elongation":true})),
            (settings, "hot", json!({"up":"+X"})),
            (settings, "study", json!({"up":"north"})),
            (settings, "study", json!({"up":"+X","moment_reference":"b"})),
        ] {
            assert!(edit(name, target, values).is_err());
            assert_eq!(session.current().0, before.0);
            assert_eq!(session.current().1.stored(), before.1.stored());
        }
    }
}

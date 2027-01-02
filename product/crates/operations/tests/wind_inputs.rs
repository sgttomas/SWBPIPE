//! Wind levels are independent model records referenced by identity.
#[path = "support/native.rs"]
pub mod native;
use native::*;
use open_pipe_stress_operation_applier::editor::{History, Travel};

fn profile(id: &str) -> Value {
    let mut step = create(
        "create_wind_input",
        id,
        json!({
            "datum_elevation":q(-7., "ft"),"reference_density":q(1.17,"kg/m^3"),
            "drag_coefficient":q(1.22,"1")
        }),
    );
    step["arguments"]["record"] = json!("wind_profile");
    step
}

fn level(id: &str, elevation: Value, pressure: Value) -> Value {
    let mut step = create(
        "create_wind_input",
        id,
        json!({
            "profile":"run  2","elevation":elevation,"pressure":pressure
        }),
    );
    step["arguments"]["record"] = json!("wind_level");
    step
}

#[test]
fn two_levels_use_the_selected_profile_and_keep_units_and_attribution() {
    trial(|t| {
        let mut history = History::new(t.editor.clone());
        let before = history.model().stored().to_owned();
        let mut velocity = create(
            "create_wind_input",
            "sheltered",
            json!({
                "profile":"run 2","elevation":q(6.,"in"),"speed":q(12.75,"m/s")
            }),
        );
        velocity["arguments"]["record"] = json!("wind_level");
        let steps = [
            profile("run 2"),
            profile("run  2"),
            level("low", q(-2.5, "m"), q(135., "Pa")),
            level("high", q(40., "ft"), q(0.72, "kPa")),
            velocity,
        ];
        let wire = json!(steps).to_string();
        let preview = history.check(t.actor, "wind", &wire).unwrap();
        assert_eq!(history.model().stored(), before);
        let receipt = history.apply(t.actor, "wind", &wire).unwrap();
        assert_eq!(receipt, preview);
        assert_eq!(receipt.len(), steps.len());
        let source = match t.actor {
            Author::Person => {
                json!({"author":"person","pending":false,"origin":{"kind":"entered"}})
            }
            Author::Assistant => {
                json!({"author":"assistant","pending":true,"origin":{"kind":"entered_by_assistant"}})
            }
        };
        let mut expected: Value = serde_json::from_str(&before).unwrap();
        for (change, step) in receipt.iter().zip(&steps) {
            assert_eq!(change.author, t.actor);
            assert_eq!(change.request, "wind");
            assert_eq!(change.operation, step["operation"]);
            let args = &step["arguments"];
            assert_eq!(change.target, args["target"]);
            let mut fields = json!({});
            for (name, value) in args["values"].as_object().unwrap() {
                let entry = json!({"value":value,"source":source});
                assert_eq!(json!(change.entries[name]), entry);
                fields[name] = json!({"entered":entry});
            }
            expected["records"].as_array_mut().unwrap().insert(
                0,
                json!({
                    "kind":args["record"],"id":args["target"],"source":source,"fields":fields
                }),
            );
        }
        let after = Model::open(&expected.to_string()).unwrap();
        assert_eq!(history.model().stored(), after.stored());
        history.travel(t.actor, "back", Travel::Undo).unwrap();
        assert_eq!(history.model().stored(), before);
        history.travel(t.actor, "again", Travel::Redo).unwrap();
        assert_eq!(history.model().stored(), after.stored());
    });
}

#[test]
fn invalid_dimensions_and_references_never_apply_part_of_a_batch() {
    trial(|t| {
        let valid = profile("run  2");
        let low = level("low", q(15., "ft"), q(240., "Pa"));
        for (field, value) in [
            ("pressure", q(3., "m/s")),
            ("elevation", q(3., "Pa")),
            ("speed", q(4., "N")),
            ("profile", json!("pipe")),
            ("profile", json!("missing")),
            ("datum_elevation", q(3., "m")),
        ] {
            let mut bad = low.clone();
            bad["arguments"]["values"][field] = value;
            t.reject(json!([valid, bad]));
        }
        for (field, unit) in [
            ("datum_elevation", "s"),
            ("reference_density", "N/m"),
            ("drag_coefficient", "kg"),
        ] {
            let mut bad = valid.clone();
            bad["arguments"]["values"][field] = q(2., unit);
            t.reject(bad);
        }
        t.apply(json!([valid, low]));
        t.reject(profile("run  2"));
        t.quantity("low", "pressure", 240., "Pa");
    });
}

fn remove(kind: &str, id: &str) -> Value {
    json!({"id":"remove","operation":"delete_wind_input","arguments":{"target":id,"record":kind}})
}

fn modify(kind: &str, id: &str, values: Value) -> Value {
    let mut step = enter("edit_wind_input", id, values);
    step["arguments"]["record"] = json!(kind);
    step
}

#[test]
fn edit_and_delete_preserve_references_and_reverse_without_losing_values() {
    trial(|t| {
        t.apply(json!([
            profile("run  2"),
            level("low", q(15., "ft"), q(240., "Pa"))
        ]));
        let edit = modify("wind_level", "low", json!({"pressure":q(-0.5,"psi")}));
        t.reject(json!([edit, remove("wind_profile", "run  2")]));
        t.reject(modify("wind_level", "low", json!({"profile":"case"})));
        t.reject(modify("wind_level", "low", json!({"pressure":q(2.,"m")})));
        t.reject(remove("wind_profile", "low"));
        let mut history = History::new(t.editor.clone());
        let mut speed = modify("wind_level", "low", json!({"speed":q(11.5,"m/s")}));
        speed["arguments"]["remove"] = json!(["pressure"]);
        for step in [
            edit,
            speed,
            modify("wind_level", "low", json!({"profile":"spare-wind"})),
            remove("wind_profile", "run  2"),
            remove("wind_level", "low"),
        ] {
            let before = history.model().stored().to_owned();
            let wire = step.to_string();
            let checked = history.check(t.actor, "edit", &wire).unwrap();
            assert_eq!(history.model().stored(), before);
            let changes = history.apply(t.actor, "edit", &wire).unwrap();
            assert_eq!(changes, checked);
            let [change] = changes.as_slice() else {
                panic!("Expected one wind change")
            };
            assert_eq!(change.author, t.actor);
            assert_eq!(change.request, "edit");
            let args = &step["arguments"];
            let id = args["target"].as_str().unwrap();
            assert_eq!(change.target, id);
            if let Some(values) = args["values"].as_object() {
                let row = history.model().get(id).unwrap();
                for (key, value) in values {
                    assert_eq!(json!(row.entered(key)), *value);
                    assert_eq!(change.entries[key].source.author, t.actor);
                }
                if values.contains_key("speed") {
                    assert!(row.entered("pressure").is_none())
                }
            } else {
                assert!(history.model().get(id).is_none())
            }
            let after = Model::open(history.model().stored()).unwrap();
            history.travel(t.actor, "back", Travel::Undo).unwrap();
            assert_eq!(history.model().stored(), before);
            history.travel(t.actor, "again", Travel::Redo).unwrap();
            assert_eq!(history.model().stored(), after.stored());
        }
    });
}

#[test]
fn existing_wind_load_keeps_its_profile_until_the_reference_is_replaced() {
    trial(|t| {
        let mut wind = create(
            "create_primitive_load",
            "gust",
            json!({
                "elements":["pipe"],"profile":"spare-wind","shape_factor":q(1.2,"1"),
                "axes":"model","direction_x":q(0.,"1"),"direction_y":q(-1.,"1"),"direction_z":q(0.,"1")
            }),
        );
        wind["arguments"]["record"] = json!("wind_load");
        wind["arguments"]["case"] = json!("case");
        t.apply(wind);
        let action = t.row("gust").clone();
        t.apply(modify(
            "wind_profile",
            "spare-wind",
            json!({"reference_density":q(0.04,"lb/in^3")}),
        ));
        assert_eq!(t.row("gust"), &action);
        t.reject(remove("wind_profile", "spare-wind"));
        t.apply(profile("other"));
        t.apply(json!({"id":"switch","operation":"update_load","arguments":{
            "record":"wind_load","target":"gust","values":{"profile":"other"}}}));
        t.apply(remove("wind_profile", "spare-wind"));
        assert_eq!(t.row("gust").text("profile"), Some("other"));
    });
}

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

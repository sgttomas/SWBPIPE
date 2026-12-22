//! Supply the independent weight candidates before a PCF importer is available.
pub mod support;
use support::*;

fn enter(session: &Session<'_, ()>, name: &str, arguments: Value) -> Value {
    let revision = session.current().0;
    session
        .window(
            name,
            &json!({"id":"edit","request":"entry","expected":{"model":revision,"pack":1},
        "arguments":arguments})
            .to_string(),
        )
        .unwrap()
}

#[test]
fn explicit_choices_survive_the_window_boundary_and_each_undo() {
    let model = Model::open(include_str!("fixtures/entry-choices.json")).unwrap();
    let list = catalogue();
    let s = start(&list, model.clone());
    let read = |key: &str| {
        let view = enter(&s, "read_model", json!({}));
        view["document"]["records"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == key)
            .unwrap()["fields"]
            .clone()
    };
    let original = read("leg");
    assert_eq!(read("wind")["profile"]["entered"]["value"], "altitude");
    let elevation = &read("altitude")["datum_elevation"]["entered"]["value"];
    assert_eq!(elevation["value"].as_f64(), Some(5.0));
    assert_eq!(elevation["unit"], "ft");
    assert!(original.get("bare_basis").is_none());
    for up in ["+X", "-X", "+Y", "-Y", "+Z", "-Z"] {
        let reply = enter(
            &s,
            "set_model_setting",
            json!({"target":"study","values":{"up":up}}),
        );
        assert_eq!(
            reply["changes"][0]["affected_loads"],
            json!(["dead", "wind"])
        );
        let after = s.current().1;
        assert_eq!(after.records().project.text("up"), Some(up));
        assert_eq!(after.records().records, model.records().records);
    }
    for (basis, dimension) in [
        ("imported", "mass_per_length"),
        ("from_section", "force_per_length"),
    ] {
        let before = s.current().1;
        let acceleration = json!({"value":9.81,"unit":"m/s^2"});
        enter(
            &s,
            "choose_bare_weight",
            json!({"target":"leg","basis":basis,"gravity":acceleration}),
        );
        let actual = read("leg");
        assert_eq!(actual["bare_basis"]["entered"]["value"], basis);
        assert_eq!(actual["conversion_basis"]["entered"]["value"], dimension);
        assert_eq!(
            actual["conversion_gravity"]["entered"]["value"],
            acceleration
        );
        for field in ["imported_weight", "section_weight"] {
            assert_eq!(actual[field], original[field]);
        }
        enter(&s, "undo", json!({}));
        assert_eq!(s.current().1.stored(), before.stored());
        enter(&s, "redo", json!({}));
        assert_eq!(read("leg"), actual);
    }
    let before = s.current().1;
    assert!(
        before
            .records()
            .project
            .entered("near_node_distance")
            .is_none()
    );
    enter(
        &s,
        "use_offered_value",
        json!({"target":"study","field":"near_node_distance"}),
    );
    let after = s.current().1;
    let distance = after
        .records()
        .project
        .quantity("near_node_distance")
        .unwrap();
    assert_eq!((distance.value, distance.unit.as_str()), (5.0, "mm"));
    enter(&s, "undo", json!({}));
    assert_eq!(s.current().1.stored(), before.stored());
}

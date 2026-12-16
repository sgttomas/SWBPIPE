//! The earlier assistant calls are callers of the shared declarations. Neither actor needs an approval.
#[path = "support/native.rs"]
pub mod native;
use native::*;
use std::collections::BTreeSet;

#[test]
fn each_admitted_kind_is_discoverable_and_executes_in_the_native_editor() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/earlier-arguments.json")).unwrap();
    let routes = fixture["admittedOperations"].as_array().unwrap();
    assert_eq!(routes.len(), 37);
    let names = routes
        .iter()
        .map(|route| route["changeKind"].as_str().unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(names.len(), 31);
    for name in names {
        trial(|t| {
            let change = t.apply(t.example(name)).pop().unwrap();
            assert_eq!(change.operation, name);
            assert_eq!(change.author, t.actor);
            assert!(change
                .records
                .iter()
                .all(|r| r.before.is_some() || r.after.is_some()));
        });
    }
}

#[test]
fn long_input_text_survives_the_same_operation_for_both_writers() {
    trial(|t| {
        let first = "A".repeat(25000);
        let second = "B".repeat(25000);
        let a = fields("material", "material", json!({"notes":first}));
        let b = fields("section", "section", json!({"notes":second}));
        t.apply(json!([a, b]));
        assert_eq!(t.row("material").text("notes"), Some(first.as_str()));
        assert_eq!(t.row("section").text("notes"), Some(second.as_str()));
    });
}

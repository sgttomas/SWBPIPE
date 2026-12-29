//! Exercise the provider independently of any installed friction operations.
#[path = "support/native.rs"]
mod native;
use native::*;
use open_pipe_stress_operation_applier::editor::{History, Travel};

fn provider() -> Catalogue {
    let create = json!({"name":"trial_pair","description":"Enter a friction choice",
        "effect":{"action":"create","record":"support_choice","fields":["case","support","friction_override"]},
        "example":{"target":"pair","position":0,"values":{"case":"case","support":"example-friction","friction_override":false}}});
    let edit = json!({"name":"trial_override","description":"Edit a friction choice",
        "effect":{"action":"modify","records":{"support_choice":["friction_override"]}},
        "example":{"target":"pair","record":"support_choice","values":{"friction_override":true}}});
    let base = catalogue();
    Catalogue::from_resources(
        [
            create,
            edit,
            json!(base.operation("update_support").unwrap()),
        ]
        .map(|d| {
            (
                format!("{}.json", d["name"].as_str().unwrap()).into(),
                d.to_string(),
            )
        }),
    )
    .unwrap()
}

#[test]
fn override_only_choices_consult_the_current_family_on_creation_edit_clear_and_replay() {
    let list = provider();
    trial(|original| {
        let mut t = Trial {
            editor: Editor::new(&list, original.model().clone(), ()).unwrap(),
            actor: original.actor,
            operations: &list,
        };
        let create = t.example("trial_pair");
        let edit = t.example("trial_override");
        let mut clear = edit.clone();
        clear["arguments"]["values"] = json!({});
        clear["arguments"]["remove"] = json!(["friction_override"]);
        let mut guide = t.example("update_support");
        guide["arguments"]["target"] = json!("example-friction");
        let mut friction = guide.clone();
        friction["arguments"]["values"] = json!({"family":"friction","restraints":["UY"]});
        let mut empty = create.clone();
        empty["arguments"]["values"]
            .as_object_mut()
            .unwrap()
            .remove("friction_override");
        assert!(t.reject(empty).contains("behaviour"));
        for call in [&create, &edit, &clear] {
            assert!(t.reject(json!([guide, call])).contains("example-friction"));
            t.apply(call.clone());
            assert!(!t.row("pair").fields.contains_key("behaviour"));
        }
        assert_eq!(t.row("pair").text("case"), Some("case"));
        assert_eq!(t.row("pair").text("support"), Some("example-friction"));
        assert!(!t.row("pair").fields.contains_key("friction_override"));
        t.apply(guide.clone());
        t.reject(edit.clone());
        t.apply(json!([friction, edit]));
        assert_eq!(
            t.row("pair").entered("friction_override"),
            Some(&Datum::Flag(true))
        );

        let mut history = History::new(t.editor);
        for change in [guide, friction, clear] {
            history
                .apply(t.actor, "trial", &change.to_string())
                .unwrap();
        }
        let before = history.model().stored().to_owned();
        let steps = json!(history.steps().collect::<Vec<_>>());
        // Why: Removing the second step would replay the clear against a guide.
        history
            .travel(t.actor, "undo", Travel::UndoStep(2))
            .unwrap_err();
        assert_eq!(history.model().stored(), before);
        assert_eq!(json!(history.steps().collect::<Vec<_>>()), steps);
    });
}

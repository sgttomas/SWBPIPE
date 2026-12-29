//! Exercise the provider independently of any installed friction operations.
#[path = "support/isolated.rs"]
mod isolated;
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
        isolated::expansions().chain(
            [
                create,
                edit,
                json!(base.operation("update_support").unwrap()),
                json!(base.operation("set_field").unwrap()),
            ]
            .map(|d| {
                (
                    format!("{}.json", d["name"].as_str().unwrap()).into(),
                    d.to_string(),
                )
            }),
        ),
    )
    .unwrap()
}

fn check_labels(t: &mut Trial<'_>) {
    let before = t.model().stored().to_owned();
    for (key, value) in [
        ("name", json!("Outlet")),
        ("notes", json!("During fill")),
        ("tags", json!(["run"])),
    ] {
        let edits = t.apply(fields("support_choice", "pair", json!({key:value})));
        assert_eq!(json!(edits[0].entries[key].value), value);
        assert_eq!(edits[0].entries[key].source.author, t.actor);
        assert_eq!(
            edits[0].entries[key].source.pending,
            t.actor == Author::Assistant
        );
        let mut remove = fields("support_choice", "pair", json!({}));
        remove["arguments"]["remove"] = json!([key]);
        t.apply(remove);
        assert_eq!(t.model().stored(), before);
    }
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
        check_labels(&mut t);
        t.apply(guide.clone());
        check_labels(&mut t);
        t.reject(edit.clone());
        t.apply(json!([friction, edit]));
        assert_eq!(
            t.row("pair").entered("friction_override"),
            Some(&Datum::Flag(true))
        );

        check_labels(&mut t);
        let mut orphan = json!(t.model().records());
        let support = orphan["records"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["id"] == "example-friction")
            .unwrap();
        support["fields"]["family"]["entered"]["value"] = json!("guide");
        let reopened = Model::open(&orphan.to_string()).unwrap();
        let mut imported = Trial {
            editor: Editor::new(&list, reopened.clone(), ()).unwrap(),
            actor: t.actor,
            operations: &list,
        };
        imported.reject(edit.clone());
        imported.apply(clear.clone());
        assert!(!imported
            .row("pair")
            .fields
            .contains_key("friction_override"));
        imported.reject(clear.clone());
        check_labels(&mut imported);

        for undo_first in [false, true] {
            let mut history = History::new(Editor::new(&list, reopened.clone(), ()).unwrap());
            history
                .apply(t.actor, "family", &friction.to_string())
                .unwrap();
            // Why: Selective travel must not exchange a live clear and an orphan repair.
            let action = if undo_first {
                history.travel(t.actor, "undo", Travel::Undo).unwrap();
                Travel::RedoStep(1)
            } else {
                Travel::UndoStep(1)
            };
            history.apply(t.actor, "clear", &clear.to_string()).unwrap();
            let before = history.model().stored().to_owned();
            let steps = json!(history.steps().collect::<Vec<_>>());
            let reason = history.travel(t.actor, "selective", action).unwrap_err();
            assert!(
                reason.contains("pair") && reason.contains("family"),
                "{reason}"
            );
            assert_eq!(history.model().stored(), before);
            assert_eq!(json!(history.steps().collect::<Vec<_>>()), steps);
            history.travel(t.actor, "undo", Travel::Undo).unwrap();
            assert_eq!(
                history
                    .model()
                    .get("pair")
                    .unwrap()
                    .entered("friction_override"),
                Some(&Datum::Flag(true))
            );
            history.travel(t.actor, "redo", Travel::Redo).unwrap();
            assert_eq!(history.model().stored(), before);
        }
    });
}

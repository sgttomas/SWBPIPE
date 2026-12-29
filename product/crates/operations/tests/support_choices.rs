//! A case can name a spring before anyone chooses how it acts.
#[path = "support/isolated.rs"]
mod isolated;
#[path = "../../model-records/tests/support/cantilever.rs"]
mod cantilever;
#[path = "support/native.rs"]
mod native;
use native::*;
use open_pipe_stress_operation_applier::editor::{History, Travel};

fn unanswered(support: &str) -> Value {
    let mut edit = create(
        "create_support_choice",
        "choice",
        json!({"case":"case","support":support}),
    );
    edit["arguments"]["position"] = json!(2);
    edit["arguments"]["unanswered"] = json!("behaviour");
    edit
}

fn accept() -> Value {
    let mut edit = call("use_offered_value", "choice");
    edit["arguments"]["field"] = json!("behaviour");
    edit
}

fn direct(actor: Author) -> Origin {
    match actor {
        Author::Person => Origin::Entered {},
        Author::Assistant => Origin::EnteredByAssistant {},
    }
}

#[test]
fn an_offer_survives_reopening_but_leaves_the_named_case_unanswered() {
    for family in [
        "variable_spring_hanger",
        "spring_hanger",
        "constant_effort_support",
    ] {
        let data = cantilever::suspended(family);
        let initial = Model::from_records(data.clone()).unwrap();
        let missing = "case[case].support[hanger].behaviour is missing";
        assert_eq!(initial.straight_static_input().unwrap_err(), missing);
        let mut complete = data;
        complete.records.push(cantilever::behaviour(
            "choice",
            "case",
            "hanger",
            "as_designed",
        ));
        let expected = Model::from_records(complete)
            .unwrap()
            .straight_static_input()
            .unwrap();
        starting_with(initial.clone(), |t| {
            let changes = t.apply(unanswered("hanger"));
            let change = &changes[0];
            assert_eq!(change.records.len(), 1);
            assert!(change.records[0].before.is_none());
            let after = change.records[0].after.as_ref().unwrap();
            assert_eq!(after.position, Some(2));
            let row = t.row("choice");
            assert_eq!(&after.record, row);
            assert_eq!(row.source.author, t.actor);
            assert_eq!(row.source.origin, direct(t.actor));
            assert_eq!(row.source.pending, t.actor == Author::Assistant);
            assert_eq!(change.entries.len(), 2);
            for key in ["case", "support"] {
                assert_eq!(change.entries[key].source, row.source);
                assert_eq!(row.fields[key].entered.as_ref(), Some(&change.entries[key]));
            }
            assert_eq!(row.text("case"), Some("case"));
            assert_eq!(row.text("support"), Some("hanger"));
            assert_eq!(
                json!(row.fields["behaviour"]),
                json!({"offered":"as_designed"})
            );
            let mut draft = t.model().records().clone();
            assert_eq!(&draft.records.remove(2), row);
            assert_eq!(
                Model::from_records(draft).unwrap().stored(),
                initial.stored()
            );

            let reopened = Model::open(t.model().stored()).unwrap();
            assert_eq!(reopened.straight_static_input().unwrap_err(), missing);
            let proposal = format!("{}:choice.behaviour", reopened.state_id());
            t.editor = Editor::new(t.operations, reopened, ()).unwrap();
            let changes = t.apply(accept());
            let entry = &changes[0].entries["behaviour"];
            assert_eq!(entry.source.origin, Origin::Proposed { proposal });
            assert_eq!(entry.source.author, t.actor);
            assert_eq!(entry.source.pending, t.actor == Author::Assistant);
            assert_eq!(entry.value, Datum::Text("as_designed".into()));
            assert_eq!(
                t.row("choice").fields["behaviour"].entered.as_ref(),
                Some(entry)
            );
            assert_eq!(t.model().straight_static_input().unwrap(), expected);
        });
    }
}

#[test]
fn only_an_explicit_unanswered_request_creates_an_offer() {
    trial(|t| {
        let draft = unanswered("example-spring");
        for value in [
            json!("unanswered"),
            json!({"offered":"as_designed"}),
            Value::Null,
        ] {
            let mut bad = t.example("create_support_choice");
            bad["arguments"]["values"]["behaviour"] = value;
            t.reject(bad);
        }
        for key in ["target", "position", "unanswered"] {
            let mut bad = draft.clone();
            bad["arguments"].as_object_mut().unwrap().remove(key);
            t.reject(bad);
        }
        for key in ["case", "support"] {
            let mut bad = draft.clone();
            bad["arguments"]["values"]
                .as_object_mut()
                .unwrap()
                .remove(key);
            t.reject(bad);
        }
        for (path, value) in [
            ("/arguments/target", json!("case")),
            ("/arguments/target", json!(" ")),
            ("/arguments/position", json!(999)),
            ("/arguments/values/case", json!("absent")),
            ("/arguments/values/case", json!("node")),
            ("/arguments/values/support", json!("absent")),
            ("/arguments/values/support", json!("node")),
            ("/arguments/values/support", json!("support")),
            ("/arguments/values/case", json!("base-case")),
            ("/arguments/unanswered", json!("support")),
            ("/arguments/unanswered", json!(true)),
            ("/arguments/unanswered", Value::Null),
        ] {
            let mut bad = draft.clone();
            *bad.pointer_mut(path).unwrap() = value;
            t.reject(bad);
        }
        let mut both = t.example("create_support_choice");
        both["arguments"]["unanswered"] = json!("behaviour");
        t.reject(both);
        let mut unrelated = t.example("create_support");
        unrelated["arguments"]["unanswered"] = json!("behaviour");
        t.reject(unrelated);
        let mut duplicate = draft.clone();
        duplicate["arguments"]["target"] = json!("other");
        duplicate["id"] = json!("other");
        t.reject(json!([draft, duplicate]));
        t.apply(draft);
        t.reject(duplicate);
        t.reject(t.example("create_support_choice"));
        t.reject(fields(
            "support_choice",
            "choice",
            json!({"case":"base-case"}),
        ));
        t.reject(fields(
            "support_choice",
            "choice",
            json!({"support":"support"}),
        ));
        t.reject(call("delete_load_case", "case"));
        t.reject(call("delete_support", "example-spring"));
    });
}

#[test]
fn creation_and_selection_consult_the_support_as_edited_so_far() {
    trial(|t| {
        let mut spring = t.example("update_support");
        spring["arguments"]["values"] = json!({"family":"linear_spring","restraints":["UY"],
            "stiffness_axis":"UY","spring_stiffness":q(9.,"N/mm")});
        let guide = t.example("update_support");
        let draft = unanswered("support");
        t.reject(json!([guide, draft]));
        t.apply(json!([spring, draft]));
        t.quantity("support", "spring_stiffness", 9., "N/mm");
        let choices: Vec<_> = t
            .model()
            .records()
            .records
            .iter()
            .filter(|row| row.kind == "support_choice")
            .map(|row| row.id.as_str())
            .collect();
        assert_eq!(choices, ["choice", "spare-choice"]);
        t.reject(json!([guide, accept()]));
        t.apply(guide);
        t.reject(accept());
        t.apply(json!([spring, accept()]));
        assert_eq!(t.row("choice").text("behaviour"), Some("as_designed"));
    });
}

#[test]
fn only_the_declared_field_can_be_left_unanswered() {
    let list = catalogue();
    let declaration = json!(list.operation("create_support_choice").unwrap());
    let discover =
        |item: &Value| Catalogue::from_resources(isolated::expansions().chain([("choice.json".into(), item.to_string())]));
    let mut undeclared = declaration.clone();
    undeclared["effect"]
        .as_object_mut()
        .unwrap()
        .remove("unanswered");
    let old = discover(&undeclared).unwrap();
    trial(|t| {
        let mut editor = Editor::new(&old, t.model().clone(), ()).unwrap();
        let wire = unanswered("example-spring").to_string();
        assert!(editor.apply(t.actor, "try", &wire).is_err());
        assert_eq!(editor.model().stored(), t.model().stored());
    });
    let mut bad = declaration.clone();
    bad["effect"]["unanswered"] = json!("name");
    assert!(discover(&bad).is_err());
    let mut missing = declaration;
    missing["effect"].as_object_mut().unwrap().remove("fields");
    assert!(discover(&missing).is_err());
}

#[test]
fn a_different_answer_preserves_the_association_and_other_draft_inputs() {
    trial(|t| {
        t.apply(unanswered("example-spring"));
        t.apply(fields(
            "support_choice",
            "choice",
            json!({"name":"During fill"}),
        ));
        let mut data = t.model().records().clone();
        let row = cantilever::get(&mut data, "choice");
        cantilever::set(row, "friction_override", Datum::Flag(false));
        let before = Model::from_records(data).unwrap();
        t.editor = Editor::new(t.operations, before.clone(), ()).unwrap();
        for answer in ["locked", "left_out"] {
            let receipt = t.apply(fields(
                "support_choice",
                "choice",
                json!({"behaviour":answer}),
            ));
            let entry = &receipt[0].entries["behaviour"];
            assert_eq!(entry.source.author, t.actor);
            assert_eq!(entry.source.origin, direct(t.actor));
            assert_eq!(entry.source.pending, t.actor == Author::Assistant);
            assert_eq!(entry.value, Datum::Text(answer.into()));
            let mut expected = before.records().clone();
            cantilever::get(&mut expected, "choice")
                .fields
                .get_mut("behaviour")
                .unwrap()
                .entered = Some(entry.clone());
            assert_eq!(
                t.model().stored(),
                Model::from_records(expected).unwrap().stored()
            );
        }
        let mut remove = fields("support_choice", "choice", json!({}));
        remove["arguments"]["remove"] = json!(["behaviour"]);
        t.reject(remove);
    });
}

#[test]
fn creation_answer_and_deletion_replay_in_their_original_positions() {
    trial(|t| {
        let mut history = History::new(t.editor.clone());
        let mut states = vec![t.model().stored().to_owned()];
        for edit in [
            unanswered("example-spring"),
            accept(),
            call("delete_support_choice", "choice"),
        ] {
            history
                .apply(t.actor, "case input", &edit.to_string())
                .unwrap();
            states.push(history.model().stored().to_owned());
        }
        assert_eq!(states[3], states[0]);
        for i in (0..3).rev() {
            history
                .travel(Author::Person, "undo", Travel::Undo)
                .unwrap();
            assert_eq!(history.model().stored(), states[i]);
        }
        for expected in &states[1..] {
            history
                .travel(Author::Person, "redo", Travel::Redo)
                .unwrap();
            assert_eq!(history.model().stored(), expected);
        }
    });
}

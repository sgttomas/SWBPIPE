#[path = "../../model-records/tests/support/cantilever.rs"]
mod cantilever;

use cantilever::{behaviour, get, list, loaded, row, suspended, text};
use open_pipe_stress_canonical_json::model::{Author, Model, Origin};
use open_pipe_stress_operation_applier::editor::{Catalogue, Editor};
use open_pipe_stress_product_physics::{solve_straight_model, PreviewSolverMode};
use serde_json::json;
use std::path::Path;

fn results(model: &Model, mode: PreviewSolverMode) -> Vec<u8> {
    let response = serde_json::to_value(solve_straight_model(model, mode).unwrap()).unwrap();
    assert_eq!(response["status"]["mechanics"], "MECHANICS_SOLVED");
    let rows = response["results"].as_array().unwrap();
    for id in [
        "result:disp:tip:uy",
        "result:disp:tip:uz",
        "result:support-action:4:case:6:anchor:Mz",
    ] {
        let values: Vec<_> = rows.iter().filter(|row| row["id"] == id).collect();
        assert_eq!(values.len(), 1);
        assert_ne!(values[0]["value"].as_f64().unwrap(), 0.);
    }
    serde_json::to_vec(rows).unwrap()
}

#[test]
fn labels_notes_and_confirmation_survive_reopening_without_altering_answers() {
    let operations =
        Catalogue::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("declarations")).unwrap();
    let mut spring = suspended("variable_spring_hanger");
    spring
        .records
        .push(behaviour("choice", "case", "hanger", "as_designed"));
    for mut data in [loaded(1000.), loaded(-1000.), spring] {
        let mut line = row("line", "L");
        list(&mut line, "elements", &["pipe"]);
        text(get(&mut data, "pipe"), "line", "L");
        data.records.push(line);
        let action = get(&mut data, "tip-action");
        let source = &mut action
            .fields
            .get_mut("force_y")
            .unwrap()
            .entered
            .as_mut()
            .unwrap()
            .source;
        source.author = Author::Assistant;
        source.origin = Origin::EnteredByAssistant {};
        source.pending = true;
        let before = Model::from_records(data).unwrap();
        for author in [Author::Person, Author::Assistant] {
            let mut editor = Editor::new(&operations, before.clone(), ()).unwrap();
            let request = json!([
                {"operation":"rename_node","id":"A","arguments":{"target":"tip","values":{"name":"Outlet","number":"003","tags":["trial"]}}},
                {"operation":"rename_line","id":"B","arguments":{"target":"L","values":{"name":"Return"}}},
                {"operation":"rename_support","id":"C","arguments":{"target":"anchor","values":{"number":"3","name":"Restraint"}}},
                {"operation":"set_source_note","id":"D","arguments":{"target":"tip-action","field":"force_y","note":"Reversible component"}},
                {"operation":"remove_source_note","id":"E","arguments":{"target":"tip-action","field":"force_z"}},
                {"operation":"confirm_value","id":"F","arguments":{"target":"tip-action","field":"force_y"}}
            ]).to_string();
            let preview = editor.check(author, "annotate", &request).unwrap();
            assert_eq!(editor.model().stored(), before.stored());
            let receipt = editor.apply(author, "annotate", &request).unwrap();
            assert_eq!(receipt, preview);
            assert_eq!(receipt.len(), 6);
            let reopened = Model::open(editor.model().stored()).unwrap();
            assert_ne!(before.state_id(), reopened.state_id());
            assert_eq!(reopened.get("tip").unwrap().text("name"), Some("Outlet"));
            assert_eq!(reopened.get("L").unwrap().text("name"), Some("Return"));
            assert_eq!(
                reopened.get("anchor").unwrap().text("name"),
                Some("Restraint")
            );
            let row = reopened.get("tip-action").unwrap();
            assert_eq!(row.text("node"), Some("tip"));
            let source = &row.fields["force_y"].entered.as_ref().unwrap().source;
            assert_eq!(source.origin, Origin::EnteredByAssistant {});
            assert_eq!(source.author, Author::Assistant);
            assert_eq!(source.pending, author == Author::Assistant);
            assert_eq!(
                source
                    .confirmation
                    .as_ref()
                    .map(|c| (c.by, c.change.as_str())),
                (author == Author::Person).then_some((Author::Person, "F"))
            );
            assert_eq!(source.note.as_deref(), Some("Reversible component"));
            assert!(row.fields["force_z"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .note
                .is_none());
            for mode in [
                PreviewSolverMode::SparseInteractive,
                PreviewSolverMode::DenseScrutiny,
            ] {
                assert_eq!(results(&before, mode), results(&reopened, mode));
            }
        }
    }
}

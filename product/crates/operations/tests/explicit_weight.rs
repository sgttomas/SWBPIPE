//! Change the meaning of an explicit action without silently recalculating its value.
#[path = "support/editor.rs"]
mod fixture;
#[path = "support/requests.rs"]
mod requests;

use open_pipe_stress_canonical_json::model::Author;
use open_pipe_stress_operation_applier::editor::Editor;
use requests::*;
use serde_json::json;

#[test]
fn point_and_line_actions_keep_their_magnitude_when_classified_as_weight() {
    let list = catalogue();
    let create_load = &list.operation("create_primitive_load").unwrap().name;
    let update = &list.operation("update_load").unwrap().name;
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let mut line = create(
            create_load,
            "line-load",
            0,
            json!({"axes":"model","element":"pipe","z":{"unit":"N/m","value":-27.0}}),
        );
        line["arguments"]["case"] = json!("case");
        line["arguments"]["record"] = json!("distributed_load");
        apply(&mut editor, actor, &line);
        for (kind, id) in [("point_load", "load"), ("distributed_load", "line-load")] {
            let original = editor.model().clone();
            let mut edit = call(update, id);
            edit["arguments"]["record"] = json!(kind);
            edit["arguments"]["values"] = json!({"is_weight": "yes"});
            reject(&mut editor, actor, &edit);
            for value in [true, false] {
                edit["arguments"]["values"] = json!({"is_weight":value});
                apply(&mut editor, actor, &edit);
                let mut row = editor.model().get(id).unwrap().clone();
                let entry = row.fields.remove("is_weight").unwrap().entered.unwrap();
                assert_eq!(json!(entry.value), value);
                assert_eq!(entry.source.author, actor);
                assert_eq!(entry.source.pending, actor == Author::Assistant);
                assert_eq!(&row, original.get(id).unwrap());
                assert_eq!(editor.model().get("case"), original.get("case"));
            }
            edit["arguments"]["values"] = json!({});
            edit["arguments"]["remove"] = json!(["is_weight"]);
            apply(&mut editor, actor, &edit);
            assert_eq!(editor.model().stored(), original.stored());
        }
    }
}

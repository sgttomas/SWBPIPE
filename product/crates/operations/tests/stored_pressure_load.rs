//! A pressure load read from a file can be removed. Its pressure belongs in a pressure region.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod cantilever;
#[path = "support/requests.rs"]
mod requests;
use open_pipe_stress_canonical_json::model::Model;
use open_pipe_stress_operation_applier::editor::{Editor, History, Travel};
use requests::*;
use serde_json::json;

#[test]
fn a_stored_pressure_load_can_only_be_deleted_and_undo_restores_it() {
    let list = catalogue();
    for actor in AUTHORS {
        for used in [true, false] {
            let mut data = cantilever::loaded(1000.);
            let mut load = cantilever::row("pressure_load", "pressure");
            cantilever::list(&mut load, "elements", &["pipe"]);
            cantilever::q(&mut load, "pressure", 2., "bar");
            data.records.push(load);
            if used {
                let members = ["tip-action", "pressure"];
                cantilever::list(cantilever::get(&mut data, "case"), "loads", &members);
            }
            let original = Model::from_records(data).unwrap();
            assert!(original.straight_static_input().is_err());
            let mut history = History::new(Editor::new(&list, original.clone(), ()).unwrap());
            let mut change = call("update_load", "pressure");
            change["arguments"]["record"] = json!("pressure_load");
            change["arguments"]["values"] = json!({"pressure":{"value":3,"unit":"bar"}});
            assert!(history.apply(actor, "edit", &change.to_string()).is_err());
            let mut remove = call("delete_primitive_load", "pressure");
            remove["arguments"]["record"] = json!("pressure_load");
            remove["arguments"]["case"] = json!("case");
            if !used {
                assert!(history.apply(actor, "wrong", &remove.to_string()).is_err());
                remove["arguments"].as_object_mut().unwrap().remove("case");
            }
            history.apply(actor, "delete", &remove.to_string()).unwrap();
            assert!(history.model().get("pressure").is_none());
            assert_eq!(
                history.model().get("case").unwrap().list("loads").unwrap(),
                ["tip-action"]
            );
            let deleted = history.model().stored().to_owned();
            history.model().straight_static_input().unwrap();
            history.travel(actor, "undo", Travel::Undo).unwrap();
            assert_eq!(history.model().stored(), original.stored());
            history.travel(actor, "redo", Travel::Redo).unwrap();
            assert_eq!(history.model().stored(), deleted);
        }
    }
}

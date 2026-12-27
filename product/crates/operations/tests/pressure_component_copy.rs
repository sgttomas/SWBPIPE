//! Independent copies of one valve carry separate pressure regions and actions on the same case.
#[path = "support/beside.rs"]
mod beside;
use beside::*;
use open_pipe_stress_canonical_json::model::{Author, Model};
use open_pipe_stress_operation_applier::editor::{Editor, History, Travel};
use serde_json::json;

fn pressurised_valve() -> Model {
    let mut d = inline("valve");
    let mut region = row("pressure_region", "zone");
    list(&mut region, "members", &["part"]);
    list(&mut region, "terminals", &["inlet", "outlet"]);
    q(&mut region, "pressure", 2., "bar");
    text(&mut region, "pressure_basis", "gauge");
    for (id, node) in [("inlet", "F"), ("outlet", "G")] {
        let mut end = row("end", id);
        text(&mut end, "node", node);
        text(&mut end, "element", "part");
        text(&mut end, "kind", "closed");
        d.records.push(end);
    }
    d.records.push(region);
    list(get(&mut d, "case"), "pressure_regions", &["zone"]);
    text(get(&mut d, "pull"), "node", "G");
    Model::from_records(d).unwrap()
}

fn valve_copy(id: &str, height: f64) -> String {
    let mut step = turn(&["part"], shift([0., height, 0.]));
    step["id"] = json!(id);
    step["arguments"]["run"]["mode"] = json!("copy");
    step["arguments"]["run"]["identities"] =
        json!({"part":id,"F":format!("{id}-F"),"G":format!("{id}-G")});
    step.to_string()
}

#[test]
fn a_pressure_carrying_valve_copy_can_be_undone_or_restored_across_another_copy() {
    let before = pressurised_valve();
    let first = valve_copy("one", 2.);
    let second = valve_copy("two", 4.);
    let editor = || Editor::new(&OPERATIONS, before.clone(), ()).unwrap();
    for (writer, later) in [
        (Author::Assistant, Author::Person),
        (Author::Person, Author::Assistant),
    ] {
        let mut both = editor();
        both.apply(writer, "first", &first).unwrap();
        both.apply(later, "second", &second).unwrap();
        let case = both.model().get("case").unwrap();
        assert_eq!(
            case.list("pressure_regions").unwrap(),
            ["zone", "one:zone", "two:zone"]
        );
        assert_eq!(
            case.list("loads").unwrap(),
            ["pull", "one:pull", "two:pull"]
        );
        let mut alone = editor();
        alone.apply(later, "second", &second).unwrap();
        assert_eq!(
            alone
                .model()
                .get("case")
                .unwrap()
                .list("pressure_regions")
                .unwrap(),
            ["zone", "two:zone"]
        );
        assert_eq!(
            alone
                .model()
                .get("two:zone")
                .unwrap()
                .list("members")
                .unwrap(),
            ["two"]
        );
        assert_eq!(
            alone.model().get("two:outlet").unwrap().text("node"),
            Some("two-G")
        );
        for undo_first in [false, true] {
            let mut history = History::new(editor());
            history.apply(writer, "first", &first).unwrap();
            if undo_first {
                history.travel(later, "back", Travel::Undo).unwrap();
                assert_eq!(history.model().stored(), before.stored());
            }
            history.apply(later, "second", &second).unwrap();
            if !undo_first {
                history
                    .travel(later, "remove first", Travel::UndoStep(1))
                    .unwrap();
            }
            assert_eq!(history.model().stored(), alone.model().stored());
            history
                .travel(writer, "restore first", Travel::RedoStep(1))
                .unwrap();
            assert_eq!(history.model().stored(), both.model().stored());
        }
    }
}

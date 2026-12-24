//! Delete a load from every case that uses it. A stored pressure belongs in a pressure region.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod cantilever;
#[path = "support/requests.rs"]
mod requests;
use open_pipe_stress_canonical_json::model::{definition::MODEL, Datum, Draft, Field, Model};
use open_pipe_stress_operation_applier::editor::{Editor, History, Travel};
use open_pipe_stress_product_physics::{solve_straight_model, PreviewSolverMode};
use requests::*;
use serde_json::{json, Value};

fn remove(kind: &str, id: &str, cases: Value) -> Value {
    json!({"id":id,"operation":"delete_primitive_load",
        "arguments":{"target":id,"record":kind,"cases":cases}})
}

fn shared(kind: &str) -> Draft {
    let mut data = cantilever::loaded(1000.);
    let mut load = cantilever::row(kind, "shared");
    cantilever::set(&mut load, "occasional", Datum::Flag(true));
    data.records.insert(0, load);
    let first = cantilever::get(&mut data, "case");
    cantilever::list(first, "loads", &["shared", "tip-action"]);
    let offer = Field {
        entered: None,
        offered: Some(Datum::List(vec!["shared".into()])),
    };
    first.fields.insert("resisted_loads".into(), offer);
    let mut second = cantilever::row("case", "second");
    cantilever::list(&mut second, "loads", &["tip-action", "shared"]);
    cantilever::list(&mut second, "resisted_loads", &["shared", "tip-action"]);
    let mut sum = cantilever::row("combination", "sum");
    cantilever::text(&mut sum, "method", "algebraic");
    data.records.extend([second, sum]);
    for case in ["case", "second"] {
        let mut term = cantilever::row("term", &format!("{case}-term"));
        cantilever::text(&mut term, "combination", "sum");
        cantilever::text(&mut term, "operand", case);
        cantilever::q(&mut term, "factor", 1., "1");
        data.records.push(term);
    }
    data
}

#[test]
fn a_shared_load_leaves_every_case_in_one_step_that_undo_and_redo_restore() {
    let list = catalogue();
    let kinds = &MODEL.types["load_set"].of;
    assert!(["point_load", "pressure_load"]
        .map(String::from)
        .iter()
        .all(|k| kinds.contains(k)));
    for kind in kinds {
        for actor in AUTHORS {
            let original = Model::from_records(shared(kind)).unwrap();
            let mut history = History::new(Editor::new(&list, original.clone(), ()).unwrap());
            let mut single = remove(kind, "shared", json!(null));
            single["arguments"].as_object_mut().unwrap().remove("cases");
            let none = single.clone();
            single["arguments"]["case"] = json!("case");
            for (partial, missed) in [
                (single.clone(), "used by second."),
                (remove(kind, "shared", json!(["case"])), "used by second."),
                (remove(kind, "shared", json!(["second"])), "used by case."),
                (remove(kind, "shared", json!([])), "used by case, second."),
                (none, "used by case, second."),
            ] {
                let reason = history
                    .apply(actor, "partial", &partial.to_string())
                    .unwrap_err();
                assert!(reason.contains(missed), "{reason}");
            }
            single["arguments"]["cases"] = json!(["case", "second"]);
            for bad in [
                single,
                remove(kind, "shared", json!(["case", "second", "case"])),
                remove(kind, "shared", json!(["case", "second", "missing"])),
                remove(kind, "shared", json!(["case", "second", "pipe"])),
            ] {
                assert!(
                    history.apply(actor, "bad", &bad.to_string()).is_err(),
                    "{bad}"
                );
            }
            assert_eq!(history.model().stored(), original.stored());
            assert_eq!(history.steps().count(), 0);

            let step = remove(kind, "shared", json!(["second", "case"]));
            let changes = history.apply(actor, "delete", &step.to_string()).unwrap();
            assert_eq!(changes.len(), 1);
            assert_eq!(changes[0].records.len(), 3);
            assert_eq!(history.steps().count(), 1);
            let mut expected = original.records().clone();
            expected.records.retain(|row| row.id != "shared");
            let after = history.model().records().clone();
            for (case, field) in [
                ("case", "loads"),
                ("second", "loads"),
                ("second", "resisted_loads"),
            ] {
                let entry =
                    after.records.iter().find(|r| r.id == case).unwrap().fields[field].clone();
                let written = entry.entered.as_ref().unwrap();
                assert_eq!(written.value, Datum::List(vec!["tip-action".into()]));
                assert_eq!(written.source.author, actor);
                cantilever::get(&mut expected, case)
                    .fields
                    .insert(field.into(), entry);
            }
            let offer = cantilever::get(&mut expected, "case")
                .fields
                .get_mut("resisted_loads")
                .unwrap();
            offer.offered = Some(Datum::List(Vec::new()));
            assert_eq!(after, expected);
            let deleted = history.model().stored().to_owned();
            for mover in AUTHORS {
                history.travel(mover, "undo", Travel::Undo).unwrap();
                assert_eq!(history.model().stored(), original.stored());
                history.travel(mover, "redo", Travel::Redo).unwrap();
                assert_eq!(history.model().stored(), deleted);
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Snubbed {
    Entered,
    Offered,
    Both,
}

fn two_occasional_loads(list: Snubbed) -> Model {
    let mut data = cantilever::loaded(1000.);
    for id in ["P", "Q"] {
        data.records.push(cantilever::row("occasional_load", id));
    }
    let case = cantilever::get(&mut data, "case");
    cantilever::list(case, "loads", &["P", "tip-action", "Q"]);
    cantilever::list(case, "resisted_loads", &["Q", "P"]);
    let field = case.fields.get_mut("resisted_loads").unwrap();
    if !matches!(list, Snubbed::Entered) {
        field.offered = Some(Datum::List(vec!["P".into(), "Q".into()]));
    }
    if matches!(list, Snubbed::Offered) {
        field.entered = None;
    }
    Model::from_records(data).unwrap()
}

#[test]
fn either_of_two_deletions_can_be_undone_alone_and_redone() {
    let list = catalogue();
    let [person, tool] = AUTHORS;
    let gone = |id: &str| remove("occasional_load", id, json!(["case"])).to_string();
    for kind in [Snubbed::Entered, Snubbed::Offered, Snubbed::Both] {
        let model = two_occasional_loads(kind);
        let start = || History::new(Editor::new(&list, model.clone(), ()).unwrap());
        let alone = |author, request: &str, id: &str| {
            let mut history = start();
            history.apply(author, request, &gone(id)).unwrap();
            history.model().stored().to_owned()
        };
        let only_p = alone(tool, "first", "P");
        let only_q = alone(person, "second", "Q");
        let mut history = start();
        history.apply(tool, "first", &gone("P")).unwrap();
        history.apply(person, "second", &gone("Q")).unwrap();
        let both = history.model().stored().to_owned();
        for (undo, redo, left) in [
            (Travel::UndoStep(1), Travel::RedoStep(1), &only_q),
            (Travel::UndoRequest(1), Travel::Redo, &only_q),
            (Travel::UndoStep(2), Travel::RedoStep(2), &only_p),
        ] {
            for mover in AUTHORS {
                history.travel(mover, "undo", undo).unwrap();
                assert_eq!(history.model().stored(), left, "{kind:?} {undo:?}");
                history.travel(mover, "redo", redo).unwrap();
                assert_eq!(history.model().stored(), both, "{kind:?} {redo:?}");
            }
        }
        for order in [[1, 2], [2, 1]] {
            for step in order {
                history
                    .travel(person, "undo", Travel::UndoStep(step))
                    .unwrap();
            }
            assert_eq!(history.model().stored(), model.stored(), "{kind:?}");
            for step in order {
                history
                    .travel(person, "redo", Travel::RedoStep(step))
                    .unwrap();
            }
            assert_eq!(history.model().stored(), both, "{kind:?}");
        }
    }
}

#[test]
fn an_edit_that_relies_on_a_deletion_still_prevents_its_undo() {
    let list = catalogue();
    let gone = remove("occasional_load", "P", json!(["case"])).to_string();
    let accept = json!({"id":"accept","operation":"use_offered_value",
        "arguments":{"target":"case","field":"resisted_loads"}});
    let mut reuse = call("create_primitive_load", "P");
    reuse["arguments"]["position"] = json!(0);
    reuse["arguments"]["case"] = json!("case");
    reuse["arguments"]["values"] =
        json!({"node":"tip","axes":"model","force_y":{"value":3,"unit":"N"}});
    for later in [accept, reuse] {
        for author in AUTHORS {
            let model = two_occasional_loads(Snubbed::Offered);
            let mut history = History::new(Editor::new(&list, model.clone(), ()).unwrap());
            history.apply(AUTHORS[1], "first", &gone).unwrap();
            history.apply(author, "second", &later.to_string()).unwrap();
            let after = history.model().stored().to_owned();
            for action in [Travel::UndoStep(1), Travel::UndoRequest(1)] {
                let reason = history.travel(author, "undo", action).unwrap_err();
                assert!(reason.starts_with("Step 2 cannot be preserved"), "{reason}");
                assert_eq!(history.model().stored(), after);
            }
            for _ in 0..2 {
                history.travel(author, "undo", Travel::Undo).unwrap();
            }
            assert_eq!(history.model().stored(), model.stored());
        }
    }
}

#[test]
fn a_finding_that_concerns_a_load_is_named_and_kept() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut data = shared("pressure_load");
        let mut finding = cantilever::row("intended_finding", "F-1");
        cantilever::list(&mut finding, "concerning", &["pipe", "shared"]);
        data.records.push(finding);
        let model = Model::from_records(data).unwrap();
        let mut editor = Editor::new(&list, model, ()).unwrap();
        let step = remove("pressure_load", "shared", json!(["case", "second"]));
        assert_eq!(
            reject(&mut editor, actor, &step),
            "Load shared cannot be deleted while the intended finding F-1 concerns it"
        );
    }
}

#[test]
fn after_the_delete_only_a_case_that_lists_the_region_carries_its_pressure() {
    let list = catalogue();
    // Why: The closed ends pull on the wall with the pressure times the bore area.
    let pull = 200_000. * std::f64::consts::PI * 0.09_f64.powi(2);
    for listed in [true, false] {
        let mut data = cantilever::loaded(1000.);
        for (id, node) in [("inlet", "root"), ("outlet", "tip")] {
            let mut end = cantilever::row("end", id);
            cantilever::text(&mut end, "node", node);
            cantilever::text(&mut end, "element", "pipe");
            cantilever::text(&mut end, "kind", "closed");
            data.records.push(end);
        }
        let mut region = cantilever::row("pressure_region", "inside");
        cantilever::text(&mut region, "pressure_basis", "gauge");
        cantilever::list(&mut region, "members", &["pipe"]);
        cantilever::list(&mut region, "terminals", &["inlet", "outlet"]);
        let mut load = cantilever::row("pressure_load", "pressure");
        for row in [&mut region, &mut load] {
            cantilever::q(row, "pressure", 2., "bar");
        }
        data.records.extend([region, load]);
        let case = cantilever::get(&mut data, "case");
        cantilever::list(case, "loads", &["tip-action", "pressure"]);
        if listed {
            cantilever::list(case, "pressure_regions", &["inside"]);
        }
        let model = Model::from_records(data).unwrap();
        let reason = model.straight_static_input().unwrap_err();
        assert!(
            reason.ends_with("listed in every case that should carry it."),
            "{reason}"
        );
        let mut editor = Editor::new(&list, model, ()).unwrap();
        let step = remove("pressure_load", "pressure", json!(["case"]));
        apply(&mut editor, AUTHORS[0], &step);
        let result =
            solve_straight_model(editor.model(), PreviewSolverMode::SparseInteractive).unwrap();
        assert_eq!(result.status.mechanics, "MECHANICS_SOLVED");
        let end = result
            .results
            .iter()
            .find(|row| row.id == "result:element-global-end:pipe:end_j:fx")
            .unwrap();
        let expected = if listed { pull } else { 0. };
        assert!(
            (end.value - expected).abs() <= 1e-9 * pull,
            "listed={listed} {} {expected}",
            end.value
        );
    }
}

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

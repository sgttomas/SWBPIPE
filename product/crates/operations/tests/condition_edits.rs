//! The case chooses each quantity independently. Values belong to a particular assignment.
#[path = "support/editor.rs"]
mod fixture;
#[path = "support/requests.rs"]
mod requests;
use open_pipe_stress_canonical_json::model::{Author, Model};
use open_pipe_stress_operation_applier::editor::Editor;
use requests::*;
use serde_json::{json, Value};

fn q(value: f64, unit: &str) -> Value {
    json!({"value":value,"unit":unit})
}
fn enter(operation: &str, target: &str, values: Value) -> Value {
    json!({"operation":operation,"id":format!("{operation}-{target}"),"arguments":{"target":target,"values":values}})
}
fn setting() -> Value {
    enter(
        "set_model_setting",
        "project",
        json!({"pressure_treatment":"exact_pressure_v3"}),
    )
}
fn clear_treatment() -> Value {
    let mut step = call("clear_model_setting", "project");
    step["arguments"]["field"] = json!("pressure_treatment");
    step
}
fn condition(id: &str) -> Value {
    create(
        "create_condition_set",
        id,
        0,
        json!({"name":format!("{id} run")}),
    )
}
fn operating(id: &str, condition: &str, element: &str) -> Value {
    create(
        "assign_condition_set",
        id,
        1,
        json!({"condition":condition,"element":element,
        "temperature":q(150.,"degC"),"pressure":q(2.,"bar"),
        "contents_name":"Water","contents_density":q(902.,"kg/m^3")}),
    )
}
fn select(values: Value) -> Value {
    enter("set_load_case_condition_use", "case", values)
}
fn change(kind: &str, id: &str, values: Value) -> Value {
    let name = if kind == "test_values" {
        "set_field"
    } else {
        "update_condition_set"
    };
    let mut input = enter(name, id, values);
    input["arguments"]["record"] = json!(kind);
    input
}
fn clear_use(field: &str) -> Value {
    let mut input = call("clear_load_case_condition_use", "case");
    input["arguments"]["field"] = json!(field);
    input
}
fn hydro(case: &str, active: bool) -> Value {
    enter(
        "set_load_case_test_condition",
        case,
        json!({"hydrostatic":active}),
    )
}
fn test_values() -> Value {
    create(
        "assign_test_values",
        "trial",
        0,
        json!({"case":"case","element":"pipe","temperature":q(25.,"degC"),
        "pressure":q(0.6,"MPa"),"reuse_contents":"hot-a"}),
    )
}
fn alternate(actor: Author) -> Author {
    if actor == Author::Assistant {
        Author::Person
    } else {
        Author::Assistant
    }
}

#[test]
fn a_case_can_draw_three_inputs_from_different_conditions_without_changing_a_direct_action() {
    let list = catalogue();
    let initial = fixture::document();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, initial.clone(), ()).unwrap();
        let mut hot_b = operating("hot-b", "hot", "bound-pipe");
        hot_b["arguments"]["values"]["temperature"] = q(79., "degC");
        let mut cold = operating("cold-a", "cold", "pipe");
        cold["arguments"]["values"]["temperature"] = q(5., "degC");
        cold["arguments"]["values"]["pressure"] = q(0.15, "MPa");
        let make = json!([
            condition("hot"),
            condition("cold"),
            condition("flush"),
            operating("hot-a", "hot", "pipe"),
            hot_b,
            cold,
            operating("flush-a", "flush", "pipe")
        ]);
        apply(&mut editor, actor, &make);
        let before = editor.model().get("case").unwrap().clone();
        let temperature = select(json!({"temperature_condition":"hot"}));
        let entry = apply(&mut editor, actor, &temperature);
        let case = editor.model().get("case").unwrap().clone();
        assert_eq!(case.text("temperature_condition"), Some("hot"));
        for field in [
            "pressure_condition",
            "contents_condition",
            "use_added_weight",
            "use_wind_exposure",
        ] {
            assert!(case.entered(field).is_none());
        }
        assert_eq!(entry[0].entries.len(), 1);
        assert_eq!(
            entry[0].entries["temperature_condition"].source.author,
            actor
        );
        assert_eq!(case.fields["loads"], before.fields["loads"]);
        reject(&mut editor, alternate(actor), &temperature);
        let others = select(
            json!({"temperature_condition":"hot","pressure_condition":"cold","contents_condition":"flush",
            "use_added_weight":false,"use_wind_exposure":true}),
        );
        apply(&mut editor, alternate(actor), &others);
        let selected = editor.model().get("case").unwrap().clone();
        assert_eq!(
            selected.fields["temperature_condition"],
            case.fields["temperature_condition"]
        );
        for (link, target) in [
            ("temperature_condition", "hot"),
            ("pressure_condition", "cold"),
            ("contents_condition", "flush"),
        ] {
            assert_eq!(selected.text(link), Some(target));
        }
        for (key, answer) in [("use_added_weight", false), ("use_wind_exposure", true)] {
            let slot = selected.fields[key].entered.as_ref().unwrap();
            assert_eq!(json!(slot.value), answer);
            assert_eq!(slot.source.author, alternate(actor));
            assert_eq!(slot.source.pending, alternate(actor) == Author::Assistant);
        }
        let previous = editor.model().get("hot-a").unwrap().clone();
        let sibling = editor.model().get("hot-b").unwrap().clone();
        let update = change(
            "operating_values",
            "hot-a",
            json!({"pressure":q(-1.5,"bar"),"temperature":q(150.,"degC")}),
        );
        apply(&mut editor, alternate(actor), &update);
        let row = editor.model().get("hot-a").unwrap();
        assert_eq!(row.quantity("pressure").unwrap().value, -1.5);
        assert_eq!(
            row.fields["pressure"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .author,
            alternate(actor)
        );
        assert_eq!(row.fields["temperature"], previous.fields["temperature"]);
        assert_eq!(editor.model().get("hot-b"), Some(&sibling));
        assert_eq!(editor.model().get("case"), Some(&selected));
        assert_eq!(editor.model().get("load"), initial.get("load"));
        assert_eq!(editor.model().get("pipe"), initial.get("pipe"));
        assert_eq!(editor.model().get("bound-pipe"), initial.get("bound-pipe"));
        reject(&mut editor, actor, &update);
        let clear = clear_use("pressure_condition");
        let receipt = apply(&mut editor, actor, &clear);
        assert!(receipt[0].entries.is_empty());
        let case = editor.model().get("case").unwrap();
        assert!(case.entered("pressure_condition").is_none());
        assert_eq!(
            case.fields["contents_condition"],
            selected.fields["contents_condition"]
        );
        assert_eq!(
            case.fields["temperature_condition"],
            selected.fields["temperature_condition"]
        );
        reject(&mut editor, actor, &clear);
        let clear_all = call("clear_load_case_condition_use", "case");
        apply(&mut editor, actor, &clear_all);
        assert_eq!(editor.model().get("case"), Some(&before));
        reject(&mut editor, actor, &clear_all);
    }
}

#[test]
fn test_values_are_independent_until_the_author_selects_a_source_on_the_same_element() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let setup = json!([
            setting(),
            condition("hot"),
            operating("hot-a", "hot", "pipe"),
            operating("hot-b", "hot", "bound-pipe"),
            hydro("case", true),
            test_values()
        ]);
        apply(&mut editor, actor, &setup);
        let row = editor.model().get("trial").unwrap().clone();
        assert_eq!(row.quantity("temperature").unwrap().value, 25.);
        assert_eq!(row.quantity("pressure").unwrap().unit, "MPa");
        assert_eq!(row.text("reuse_contents"), Some("hot-a"));
        assert!(row.entered("contents_density").is_none());
        assert!(row.entered("contents_name").is_none());
        for values in [
            json!({"temperature":q(21.,"degC"),"reuse_temperature":"hot-a"}),
            json!({"reuse_pressure":"hot-a"}),
            json!({"reuse_contents":"hot-b"}),
            json!({"reuse_contents":"hot"}),
            json!({"contents_name":"Steam"}),
            json!({"contents_density":q(5.,"kg/m^3")}),
            json!({"case":"base-case"}),
            json!({"element":"bound-pipe"}),
            json!({"pressure":q(5.,"N")}),
        ] {
            reject(&mut editor, actor, &change("test_values", "trial", values));
        }
        reject(&mut editor, actor, &call("assign_condition_set", "hot-a"));
        let mut swap = change(
            "test_values",
            "trial",
            json!({"reuse_temperature":"hot-a","reuse_pressure":"hot-a",
            "contents_name":"Independent water","contents_density":q(998.,"kg/m^3")}),
        );
        swap["arguments"]["remove"] = json!(["temperature", "pressure", "reuse_contents"]);
        apply(&mut editor, alternate(actor), &swap);
        let after = editor.model().get("trial").unwrap().clone();
        assert_eq!(after.text("reuse_temperature"), Some("hot-a"));
        assert_eq!(after.text("reuse_pressure"), Some("hot-a"));
        assert_eq!(after.text("contents_name"), Some("Independent water"));
        assert_eq!(after.quantity("contents_density").unwrap().value, 998.);
        assert_eq!(after.source, row.source);
        for key in [
            "reuse_temperature",
            "reuse_pressure",
            "contents_density",
            "contents_name",
        ] {
            assert_eq!(
                after.fields[key].entered.as_ref().unwrap().source.author,
                alternate(actor)
            );
        }
        reject(&mut editor, actor, &swap);
        apply(
            &mut editor,
            actor,
            &change(
                "operating_values",
                "hot-a",
                json!({"temperature":q(200.,"degC")}),
            ),
        );
        assert_eq!(editor.model().get("trial"), Some(&after));
        let clear = call("clear_load_case_test_condition", "case");
        apply(&mut editor, actor, &clear);
        assert!(editor
            .model()
            .get("case")
            .unwrap()
            .entered("hydrostatic")
            .is_none());
        assert_eq!(editor.model().get("trial"), Some(&after));
        reject(&mut editor, actor, &clear);
        reject(&mut editor, actor, &call("delete_load_case", "case"));
        let removed = apply(&mut editor, actor, &call("assign_test_values", "trial"));
        assert_eq!(removed[0].records[0].before.as_ref().unwrap().record, after);
        assert!(editor.model().get("trial").is_none());
        apply(&mut editor, actor, &call("assign_condition_set", "hot-a"));
    }
}

#[test]
fn a_new_hydrostatic_test_needs_a_treatment_and_never_selects_supports_or_regions() {
    let list = catalogue();
    let base = fixture::document();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
        let new_case = create(
            "create_load_case",
            "test",
            0,
            json!({"hydrostatic":true,"loads":[]}),
        );
        for invalid in [
            new_case.clone(),
            hydro("case", true),
            json!([hydro("case", true), setting()]),
        ] {
            let refusal = reject(&mut editor, actor, &invalid);
            assert!(refusal.contains("hydrostatic test"), "{refusal}");
        }
        apply(&mut editor, actor, &hydro("case", false));
        assert_eq!(
            json!(editor.model().get("case").unwrap().entered("hydrostatic")),
            false
        );
        apply(
            &mut editor,
            actor,
            &json!([setting(), new_case, hydro("case", true)]),
        );
        for name in ["case", "test"] {
            let item = editor.model().get(name).unwrap();
            assert_eq!(json!(item.entered("hydrostatic")), true);
            for key in [
                "pressure_regions",
                "contents_condition",
                "pressure_condition",
                "friction_active",
                "snubbers_active",
            ] {
                assert!(item.entered(key).is_none(), "{name}.{key}");
            }
        }
        assert_eq!(editor.model().get("support"), base.get("support"));
        reject(&mut editor, actor, &hydro("case", true));
        reject(&mut editor, actor, &clear_treatment());
        let first = call("clear_load_case_test_condition", "case");
        let last = call("clear_load_case_test_condition", "test");
        let problem = reject(&mut editor, actor, &json!([first, clear_treatment()]));
        assert!(
            problem.contains("Clear hydrostatic test `test` before removing"),
            "{problem}"
        );
        apply(&mut editor, actor, &json!([first, last, clear_treatment()]));
        assert!(editor
            .model()
            .get("project")
            .unwrap()
            .entered("pressure_treatment")
            .is_none());
        assert_eq!(editor.model().get("case"), base.get("case"));
        let mut raw: Value = serde_json::from_str(base.stored()).unwrap();
        let by = raw["project"]["source"].clone();
        let case = raw["records"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|row| row["id"] == "case")
            .unwrap();
        case["fields"]["hydrostatic"] = json!({"entered":{"value":true,"source":by}});
        let mut draft = Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
        apply(&mut draft, actor, &condition("warm"));
        reject(&mut draft, actor, &hydro("base-case", true));
        apply(&mut draft, actor, &first);
        assert_eq!(draft.model().get("case"), base.get("case"));
    }
}

#[test]
fn removing_a_condition_requires_releasing_each_assignment_and_selection() {
    let list = catalogue();
    let original = fixture::document();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        let name = condition("hot");
        let bind = operating("hot-a", "hot", "pipe");
        let use_temperature = select(json!({"temperature_condition":"hot"}));
        let unset = clear_use("temperature_condition");
        let detach = call("assign_condition_set", "hot-a");
        let remove = call("delete_condition_set", "hot");
        apply(&mut editor, actor, &json!([name, bind, use_temperature]));
        let line = editor.model().get("pipe").unwrap().clone();
        reject(&mut editor, actor, &remove);
        reject(&mut editor, actor, &json!([unset, remove]));
        reject(&mut editor, actor, &json!([detach, remove]));
        let receipt = apply(&mut editor, actor, &json!([unset, detach, remove]));
        assert_eq!(
            receipt[1].records[0].before.as_ref().unwrap().position,
            Some(1)
        );
        assert_eq!(
            receipt[2].records[0].before.as_ref().unwrap().position,
            Some(0)
        );
        assert!(receipt[1].records[0].after.is_none());
        assert_eq!(editor.model().get("pipe"), Some(&line));
        assert_eq!(editor.model().stored(), original.stored());
    }
}

#[test]
fn only_declared_fields_references_and_usable_quantities_can_be_submitted() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let all = call("clear_load_case_condition_use", "case");
        for invalid in [
            create(
                "create_condition_set",
                "blank",
                0,
                json!({"tags":["unlabelled"]}),
            ),
            create("create_condition_set", "bad", 0, json!({"name":" "})),
            create(
                "create_condition_set",
                "bad",
                0,
                json!({"name":"A","kept":true}),
            ),
            clear_use("hydrostatic"),
            clear_use("loads"),
            clear_use("temperature_condition"),
            all,
            call("clear_load_case_condition_use", "pipe"),
            enter(
                "set_load_case_condition_use",
                "case",
                json!({"pressure_regions":[]}),
            ),
            select(json!({"temperature_condition":"unknown"})),
            select(json!({"pressure_condition":"material"})),
            select(json!({"contents_condition":"pipe"})),
            select(json!({"use_wind_exposure":1})),
            enter(
                "set_load_case_test_condition",
                "case",
                json!({"held_supports":"none"}),
            ),
            enter(
                "set_load_case_test_condition",
                "case",
                json!({"hydrostatic":"true"}),
            ),
            hydro("pipe", false),
        ] {
            reject(&mut editor, actor, &invalid);
        }
        apply(&mut editor, actor, &condition("hot"));
        let label = enter(
            "update_condition_set",
            "hot",
            json!({"name":"Hot operation","tags":["startup"]}),
        );
        apply(&mut editor, actor, &label);
        let row = editor.model().get("hot").unwrap();
        assert_eq!(row.text("name"), Some("Hot operation"));
        assert_eq!(row.list("tags").unwrap(), ["startup"]);
        reject(&mut editor, actor, &label);
        let mut erase = change("condition", "hot", json!({}));
        erase["arguments"]["remove"] = json!(["name"]);
        reject(&mut editor, actor, &erase);
        let first = operating("hot-a", "hot", "pipe");
        for key in ["condition", "element"] {
            let mut incomplete = first.clone();
            incomplete["arguments"]["values"]
                .as_object_mut()
                .unwrap()
                .remove(key);
            reject(&mut editor, actor, &incomplete);
        }
        for key in ["case", "element"] {
            let mut incomplete = test_values();
            let values = incomplete["arguments"]["values"].as_object_mut().unwrap();
            values.remove("reuse_contents");
            values.remove(key);
            reject(&mut editor, actor, &incomplete);
        }
        for (field, bad) in [
            ("condition", json!("case")),
            ("element", json!("support")),
            ("temperature", q(-280., "degC")),
            ("pressure", q(1e308, "MPa")),
            ("contents_density", q(-0.01, "kg/m^3")),
            ("contents_name", json!(" ")),
            ("source", json!("imported")),
            ("origin", json!("entered")),
        ] {
            let mut invalid = first.clone();
            invalid["arguments"]["values"][field] = bad;
            reject(&mut editor, actor, &invalid);
        }
        let duplicate = operating("other", "hot", "pipe");
        reject(&mut editor, actor, &json!([first, duplicate]));
        apply(&mut editor, actor, &first);
        let mut second = test_values();
        second["arguments"]["target"] = json!("test-other");
        second["id"] = json!("test-other");
        reject(&mut editor, actor, &json!([test_values(), second]));
        for change in [
            change("operating_values", "hot-a", json!({"condition":"hot"})),
            change(
                "operating_values",
                "hot-a",
                json!({"pressure":q(1e308,"GPa")}),
            ),
            change(
                "operating_values",
                "hot-a",
                json!({"contents_density":q(-0.01,"kg/m^3")}),
            ),
            change(
                "operating_values",
                "hot-a",
                json!({"temperature":q(0.,"K")}),
            ),
        ] {
            reject(&mut editor, actor, &change);
        }
        let mut remove = change("operating_values", "hot-a", json!({}));
        remove["arguments"]["remove"] = json!(["contents_name", "contents_density"]);
        apply(&mut editor, actor, &remove);
        let after = editor.model().get("hot-a").unwrap();
        assert!(after.entered("contents_name").is_none());
        assert!(after.entered("contents_density").is_none());
        assert_eq!(after.quantity("pressure").unwrap().value, 2.);
        reject(&mut editor, actor, &remove);
    }
}

#[test]
fn labels_and_unanswered_reuse_do_not_supply_missing_operating_inputs() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let empty = create(
            "assign_condition_set",
            "assigned",
            0,
            json!({"element":"pipe","condition":"incomplete"}),
        );
        let reuse = create(
            "assign_test_values",
            "test-a",
            1,
            json!({"case":"case","element":"pipe","reuse_temperature":"assigned"}),
        );
        apply(
            &mut editor,
            actor,
            &json!([condition("incomplete"), empty, reuse]),
        );
        for (kind, id) in [("operating_values", "assigned"), ("test_values", "test-a")] {
            let before = editor.model().get(id).unwrap().clone();
            let labels = change(
                kind,
                id,
                json!({"name":"Upper level","tags":["assigned"],"notes":"Review source data"}),
            );
            apply(&mut editor, alternate(actor), &labels);
            let row = editor.model().get(id).unwrap();
            assert_eq!(row.text("name"), Some("Upper level"));
            assert_eq!(row.text("notes"), Some("Review source data"));
            assert_eq!(row.list("tags").unwrap(), ["assigned"]);
            assert_eq!(
                row.fields["name"].entered.as_ref().unwrap().source.author,
                alternate(actor)
            );
            assert_eq!(row.source, before.source);
            assert!(row.entered("temperature").is_none());
            assert!(row.entered("contents_density").is_none());
            let mut clear = change(kind, id, json!({}));
            clear["arguments"]["remove"] = json!(["name", "tags", "notes"]);
            apply(&mut editor, actor, &clear);
            assert_eq!(editor.model().get(id), Some(&before));
        }
        let test = editor.model().get("test-a").unwrap().clone();
        apply(
            &mut editor,
            actor,
            &change(
                "operating_values",
                "assigned",
                json!({"temperature":q(20.,"degC")}),
            ),
        );
        assert_eq!(editor.model().get("test-a"), Some(&test));
        let mut clear = change("operating_values", "assigned", json!({}));
        clear["arguments"]["remove"] = json!(["temperature"]);
        apply(&mut editor, actor, &clear);
        assert_eq!(editor.model().get("test-a"), Some(&test));
        assert!(editor
            .model()
            .get("assigned")
            .unwrap()
            .entered("temperature")
            .is_none());
        assert_eq!(test.text("reuse_temperature"), Some("assigned"));
    }
}

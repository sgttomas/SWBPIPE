//! The model supplies provenance and omission decisions. Raw requests cannot assert either.
use super::*;
use beam::{get, list, q, row, text};

#[test]
fn no_direct_or_nested_call_can_claim_native_copy_decisions() {
    let list = catalog();
    for actor in AUTHORS {
        let m = overlap();
        for input in [once(), from_named()] {
            let (_, receipt) = checked(&list, m.clone(), actor, &input);
            let raw = receipt["operations"]
                .as_array()
                .unwrap()
                .iter()
                .find(|part| !part["arguments"]["run"]["resolved"].is_null())
                .unwrap();
            let mut replay = single_transform();
            replay["arguments"] = raw["arguments"].clone();
            reject(&list, m.clone(), actor, &replay);
            for field in [
                "request",
                "resolved",
                "leg",
                "members",
                "omissions",
                "normal",
                "withheld",
                "copies",
                "source",
                "origin",
                "author",
                "pending",
                "confirmation",
            ] {
                let mut edit = single_transform();
                edit["arguments"]["run"][field] = json!({"start":"stay"});
                reject(&list, m.clone(), actor, &json!([generated(), edit]));
                let mut block = input.clone();
                let run = &mut block["arguments"]["run"];
                let key = if run.get("legs").is_some() {
                    "legs"
                } else {
                    "copies"
                };
                run[key][0][field] = json!({"start":"stay"});
                reject(&list, m.clone(), actor, &block);
            }
        }
        for key in [
            "kept",
            "number",
            "section",
            "from_node",
            "ends",
            "line",
            "origin",
            "bare_basis",
            "imported_weight",
            "conversion_gravity",
            "source_frame",
        ] {
            for mut input in [generated(), from_named()] {
                input["arguments"]["run"]["legs"][1]["properties"] = json!({(key):"spoof"});
                reject(&list, m.clone(), actor, &input);
            }
        }
    }
}

#[test]
fn endpoint_units_exact_divisions_and_omitted_properties() {
    let list = catalog();
    let mut d = empty().records().clone();
    q(get(&mut d, "C"), "x", 4000., "mm");
    q(get(&mut d, "AB"), "insulation_thickness", 7., "mm");
    let m = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let mut edit = from_named();
        edit["arguments"]["run"]["legs"][1] = generated()["arguments"]["run"]["legs"][1].clone();
        edit["arguments"]["run"]["legs"][1]["properties"] =
            json!({"lining_thickness":{"value":0.25,"unit":"in"}});
        let (after, _) = checked(&list, m.clone(), actor, &edit);
        for (id, x) in [("D", 5000.), ("E", 6000.)] {
            let end = after.get(id).unwrap().quantity("x").unwrap();
            assert_eq!(end.unit, "mm");
            assert_eq!(end.value, x);
        }
        for id in ["CD", "DE"] {
            assert_eq!(
                after
                    .get(id)
                    .unwrap()
                    .quantity("insulation_thickness")
                    .unwrap()
                    .value,
                7.
            );
        }
        for id in ["EF", "FG"] {
            let r = after.get(id).unwrap();
            assert!(r.entered("insulation_thickness").is_none());
            assert_eq!(r.quantity("lining_thickness").unwrap().unit, "in");
            assert_eq!(r.quantity("lining_thickness").unwrap().value, 0.25);
        }
        for bad in [
            json!({"length":{"value":1,"unit":"N"},"direction":{"x":1,"y":1,"z":0}}),
            json!({"length":{"value":-1,"unit":"m"},"direction":{"x":1,"y":1,"z":0}}),
            json!({"length":{"value":1,"unit":"m"},"direction":{"x":0,"y":0,"z":0}}),
            json!({"to":{"x":6,"y":0,"z":0,"unit":"m"}}),
            json!({"to":{"x":8,"y":0,"z":0,"unit":"m"}}),
        ] {
            let mut broken = edit.clone();
            broken["arguments"]["run"]["legs"][1]["geometry"] = bad;
            reject(&list, m.clone(), actor, &broken);
        }
    }
}

#[test]
fn copies_keep_complete_pressure_regions_and_case_controls_with_their_own_terminals() {
    let catalogue = catalog();
    let mut d = empty().records().clone();
    let mut zone = row("pressure_region", "zone");
    list(&mut zone, "members", &["AB"]);
    list(&mut zone, "terminals", &["inlet", "outlet"]);
    q(&mut zone, "pressure", 2., "bar");
    text(&mut zone, "pressure_basis", "gauge");
    for (id, node) in [("inlet", "A"), ("outlet", "B")] {
        let mut end = row("end", id);
        text(&mut end, "node", node);
        text(&mut end, "element", "AB");
        text(&mut end, "kind", "closed");
        d.records.push(end);
    }
    let mut p = row("pressure_load", "press");
    list(&mut p, "regions", &["zone"]);
    q(&mut p, "pressure", 2., "bar");
    d.records.extend([zone, p]);
    let case = get(&mut d, "case");
    list(case, "loads", &["press"]);
    list(case, "pressure_regions", &["zone"]);
    let before = Model::from_records(d.clone()).unwrap();
    list(get(&mut d, "zone"), "members", &["AB", "BC"]);
    let partial = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let (m, _) = checked(&catalogue, before.clone(), actor, &pattern(true));
        for (id, start, end) in [("next", "B", "tip"), ("last", "tip", "finish")] {
            let region = m.get(&format!("{id}:zone")).unwrap();
            assert_eq!(region.list("members").unwrap(), [id]);
            for (key, node) in [("inlet", start), ("outlet", end)] {
                let terminal = m.get(&format!("{id}:{key}")).unwrap();
                assert_eq!(terminal.text("node"), Some(node));
                assert_eq!(terminal.text("element"), Some(id));
            }
            assert_eq!(
                m.get(&format!("{id}:press"))
                    .unwrap()
                    .list("regions")
                    .unwrap(),
                [format!("{id}:zone")]
            );
        }
        let case = m.get("case").unwrap();
        assert_eq!(
            case.list("pressure_regions").unwrap(),
            ["zone", "next:zone", "last:zone"]
        );
        assert_eq!(
            case.list("loads").unwrap(),
            ["press", "next:press", "last:press"]
        );
        assert!(reject(&catalogue, partial.clone(), actor, &pattern(true)).contains("zone"));
    }
}

#[test]
fn omitted_values_cannot_change_across_a_selective_undo() {
    let list = catalog();
    for actor in AUTHORS {
        let other = if actor == Author::Person {
            Author::Assistant
        } else {
            Author::Person
        };
        let mut h = History::new(Editor::new(&list, offered(true, false), ()).unwrap());
        let change = json!({"id":"edit","operation":"update_load","arguments":{"target":"held","values":{"force_y":{"value":18,"unit":"N"}}}});
        h.apply(actor, "load", &change.to_string()).unwrap();
        h.apply(other, "repeat", &pattern(true).to_string())
            .unwrap();
        let after = h.model().clone();
        let why = h.travel(actor, "undo", Travel::UndoStep(1)).unwrap_err();
        assert!(why.contains("depends"), "{why}");
        assert_eq!(h.model().stored(), after.stored());
        let independent = json!({"id":"label","operation":"rename_node","arguments":{"target":"C","values":{"name":"East"}}});
        h.apply(actor, "label", &independent.to_string()).unwrap();
        let both = h.model().clone();
        h.travel(other, "undo", Travel::UndoStep(2)).unwrap();
        assert_eq!(h.model().get("C").unwrap().text("name"), Some("East"));
        assert_eq!(
            h.model().get("case").unwrap().list("loads").unwrap(),
            ["pull", "held", "disp"]
        );
        h.travel(actor, "redo", Travel::RedoStep(2)).unwrap();
        assert_eq!(h.model().stored(), both.stored());
    }
}

#[test]
fn each_join_uses_the_previous_end_and_never_creates_an_answer_to_an_offer() {
    let catalogue = catalog();
    let mut d = offered(true, false).records().clone();
    let case = get(&mut d, "case");
    case.fields.get_mut("resisted_loads").unwrap().entered = None;
    let mut existing = row("support", "next:stay");
    text(&mut existing, "node", "C");
    text(&mut existing, "family", "undefined");
    d.records.push(existing);
    let opening = Model::from_records(d).unwrap();
    for author in AUTHORS {
        let (m, receipt) = checked(&catalogue, opening.clone(), author, &pattern(true));
        assert_eq!(m.get("next:stay"), opening.get("next:stay"));
        assert_eq!(m.get("next:stay:").unwrap().text("node"), Some("tip"));
        assert_eq!(
            m.get("last:slide").unwrap().text("normal_support"),
            Some("next:stay:")
        );
        assert_eq!(m.get("last:slide").unwrap().text("node"), Some("tip"));
        let held = m.get("case").unwrap();
        assert_eq!(
            held.list("loads").unwrap(),
            ["pull", "held", "disp", "next:held", "last:held"]
        );
        assert_eq!(
            held.fields["resisted_loads"],
            opening.get("case").unwrap().fields["resisted_loads"]
        );
        assert_eq!(
            m.get("other").unwrap().list("loads").unwrap(),
            ["pull", "next:pull", "last:pull"]
        );
        for id in [
            "last:start",
            "last:disp",
            "last:choice",
            "last:size",
            "last:next:pull",
            "last:next:slide",
        ] {
            assert!(m.get(id).is_none(), "{id}");
        }
        let omitted = receipt["selection"].as_array().unwrap();
        assert!(omitted
            .iter()
            .any(|r| r["record"] == "start" && r["retained"] == "next:stay:"));
        assert!(omitted.iter().any(|r| r["record"] == "pull"
            && r["retained"] == "next:held"
            && r["omitted_values"]["node"] == "tip"));
    }
}

#[test]
fn selective_confirmation_respects_an_explicit_equal_input_and_an_inherited_entry() {
    let catalogue = catalog();
    let mut data = empty().records().clone();
    let mut alternate = get(&mut data, "material").clone();
    alternate.id = "alloy".into();
    data.records.push(alternate);
    let m = Model::from_records(data).unwrap();
    for explicit in [false, true] {
        let mut h = History::new(Editor::new(&catalogue, m.clone(), ()).unwrap());
        let change = json!({"id":"source","operation":"set_field","arguments":{"target":"AB","record":"pipe","values":{"material":"alloy"}}});
        h.apply(Author::Assistant, "source", &change.to_string())
            .unwrap();
        let mut plan = from_named();
        for leg in plan["arguments"]["run"]["legs"].as_array_mut().unwrap() {
            if explicit {
                leg["material"] = json!("alloy");
            }
        }
        h.apply(Author::Assistant, "generate", &plan.to_string())
            .unwrap();
        let confirmation = json!({"id":"accept","operation":"confirm_value","arguments":{"target":"CD","field":"material"}});
        h.apply(Author::Person, "answer", &confirmation.to_string())
            .unwrap();
        let confirmed = h.model().clone();
        let result = h.travel(Author::Person, "undo", Travel::UndoStep(1));
        if explicit {
            result.unwrap();
            assert_eq!(
                h.model().get("AB").unwrap().text("material"),
                Some("material")
            );
            assert_eq!(h.model().get("CD"), confirmed.get("CD"));
            h.travel(Author::Assistant, "redo", Travel::RedoStep(1))
                .unwrap();
        } else {
            let why = result.unwrap_err();
            assert!(why.contains("CD.material"), "{why}");
        }
        assert_eq!(h.model().stored(), confirmed.stored());
    }
}

#[test]
fn replay_keeps_the_weight_present_at_copy_time_across_later_independent_edits() {
    let catalogue = catalog();
    let initial = Model::from_records(weights::pair(
        [[0.; 3], [2., 0., 0.], [4., 0., 0.]],
        [Some([0., 1., 0.]); 2],
        vec![weights::station("weight", "AB", [0., 0., -10.], [0.; 3])],
    ))
    .unwrap();
    let weight = |m: &Model, id: &str| m.get(id).unwrap().quantity("force_z").unwrap().value;
    let mut seed = 42u32;
    for actor in AUTHORS {
        let other = if actor == Author::Person {
            Author::Assistant
        } else {
            Author::Person
        };
        for i in 0..12 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let changed = -20. - f64::from(seed % 2000);
            let edit=json!({"id":"load","operation":"update_load","arguments":{"target":"weight","values":{"force_z":{"value":changed,"unit":"N"}}}}).to_string();
            let mut h = History::new(Editor::new(&catalogue, initial.clone(), ()).unwrap());
            let before = i % 2 == 0;
            if before {
                h.apply(other, "load", &edit).unwrap();
            }
            h.apply(actor, "repeat", &pattern(seed & 2 == 0).to_string())
                .unwrap();
            if !before {
                h.apply(other, "load", &edit).unwrap();
            }
            let expected = h.model().clone();
            assert_eq!(weight(&expected, "weight"), changed);
            for id in ["next:weight", "last:weight"] {
                assert_eq!(weight(&expected, id), if before { changed } else { -10. });
            }
            if before {
                h.travel(other, "cancel", Travel::UndoStep(1)).unwrap_err();
                assert_eq!(h.model().stored(), expected.stored());
            }
            let step = if before { 2 } else { 1 };
            h.travel(other, "back", Travel::UndoStep(step)).unwrap();
            assert!(h.model().get("next:weight").is_none());
            let mut alone = Editor::new(&catalogue, initial.clone(), ()).unwrap();
            alone.apply(other, "load", &edit).unwrap();
            assert_eq!(h.model().stored(), alone.model().stored());
            h.travel(actor, "restore", Travel::RedoStep(step)).unwrap();
            assert_eq!(h.model().stored(), expected.stored());
        }
    }
}

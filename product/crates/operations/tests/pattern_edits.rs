//! Installed block edits through the public editor, including the recorded replay inputs.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/weights.rs"]
mod weights;
use open_pipe_stress_canonical_json::{
    binary64::engineering::Canonical,
    model::{Author, Datum, Model, Origin, Record},
};
use open_pipe_stress_operation_applier::editor::{Catalogue, Editor, History, Travel};
use requests::{catalogue as catalog, AUTHORS};
use serde_json::{json, Value};
fn empty() -> Model {
    Model::from_records(weights::pair(
        [[0.; 3], [2., 0., 0.], [4., 0., 0.]],
        [Some([0., 1., 0.]); 2],
        vec![],
    ))
    .unwrap()
}
fn checked(list: &Catalogue, m: Model, author: Author, raw: &Value) -> (Model, Value) {
    let mut h = History::new(Editor::new(list, m.clone(), ()).unwrap());
    let wire = raw.to_string();
    let preview = h.check(author, "edit", &wire).unwrap();
    assert_eq!(h.model().stored(), m.stored());
    assert_eq!(h.steps().count(), 0);
    let receipt = h.apply(author, "edit", &wire).unwrap();
    assert_eq!(receipt, preview);
    assert_eq!(receipt.len(), 1);
    assert_eq!(receipt[0].operation, raw["operation"]);
    assert_eq!(h.steps().count(), 1);
    let expansion = receipt[0].expansion.as_ref().unwrap();
    let canonical = |v: &Value| Canonical::parse(&v.to_string()).unwrap();
    assert_eq!(
        canonical(&json!(expansion.values)),
        canonical(&raw["arguments"]["run"])
    );
    assert_eq!(
        canonical(&json!(h.steps().next().unwrap().changes[0].values)),
        canonical(&raw["arguments"]["run"])
    );
    for op in &expansion.operations {
        assert_eq!(op.change.author, author);
        assert_eq!(op.change.request, "edit");
    }
    let after = h.model().clone();
    assert_eq!(
        Model::open(after.stored()).unwrap().stored(),
        after.stored()
    );
    assert_eq!(
        h.travel(author, "undo", Travel::Undo).unwrap().changes,
        receipt
    );
    assert_eq!(h.model().stored(), m.stored());
    assert_eq!(
        h.travel(author, "redo", Travel::Redo).unwrap().changes,
        receipt
    );
    assert_eq!(h.model().stored(), after.stored());
    (after, json!(expansion))
}
fn reject(list: &Catalogue, m: Model, actor: Author, bad: &Value) -> String {
    let mut h = History::new(Editor::new(list, m.clone(), ()).unwrap());
    let text = bad.to_string();
    let reason = h.check(actor, "reject", &text).unwrap_err();
    assert_eq!(h.apply(actor, "reject", &text).unwrap_err(), reason);
    assert_eq!(h.steps().count(), 0);
    assert_eq!(m.stored(), h.model().stored());
    reason
}
fn generated() -> Value {
    let to = json!({"parts":[{"node":"D","pipe":"CD"},{"node":"E","pipe":"DE"}],"geometry":{"to":{"x":6000,"y":0,"z":0,"unit":"mm"}},"section":"section","material":"material","local_y":{"x":0,"y":1,"z":0}});
    let along = json!({"parts":[{"node":"F","pipe":"EF"},{"node":"G","pipe":"FG"}],"geometry":{"length":{"value":10,"unit":"in"},"direction":{"x":0,"y":3,"z":4}},"section":"section","material":"material","local_y":{"x":1,"y":0,"z":0}});
    json!({"id":"block","operation":"generate_run","arguments":{"target":"C","run":{"legs":[to,along]}}})
}
#[test]
fn explicit_run() {
    let list = catalog();
    for actor in AUTHORS {
        let input = generated();
        let (made, edit) = checked(&list, empty(), actor, &input);
        assert_eq!(edit["operations"].as_array().unwrap().len(), 8);
        for (from, node, pipe, expected) in [
            ("C", "D", "CD", [5., 0., 0.]),
            ("D", "E", "DE", [6., 0., 0.]),
            ("E", "F", "EF", [6., 0.0762, 0.1016]),
            ("F", "G", "FG", [6., 0.1524, 0.2032]),
        ] {
            let n = made.get(node).unwrap();
            let r = made.get(pipe).unwrap();
            assert_eq!(r.text("from_node"), Some(from));
            assert_eq!(r.text("to_node"), Some(node));
            assert_eq!(r.text("section"), Some("section"));
            assert_eq!(r.text("material"), Some("material"));
            for row in [n, r] {
                assert_eq!(row.source.author, actor);
                for entry in row.fields.values().filter_map(|f| f.entered.as_ref()) {
                    assert_eq!(entry.source.author, actor);
                    assert_eq!(entry.source.pending, actor == Author::Assistant);
                }
            }
            let scale = expected[0];
            for (key, want) in ["x", "y", "z"].into_iter().zip(expected) {
                let quantity = n.quantity(key).unwrap();
                let got = quantity.value
                    * if quantity.unit == "mm" {
                        0.001
                    } else {
                        assert_eq!(quantity.unit, "in");
                        0.0254
                    };
                assert!((got - want).abs() <= 64. * f64::EPSILON * scale);
            }
        }
        let mut missing = input.clone();
        let leg = missing["arguments"]["run"]["legs"][1]
            .as_object_mut()
            .unwrap();
        for key in ["material", "section", "local_y"] {
            leg.remove(key);
        }
        let why = reject(&list, empty(), actor, &missing);
        for key in ["section", "material", "local Y"] {
            assert!(why.contains(key), "{why}")
        }
        for id in ["A", "D", "EF", "section"] {
            let mut bad = input.clone();
            bad["arguments"]["run"]["legs"][1]["parts"][1]["pipe"] = json!(id);
            assert!(reject(&list, empty(), actor, &bad).contains(id));
        }
        let mut late = input.clone();
        late["arguments"]["run"]["legs"][1]["material"] = json!("absent");
        let why = reject(&list, empty(), actor, &late);

        assert!(why.contains("material"), "{why}");
        let mut source = input.clone();
        source["arguments"]["run"]["legs"][0]["source"] = json!({"author":"person"});
        reject(&list, empty(), actor, &source);
    }
}
fn pattern(joined: bool) -> Value {
    let mut copies = vec![];
    for (x, p, n, s) in [
        (2., "next", "tip", "apart"),
        (4., "last", "finish", "apart2"),
    ] {
        let mut ids = json!({"AB":p,"B":n});
        if !joined {
            ids["A"] = json!(s)
        }
        copies.push(json!({"identities":ids,"transform":weights::shift([x,0.,0.])}));
    }
    let placement = if joined {
        json!({"mode":"joined","start":"A","end":"B"})
    } else {
        json!({"mode":"apart"})
    };
    json!({"id":"block","operation":"repeat_pattern","arguments":{"target":"AB","run":{"range":["AB"],"placement":placement,"copies":copies}}})
}
#[test]
fn chains_and_coincidence() {
    let list = catalog();
    for actor in AUTHORS {
        for joined in [true, false] {
            let input = pattern(joined);
            let (made, edit) = checked(&list, empty(), actor, &input);
            assert_eq!(edit["operations"].as_array().unwrap().len(), 2);
            for (id, from, to) in [
                ("next", if joined { "B" } else { "apart" }, "tip"),
                ("last", if joined { "tip" } else { "apart2" }, "finish"),
            ] {
                let r = made.get(id).unwrap();
                assert_eq!(r.text("from_node"), Some(from));
                assert_eq!(r.text("to_node"), Some(to));
            }
            for (id, x) in [("tip", 4.), ("finish", 6.)] {
                assert_eq!(made.get(id).unwrap().quantity("x").unwrap().value, x)
            }
            assert_eq!(made.get("BC").unwrap().text("from_node"), Some("B"));
            assert_eq!(made.get("BC").unwrap().text("to_node"), Some("C"));
            assert_eq!(
                made.get("tip").unwrap().quantity("x"),
                made.get("C").unwrap().quantity("x")
            );
            let mut clash = input.clone();
            clash["arguments"]["run"]["copies"][1]["identities"]["B"] = json!("tip");
            assert!(reject(&list, empty(), actor, &clash).contains("tip"));
            let mut short = input;
            short["arguments"]["run"]["copies"][1]["identities"]
                .as_object_mut()
                .unwrap()
                .remove("AB");
            assert!(reject(&list, empty(), actor, &short).contains("AB"));
        }
    }
}
fn enriched() -> Model {
    use open_pipe_stress_canonical_json::model::{AttributeKind, Confirmation, KeptAttribute};
    let mut data = empty().records().clone();
    let part = beam::get(&mut data, "AB");
    beam::text(part, "number", "71");
    part.kept.push(KeptAttribute {
        id: "src-only".into(),
        kind: AttributeKind::FreeText,
        file: "A.pcf".into(),
        source_record: "7".into(),
        key: "TAG".into(),
        bytes: b" untouched ".to_vec(),
    });
    for key in ["section", "material", "local_y_x", "local_y_y", "local_y_z"] {
        let s = &mut part
            .fields
            .get_mut(key)
            .unwrap()
            .entered
            .as_mut()
            .unwrap()
            .source;
        s.note = Some(format!("Note for {key}"));
        match key {
            "section" => {
                s.author = Author::Assistant;
                s.pending = true;
                s.origin = Origin::EnteredByAssistant {};
            }
            "material" => {
                s.origin = Origin::Library {
                    file: "parts.json".into(),
                    version: "one".into(),
                    content_sha256: "a".repeat(64),
                    record: "m".into(),
                }
            }
            "local_y_x" => {
                s.origin = Origin::Proposed {
                    proposal: "accepted".into(),
                }
            }
            "local_y_y" => {
                s.author = Author::Assistant;
                s.origin = Origin::EnteredByAssistant {};
                s.confirmation = Some(Confirmation {
                    by: Author::Person,
                    change: "review".into(),
                });
            }
            _ => {}
        }
    }
    Model::from_records(data).unwrap()
}
fn once() -> Value {
    let mut plan = pattern(true);
    plan["arguments"]["run"]["copies"]
        .as_array_mut()
        .unwrap()
        .truncate(1);
    plan
}

#[test]
fn source_values_and_endpoint_limits() {
    let list = catalog();
    let before = enriched();
    for actor in AUTHORS {
        let (m, _) = checked(&list, before.clone(), actor, &once());
        let original = before.get("AB").unwrap();
        let copy = m.get("next").unwrap();
        assert_eq!(m.get("AB").unwrap(), original);
        assert!(copy.kept.is_empty());
        assert_eq!(copy.text("number"), None);
        let source = |key: &str| copy.fields[key].entered.as_ref().unwrap().source.clone();
        for key in ["section", "material", "local_y_x", "local_y_y", "local_y_z"] {
            let a = source(key);
            assert_eq!(a.note, Some(format!("Note for {key}")));
            assert!(a.confirmation.is_none());
            assert_eq!(
                a.author,
                if key == "section" {
                    Author::Assistant
                } else {
                    actor
                }
            );
            assert_eq!(a.pending, actor == Author::Assistant || key == "section");
        }
        for key in ["material", "local_y_x"] {
            assert_eq!(
                source(key).origin,
                original.fields[key].entered.as_ref().unwrap().source.origin
            );
        }
        assert!(source("from_node").note.is_none());
        assert_eq!(source("from_node").author, actor);
        assert_eq!(copy.text("from_node"), Some("B"));
        assert_eq!(copy.text("to_node"), Some("tip"));
        assert_eq!(copy.quantity("local_y_y").unwrap().value, 1.);
        let mut prohibited = once();
        prohibited["arguments"]["run"]["copies"][0]["identities"]["B"] = json!("C");
        assert!(reject(&list, before.clone(), actor, &prohibited).contains("C"));
        let mut y = once();
        y["arguments"]["run"]["copies"][0]["local_y"] = json!({"x":0,"y":0,"z":1});
        reject(&list, before.clone(), actor, &y);
        let mut wrongly_placed = once();
        wrongly_placed["arguments"]["run"]["copies"][0]["transform"] = weights::shift([6., 0., 0.]);
        reject(&list, before.clone(), actor, &wrongly_placed);
    }
}
fn guide(id: &str, node: &str) -> Record {
    let mut g = beam::row("support", id);
    beam::text(&mut g, "node", node);
    beam::text(&mut g, "family", "guide");
    beam::list(&mut g, "restraints", &["UY"]);
    g
}
fn point(id: &str, node: &str, y: f64) -> Record {
    let mut p = beam::row("point_load", id);
    beam::text(&mut p, "node", node);
    beam::text(&mut p, "axes", "model");
    beam::q(&mut p, "force_y", y, "N");
    p
}
fn overlap() -> Model {
    let mut data = enriched().records().clone();
    let mut other = beam::row("case", "other");
    beam::list(&mut other, "loads", &["pull"]);
    beam::list(&mut other, "pressure_regions", &[]);
    let case = beam::get(&mut data, "case");
    beam::list(case, "loads", &["pull", "held", "disp"]);
    let mut disp = beam::row("imposed_motion", "disp");
    beam::text(&mut disp, "support", "start");
    beam::text(&mut disp, "axes", "model");
    beam::q(&mut disp, "movement_y", 2., "mm");
    let mut choice = beam::row("support_choice", "choice");
    beam::text(&mut choice, "support", "start");
    beam::text(&mut choice, "case", "case");
    beam::text(&mut choice, "behaviour", "as_designed");
    let mut slide = beam::row("support", "slide");
    beam::text(&mut slide, "family", "friction");
    beam::text(&mut slide, "node", "A");
    beam::text(&mut slide, "normal_support", "start");
    beam::list(&mut slide, "restraints", &["UX"]);
    beam::q(&mut slide, "friction_coefficient", 0.2, "1");
    let mut sizing = beam::row("hanger_sizing", "size");
    beam::text(&mut sizing, "support", "start");
    data.records.extend([
        guide("start", "A"),
        guide("stay", "B"),
        point("pull", "A", 20.),
        point("held", "B", 90.),
        other,
        disp,
        choice,
        slide,
        sizing,
    ]);
    Model::from_records(data).unwrap()
}
#[test]
fn each_copy_selects_only_the_original_attachments() {
    let list = catalog();
    let mut data = empty().records().clone();
    data.records.push(guide("start", "A"));
    let m = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let (after, _) = checked(&list, m.clone(), actor, &pattern(true));
        assert_eq!(after.get("next:start").unwrap().text("node"), Some("B"));
        let at_tip: Vec<_> = after
            .records()
            .records
            .iter()
            .filter(|r| r.kind == "support" && r.text("node") == Some("tip"))
            .map(|r| r.id.clone())
            .collect();

        assert!(!after
            .records()
            .records
            .iter()
            .any(|r| r.kind == "support" && r.text("node") == Some("finish")));
        assert_eq!(at_tip, ["last:start"]);
    }
}
fn single_transform() -> Value {
    json!({"id":"copy","operation":"transform_pipe_run","arguments":{"target":"AB","run":{
           "mode":"copy","pipes":["AB"],"identities":{"AB":"next","A":"B","B":"tip"},
           "transform":weights::shift([2.,0.,0.]),"join":{"source":"A","target":"B"} }}})
}
fn from_named() -> Value {
    let mut g = generated();
    for (i, leg) in g["arguments"]["run"]["legs"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        let l = leg.as_object_mut().unwrap();
        l.remove("section");
        l.remove("material");
        if i == 0 {
            l.remove("local_y");
        }
        l.insert("copy_from".into(), json!("AB"));
    }
    g
}
#[test]
fn projected_legs_keep_the_sources_without_their_attachments() {
    let list = catalog();
    let initial = overlap();
    for actor in AUTHORS {
        let args = from_named();
        let (after, receipt) = checked(&list, initial.clone(), actor, &args);
        assert_eq!(
            after.records().records.len(),
            initial.records().records.len() + 8
        );
        for row in &initial.records().records {
            assert_eq!(after.get(&row.id), Some(row));
        }
        assert_eq!(receipt["operations"].as_array().unwrap().len(), 8);
        let (full, _) = checked(&list, initial.clone(), actor, &once());
        let ordinary = full.get("next").unwrap();
        for (i, (id, a, b)) in [
            ("CD", "C", "D"),
            ("DE", "D", "E"),
            ("EF", "E", "F"),
            ("FG", "F", "G"),
        ]
        .into_iter()
        .enumerate()
        {
            let r = after.get(id).unwrap();
            assert_eq!(r.source.author, actor);
            assert_eq!(r.fields.len(), 7);
            assert_eq!(r.text("from_node"), Some(a));
            assert_eq!(r.text("to_node"), Some(b));
            for key in ["section", "material"] {
                assert_eq!(r.fields[key], ordinary.fields[key]);
            }
            for (key, want) in ["local_y_x", "local_y_y", "local_y_z"]
                .into_iter()
                .zip(if i < 2 { [0., 1., 0.] } else { [1., 0., 0.] })
            {
                assert_eq!(r.quantity(key).unwrap().value, want);
                if i < 2 {
                    assert_eq!(r.fields[key], ordinary.fields[key]);
                } else {
                    let source = &r.fields[key].entered.as_ref().unwrap().source;
                    assert_eq!(source.author, actor);
                    assert_eq!(source.pending, actor == Author::Assistant);
                    assert!(source.note.is_none() && source.confirmation.is_none());
                }
            }
            assert!(r.kept.is_empty());
            let op = &receipt["operations"][2 * i + 1];
            assert_eq!(
                op["operation"],
                list.operation("transform_pipe_run").unwrap().name
            );
            assert_eq!(op["arguments"]["target"], "AB");
        }
        let mut data = initial.records().clone();
        let r = beam::get(&mut data, "AB");
        for key in ["material", "section", "local_y_z"] {
            r.fields.remove(key);
        }
        let why = reject(&list, Model::from_records(data).unwrap(), actor, &args);
        for message in ["section", "material", "local Y"] {
            assert!(why.contains(message), "{why}");
        }
        let mut bad = args.clone();
        bad["arguments"]["run"]["legs"][0]["geometry"]["to"] =
            json!({"x":4,"y":6,"z":0,"unit":"m"});
        assert!(reject(&list, initial.clone(), actor, &bad).contains("parallel"));
        for id in ["absent", "case", "C"] {
            let mut bad = args.clone();
            bad["arguments"]["run"]["legs"][1]["copy_from"] = json!(id);
            assert!(reject(&list, initial.clone(), actor, &bad).contains("source pipe"));
        }
    }
}
#[test]
fn projected_confirmation_and_selective_history() {
    let list = catalog();
    let initial = overlap();
    for actor in AUTHORS {
        let other = if actor == Author::Assistant {
            Author::Person
        } else {
            Author::Assistant
        };
        let mut h = History::new(Editor::new(&list, initial.clone(), ()).unwrap());
        let args = from_named();
        h.apply(actor, "generate", &args.to_string()).unwrap();
        let generated = h.model().clone();
        let name=json!({"id":"independent","operation":"rename_node","arguments":{"target":"A","values":{"name":"west"}}}).to_string();
        h.apply(other, "rename", &name).unwrap();
        let both = h.model().clone();
        h.travel(other, "back", Travel::UndoStep(1)).unwrap();
        assert_eq!(h.model().get("A").unwrap().text("name"), Some("west"));
        assert!(h.model().get("CD").is_none());
        h.travel(actor, "again", Travel::RedoStep(1)).unwrap();
        assert_eq!(h.model().stored(), both.stored());
        h.travel(actor, "back", Travel::UndoStep(2)).unwrap();
        assert_eq!(h.model().stored(), generated.stored());
        let confirm=json!({"id":"confirm","operation":"confirm_value","arguments":{"target":"CD","field":"section"}}).to_string();
        h.apply(Author::Person, "verify", &confirm).unwrap();
        assert!(
            h.model().get("AB").unwrap().fields["section"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .pending
        );
        assert!(
            !h.model().get("CD").unwrap().fields["section"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .pending
        );
        let confirmed = h.model().clone();
        let why = h.travel(other, "back", Travel::UndoStep(1)).unwrap_err();
        assert!(why.contains("CD.section"), "{why}");
        assert_eq!(h.model().stored(), confirmed.stored());
    }
}

fn offered(shared: bool, opposite: bool) -> Model {
    let mut data = overlap().records().clone();
    if !shared {
        data.records.retain(|r| r.id != "other");
    }
    if opposite {
        beam::q(beam::get(&mut data, "held"), "force_y", -90., "N");
    }
    beam::set(
        beam::get(&mut data, "pull"),
        "occasional",
        Datum::Flag(true),
    );
    let case = beam::get(&mut data, "case");
    beam::list(case, "resisted_loads", &["pull"]);
    case.fields.get_mut("resisted_loads").unwrap().offered = Some(Datum::List(vec!["pull".into()]));
    Model::from_records(data).unwrap()
}
#[test]
fn selective_repeat_reuses_case_extension_and_native_copies() {
    let list = catalog();
    for actor in AUTHORS {
        for (shared, opposite) in [(true, false), (false, false), (true, true)] {
            let before = offered(shared, opposite);
            let (made, receipt) = checked(&list, before.clone(), actor, &once());
            let shown = receipt["selection"].as_array().unwrap();
            assert_eq!(shown.len(), if opposite { 5 } else { 6 });
            for id in ["start", "disp", "choice", "size"] {
                let omitted = shown.iter().find(|r| r["record"] == id).unwrap();
                assert_eq!(omitted["kind"], "omitted");
                assert_eq!(omitted["retained"], "stay");
                assert_eq!(omitted["retained_values"]["node"], "B");
                assert!(made.get(&format!("next:{id}")).is_none());
                assert_eq!(made.get(id), before.get(id));
            }
            assert_eq!(
                made.get("next:slide").unwrap().text("normal_support"),
                Some("stay")
            );
            assert_eq!(made.get("next:slide").unwrap().text("node"), Some("B"));
            assert_eq!(made.get("next:stay").unwrap().text("node"), Some("tip"));
            assert_eq!(made.get("next:held").unwrap().text("node"), Some("tip"));
            let case = made.get("case").unwrap();
            assert!(!case.list("loads").unwrap().iter().any(|s| s == "next:disp"));
            assert_eq!(
                case.list("loads").unwrap().iter().any(|s| s == "next:pull"),
                opposite
            );
            let mut resisted = vec!["pull".to_string()];
            if opposite {
                resisted.push("next:pull".into());
            }
            assert_eq!(case.list("resisted_loads").unwrap(), resisted);
            assert_eq!(
                case.fields["resisted_loads"].offered,
                Some(Datum::List(resisted))
            );
            if shared {
                assert_eq!(
                    made.get("other").unwrap().list("loads").unwrap(),
                    ["pull", "next:pull"]
                );
                let load = made.get("next:pull").unwrap();
                assert_eq!(load.text("node"), Some("B"));
                assert_eq!(load.quantity("force_y").unwrap().value, 20.);
            } else {
                assert!(made.get("next:pull").is_none());
            }
            if !opposite {
                let item = shown.iter().find(|r| r["record"] == "pull").unwrap();
                assert_eq!(item["retained"], "held");
                assert_eq!(item["omitted_values"]["case"], "case");
                assert_eq!(
                    item["omitted_values"]["force_y"]["value"].as_f64(),
                    Some(20.)
                );
                assert_eq!(
                    item["retained_values"]["force_y"]["value"].as_f64(),
                    Some(90.)
                );
                let mut edit = single_transform();
                edit["arguments"] = receipt["operations"][0]["arguments"].clone();
                edit["arguments"]["run"]["repeat"]["supports"]["start"] = json!("slide");
                reject(&list, before.clone(), actor, &edit);
            }
        }
    }
}

#[test]
fn a_mirrored_join_and_public_range_keep_distinct_identities() {
    let list = catalog();
    let mut data = enriched().records().clone();
    let mut force = point("force", "A", 7.);
    beam::q(&mut force, "force_x", 11., "N");
    let weight = weights::point("weight", "A", [11., 7., 0.], [0.; 3]);
    data.records.extend([force, weight]);
    beam::list(beam::get(&mut data, "case"), "loads", &["force", "weight"]);
    let before = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let mut edit = once();
        edit["arguments"]["run"]["copies"][0]["transform"] =
            weights::mirror([1., 0., 0.], [1., 0., 0.]);
        let (made, receipt) = checked(&list, before.clone(), actor, &edit);
        assert_eq!(
            receipt["selection"],
            json!([{"kind":"record","record":"AB"}])
        );
        assert_eq!(
            made.get("tip").unwrap().quantity("x"),
            before.get("A").unwrap().quantity("x")
        );
        assert_eq!(made.get("next").unwrap().text("from_node"), Some("B"));
        assert_eq!(made.get("next").unwrap().text("to_node"), Some("tip"));
        for (id, x) in [("next:force", -11.), ("next:weight", 11.)] {
            let action = made.get(id).unwrap();
            assert_eq!(action.text("node"), Some("B"));
            assert_eq!(action.quantity("force_x").unwrap().value, x);
            assert_eq!(action.quantity("force_y").unwrap().value, 7.);
        }
        for range in [
            json!([]),
            json!(["AB", "AB"]),
            json!(["AB", " C"]),
            json!(["BC"]),
        ] {
            let mut bad = edit.clone();
            bad["arguments"]["run"]["range"] = range;
            reject(&list, before.clone(), actor, &bad);
        }
    }
}

#[path = "pattern_edits/controls.rs"]
mod controls;
#[path = "pattern_edits/joins.rs"]
mod joins;

#[path = "pattern_edits/legs.rs"]
mod legs;

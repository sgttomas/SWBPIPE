//! Follow positioned ends through the public edit and history routes.
#[path = "support/beside.rs"]
mod beside;
use beside::*;
use open_pipe_stress_canonical_json::model::{Author, Draft, Model, Record};
use open_pipe_stress_operation_applier::editor::{Editor, History, Travel};
use serde_json::{json, Value};

fn end(id: &str, at: Point) -> Record {
    let mut e = row("end", id);
    vector(&mut e, "", at, "mm");
    e
}

fn region(members: &[&str], ends: &[&str]) -> Record {
    let mut r = row("pressure_region", "zone");
    list(&mut r, "members", members);
    list(&mut r, "terminals", ends);
    r
}

fn line(b: Point) -> Draft {
    let mut d = loaded("B");
    d.records.extend([
        node("A", [0.; 3]),
        node("T1", [4.5, 0., 0.]),
        node("B", b),
        pipe("first", "A", "T1"),
        pipe("next", "T1", "B"),
    ]);
    for id in ["first", "next"] {
        vector(get(&mut d, id), "local_y", Z, "1");
    }
    d
}

fn editor(d: Draft) -> Editor<'static, ()> {
    Editor::new(&OPERATIONS, Model::from_records(d).unwrap(), ()).unwrap()
}

fn round_trip(ids: &[&str]) -> Value {
    let mut back = turn(ids, rotate([0.; 3], Z, -37.));
    back["id"] = json!("back");
    json!([turn(ids, rotate([0.; 3], Z, 37.)), back])
}

fn check_mm(model: &Model, end: &str, node: &str, expected_x: f64) {
    let e = model.get(end).unwrap();
    assert_eq!(e.text("node"), None);
    for k in ["x", "y", "z"] {
        let q = e.quantity(k).unwrap();
        assert_eq!(q.unit, "mm");
        let m = model.get(node).unwrap().quantity(k).unwrap().value;
        assert!(
            (m - q.value * 0.001).abs() <= 4. * f64::EPSILON * m.abs(),
            "{end}.{k} = {q:?}, {node} at {m} m"
        );
    }
    assert!((e.quantity("x").unwrap().value - expected_x).abs() < 1e-8);
}

#[test]
fn round_trips_keep_the_ends_of_the_neighbour_and_the_region_on_their_nodes() {
    for actor in AUTHORS {
        for bend in [false, true] {
            let mut d = if bend {
                elbow().records().clone()
            } else {
                line([9., 0., 0.])
            };
            let run = if bend {
                &["first", "elbow", "next"][..]
            } else {
                &["first", "next"][..]
            };
            let mut e = end("near", [4500., 0., 0.]);
            text(&mut e, "element", "first");
            let far = if bend {
                [5000., 6000., 0.]
            } else {
                [9000., 0., 0.]
            };
            d.records
                .extend([e, end("far", far), region(run, &["far"])]);
            let mut ed = editor(d);
            for _ in 0..3 {
                apply(&mut ed, actor, &round_trip(run));
                check_mm(ed.model(), "near", "T1", 4500.);
                check_mm(ed.model(), "far", "B", far[0]);
            }
            let before = ed.model().clone();
            let step = turn(&run[1..], shift(X));
            apply(&mut ed, actor, &step);
            check_mm(ed.model(), "near", "T1", 5500.);
            check_mm(ed.model(), "far", "B", far[0] + 1000.);
            let mut history = History::new(Editor::new(&OPERATIONS, before.clone(), ()).unwrap());
            history.apply(actor, "move", &step.to_string()).unwrap();
            history.travel(actor, "undo", Travel::Undo).unwrap();
            assert_eq!(history.model().stored(), before.stored());
            history.travel(actor, "redo", Travel::Redo).unwrap();
            assert_eq!(history.model().stored(), ed.model().stored());
        }
    }
}

fn join(id: &str, previous: &str, node: &str) -> Value {
    json!({"id":"join","operation":"reconnect_pipe_run","arguments":{"target":id,
        "connection":{"end":"to","previous":previous,"node":node}}})
}

fn loop_line() -> Draft {
    let mut d = loaded("K");
    d.records.extend([
        node("A", [0.; 3]),
        node("P", [4., 0., 0.]),
        node("Q", [4., 4., 0.]),
        node("K", [0.; 3]),
        node("U", [3., 5., 0.]),
        node("V", [4., 5., 0.]),
        pipe("outside", "U", "V"),
        end("outlet", [0.; 3]),
        region(&["one", "two", "last"], &["outlet"]),
    ]);
    for (id, a, b) in [("one", "A", "P"), ("two", "P", "Q"), ("last", "Q", "K")] {
        let mut p = pipe(id, a, b);
        vector(&mut p, "local_y", Z, "1");
        d.records.push(p);
    }
    d
}

#[test]
fn the_terminal_and_permission_to_join_stay_with_the_owner_at_a_loop_closure() {
    for actor in AUTHORS {
        for listed in [true, false] {
            let mut d = loop_line();
            if listed {
                list(get(&mut d, "last"), "ends", &["outlet"]);
            } else {
                text(get(&mut d, "outlet"), "element", "last");
            }
            let mut ed = editor(d);
            assert!(reject(&mut ed, actor, &join("outside", "V", "A")).contains("zone"));
            apply(&mut ed, actor, &join("outside", "V", "K"));
            apply(&mut ed, actor, &turn(&["one", "two"], shift(X)));
            check_mm(ed.model(), "outlet", "K", 0.);
            apply(&mut ed, actor, &turn(&["last"], shift(Y)));
            check_mm(ed.model(), "outlet", "K", 0.);
        }
    }
}

fn place_x(node: &str, x: f64) -> Value {
    json!({"id":"move","operation":"set_field","arguments":{"record":"node","target":node,
        "values":{"x":{"value":x,"unit":"m"}}}})
}

#[test]
fn a_choice_between_coincident_nodes_requires_a_name_before_they_separate() {
    for actor in AUTHORS {
        for conflict in [false, true] {
            let mut d = loop_line();
            if conflict {
                text(get(&mut d, "outlet"), "element", "last");
                list(get(&mut d, "one"), "ends", &["outlet"]);
            }
            let mut ed = editor(d);
            for at in ["A", "K"] {
                assert!(reject(&mut ed, actor, &join("outside", "V", at)).contains("zone"));
                assert!(reject(&mut ed, actor, &place_x(at, 1.)).contains("outlet"));
            }
            let step = turn(&["one", "two"], shift(X));
            assert!(reject(&mut ed, actor, &json!([place_x("V", 2.), step])).contains("outlet"));
        }
        let mut d = loop_line();
        text(get(&mut d, "outlet"), "node", "K");
        let mut ed = editor(d);
        apply(&mut ed, actor, &turn(&["one", "two"], shift(X)));
        assert_eq!(
            ed.model()
                .get("outlet")
                .unwrap()
                .quantity("x")
                .unwrap()
                .value,
            0.
        );
    }
}

#[test]
fn a_node_edit_moves_only_its_attachment_and_preserves_close_distinct_positions() {
    for actor in AUTHORS {
        let mut d = line([9., 0., 0.]);
        let mut near = row("end", "near");
        vector(&mut near, "", [4.5_f64.next_up(), 0., 0.], "m");
        d.records.extend([
            near,
            end("remote", [4500., 1e-12, 0.]),
            end("port", [4500., 0., 0.]),
        ]);
        list(get(&mut d, "first"), "ends", &["near", "remote", "port"]);
        let mut ed = editor(d);
        let before = ed.model().clone();
        let step = place_x("T1", 5.5);
        apply(&mut ed, actor, &step);
        check_mm(ed.model(), "port", "T1", 5500.);
        for id in ["T1", "port"] {
            let row = ed.model().get(id).unwrap();
            let source = &row.fields["x"].entered.as_ref().unwrap().source;
            assert_eq!(source.author, actor);
            assert_eq!(source.pending, actor == Author::Assistant);
            for key in ["y", "z"] {
                assert_eq!(row.fields[key], before.get(id).unwrap().fields[key]);
            }
        }
        let mut history = History::new(editor(before.records().clone()));
        history.apply(actor, "move", &step.to_string()).unwrap();
        history.travel(actor, "undo", Travel::Undo).unwrap();
        assert_eq!(history.model().stored(), before.stored());
        history.travel(actor, "redo", Travel::Redo).unwrap();
        assert_eq!(history.model().stored(), ed.model().stored());
        apply(&mut ed, actor, &turn(&["next"], shift(X)));
        check_mm(ed.model(), "port", "T1", 6500.);
        for id in ["near", "remote"] {
            assert_eq!(ed.model().get(id), before.get(id));
        }
    }
}

#[test]
fn split_join_and_insert_read_the_position_after_turning_in_different_units() {
    let split = json!({"id":"split","operation":"split_pipe_run","arguments":{"target":"first",
        "split":{"fraction":0.4,"new_node":"cut","new_pipe":"tail"}}});
    let corner = json!({"id":"corner","operation":"insert_bend_at_corner","arguments":{"target":"bend",
        "corner":{"node":"T1","incoming":"first","outgoing":"next","tangent_in":"in","tangent_out":"out",
        "mode":"new","radius":{"value":500,"unit":"mm"},"geometry_source":"Invented radius",
        "modifier_source":"Invented factors","flexibility_in_plane":{"value":8,"unit":"1"},
        "flexibility_out_of_plane":{"value":8,"unit":"1"}}}});
    for actor in AUTHORS {
        let mut d = line([4.5, 6., 0.]);
        let mut e = end("port", [4500., 0., 0.]);
        text(&mut e, "element", "first");
        list(get(&mut d, "first"), "ends", &["port"]);
        d.records.extend([
            e,
            node("U", [3., 5., 0.]),
            node("V", [4., 5., 0.]),
            pipe("outside", "U", "V"),
        ]);
        let mut ed = editor(d.clone());
        let turns = round_trip(&["first", "next"]);
        apply(&mut ed, actor, &turns);
        for step in [corner.clone(), join("first", "T1", "V")] {
            assert!(reject(&mut ed, actor, &step).contains("port"));
        }
        apply(&mut ed, actor, &split);
        assert_eq!(
            ed.model().get("tail").unwrap().list("ends").unwrap(),
            ["port"]
        );
        assert_eq!(
            ed.model().get("port").unwrap().text("element"),
            Some("tail")
        );
        check_mm(ed.model(), "port", "T1", 4500.);
        d.records.push(region(&["first"], &["port"]));
        let mut ed = editor(d);
        apply(&mut ed, actor, &turns);
        apply(&mut ed, actor, &join("outside", "V", "T1"));
        check_mm(ed.model(), "port", "T1", 4500.);
    }
}

#[test]
fn a_bend_in_the_selection_does_not_change_which_node_owns_the_closing_end() {
    for actor in AUTHORS {
        let mut d = elbow().records().clone();
        let mut last = pipe("last", "B", "K");
        vector(&mut last, "local_y", Z, "1");
        list(&mut last, "ends", &["outlet"]);
        d.records.extend([
            node("K", [0.; 3]),
            last,
            end("outlet", [0.; 3]),
            region(&["first", "elbow", "next", "last"], &["outlet"]),
        ]);
        let mut ed = editor(d);
        apply(&mut ed, actor, &turn(&["first", "elbow", "next"], shift(X)));
        check_mm(ed.model(), "outlet", "K", 0.);
    }
}

#[test]
fn a_cap_claims_its_closed_end_for_direct_moves_shifts_and_joins() {
    for actor in AUTHORS {
        for (at, node, step) in [
            (2600., "G", place_x("G", 3.)),
            (2000., "F", turn(&["first"], shift(X))),
        ] {
            let mut d = inline("cap");
            text(get(&mut d, "part"), "closed_end", "shut");
            d.records.push(end("shut", [at, 0., 0.]));
            let mut ed = editor(d);
            apply(&mut ed, actor, &step);
            check_mm(ed.model(), "shut", node, 3000.);
        }
        let mut d = loop_line();
        let cap = get(&mut d, "last");
        cap.kind = "cap".into();
        text(cap, "closed_end", "outlet");
        let mut ed = editor(d);
        assert!(reject(&mut ed, actor, &join("outside", "V", "A")).contains("zone"));
        apply(&mut ed, actor, &join("outside", "V", "K"));
        apply(&mut ed, actor, &turn(&["one", "two"], shift(X)));
        check_mm(ed.model(), "outlet", "K", 0.);
    }
}

#[test]
fn changing_units_preserves_the_end_even_when_another_coordinate_moves() {
    for actor in AUTHORS {
        for move_y in [false, true] {
            let mut d = line([9., 0., 0.]);
            q(get(&mut d, "T1"), "x", 570., "mm");
            let mut port = end("port", [570., 0., 0.]);
            text(&mut port, "element", "first");
            let source = &mut port
                .fields
                .get_mut("x")
                .unwrap()
                .entered
                .as_mut()
                .unwrap()
                .source;
            source.note = Some("Verified survey".into());
            source.pending = true;
            source.author = Author::Assistant;
            source.origin = open_pipe_stress_canonical_json::model::Origin::EnteredByAssistant {};
            d.records.push(port.clone());
            let mut ed = editor(d);
            let mut step = place_x("T1", 0.57);
            if move_y {
                step["arguments"]["values"]["y"] = json!({"value":1.,"unit":"m"});
            }
            let receipt = apply(&mut ed, actor, &step);
            let after = ed.model().get("port").unwrap();
            assert_eq!(after.fields["x"], port.fields["x"]);
            assert_eq!(receipt[0].records.len(), if move_y { 2 } else { 1 });
            if move_y {
                check_mm(ed.model(), "port", "T1", 570.);
            } else {
                assert_eq!(after, &port);
            }
        }
    }
}

#[test]
fn restating_a_node_in_mm_neither_records_a_stationary_end_nor_requires_a_choice() {
    for actor in AUTHORS {
        let mut d = line([9., 0., 0.]);
        d.records.push(end("port", [4500., 0., 0.]));
        list(get(&mut d, "first"), "ends", &["port"]);
        for (d, node, x) in [(d, "T1", 4500.), (loop_line(), "A", 0.)] {
            let mut ed = editor(d);
            let mut step = place_x(node, x);
            step["arguments"]["values"]["x"]["unit"] = json!("mm");
            assert_eq!(apply(&mut ed, actor, &step)[0].records.len(), 1);
        }
    }
}

#[test]
fn a_partly_located_end_stops_both_a_direct_move_and_a_connected_shift() {
    for actor in AUTHORS {
        let mut d = line([9., 0., 0.]);
        let mut port = end("port", [4500., 0., 0.]);
        port.fields.remove("z");
        text(&mut port, "element", "first");
        d.records.push(port);
        let mut ed = editor(d);
        let mut earlier = place_x("B", 10.);
        earlier["id"] = json!("earlier");
        for step in [turn(&["next"], shift(X)), place_x("T1", 5.5)] {
            assert!(reject(&mut ed, actor, &step).contains("port.z"));
            assert!(reject(&mut ed, actor, &json!([earlier, step])).contains("port.z"));
        }
    }
}

#[test]
fn changing_units_must_not_break_a_match_or_create_one() {
    for actor in AUTHORS {
        for (x, unit) in [(570., "mm"), (0.57_f64.next_up(), "m")] {
            let mut d = line([9., 0., 0.]);
            q(get(&mut d, "T1"), "x", 0.57, "m");
            let mut port = end("port", [570., 0., 0.]);
            q(&mut port, "x", x, unit);
            text(&mut port, "element", "first");
            d.records.push(port);
            let mut ed = editor(d);
            let mut restate = place_x("T1", 0.57 / 0.001);
            restate["arguments"]["values"]["x"]["unit"] = json!("mm");
            assert!(reject(&mut ed, actor, &restate).contains("port"));
            apply(&mut ed, actor, &place_x("T1", 1.));
            assert_eq!(
                ed.model().get("port").unwrap().quantity("x").unwrap().value,
                if unit == "mm" { 1000. } else { x }
            );
        }
    }
}

#[test]
fn an_unfinished_far_node_does_not_hide_a_known_terminal() {
    for actor in AUTHORS {
        let mut d = line([9., 0., 0.]);
        let mut port = end("port", [4500., 0., 0.]);
        text(&mut port, "element", "draft");
        d.records.extend([
            row("node", "D"),
            pipe("draft", "T1", "D"),
            port,
            end("inlet", [0.; 3]),
            region(&["first", "draft"], &["inlet"]),
            node("U", [3., 5., 0.]),
            node("V", [4., 5., 0.]),
            pipe("outside", "U", "V"),
        ]);
        let mut ed = editor(d);
        apply(&mut ed, actor, &join("outside", "V", "A"));
        apply(&mut ed, actor, &place_x("A", 1.));
        apply(&mut ed, actor, &place_x("T1", 5.5));
        apply(&mut ed, actor, &turn(&["first"], shift(X)));
        check_mm(ed.model(), "inlet", "A", 2000.);
        check_mm(ed.model(), "port", "T1", 6500.);
    }
}

#[test]
fn a_valve_with_no_nodes_uses_its_regions_connection() {
    for actor in AUTHORS {
        for listed in [true, false] {
            let mut d = line([9., 0., 0.]);
            let mut port = end("port", [9000., 0., 0.]);
            let mut valve = row("valve", "valve");
            if listed {
                list(&mut valve, "ends", &["port"]);
            } else {
                text(&mut port, "element", "valve");
            }
            d.records.extend([
                valve,
                port,
                region(&["first", "next", "valve"], &["port"]),
                node("U", [3., 5., 0.]),
                node("V", [4., 5., 0.]),
                pipe("outside", "U", "V"),
            ]);
            let mut ed = editor(d);
            apply(&mut ed, actor, &join("outside", "V", "B"));
            apply(&mut ed, actor, &turn(&["first", "next"], shift(X)));
            check_mm(ed.model(), "port", "B", 10000.);
            apply(&mut ed, actor, &place_x("B", 11.));
            check_mm(ed.model(), "port", "B", 11000.);
        }
    }
}

#[test]
fn coincident_nodes_in_different_units_can_turn_together_but_cannot_part_silently() {
    for actor in AUTHORS {
        let mut d = loop_line();
        for (id, x, y) in [("A", 1., 2.), ("P", 5., 2.), ("Q", 5., 6.)] {
            vector(get(&mut d, id), "", [x, y, 0.], "m");
        }
        for id in ["K", "outlet"] {
            vector(get(&mut d, id), "", [1000., 2000., 0.], "mm");
        }
        let mut own = end("second_end", [1000., 2000., 0.]);
        text(&mut own, "element", "last");
        d.records.push(own);
        let mut ed = editor(d);
        let all = ["one", "two", "last"];
        for step in [
            turn(&all, rotate([0.; 3], Z, 37.)),
            turn(&all, rotate([0.; 3], Z, -37.)),
            turn(&all, shift([0.1, 0.7, 0.])),
        ] {
            apply(&mut ed, actor, &step);
            let model = ed.model();
            for key in ["x", "y", "z"] {
                let at = |id: &str| model.get(id).unwrap().quantity(key).unwrap();
                assert_eq!(at("outlet"), at("K"));
                assert_eq!(at("second_end"), at("K"));
                let m = at("A").value;
                assert!((at("outlet").value * 0.001 - m).abs() <= 4. * f64::EPSILON * m.abs());
            }
            assert!(reject(&mut ed, actor, &turn(&["one"], shift(X))).contains("outlet"));
        }
        check_mm(ed.model(), "outlet", "A", 1100.);
    }
}

#[test]
fn a_straight_run_keeps_independent_terminal_positions() {
    for actor in AUTHORS {
        let mut d = line([9., 0., 0.]);
        let mut named = row("end", "named");
        text(&mut named, "node", "H");
        let mut owned = named.clone();
        owned.id = "owned".into();
        text(&mut owned, "element", "first");
        d.records.extend([
            node("H", [4., 2., 0.]),
            named,
            owned,
            end("free", [2000., 500., 0.]),
            region(&["first", "next"], &["free", "named"]),
        ]);
        let mut ed = editor(d);
        let before = ed.model().clone();
        for id in ["first", "next"] {
            apply(&mut ed, actor, &turn(&[id], shift(Y)));
            assert_eq!(ed.model().get("free"), before.get("free"));
        }
        apply(&mut ed, actor, &turn(&["first", "next"], shift(Y)));
        for id in ["H", "named", "owned"] {
            assert_eq!(ed.model().get(id), before.get(id));
        }
        assert_eq!(
            ed.model().get("free").unwrap().quantity("y").unwrap().value,
            1500.
        );
    }
}

#[test]
fn a_copy_can_take_a_shared_listed_end_without_changing_the_neighbour() {
    for actor in AUTHORS {
        for whole in [false, true] {
            let mut d = line([9., 0., 0.]);
            d.records.push(end("port", [4500., 0., 0.]));
            list(get(&mut d, "next"), "ends", &["port"]);
            if whole {
                d.records.push(region(&["first"], &["port"]));
            } else {
                list(get(&mut d, "first"), "ends", &["port"]);
            }
            let mut ed = editor(d);
            let before = ed.model().clone();
            let mut step = turn(&["first"], shift(Y));
            let run = &mut step["arguments"]["run"];
            run["mode"] = json!("copy");
            run["identities"] = json!({"first":"f2","A":"A2","T1":"T12"});
            apply(&mut ed, actor, &step);
            for id in ["next", "port"] {
                assert_eq!(ed.model().get(id), before.get(id));
            }
            check_mm(ed.model(), "f2:port", "T12", 4500.);
            assert_eq!(
                ed.model()
                    .get("f2:port")
                    .unwrap()
                    .quantity("y")
                    .unwrap()
                    .value,
                1000.
            );
            let (owner, key) = if whole {
                ("f2:zone", "terminals")
            } else {
                ("f2", "ends")
            };
            assert_eq!(
                ed.model().get(owner).unwrap().list(key).unwrap(),
                ["f2:port"]
            );
        }
    }
}

#[test]
fn the_region_locates_an_end_until_its_owners_nodes_are_placed() {
    for actor in AUTHORS {
        for (kind, listed) in [
            ("valve", true),
            ("valve", false),
            ("pipe", true),
            ("pipe", false),
        ] {
            let mut d = line([9., 0., 0.]);
            let mut owner = row(kind, "part");
            text(&mut owner, "from_node", "D");
            if kind == "pipe" {
                text(&mut owner, "to_node", "E");
                d.records.push(row("node", "E"));
            }
            let mut port = end("port", [9000., 0., 0.]);
            if listed {
                list(&mut owner, "ends", &["port"]);
            } else {
                text(&mut port, "element", "part");
            }
            d.records.extend([
                row("node", "D"),
                owner,
                port,
                region(&["first", "next", "part"], &["port"]),
                node("U", [3., 5., 0.]),
                node("V", [4., 5., 0.]),
                pipe("outside", "U", "V"),
            ]);
            let mut ed = editor(d);
            apply(&mut ed, actor, &turn(&["first", "next"], shift(X)));
            check_mm(ed.model(), "port", "B", 10000.);
            apply(&mut ed, actor, &join("outside", "V", "B"));
            apply(&mut ed, actor, &place_x("B", 11.));
            check_mm(ed.model(), "port", "B", 11000.);
        }
    }
}

#[test]
fn a_placed_owner_keeps_an_independent_end_and_an_unplaced_owner_cannot_decide_a_tie() {
    for actor in AUTHORS {
        let mut d = line([9., 0., 0.]);
        let mut port = end("port", [9000., 0., 0.]);
        text(&mut port, "element", "part");
        d.records.extend([
            node("D", [12., 0., 0.]),
            row("node", "E"),
            pipe("part", "D", "E"),
            port,
            region(&["first", "next", "part"], &["port"]),
            node("U", [3., 5., 0.]),
            node("V", [4., 5., 0.]),
            pipe("outside", "U", "V"),
        ]);
        let mut ed = editor(d);
        let before = ed.model().clone();
        assert!(reject(&mut ed, actor, &join("outside", "V", "B")).contains("zone"));
        apply(&mut ed, actor, &turn(&["first", "next"], shift(X)));
        apply(&mut ed, actor, &place_x("B", 11.));
        assert_eq!(ed.model().get("port"), before.get("port"));

        let mut d = loop_line();
        d.records
            .extend([row("node", "D"), row("node", "E"), pipe("part", "D", "E")]);
        list(
            get(&mut d, "zone"),
            "members",
            &["one", "two", "last", "part"],
        );
        text(get(&mut d, "outlet"), "element", "part");
        let mut ed = editor(d);
        assert!(reject(&mut ed, actor, &turn(&["one", "two"], shift(X))).contains("outlet"));
        assert!(reject(&mut ed, actor, &place_x("K", 1.)).contains("outlet"));
        assert!(reject(&mut ed, actor, &join("outside", "V", "K")).contains("zone"));
    }
}

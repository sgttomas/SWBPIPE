//! Compare the requested mirror with the actual stored point, with and without a named join.
use super::*;

fn line(a: Point, f: Point, c: Point) -> Draft {
    let mut d = loaded("F");
    d.records.extend([
        node("A", a),
        node("F", f),
        node("C", c),
        pipe("first", "A", "F"),
    ]);
    d
}

fn verify(before: &Model, motion: Value, source: &str, expected: Point) {
    let joined = joined_copy(motion.clone(), source, "C");
    let apart = copy(&["first"], &["A", "F"], motion);
    let key = if source == "A" {
        "from_node"
    } else {
        "to_node"
    };
    let fresh = format!("{source}2");
    for actor in AUTHORS {
        let separate = exercise(before, actor, &apart);
        assert_eq!(
            separate.get("first2").unwrap().text(key),
            Some(fresh.as_str())
        );
        assert_eq!(stored(&separate, &fresh, ""), expected);
        let after = exercise(before, actor, &joined);
        assert!(after.get(&fresh).is_none());
        assert_eq!(after.get("first2").unwrap().text(key), Some("C"));
        let attachment = if source == "A" {
            "first2:anchor"
        } else {
            "first2:pull"
        };
        assert_eq!(after.get(attachment).unwrap().text("node"), Some("C"));
        for id in ["A", "F", "C", "first", "pull", "anchor"] {
            assert_eq!(after.get(id), before.get(id));
            assert_eq!(separate.get(id), before.get(id));
        }
    }
}

#[test]
fn an_inch_coordinate_reflects_in_inches_even_beside_metre_coordinates() {
    let mut d = line([3., 0., 0.], [5., 0., 0.], [-1., 0., 0.]);
    for (id, x) in [("A", 3.), ("F", 5.), ("C", -1.)] {
        q(get(&mut d, id), "x", x, "in");
    }
    let mut motion = through(mirror(X), X);
    motion["origin"]["unit"] = json!("in");
    let before = Model::from_records(d.clone()).unwrap();
    let step = joined_copy(motion.clone(), "A", "C");
    assert_eq!(refused(&before, &step), None);
    verify(&before, motion.clone(), "A", [-1., 0., 0.]);
    q(get(&mut d, "C"), "x", (-1_f64).next_up(), "in");
    let miss = Model::from_records(d).unwrap();
    assert!(refused(&miss, &step).unwrap().contains("exactly"));
}

#[test]
fn exact_skew_images_join_without_rounding_a_neighbour_into_place() {
    // Why: These numerator and denominator pairs come from hand expansion in the supplied integer normal.
    let cases = [
        ([1., 3., 0.], [10., 0., 0.], [8., -6., 0.]),
        ([1., 2., 3.], [7., 0., 0.], [6., -2., -3.]),
        ([2., 3., 6.], [49., 0., 0.], [41., -12., -24.]),
        ([1., 2., 0.], [3., 4., 0.], [-7. / 5., -24. / 5., 0.]),
    ];
    let mut failures = Vec::new();
    for (normal, point, expected) in cases {
        let mut d = line([0.; 3], point, expected);
        let before = Model::from_records(d.clone()).unwrap();
        let step = joined_copy(mirror(normal), "F", "C");
        if let Some(reason) = refused(&before, &step) {
            failures.push((normal, reason));
            continue;
        }
        verify(&before, mirror(normal), "F", expected);
        q(get(&mut d, "C"), "y", expected[1].next_up(), "m");
        let miss = Model::from_records(d).unwrap();
        assert!(refused(&miss, &step).unwrap().contains("exactly"));
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn a_separate_copy_stores_the_same_skew_image_as_the_hand_calculation() {
    let before = Model::from_records(line([0.; 3], [3., 4., 0.], [-1.4, -4.8, 0.])).unwrap();
    let step = copy(&["first"], &["A", "F"], mirror([1., 2., 0.]));
    for actor in AUTHORS {
        let after = exercise(&before, actor, &step);
        assert_eq!(stored(&after, "F2", ""), [-1.4, -4.8, 0.]);
        assert_eq!(after.get("first2").unwrap().text("to_node"), Some("F2"));
    }
}

#[test]
fn changing_the_normal_scale_or_moving_the_origin_along_the_plane_keeps_the_same_copy() {
    let hand = [8., -6., 0.];
    let before = Model::from_records(line([0.; 3], [10., 0., 0.], hand)).unwrap();
    for exponent in [-30, 0, 510, 1000] {
        let scale = 2_f64.powi(exponent);
        let motion = mirror([scale, 3. * scale, 0.]);
        verify(&before, motion, "F", hand);
    }
    // Why: Both origins lie exactly in the same plane. Subtracting the distant one first loses the whole pipe.
    let far = 2_f64.powi(500);
    verify(
        &before,
        through(mirror([1., 3., 0.]), [3. * far, -far, 0.]),
        "F",
        hand,
    );
}

#[test]
fn skew_joins_keep_the_unit_of_the_active_plane_and_preserve_a_small_coordinate() {
    let a = [0., 0., 7.];
    let f = [10., 0., 7.];
    let c = [8., -6., 7.];
    let mut d = line(a, f, c);
    for (name, p) in [("A", a), ("F", f), ("C", c)] {
        q(get(&mut d, name), "x", p[0], "in");
        q(get(&mut d, name), "y", p[1], "in");
    }
    let model = Model::from_records(d).unwrap();
    let mut motion = mirror([1., 3., 0.]);
    motion["origin"]["unit"] = json!("in");
    verify(&model, motion, "F", c);
    let tiny = 2_f64.powi(-80);
    let hand = [tiny, 1., 0.];
    let before = Model::from_records(line([0.; 3], [1., tiny, 0.], hand)).unwrap();
    verify(&before, mirror([1., -1., 0.]), "F", hand);
}

#[test]
fn a_converted_mirror_uses_the_position_bound_with_no_pivot_allowance() {
    let mut motion = mirror(X);
    motion["origin"]["unit"] = json!("mm");
    let step = joined_copy(motion, "F", "C");
    for (error, allowed) in [(63., true), (64., true), (65., false)] {
        let before =
            Model::from_records(line([0.; 3], X, [-1., error * f64::EPSILON, 0.])).unwrap();
        assert_eq!(
            refused(&before, &step).is_none(),
            allowed,
            "{error} epsilon"
        );
    }
}

#[test]
fn a_mirrored_reducer_keeps_its_join_and_fixed_weight_across_independent_edits() {
    let mut d = branch_run().records().clone();
    vector(get(&mut d, "G"), "", [2., 9., 3.], "m");
    let before = Model::from_records(d).unwrap();
    // Why: Reflection across x = y swaps the first two coordinates and reverses axial parity.
    let mut motion = mirror([1., -1., 0.]);
    motion["origin"]["unit"] = json!("mm");
    let mut step = copy(
        &["AB", "T", "DE", "R"],
        &["A", "B", "C", "D", "E", "F"],
        motion,
    );
    let run = &mut step["arguments"]["run"];
    run["identities"]["F"] = json!("G");
    run["join"] = json!({"source":"F","target":"G"});
    let label = |id, name| {
        json!({"id":"label","operation":"rename_node","arguments":{"target":id,"values":{"name":name}}}).to_string()
    };
    for (actor, other) in [
        (Author::Person, Author::Assistant),
        (Author::Assistant, Author::Person),
    ] {
        let after = exercise(&before, actor, &step);
        assert!(after.get("F2").is_none());
        assert_eq!(after.get("G"), before.get("G"));
        assert_eq!(after.get("FG"), before.get("FG"));
        let body = after.get("R2").unwrap();
        assert_eq!(body.text("from_node"), Some("C2"));
        assert_eq!(body.text("to_node"), Some("G"));
        assert_eq!(stored(&after, "C2", ""), [2., 5., 3.]);
        assert_eq!(stored(&after, "A2", ""), [2., 1., 3.]);
        assert_eq!(stored(&after, "R2", "local_y"), X);
        assert_eq!(stored(&after, "R2", "eccentric_offset"), [0.125, 0., -0.25]);
        let loads = after.get("case").unwrap().list("loads").unwrap();
        for id in ["AB2:force", "AB2:weight"] {
            assert_eq!(loads.iter().filter(|name| *name == id).count(), 1);
            let load = after.get(id).unwrap();
            assert_eq!(load.text("element"), Some("R2"));
            assert_eq!(load.quantity("distance").unwrap().value, 1.5);
            assert_eq!(stored(&after, id, "eccentricity"), [-0.5, 0.25, 0.75]);
        }
        assert_eq!(stored(&after, "AB2:force", "force"), [3., 2., -4.]);
        assert_eq!(stored(&after, "AB2:force", "moment"), [6., -5., -7.]);
        assert_eq!(stored(&after, "AB2:weight", "force"), [0., -8., 0.]);
        // Why: Both actions have the same arm from A2, (-0.5, 5.75, 0.75) m. Only the ordinary force turns.
        assert_eq!(
            root_moment(&after, "AB2:force", "A2"),
            [-18.5, -4.75, -25.25]
        );
        assert_eq!(root_moment(&after, "AB2:weight", "A2"), [6., 0., 4.]);

        let edit = |model: &Model| Editor::new(&OPERATIONS, model.clone(), ()).unwrap();
        let mut history = History::new(edit(&before));
        history.apply(actor, "copy", &step.to_string()).unwrap();
        let mut alone = edit(&before);
        let mut together = edit(&after);
        for (name, travel) in [
            ("Inlet", Travel::UndoStep(1)),
            ("Outlet", Travel::RedoStep(1)),
        ] {
            let change = label("other", name);
            alone.apply(other, name, &change).unwrap();
            together.apply(other, name, &change).unwrap();
            history.apply(other, name, &change).unwrap();
            history.travel(other, "copy history", travel).unwrap();
            let expected = if travel == Travel::UndoStep(1) {
                &alone
            } else {
                &together
            };
            assert_eq!(history.model().stored(), expected.model().stored());
        }
        history
            .apply(other, "dependent", &label("C2", "New connection"))
            .unwrap();
        let saved = history.model().stored().to_owned();
        let steps = json!(history.steps().collect::<Vec<_>>());
        assert!(history
            .travel(actor, "remove", Travel::UndoStep(1))
            .is_err());
        assert_eq!(history.model().stored(), saved);
        assert_eq!(json!(history.steps().collect::<Vec<_>>()), steps);
    }
}

#[test]
fn a_mirror_cannot_discard_a_normal_component_or_use_a_degenerate_normal() {
    let before = Model::from_records(line([0.; 3], X, [-1., 0., 0.])).unwrap();
    for (normal, why) in [
        ([0.; 3], "Degenerate"),
        ([1e-20, 0., 0.], "Degenerate"),
        ([f64::MAX, 1e-100, 0.], "component ratios"),
    ] {
        let step = joined_copy(mirror(normal), "F", "C");
        let reason = refused(&before, &step).unwrap();
        assert!(reason.contains(why), "{reason}");
    }
}

#[test]
fn the_reflected_force_follows_the_copy_and_the_couple_has_the_opposite_parity() {
    let mut d = line([0.; 3], [3., 4., 0.], [-1.4, -4.8, 0.]);
    for (group, unit) in [("force", "N"), ("moment", "N*m")] {
        vector(get(&mut d, "pull"), group, [3., 4., 0.], unit);
    }
    let before = Model::from_records(d).unwrap();
    let motion = mirror([1., 2., 0.]);
    for step in [
        copy(&["first"], &["A", "F"], motion.clone()),
        joined_copy(motion, "F", "C"),
    ] {
        for actor in AUTHORS {
            let after = exercise(&before, actor, &step);
            assert_eq!(stored(&after, "first2:pull", "force"), [-1.4, -4.8, 0.]);
            assert_eq!(stored(&after, "first2:pull", "moment"), [1.4, 4.8, 0.]);
        }
    }
}

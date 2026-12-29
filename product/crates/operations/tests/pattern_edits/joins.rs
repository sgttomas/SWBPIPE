//! Hand comparisons of one transformed action against one occupant of the joint.
use super::*;
use beam::{list, q, text};

fn support(family: &str, axes: &[&str], sense: Option<&str>) -> Record {
    let mut r = guide("incoming", "A");
    text(&mut r, "family", family);
    list(&mut r, "restraints", axes);
    if let Some(sign) = sense {
        text(&mut r, "sense", sign);
    }
    r
}
fn spring(k: f64, unit: &str) -> Record {
    let mut r = support("linear_spring", &["UY"], None);
    text(&mut r, "stiffness_axis", "UY");
    q(&mut r, "spring_stiffness", k, unit);
    r
}
fn snubber(k: Option<f64>) -> Record {
    let mut r = support("snubber", &["UY"], None);
    text(
        &mut r,
        "snubber_response",
        if k.is_some() { "elastic" } else { "rigid" },
    );
    if let Some(k) = k {
        q(&mut r, "snubber_stiffness", k, "N/mm");
    }
    r
}
fn rotation(k: f64) -> Record {
    let mut r = support("linear_spring", &["RY"], None);
    q(&mut r, "rotational_stiffness", k, "N*m/rad");
    r
}
fn gap(g: f64, unit: &str) -> Record {
    let mut r = support("gap", &["UY"], Some("negative"));
    q(&mut r, "gap", g, unit);
    r
}
fn rest(sign: &str) -> Record {
    support("rest", &["UY"], Some(sign))
}
fn slide() -> Record {
    let mut r = support("friction", &["UY"], None);
    q(&mut r, "friction_coefficient", 0.2, "1");
    q(&mut r, "reference_load", 2., "kN");
    r
}

#[test]
fn only_one_support_holding_every_acted_direction_at_least_as_firmly_can_replace_a_copy() {
    let list = catalog();
    let anchor = || support("anchor", &["UX", "UY", "UZ", "RX", "RY", "RZ"], None);
    let y = || support("guide", &["UY"], None);
    let mut hanger = spring(10., "N/mm");
    text(&mut hanger, "family", "variable_spring_hanger");
    beam::list(&mut hanger, "restraints", &[]);
    let mut diagonal = rest("positive");
    beam::list(&mut diagonal, "restraints", &[]);
    for key in ["direction_x", "direction_y", "direction_z"] {
        q(
            &mut diagonal,
            key,
            if key == "direction_z" { 0. } else { 1. },
            "1",
        );
    }
    let mut negative = diagonal.clone();
    text(&mut negative, "sense", "negative");
    for (source, mut occupant, omitted) in [
        (rest("positive"), support("guide", &["UX"], None), false),
        (rest("positive"), rest("positive"), true),
        (rest("negative"), rest("positive"), false),
        (rest("positive"), anchor(), true),
        (anchor(), rest("positive"), false),
        (rest("positive"), rest("both"), true),
        (rest("both"), rest("positive"), false),
        (rest("negative"), spring(10., "N/mm"), false),
        (spring(10., "N/mm"), rest("both"), true),
        (spring(10., "N/mm"), rest("negative"), false),
        (spring(10., "N/mm"), spring(10000., "N/m"), true),
        (spring(10., "N/mm"), spring(9., "N/mm"), false),
        (spring(10., "N/mm"), spring(11., "N/mm"), true),
        (snubber(Some(7.)), snubber(None), true),
        (snubber(None), snubber(Some(7.)), false),
        (snubber(Some(7.)), snubber(Some(6.)), false),
        (snubber(Some(7.)), snubber(Some(8.)), true),
        (rotation(7.), rotation(7.), true),
        (rotation(7.), rotation(6.), false),
        (rotation(7.), y(), false),
        (gap(3., "mm"), gap(0.002, "m"), true),
        (gap(3., "mm"), gap(4., "mm"), false),
        (gap(3., "mm"), rest("positive"), true),
        (gap(3., "mm"), rest("negative"), false),
        (rest("positive"), gap(3., "mm"), false),
        (hanger.clone(), rest("positive"), false),
        (hanger, y(), true),
        (slide(), y(), false),
        (y(), slide(), false),
        (slide(), slide(), true),
        (diagonal.clone(), diagonal.clone(), true),
        (diagonal, negative, false),
    ] {
        let mut d = empty().records().clone();
        occupant.id = "held".into();
        text(&mut occupant, "node", "B");
        d.records.extend([source.clone(), occupant.clone()]);
        let m = Model::from_records(d).unwrap();
        for actor in AUTHORS {
            let (result, receipt) = checked(&list, m.clone(), actor, &once());
            assert_eq!(result.get("held"), Some(&occupant));
            assert_eq!(
                result.get("next:incoming").is_none(),
                omitted,
                "{source:?} against {occupant:?}"
            );
            assert_eq!(
                receipt["selection"].as_array().unwrap().len(),
                1 + usize::from(omitted)
            );
            if omitted {
                assert_eq!(receipt["selection"][1]["retained"], "held");
            }
        }
    }
}

#[test]
fn force_and_moment_must_both_be_covered_by_one_matching_action() {
    let catalogue = catalog();
    for (force, moment, weight, omitted) in [
        (20., 10., false, true),
        (-20., 10., false, false),
        (20., -10., false, false),
        (0., 10., false, false),
        (20., 0., false, false),
        (20., 10., true, false),
    ] {
        let mut d = empty().records().clone();
        let mut action = point("action", "A", 7.);
        q(&mut action, "moment_z", 3., "N*m");
        let mut kept = point("kept", "B", force);
        q(&mut kept, "moment_z", moment, "N*m");
        if weight {
            beam::set(&mut kept, "is_weight", Datum::Flag(true));
        }
        let mut couple = point("couple", "B", 0.);
        q(&mut couple, "moment_z", 3., "N*m");
        d.records
            .extend([action, kept, couple, point("extra", "B", 5.)]);
        list(
            beam::get(&mut d, "case"),
            "loads",
            &["action", "kept", "couple", "extra"],
        );
        let m = Model::from_records(d).unwrap();
        for actor in AUTHORS {
            let (result, receipt) = checked(&catalogue, m.clone(), actor, &once());
            assert_eq!(result.get("next:action").is_none(), omitted);
            if omitted {
                let pair = &receipt["selection"][1];
                assert_eq!(pair["retained"], "kept");
                assert_eq!(
                    pair["omitted_values"]["moment_z"]["value"].as_f64(),
                    Some(3.)
                );
            }
        }
    }
}

#[test]
fn the_join_compares_the_rotated_directions_including_signed_restraints() {
    let catalogue = catalog();
    let mut d = empty().records().clone();
    let mut stop = rest("negative");
    stop.id = "existing".into();
    text(&mut stop, "node", "B");
    let mut incoming = support("rest", &["UX"], Some("negative"));
    incoming.id = "moving".into();
    let mut action = point("action", "A", 0.);
    q(&mut action, "force_x", 3., "N");
    d.records
        .extend([incoming, stop, action, point("other", "B", 15.)]);
    list(beam::get(&mut d, "case"), "loads", &["action", "other"]);
    let mut input = once();
    input["arguments"]["run"]["copies"][0]["transform"] =
        weights::rotate([1., 1., 0.], [0., 0., 1.], 90.);
    let m = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let (made, receipt) = checked(&catalogue, m.clone(), actor, &input);
        assert!(made.get("next:action").is_none() && made.get("next:moving").is_none());
        assert_eq!(
            receipt["selection"][1]["omitted_values"]["restraints"],
            json!(["UY"])
        );
        assert_eq!(receipt["selection"][2]["retained"], "other");
        for (key, want) in [("x", 2.), ("y", 2.), ("z", 0.)] {
            assert!(
                (made.get("tip").unwrap().quantity(key).unwrap().value - want).abs()
                    < 64. * f64::EPSILON * 3.
            );
        }
    }
}

fn bearing_cases() -> Vec<(&'static str, Record, Record, bool, bool)> {
    let mut constant = support("constant_effort_support", &["UY"], None);
    text(&mut constant, "hanger_type", "constant_effort_support");
    q(&mut constant, "constant_load", 50., "N");
    q(&mut constant, "travel", 1., "m");
    text(&mut constant, "source_reference", "Catalogue item");
    let guide_y = || support("guide", &["UY"], None);
    let guide_x = || support("guide", &["UX"], None);
    let mut multi = spring(10., "N/mm");
    list(&mut multi, "restraints", &["UX", "UY"]);
    let mut draft = spring(10., "N/mm");
    draft.fields.remove("spring_stiffness");
    let mut friction = slide();
    q(&mut friction, "reference_load", 50000., "N");
    q(&mut friction, "friction_coefficient", 0.5, "1");
    let mut zero = slide();
    q(&mut zero, "reference_load", 0., "N");
    q(&mut zero, "friction_coefficient", 0., "1");
    let mut strong = slide();
    q(&mut strong, "reference_load", 10., "kN");
    q(&mut strong, "friction_coefficient", 0.4, "1");
    let mut weak = slide();
    q(&mut weak, "reference_load", 10000., "N");
    q(&mut weak, "friction_coefficient", 0.1, "1");
    let mut high_normal = weak.clone();
    q(&mut high_normal, "reference_load", 50., "kN");
    let mut diagonal = rest("positive");
    list(&mut diagonal, "restraints", &[]);
    for (k, n) in [
        ("direction_x", 1.),
        ("direction_y", 1.),
        ("direction_z", 0.),
    ] {
        q(&mut diagonal, k, n, "1");
    }
    let anchor = || support("anchor", &["UX", "UY", "UZ", "RX", "RY", "RZ"], None);
    vec![
        (
            "constant and rest",
            rest("positive"),
            constant.clone(),
            false,
            false,
        ),
        (
            "constant and guide",
            guide_y(),
            constant.clone(),
            false,
            false,
        ),
        (
            "constant and spring",
            spring(10., "N/mm"),
            constant.clone(),
            false,
            false,
        ),
        (
            "constant and snubber",
            snubber(None),
            constant.clone(),
            false,
            false,
        ),
        ("constant bearing", rest("positive"), constant, false, true),
        (
            "snubber and rest",
            rest("positive"),
            snubber(None),
            false,
            false,
        ),
        ("snubber and guide", guide_y(), snubber(None), false, false),
        (
            "snubber and spring",
            spring(5., "N/mm"),
            snubber(Some(10.)),
            false,
            false,
        ),
        (
            "snubber bearing",
            rest("positive"),
            snubber(None),
            false,
            true,
        ),
        (
            "zero-gap bearing",
            rest("positive"),
            gap(0., "mm"),
            false,
            true,
        ),
        ("spring auxiliary restraint", guide_x(), multi, false, true),
        ("inclined anchor", diagonal.clone(), anchor(), true, false),
        (
            "inclined guide",
            diagonal.clone(),
            support("guide", &["UX", "UY"], None),
            true,
            false,
        ),
        (
            "outside guide plane",
            diagonal,
            support("guide", &["UX", "UZ"], None),
            false,
            false,
        ),
        (
            "unknown gap",
            rest("positive"),
            support("gap", &["UY"], Some("negative")),
            false,
            false,
        ),
        ("unknown spring", guide_x(), draft, false, false),
        (
            "unknown snubber",
            guide_x(),
            support("snubber", &["UY"], None),
            false,
            false,
        ),
        ("zero friction", friction, zero, false, false),
        (
            "weaker friction",
            strong.clone(),
            weak.clone(),
            false,
            false,
        ),
        (
            "higher load compensates",
            strong.clone(),
            high_normal.clone(),
            true,
            false,
        ),
        (
            "higher coefficient insufficient",
            high_normal,
            strong.clone(),
            false,
            false,
        ),
        ("stronger friction", weak, strong, true, false),
    ]
}

#[test]
fn active_directions_and_bearing_sources_must_prove_coverage() {
    let catalogue = catalog();
    let mut faults = Vec::new();
    for (case, source, mut held, omit, friction) in bearing_cases() {
        let mut d = empty().records().clone();
        held.id = "stay".into();
        text(&mut held, "node", "B");
        if friction {
            let axis = if source.list("restraints").unwrap() == ["UX"] {
                "UY"
            } else {
                "UX"
            };
            let mut shoe = support("friction", &[axis], None);
            shoe.id = "slide".into();
            text(&mut shoe, "normal_support", "incoming");
            q(&mut shoe, "friction_coefficient", 0.25, "1");
            d.records.push(shoe);
        }
        d.records.extend([source, held]);
        let m = Model::from_records(d).unwrap();
        for actor in AUTHORS {
            let mut e = Editor::new(&catalogue, m.clone(), ()).unwrap();
            if let Err(why) = e.apply(actor, "pattern", &once().to_string()) {
                faults.push(format!("{case}: {why}"));
                continue;
            }
            let made = e.model();
            if made.get("next:incoming").is_none() != omit {
                faults.push(format!("{case}: wrong omission"));
            }
            if friction {
                if made.get("next:slide").unwrap().text("normal_support") != Some("next:incoming") {
                    faults.push(format!("{case}: invalid normal"));
                }
                let update = json!({"id":"adjust","operation":"update_support","arguments":{"target":"next:slide","record":"support","values":{"friction_coefficient":{"value":0.35,"unit":"1"}}}});
                if let Err(why) = e.check(actor, "verify", &update.to_string()) {
                    faults.push(format!("{case}: {why}"));
                }
            }
            if faults.is_empty() {
                checked(&catalogue, m.clone(), actor, &once());
            }
        }
    }
    assert!(faults.is_empty(), "{faults:?}");
}

#[test]
fn an_inclined_reaction_rotated_onto_an_anchor_is_covered() {
    let catalogue = catalog();
    let mut d = empty().records().clone();
    let mut action = support("rest", &[], Some("positive"));
    for (key, v) in [
        ("direction_x", 1.),
        ("direction_y", 0.),
        ("direction_z", 0.),
    ] {
        q(&mut action, key, v, "1");
    }
    let mut held = support("anchor", &["UX", "UY", "UZ", "RX", "RY", "RZ"], None);
    held.id = "anchor".into();
    text(&mut held, "node", "B");
    d.records.extend([action, held]);
    let m = Model::from_records(d).unwrap();
    let mut edit = once();
    edit["arguments"]["run"]["copies"][0]["transform"] =
        weights::rotate([1., 1. + 2f64.sqrt(), 0.], [0., 0., 1.], 45.);
    for actor in AUTHORS {
        let (after, _) = checked(&catalogue, m.clone(), actor, &edit);
        assert!(after.get("next:incoming").is_none());
    }
}

#[test]
fn the_nodal_moment_includes_the_signed_force_arm_in_common_units() {
    let catalogue = catalog();
    for (applied, existing, omit) in [
        (0., 0., false),
        (0., 50., true),
        (0., -50., false),
        (-50., 0., true),
        (-100., -1., true),
    ] {
        let mut d = empty().records().clone();
        let mut p = point("action", "A", 100.);
        for (key, n) in [
            ("eccentricity_x", 500.),
            ("eccentricity_y", 0.),
            ("eccentricity_z", 0.),
        ] {
            q(&mut p, key, n, "mm");
        }
        if applied != 0. {
            q(&mut p, "moment_z", applied, "N*m");
        }
        let mut held = point("kept", "B", 100.);
        if existing != 0. {
            q(&mut held, "moment_z", existing, "N*m");
        }
        d.records.extend([p, held]);
        list(beam::get(&mut d, "case"), "loads", &["action", "kept"]);
        let m = Model::from_records(d).unwrap();
        for actor in AUTHORS {
            let (after, _) = checked(&catalogue, m.clone(), actor, &once());
            assert_eq!(
                after.get("next:action").is_none(),
                omit,
                "{applied} + 50 versus {existing}"
            );
        }
    }
}

#[test]
fn repeat_needs_each_member_identity() {
    let catalogue = catalog();
    let mut edit = once();
    edit["arguments"]["run"]["range"] = json!({"kept":{"name":"Line","text":"West"}});
    for actor in AUTHORS {
        assert!(reject(&catalogue, empty(), actor, &edit).contains("explicit member identities"));
    }
}

#[test]
fn reaction_friction_needs_the_same_usable_bearing_and_at_least_the_same_coefficient() {
    let catalogue = catalog();
    for (source, mu, omit) in [
        ("stay", 0.15, false),
        ("stay", 0.2, true),
        ("stay", 0.3, true),
        ("other", 0.3, false),
        ("fixed", 0.3, false),
    ] {
        let mut d = empty().records().clone();
        let mut shoe = slide();
        shoe.id = "shoe".into();
        list(&mut shoe, "restraints", &["UX"]);
        shoe.fields.remove("reference_load");
        text(&mut shoe, "normal_support", "incoming");
        let mut held = shoe.clone();
        held.id = "held".into();
        text(&mut held, "node", "B");
        q(&mut held, "friction_coefficient", mu, "1");
        if source == "fixed" {
            held.fields.remove("normal_support");
            q(&mut held, "reference_load", 5000., "N");
        } else {
            text(&mut held, "normal_support", source);
        }
        let mut anchor = guide("anchor", "B");
        list(
            &mut anchor,
            "restraints",
            &["UX", "UY", "UZ", "RX", "RY", "RZ"],
        );
        d.records.extend([
            shoe,
            held,
            guide("incoming", "A"),
            anchor,
            guide("stay", "B"),
            guide("other", "B"),
        ]);
        let before = Model::from_records(d).unwrap();
        for actor in AUTHORS {
            let (after, receipt) = checked(&catalogue, before.clone(), actor, &once());
            assert!(after.get("next:incoming").is_none());
            assert_eq!(after.get("next:shoe").is_none(), omit);
            if omit {
                assert_eq!(
                    receipt["selection"][1]["omitted_values"]["normal_support"],
                    "stay"
                );
            } else {
                assert_eq!(
                    after.get("next:shoe").unwrap().text("normal_support"),
                    Some("stay")
                );
            }
        }
    }
}

#[test]
fn independent_occupants_and_mismatched_case_states_cannot_supply_coverage() {
    let catalogue = catalog();
    for state in [
        "separate",
        "locked",
        "left_out",
        "unknown",
        "override",
        "as_designed",
    ] {
        let mut d = empty().records().clone();
        let mut incoming = guide("incoming", "A");
        if state == "separate" {
            list(&mut incoming, "restraints", &["UX", "UY"]);
            let mut first = guide("other", "B");
            list(&mut first, "restraints", &["UX"]);
            d.records.push(first);
        } else {
            let mut choice = beam::row("support_choice", "setting");
            text(&mut choice, "case", "case");
            text(&mut choice, "support", "stay");
            match state {
                "unknown" => {}
                "override" => {
                    text(&mut choice, "behaviour", "as_designed");
                    beam::set(&mut choice, "friction_override", Datum::Flag(false));
                }
                _ => text(&mut choice, "behaviour", state),
            }
            d.records.push(choice);
        }
        d.records.extend([incoming, guide("stay", "B")]);
        let before = Model::from_records(d).unwrap();
        for actor in AUTHORS {
            let (after, _) = checked(&catalogue, before.clone(), actor, &once());
            assert_eq!(
                after.get("next:incoming").is_none(),
                state == "as_designed",
                "{state}"
            );
        }
    }
}

#[test]
fn a_mirror_reverses_the_moment_arm_and_keeps_an_uncovered_case() {
    let catalogue = catalog();
    let mut edit = once();
    edit["arguments"]["run"]["copies"][0]["transform"] =
        weights::mirror([1., 0., 0.], [1., 0., 0.]);
    for actor in AUTHORS {
        let mut d = empty().records().clone();
        let mut p = point("action", "A", 100.);
        for (key, n) in [
            ("eccentricity_x", 0.5),
            ("eccentricity_y", 0.),
            ("eccentricity_z", 0.),
        ] {
            q(&mut p, key, n, "m");
        }
        let mut held = point("held", "B", 10.);
        q(&mut held, "moment_z", -150., "N*m");
        let mut other = beam::row("case", "other");
        list(&mut other, "pressure_regions", &[]);
        list(&mut other, "loads", &["action", "opposite"]);
        let mut opposite = point("opposite", "B", 100.);
        q(&mut opposite, "moment_z", 50., "N*m");
        list(beam::get(&mut d, "case"), "loads", &["action", "held"]);
        d.records.extend([p, held, opposite, other]);
        let (after, _) = checked(&catalogue, Model::from_records(d).unwrap(), actor, &edit);
        assert_eq!(
            after.get("case").unwrap().list("loads").unwrap(),
            ["action", "held", "next:held"]
        );
        assert!(after
            .get("other")
            .unwrap()
            .list("loads")
            .unwrap()
            .contains(&"next:action".into()));
        assert_eq!(
            after
                .get("next:action")
                .unwrap()
                .quantity("eccentricity_x")
                .unwrap()
                .value,
            -0.5
        );
    }
}

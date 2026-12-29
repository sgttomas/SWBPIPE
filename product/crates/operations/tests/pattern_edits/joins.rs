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

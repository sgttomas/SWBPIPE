//! Invented records with deliberate differences, including otherwise identical siblings.
mod support;
use support::*;
use swbpipe_model_audit::{Warning, repeated_component_weights};
use swbpipe_model_records::model::{Model, Record};

fn check(records: Vec<Record>, expected: &[&[&str]]) {
    let mut data = model(records);
    for _ in 0..2 {
        let before = data.stored().to_owned();
        let warnings = repeated_component_weights(&data);
        let mut got = Vec::new();
        for Warning::RepeatedComponentWeight { components } in &warnings {
            for id in components {
                assert!(data.get(id).unwrap().quantity("component_weight").is_some());
            }
            got.push(components.as_slice());
        }
        got.sort_unstable();
        assert_eq!(got, expected);
        assert_eq!(data.stored(), before);
        let mut reversed = Model::open(&before).unwrap().records().clone();
        reversed.records.reverse();
        data = Model::from_records(reversed).unwrap();
    }
}

fn valve(id: &str) -> Record {
    component("valve", id, 4., "kN")
}

#[test]
fn a_known_kind_alone_is_enough_even_across_source_files() {
    let mut b = component("flange", "B", 4000., "N");
    let source = &mut b
        .fields
        .get_mut("component_weight")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source;
    source.origin = imported("Second.pcf", "item-9");
    check(
        vec![
            valve("A"),
            b,
            valve("D"),
            row("flange", "unweighed"),
            component("unclassified", "unknown", 4., "kN"),
        ],
        &[&["A", "B", "D"]],
    );
}

#[test]
fn only_the_weights_own_entered_origin_counts() {
    let mut r = component("tee", "B", 4., "kN");
    r.source.origin = imported("Invented.pcf", "B");
    quantity(&mut r, "component_weight", 4., "kN");
    let mut pipe = row("pipe", "P");
    quantity(&mut pipe, "imported_weight", 4., "N/m");
    pipe.fields
        .get_mut("imported_weight")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source
        .origin = imported("Invented.pcf", "P");
    check(vec![valve("A"), r, pipe], &[]);
}

#[test]
fn component_mass_never_compares_with_force_or_weight_per_length() {
    check(
        vec![
            component("valve", "a", 1., "kg"),
            component("flange", "b", 1., "N"),
            component("cap", "c", 9.80665, "N"),
            component("valve", "d", 1., "lb"),
        ],
        &[],
    );
    check(
        vec![
            component("tee", "a", 0.45359237, "kg"),
            component("flange", "b", 1., "lb"),
            component("tee", "c", 1., "lbf"),
            component("bend", "d", 4.4482216152605, "N"),
        ],
        &[&["a", "b"], &["c", "d"]],
    );
}

#[test]
fn a_changed_weight_in_the_same_unit_is_a_different_value() {
    check(
        vec![valve("A"), component("flange", "B", 4_f64.next_up(), "kN")],
        &[],
    );
    check(
        vec![valve("A"), component("flange", "B", 3999.999, "N")],
        &[],
    );
}

fn section(id: &str, outer: f64, unit: &str) -> Record {
    let mut row = row("section", id);
    quantity(&mut row, "outside_diameter", outer, unit);
    row
}

fn attached(id: &str, section_id: &str) -> Record {
    let mut r = valve(id);
    text(&mut r, "section", section_id);
    r
}

#[test]
fn different_diameters_warn_but_equivalent_or_missing_ones_do_not() {
    let records = vec![
        attached("A", "S"),
        attached("B", "T"),
        valve("unknown"),
        section("S", 1., "ft"),
        section("T", 304.8, "mm"),
    ];
    check(records.clone(), &[]);
    let mut changed = records;
    changed.extend([attached("C", "U"), section("U", 10., "in")]);
    check(changed, &[&["A", "B", "C"]]);
}

fn ends(id: &str, labels: &[Option<(&str, &str)>], reverse: bool) -> Vec<Record> {
    let mut valve = valve(id);
    let mut records = Vec::new();
    for (i, label) in labels.iter().enumerate() {
        let mut end = row("end", &format!("{id}-{i}"));
        if let Some((size, system)) = label {
            text(&mut end, "nominal_size", size);
            text(&mut end, "nominal_system", system);
        }
        if reverse {
            text(&mut end, "element", id);
        }
        records.push(end);
    }
    if !reverse {
        let ids: Vec<_> = records.iter().map(|end| end.id.as_str()).collect();
        list(&mut valve, "ends", &ids);
    }
    records.push(valve);
    records
}

#[test]
fn end_labels_compare_in_the_recorded_system_without_turning_them_into_lengths() {
    let a = ends("A", &[Some(("2 1/2", "inch")), Some(("6", "inch"))], false);
    let b = ends("B", &[Some(("6.00", "inch")), Some(("2.5", "inch"))], true);
    let c = ends("C", &[Some(("65", "mm")), Some(("150", "mm"))], false);
    let d = ends("D", &[Some(("4", "inch")), Some(("6", "inch"))], true);
    check([a.clone(), b.clone(), c.clone()].concat(), &[]);
    check([a, b, c, d].concat(), &[&["A", "B", "D"]]);
}

#[test]
fn incomplete_data_must_prove_a_difference_against_a_specific_peer() {
    let inch = |x| Some((x, "inch"));
    let a = ends("A", &[inch("4"), inch("6")], false);
    let b = ends("B", &[inch("4"), None], false);
    let c = ends("C", &[None, inch("8")], true);
    check([a.clone(), b.clone()].concat(), &[]);
    check([b.clone(), c.clone()].concat(), &[]);
    check([a, b, c].concat(), &[&["A", "C"]]);
}

#[test]
fn section_labels_differ_without_any_diameter_and_can_be_the_only_evidence() {
    let mut s = row("section", "S");
    let mut t = row("section", "T");
    for section in [&mut s, &mut t] {
        text(section, "nominal_system", "mm");
        text(section, "nominal_size", "100");
    }
    let pair = vec![attached("A", "S"), attached("B", "T")];
    check([pair.clone(), vec![s.clone(), t.clone()]].concat(), &[]);
    text(&mut t, "nominal_size", "125");
    check([pair, vec![s, t]].concat(), &[&["A", "B"]]);
}

#[test]
fn a_separate_unresolved_pipe_weight_does_not_hide_a_component_warning() {
    let mut pipe = row("pipe", "P");
    quantity(&mut pipe, "section_weight", 12., "N/m");
    quantity(&mut pipe, "imported_weight", 15., "N/m");
    check(
        vec![pipe, valve("A"), component("flange", "B", 4., "kN")],
        &[&["A", "B"]],
    );
}

#[test]
fn a_label_and_an_outside_diameter_are_never_compared_with_each_other() {
    let mut data = ends("A", &[Some(("6", "inch"))], false);
    data.extend([attached("B", "T"), section("T", 3., "in")]);
    check(data, &[]);
}

#[test]
fn a_neighbouring_value_needs_its_own_match_on_both_weight_and_properties() {
    let other = component("flange", "C", 4_f64.next_up(), "kN");
    let unknown = component("unclassified", "B", 4000., "N");
    check(vec![valve("A"), unknown, other.clone()], &[]);
    let peer = component("valve", "B", 4000., "N");
    check(vec![valve("A"), peer, other], &[&["B", "C"]]);
}

#[test]
fn rounding_to_zero_does_not_turn_a_nonzero_weight_into_a_match() {
    let small = component("flange", "C", f64::from_bits(1), "lb");
    check(
        vec![
            component("valve", "A", 0., "kg"),
            component("tee", "B", 0., "lb"),
            small,
        ],
        &[&["A", "B"]],
    );
}

#[test]
fn conversion_overflow_does_not_separate_matching_weights_or_join_a_larger_one() {
    for (value, unit) in [
        ((f64::MAX / 1000.).next_up(), "kN"),
        (4.041_374_936_660_025_7e307, "lbf"),
    ] {
        check(
            vec![
                component("valve", "A", f64::MAX, "N"),
                component("tee", "B", f64::MAX, "kN"),
                component("flange", "C", value, unit),
            ],
            &[&["A", "C"]],
        );
    }
}

#[test]
fn very_small_cross_unit_matches_use_the_original_inputs() {
    check(
        vec![
            component("valve", "A", 2.225_073_858_506_721_6e-308, "N"),
            component("flange", "B", 5.002_165_024_496_914e-309, "lbf"),
        ],
        &[&["A", "B"]],
    );
}

#[test]
fn tee_sizes_keep_multiplicity_but_do_not_count_the_same_end_twice() {
    let tee = |id, sizes: [&str; 3]| {
        let mut rows = ends(id, &sizes.map(|s| Some((s, "inch"))), false);
        rows[3].kind = "tee".into();
        rows
    };
    let mut a = tee("A", ["4", "6", "6"]);
    text(&mut a[0], "element", "A");
    let b = tee("B", ["6", "6", "4"]);
    let c = tee("C", ["6", "4", "4"]);
    check([a.clone(), b.clone()].concat(), &[]);
    check([a, b, c].concat(), &[&["A", "B", "C"]]);
}

#[test]
fn sections_at_a_branch_and_at_either_end_of_a_reducer_supply_diameters() {
    let mut a = component("tee", "A", 4., "kN");
    let mut b = component("tee", "B", 4., "kN");
    text(&mut a, "branch_section", "small");
    text(&mut b, "branch_section", "large");
    let sizes = vec![section("small", 100., "mm"), section("large", 200., "mm")];
    check([sizes.clone(), vec![a, b]].concat(), &[&["A", "B"]]);

    let mut r = component("reducer", "R", 4., "kN");
    text(&mut r, "section", "large");
    text(&mut r, "outlet_section", "small");
    let mut s = component("reducer", "S", 4000., "N");
    text(&mut s, "section", "small");
    quantity(&mut s, "outlet_outside_diameter", 0.2, "m");
    check([sizes.clone(), vec![r.clone(), s.clone()]].concat(), &[]);
    quantity(&mut s, "outlet_outside_diameter", 0.3, "m");
    check([sizes, vec![r, s]].concat(), &[&["R", "S"]]);
}

fn check_partial_reducer(sizes: Vec<Record>) {
    for (from, to) in [("small", "large"), ("large", "small")] {
        let mut r = component("reducer", "R", 4., "kN");
        text(&mut r, "section", from);
        text(&mut r, "outlet_section", to);
        for kind in ["unclassified", "reducer"] {
            let mut u = component(kind, "U", 4., "kN");
            text(&mut u, "section", "small");
            check([sizes.clone(), vec![r.clone(), u.clone()]].concat(), &[]);
            text(&mut u, "section", "different");
            check([sizes.clone(), vec![r.clone(), u]].concat(), &[&["R", "U"]]);
        }
    }
}

#[test]
fn an_unclassified_section_may_match_either_reducer_diameter() {
    check_partial_reducer(vec![
        section("small", 100., "mm"),
        section("large", 200., "mm"),
        section("different", 300., "mm"),
    ]);
}

#[test]
fn an_unclassified_section_may_match_either_nominal_size_of_a_reducer() {
    let nominal = |id, label| {
        let mut s = row("section", id);
        text(&mut s, "nominal_system", "inch");
        text(&mut s, "nominal_size", label);
        s
    };
    check_partial_reducer(vec![
        nominal("small", "4"),
        nominal("large", "6"),
        nominal("different", "8"),
    ]);
}

#[test]
fn padding_around_a_label_or_fraction_separator_is_insignificant() {
    for (left, right) in [("2 - 1/2", "2-1/2"), ("Special A", " Special A ")] {
        check(
            [
                ends("A", &[Some((left, "inch"))], true),
                ends("B", &[Some((right, "inch"))], false),
            ]
            .concat(),
            &[],
        );
    }
}

#[test]
fn closed_end_references_and_unusual_nominal_labels_are_preserved() {
    let cap = |id: &str, size: &str| {
        let mut c = component("cap", id, 4., "kN");
        let mut end = row("end", &format!("{id}-closed"));
        text(&mut c, "closed_end", &end.id);
        text(&mut end, "nominal_size", size);
        text(&mut end, "nominal_system", "inch");
        vec![c, end]
    };
    check(
        [cap("A", "2-1/2"), cap("B", "5/2"), cap("C", "02.500")].concat(),
        &[],
    );
    check([cap("A", "Special A"), cap("B", "Special A")].concat(), &[]);
    check(
        [cap("A", "Special A"), cap("B", "Special B")].concat(),
        &[&["A", "B"]],
    );
}

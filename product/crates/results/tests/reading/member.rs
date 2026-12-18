use super::*;

const BENDING: &str = "element_local_bending_moment_y";

fn action(case: &str, initial: f64) -> Row {
    let mut row = kinds().get(BENDING).unwrap().example.clone();
    row.id = format!("{case}-moment");
    row.basis_ref = Some(Basis::new("load_case", case));
    row.value = Some(initial);
    row.metadata = Some(Metadata {
        component: "My".into(),
        coordinate_system: "member".into(),
        location: "i".into(),
        basis: "pipe-section".into(),
        sign_convention: "On the increasing station face".into(),
    });
    row
}

fn piece(end_m: f64, controls: [f64; 3]) -> MemberSpan {
    MemberSpan { end_m, controls }
}

#[test]
fn a_field_keeps_the_smaller_distance_to_either_end_of_a_span() {
    let mut data = table(vec![action("limits", 0.)], ("solve", "state", 7));
    data.retain_member_basis(
        0,
        10.,
        Box::new([piece(3., [0., 1.5, 0.]), piece(10., [0., -3.5, 0.])]),
    )
    .unwrap();
    let field = data.member_basis(0).unwrap();
    // Why: The laws x(3-x)/3 and -(x-3)(10-x)/7 are small but nonzero next to their roots.
    for x in [
        f64::EPSILON,
        3_f64.next_down(),
        3_f64.next_up(),
        10_f64.next_down(),
    ] {
        let expected = if x < 3. {
            x * (3. - x) / 3.
        } else {
            -(x - 3.) * (10. - x) / 7.
        };
        for side in [StationSide::Left, StationSide::Right] {
            let value = field.at(x, side).unwrap();
            assert!(
                (value - expected).abs() <= 4. * f64::EPSILON * expected.abs(),
                "at {x}: {value:e} vs {expected:e}"
            );
        }
    }
}

#[test]
fn rounding_cannot_take_a_blend_outside_the_controls() {
    for sign in [1., -1.] {
        let mut data = table(vec![action("large", 0.)], ("solve", "state", 7));
        let high = f64::MAX;
        let low = high.next_down();
        data.retain_member_basis(
            0,
            0.8,
            Box::new([
                piece(0.3, [0.; 3]),
                piece(0.8, [sign * high, sign * low, sign * high]),
            ]),
        )
        .unwrap();
        let field = data.member_basis(0).unwrap();
        let value = field.at(0.4, StationSide::Right).unwrap();
        assert!((low..=high).contains(&(sign * value)));
    }
}

#[test]
fn a_field_must_identify_the_case_component_frame_and_sign() {
    let mut local = action("wind", 2.);
    local.metadata.as_mut().unwrap().coordinate_system = "element_local".into();
    let mut global = kinds()
        .get("element_global_end_force_v1")
        .unwrap()
        .example
        .clone();
    global.value = Some(2.);
    global.basis_ref = Some(Basis::new("combination", "wind + weight"));
    global.metadata = Some(Metadata {
        component: "Fz".into(),
        coordinate_system: "global".into(),
        location: "end_i".into(),
        basis: "rotated_from_published_element_local_end_actions_v1".into(),
        sign_convention: "Node acting on member in positive model Z at end i".into(),
    });
    let accepts = |row: Row| {
        let mut data = table(vec![row], ("solve", "state", 1));
        data.retain_member_basis(0, 3., Box::new([piece(3., [2.; 3])]))
            .is_ok()
    };
    assert!(accepts(local.clone()));
    assert!(accepts(global.clone()));
    let mut wrong = local.clone();
    wrong.basis_ref = Some(Basis::new("support", "wind"));
    assert!(!accepts(wrong));
    let mut wrong = global.clone();
    wrong.basis_ref = Some(Basis::new("load_case", " \u{feff} "));
    assert!(!accepts(wrong));
    let mut wrong = local.clone();
    wrong.entity_ref = "\u{feff}".into();
    assert!(!accepts(wrong));
    for row in [&local, &global] {
        let mut wrong = row.clone();
        wrong.metadata = None;
        let mut data = table(vec![wrong], ("solve", "state", 1));
        assert_eq!(
            data.retain_member_basis(0, 3., Box::new([piece(3., [2.; 3])]))
                .unwrap_err(),
            "Missing member field metadata"
        );
        for field in [
            "component",
            "coordinate_system",
            "location",
            "basis",
            "sign_convention",
        ] {
            for missing in ["", " TBD ", "\u{feff}", "\u{feff}tbd "] {
                let mut wrong = serde_json::to_value(row).unwrap();
                wrong["metadata"][field] = missing.into();
                assert!(
                    !accepts(serde_json::from_value(wrong).unwrap()),
                    "{field} {missing:?}"
                );
            }
        }
    }
    local.metadata.as_mut().unwrap().coordinate_system = "global".into();
    assert!(!accepts(local));
    global.metadata.as_mut().unwrap().coordinate_system = "member".into();
    assert!(!accepts(global));
}

#[test]
fn resolved_extremes_and_unitless_reviews_cannot_replace_signed_operands() {
    for kind in [
        "curved_bend_macro_element_review",
        "element_local_normal_stress_extreme",
        "element_local_transverse_shear_stress_maximum",
        "pipe_elastic_normal_stress_maximum_v2",
    ] {
        let mut row = kinds().get(kind).unwrap().example.clone();
        row.basis_ref = Some(Basis::new("load_case", "case"));
        row.metadata = action("case", 1.).metadata;
        row.metadata.as_mut().unwrap().basis = "nominal".into();
        let value = row.value.unwrap();
        let mut data = table(vec![row], ("solve", "state", 1));
        assert!(
            data.retain_member_basis(0, 1., Box::new([piece(1., [value; 3])]))
                .is_err(),
            "{kind}"
        );
    }
}

#[test]
fn a_signed_member_length_is_not_a_force_moment_or_stress_operand() {
    let mut declaration = serde_json::to_value(kinds().get(BENDING).unwrap()).unwrap();
    declaration["kind"] = "test_extension".into();
    declaration["label"] = "Axial extension".into();
    declaration["sign"] = "Positive in extension along member X".into();
    declaration["units"] = serde_json::json!({"m":{"dimension":"length","family":"displacement"}});
    declaration["example"]["kind"] = declaration["kind"].clone();
    declaration["example"]["unit"] = "m".into();
    let registry = Kinds::from_resources([declaration.to_string()]).unwrap();
    let mut row = registry.get("test_extension").unwrap().example.clone();
    row.metadata = Some(Metadata {
        component: "extension".into(),
        coordinate_system: "member".into(),
        location: "end_i".into(),
        basis: "relative motion".into(),
        sign_convention: "Positive in extension along member X".into(),
    });
    let initial = row.value.unwrap();
    let mut builder = Builder::new(1).unwrap();
    builder.push(row).unwrap();
    let mut data = Held::new(
        Identity {
            solve: "s".into(),
            state: "m".into(),
            revision: 1,
        },
        Frame::open(builder.finish().unwrap()).unwrap(),
        Arc::new(registry),
    )
    .unwrap();
    assert!(data.page(&page()).is_ok());
    assert!(data
        .retain_member_basis(0, 1., Box::new([piece(1., [initial; 3])]))
        .is_err());
}

#[test]
fn a_member_field_must_match_one_end_and_length_and_cannot_be_replaced() {
    let mut tip = action("second", 7.);
    tip.metadata.as_mut().unwrap().location = "end_j".into();
    let mut interior = action("third", 1.);
    interior.metadata.as_mut().unwrap().location = "midspan".into();
    let mut data = table(
        vec![action("first", 4.), tip, interior],
        ("source", "state", 8),
    );
    let spans = || Box::new([piece(1., [4., 2., 1.]), piece(3., [1., 5., 7.])]);
    assert!(data.member_basis(3).is_err());
    assert_eq!(
        data.member_basis(0).unwrap_err(),
        "No field held for this row"
    );
    for length in [0., 2., 4., f64::NAN, f64::INFINITY] {
        assert!(data.retain_member_basis(0, length, spans()).is_err());
    }
    let mut wrong = spans();
    wrong[0].controls[0] = 999.;
    assert!(data.retain_member_basis(0, 3., wrong).is_err());
    let mut wrong = spans();
    wrong[1].controls[2] = -7.;
    assert!(data.retain_member_basis(1, 3., wrong).is_err());
    assert!(data.retain_member_basis(2, 3., spans()).is_err());
    data.retain_member_basis(0, 3., spans()).unwrap();
    let mut different = spans();
    different[0].controls[1] = -1.;
    assert!(data.retain_member_basis(0, 3., different).is_err());
    data.retain_member_basis(1, 3., spans()).unwrap();
    assert_eq!(data.member_basis(0).unwrap().spans()[0].controls[1], 2.);
    assert_eq!(
        data.member_basis(1).unwrap().at(3., StationSide::Left),
        Some(7.)
    );
}

#[test]
fn two_operands_remain_readable_at_common_stations_and_both_sides_of_a_jump() {
    use StationSide::{Left, Right};
    let a = action("first", 4.0);
    let b = action("second", 1.0);
    let mut data = table(
        vec![a.clone(), b.clone()],
        ("original-solve", "state-A", 17),
    );
    // Why: The independent laws 4 - 5x + 2x² then 4x - 11 expose a jump at 2 m where 1 + x stays continuous.
    let spans = Box::new([piece(2., [4., -1., 2.]), piece(4., [-3., 1., 5.])]);
    let address = spans.as_ptr();
    let before = data.bytes();
    let added = std::mem::size_of_val(&*spans);
    data.retain_member_basis(0, 4., spans).unwrap();
    assert_eq!(data.bytes(), before + added);
    data.retain_member_basis(1, 4., Box::new([piece(4., [1., 3., 5.])]))
        .unwrap();
    let first = data.member_basis(0).unwrap();
    let second = data.member_basis(1).unwrap();
    assert_eq!(address, first.spans().as_ptr());
    assert_eq!(first.spans().len(), 2);
    assert_eq!(first.spans()[0].controls, [4., -1., 2.]);
    for (field, source) in [(&first, a), (&second, b)] {
        assert!(std::ptr::eq(field.identity(), data.identity()));
        assert_eq!(field.section(), Section::NotApplicable);
        assert_eq!(field.source().unwrap().row, source);
        assert_eq!(field.declaration().kind, BENDING);
        assert_eq!(field.declaration().axes, "member");
        assert_eq!(field.declaration().combine, Combination::SignedComponent);
        assert_eq!(field.source().unwrap().row.unit, "N*m");
        assert_eq!(
            field.source().unwrap().row.metadata.as_ref().unwrap().basis,
            "pipe-section"
        );
    }
    let expected = [
        (0., Right, 4., 1.),
        (0.5, Left, 2., 1.5),
        (1.25, Right, 0.875, 2.25),
        (2., Left, 2., 3.),
        (2., Right, -3., 3.),
        (3.25, Left, 2., 4.25),
        (4., Left, 5., 5.),
    ];
    for (x, side, left_case, right_case) in expected {
        assert_eq!(first.at(x, side), Some(left_case), "{x} {side:?}");
        assert_eq!(second.at(x, side), Some(right_case), "{x} {side:?}");
    }
    // Why: Endpoints, a constant peak and exchanged limits can each hide an incorrect field.
    for wrong in [
        vec![piece(4., [4., 4.5, 5.])],
        vec![piece(4., [5.; 3])],
        vec![piece(2., [4., -1., -3.]), piece(4., [2., 1., 5.])],
    ] {
        let mut altered = table(
            vec![action("first", wrong[0].controls[0])],
            ("original-solve", "state-A", 17),
        );
        altered
            .retain_member_basis(0, 4., wrong.into_boxed_slice())
            .unwrap();
        let field = altered.member_basis(0).unwrap();
        assert!(expected
            .iter()
            .any(|&(x, side, want, _)| field.at(x, side) != Some(want)));
    }
    for (x, side) in [
        (0., Left),
        (4., Right),
        (-0.1, Right),
        (4.1, Left),
        (f64::NAN, Left),
        (f64::INFINITY, Left),
        (f64::NEG_INFINITY, Right),
    ] {
        assert_eq!(first.at(x, side), None);
    }
    assert_eq!(first.at(2_f64.next_down(), Right).unwrap().signum(), 1.);
    assert_eq!(first.at(2_f64.next_up(), Left).unwrap().signum(), -1.);
}

#[test]
fn a_short_first_span_keeps_a_constant_even_at_the_smallest_binary64_step() {
    let tiny = f64::from_bits(1);
    let mut data = table(vec![action("short", tiny)], ("short", "state", 3));
    data.retain_member_basis(
        0,
        0.5,
        Box::new([piece(0.25, [tiny; 3]), piece(0.5, [-tiny; 3])]),
    )
    .unwrap();
    let field = data.member_basis(0).unwrap();
    for side in [StationSide::Left, StationSide::Right] {
        assert_eq!(field.at(0.125, side), Some(tiny));
        assert_eq!(field.at(0.375, side), Some(-tiny));
    }
    assert_eq!(field.at(0.25, StationSide::Left), Some(tiny));
    assert_eq!(field.at(0.25, StationSide::Right), Some(-tiny));
}

#[test]
fn a_field_needs_the_published_section_and_a_named_member_and_case() {
    let mut stress = action("one", 4.);
    stress.kind = "element_local_bending_normal_stress_y".into();
    stress.unit = "MPa".into();
    stress.metadata.as_mut().unwrap().basis = "nominal".into();
    let mut changed = stress.clone();
    let mut rows = vec![stress.clone()];
    changed.entity_ref = " ".into();
    rows.push(changed);
    let mut changed = stress.clone();
    changed.basis_ref = Some(Basis::new("load_case", " "));
    rows.push(changed);
    let mut changed = stress.clone();
    changed.metadata.as_mut().unwrap().basis = " ".into();
    rows.push(changed);
    let mut changed = stress.clone();
    changed.metadata = None;
    rows.push(changed);
    let mut data = table(rows, ("solve", "state", 1));
    let spans = || Box::new([piece(2., [4., 0., -4.])]);
    data.retain_member_basis(0, 2., spans()).unwrap();
    let field = data.member_basis(0).unwrap();
    assert_eq!(field.source().unwrap().row, stress);
    assert_eq!(field.declaration().section, Section::PublishedBasis);
    assert_eq!(field.section(), Section::Nominal);
    assert_eq!(field.at(1., StationSide::Left), Some(0.));
    for index in 1..5 {
        assert!(
            data.retain_member_basis(index, 2., spans()).is_err(),
            "{index}"
        );
    }
}

#[test]
fn the_section_belongs_to_the_operand_at_every_station() {
    let kind = "element_local_bending_normal_stress_y";
    let retain = |section, basis: &str| {
        let mut declaration = serde_json::to_value(kinds().get(kind).unwrap()).unwrap();
        declaration["section"] = serde_json::to_value(section).unwrap();
        let resources = Kinds::from_resources([declaration.to_string()]).unwrap();
        let mut row = action("weight", 0.);
        row.kind = kind.into();
        row.unit = "MPa".into();
        let metadata = row.metadata.as_mut().unwrap();
        metadata.component = "bending_normal_stress_y".into();
        metadata.coordinate_system = "pipe_section".into();
        metadata.basis = basis.into();
        metadata.sign_convention = "Positive normal stress is tension".into();
        let mut builder = Builder::new(1).unwrap();
        builder.push(row).unwrap();
        let frame = Frame::open(builder.finish().unwrap()).unwrap();
        let mut data = Held::new(
            Identity {
                solve: "s".into(),
                state: "m".into(),
                revision: 1,
            },
            frame,
            Arc::new(resources),
        )
        .unwrap();
        data.retain_member_basis(0, 1., Box::new([piece(1., [0., 2., 0.])]))
            .and_then(|()| data.member_basis(0))
            .map(|field| field.section())
    };
    for (section, token, name) in [
        (Section::Nominal, "nominal_section", "nominal"),
        (Section::Reduced, "reduced_section", "reduced"),
    ] {
        let native = format!("recovery; section_basis={token}");
        for basis in [token, name, &native] {
            assert_eq!(retain(Section::PublishedBasis, basis).unwrap(), section);
            assert_eq!(retain(section, basis).unwrap(), section);
        }
        assert_eq!(retain(section, "recovery").unwrap(), section);
    }
    assert!(retain(Section::Nominal, "reduced").is_err());
    assert!(retain(Section::Reduced, "nominal").is_err());
    assert!(retain(Section::PublishedBasis, "unknown").is_err());
    assert!(retain(Section::PublishedBasis, "recover; section_basis=ambiguous").is_err());
}

#[test]
fn empty_or_invalid_spans_and_unavailable_results_cannot_supply_a_field() {
    let mut absent = action("withheld", 1.);
    absent.value = None;
    let mut unnamed = action("orphan", 2.);
    unnamed.basis_ref = None;
    let mut data = table(
        vec![action("one", 4.), value(1), absent, unnamed],
        ("solve", "state", 1),
    );
    let mut retain = |index, rows: Vec<MemberSpan>| {
        let length = rows.last().map_or(0., |span| span.end_m);
        data.retain_member_basis(index, length, rows.into_boxed_slice())
    };
    let valid = || piece(2., [4., -1., 2.]);
    for index in [1, 2, 3, 4] {
        assert!(retain(index, vec![valid()]).is_err());
    }
    assert_eq!(retain(0, vec![]).unwrap_err(), "Missing member spans");
    for end in [
        0.,
        -0.,
        -1.,
        -f64::from_bits(1),
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(retain(0, vec![piece(end, [4., 0., 0.])]).is_err());
    }
    for end in [0., -1., f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1., 2.] {
        assert!(retain(0, vec![valid(), piece(end, [4., 0., 0.])]).is_err());
    }
    for n in 0..3 {
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut span = valid();
            span.controls[n] = invalid;
            assert!(retain(0, vec![span]).is_err());
        }
    }
    retain(0, vec![valid(), piece(5., [-0., 6., 3.])]).unwrap();
    let field = data.member_basis(0).unwrap();
    assert_eq!(
        field.at(2., StationSide::Right).unwrap().to_bits(),
        (-0.0_f64).to_bits()
    );
    assert_eq!(field.at(3.5, StationSide::Right), Some(3.75));
}

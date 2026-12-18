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
fn two_operands_remain_readable_at_common_stations_and_both_sides_of_a_jump() {
    use StationSide::{Left, Right};
    let a = action("first", 4.0);
    let b = action("second", 1.0);
    let data = table(
        vec![a.clone(), b.clone()],
        ("original-solve", "state-A", 17),
    );
    // Why: The independent laws 4 - 5x + 2x² then 4x - 11 expose a jump at 2 m where 1 + x stays continuous.
    let spans = Box::new([piece(2., [4., -1., 2.]), piece(4., [-3., 1., 5.])]);
    let address = spans.as_ptr();
    let first = data.retain_member_basis(0, spans).unwrap();
    let second = data
        .retain_member_basis(1, Box::new([piece(4., [1., 3., 5.])]))
        .unwrap();
    assert_eq!(address, first.spans().as_ptr());
    assert_eq!(first.spans().len(), 2);
    assert_eq!(first.spans()[0].controls, [4., -1., 2.]);
    for (field, source) in [(&first, a), (&second, b)] {
        assert!(std::ptr::eq(field.identity(), data.identity()));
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
        let field = data
            .retain_member_basis(0, wrong.into_boxed_slice())
            .unwrap();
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
    let data = table(vec![action("short", tiny)], ("short", "state", 3));
    let field = data
        .retain_member_basis(
            0,
            Box::new([piece(0.25, [tiny; 3]), piece(0.5, [-tiny; 3])]),
        )
        .unwrap();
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
    let data = table(rows, ("solve", "state", 1));
    let retain = |index| data.retain_member_basis(index, Box::new([piece(2., [4., 0., -4.])]));
    let field = retain(0).unwrap();
    assert_eq!(field.source().unwrap().row, stress);
    assert_eq!(field.declaration().section, Section::PublishedBasis);
    assert_eq!(field.at(1., StationSide::Left), Some(0.));
    for index in 1..5 {
        assert!(retain(index).is_err(), "{index}");
    }
}

#[test]
fn empty_or_invalid_spans_and_unavailable_results_cannot_supply_a_field() {
    let mut absent = action("withheld", 1.);
    absent.value = None;
    let mut unnamed = action("orphan", 2.);
    unnamed.basis_ref = None;
    let data = table(
        vec![action("one", 4.), value(1), absent, unnamed],
        ("solve", "state", 1),
    );
    let retain =
        |index, rows: Vec<MemberSpan>| data.retain_member_basis(index, rows.into_boxed_slice());
    let valid = || piece(2., [4., -1., 2.]);
    for index in [1, 2, 3, 4] {
        assert!(retain(index, vec![valid()]).is_err());
    }
    assert!(retain(0, vec![]).is_err());
    for end in [0., -1., f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1., 2.] {
        assert!(retain(0, vec![valid(), piece(end, [0.; 3])]).is_err());
    }
    for n in 0..3 {
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut span = valid();
            span.controls[n] = invalid;
            assert!(retain(0, vec![span]).is_err());
        }
    }
    let field = retain(0, vec![valid(), piece(5., [-0., 6., 3.])]).unwrap();
    assert_eq!(
        field.at(2., StationSide::Right).unwrap().to_bits(),
        (-0.0_f64).to_bits()
    );
    assert_eq!(field.at(3.5, StationSide::Right), Some(3.75));
}

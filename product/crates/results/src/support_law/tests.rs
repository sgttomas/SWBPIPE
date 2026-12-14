//! Each law with facts on both sides of its tolerance, each sense and state
//! branch, the held-status distinction, the scale and the message bound. The
//! case scale is 1,000 N and 10 mm throughout unless a test says otherwise, so
//! tolF = 1e-6 N and tolU = 1e-8 mm: a value at the tolerance passes and one at
//! twice the tolerance is refused, so a tolerance factor ten times larger or
//! smaller than 1e-9 fails a test.
use super::*;

/// The solve's own capacity fraction, which the producer's gate passes in.
const PHI: f64 = open_pipe_stress_nonlinear_integration::SLIDING_FORCE_CAPACITY_FRACTION;
const TOL_F: f64 = 1e-6;
const TOL_U: f64 = 1e-8;

fn scale() -> Scale {
    Scale { force: 1000.0, moment: 1000.0, translation: 10.0, rotation: 10.0 }
}

/// A state's published code; `Unknown` as a code outside 0 to 3.
fn code(state: State) -> Read {
    match state {
        State::Unknown => Read::One(4.0),
        known => Read::One(known.code()),
    }
}

/// A support with its facts published once: the displacement `delta` (no moved
/// ground), and `force` in its force row and its action component, or (`None`)
/// withheld by the route.
fn support<'a>(id: &'a str, kind: Kind<'a>, state: State, delta: f64, force: Option<f64>) -> Support<'a> {
    let (force, component, withheld) = match force {
        Some(f) => (Read::One(f), Read::One(f), false),
        None => (Read::Absent, Read::Absent, true),
    };
    Support {
        id,
        node: "node:1",
        dof: Dof::Uy,
        kind,
        state: code(state),
        displacement: Read::One(delta),
        nodal: Read::One(delta),
        relative: Read::Absent,
        ground: Read::Absent,
        ground_published: false,
        published_ground: Read::Absent,
        force,
        withheld,
        component,
        normal: Read::Absent,
        held_against_solution: false,
        free_row_bound: Read::Absent,
        restrains: Vec::new(),
    }
}

fn friction<'a>(id: &'a str, normal_source: Normal<'a>, normal: f64, state: State, delta: f64, force: Option<f64>) -> Support<'a> {
    Support { normal: Read::One(normal), ..support(id, Kind::Friction { coefficient: Read::One(0.3), normal: normal_source }, state, delta, force) }
}

fn case<'a>(supports: Vec<Support<'a>>) -> Case<'a> {
    Case { id: "case:c", held: false, supports, holders: Vec::new(), totals: Vec::new(), scale: scale(), rows: Vec::new(), free_row_report: Read::One(0.0), capacity_fraction: PHI }
}

fn with_total<'a>(mut c: Case<'a>, total: Read) -> Case<'a> {
    c.totals.push(NodeTotal { node: "node:1", dof: Dof::Uy, total });
    c
}

fn laws(c: &Case<'_>) -> Vec<Law> {
    check(c).iter().map(|f| f.law).collect()
}

fn one(s: Support<'_>) -> Vec<Law> {
    laws(&case(vec![s]))
}

const UP: Kind<'static> = Kind::OneWay(Sense::Positive);
const DOWN: Kind<'static> = Kind::OneWay(Sense::Negative);
const LIFT_UP: Kind<'static> = Kind::LiftOff(Sense::Positive);
const GAP_UP: Kind<'static> = Kind::Gap { sense: Sense::Positive, clearance: Read::One(1.0) };
const GAP_DOWN: Kind<'static> = Kind::Gap { sense: Sense::Negative, clearance: Read::One(1.0) };

#[test]
fn a_released_support_carries_no_force_on_either_side_of_the_tolerance() {
    for kind in [UP, DOWN, LIFT_UP, GAP_UP, GAP_DOWN] {
        assert_eq!(one(support("s", kind, State::Inactive, 0.0, Some(TOL_F))), Vec::<Law>::new(), "{kind:?}");
        assert_eq!(one(support("s", kind, State::Inactive, 0.0, Some(-TOL_F))), Vec::<Law>::new(), "{kind:?}");
        assert_eq!(one(support("s", kind, State::Inactive, 0.0, Some(2.0 * TOL_F))), [Law::ReleasedCarriesForce], "{kind:?}");
        assert_eq!(one(support("s", kind, State::Inactive, 0.0, Some(-2.0 * TOL_F))), [Law::ReleasedCarriesForce], "{kind:?}");
        // A withheld force is not judged as a row.
        assert_eq!(one(support("s", kind, State::Inactive, 0.0, None)), Vec::<Law>::new(), "{kind:?}");
    }
    let n = Normal::Entered(Read::One(0.0));
    assert_eq!(one(friction("f", n, 0.0, State::Inactive, 3.0, Some(TOL_F))), Vec::<Law>::new());
    assert_eq!(one(friction("f", n, 0.0, State::Inactive, 3.0, Some(2.0 * TOL_F))), [Law::ReleasedCarriesForce]);
}

#[test]
fn an_active_stop_is_at_its_seat_and_pushes_in_its_sense() {
    for (kind, sigma) in [(UP, 1.0), (DOWN, -1.0), (LIFT_UP, 1.0)] {
        assert_eq!(one(support("s", kind, State::Active, TOL_U, Some(sigma * 50.0))), Vec::<Law>::new());
        assert_eq!(one(support("s", kind, State::Active, -TOL_U, Some(0.0))), Vec::<Law>::new());
        assert_eq!(one(support("s", kind, State::Active, 2.0 * TOL_U, Some(sigma * 50.0))), [Law::ActiveNotAtSeat]);
        assert_eq!(one(support("s", kind, State::Active, -2.0 * TOL_U, Some(sigma * 50.0))), [Law::ActiveNotAtSeat]);
        assert_eq!(one(support("s", kind, State::Active, 0.0, Some(-sigma * TOL_F))), Vec::<Law>::new(), "{kind:?}");
        assert_eq!(one(support("s", kind, State::Active, 0.0, Some(-sigma * 2.0 * TOL_F))), [Law::StopPulls], "{kind:?}");
        assert_eq!(one(support("s", kind, State::Active, 0.0, Some(-sigma * 5000.0))), [Law::StopPulls], "{kind:?}");
    }
}

#[test]
fn a_released_stop_has_not_passed_its_seat() {
    for (kind, sigma) in [(UP, 1.0), (DOWN, -1.0), (LIFT_UP, 1.0)] {
        assert_eq!(one(support("s", kind, State::Inactive, sigma * 3.0, Some(0.0))), Vec::<Law>::new());
        assert_eq!(one(support("s", kind, State::Inactive, -sigma * TOL_U, Some(0.0))), Vec::<Law>::new());
        assert_eq!(one(support("s", kind, State::Inactive, -sigma * 2.0 * TOL_U, Some(0.0))), [Law::ReleasedPenetrates], "{kind:?}");
    }
}

#[test]
fn a_closed_gap_is_at_its_clearance_and_pushes_back() {
    for (kind, sigma) in [(GAP_UP, 1.0), (GAP_DOWN, -1.0)] {
        assert_eq!(one(support("g", kind, State::Active, sigma * (1.0 + 0.5 * TOL_U), Some(-sigma * 40.0))), Vec::<Law>::new());
        assert_eq!(one(support("g", kind, State::Active, sigma * (1.0 - 0.5 * TOL_U), Some(-sigma * 40.0))), Vec::<Law>::new());
        assert_eq!(one(support("g", kind, State::Active, sigma * (1.0 + 3.0 * TOL_U), Some(-sigma * 40.0))), [Law::GapClosedNotAtClearance], "{kind:?}");
        assert_eq!(one(support("g", kind, State::Active, sigma * (1.0 - 3.0 * TOL_U), Some(-sigma * 40.0))), [Law::GapClosedNotAtClearance], "{kind:?}");
        // At the opposite clearance it is not closed.
        assert_eq!(one(support("g", kind, State::Active, -sigma, Some(-sigma * 40.0))), [Law::GapClosedNotAtClearance], "{kind:?}");
        assert_eq!(one(support("g", kind, State::Active, sigma, Some(sigma * TOL_F))), Vec::<Law>::new());
        assert_eq!(one(support("g", kind, State::Active, sigma, Some(sigma * 2.0 * TOL_F))), [Law::GapClosedPulls], "{kind:?}");
    }
}

#[test]
fn an_open_gap_is_within_its_clearance() {
    for (kind, sigma) in [(GAP_UP, 1.0), (GAP_DOWN, -1.0)] {
        assert_eq!(one(support("g", kind, State::Inactive, -sigma * 50.0, Some(0.0))), Vec::<Law>::new());
        assert_eq!(one(support("g", kind, State::Inactive, sigma * (1.0 + 0.5 * TOL_U), Some(0.0))), Vec::<Law>::new());
        assert_eq!(one(support("g", kind, State::Inactive, sigma * (1.0 + 3.0 * TOL_U), Some(0.0))), [Law::GapOpenPastClearance], "{kind:?}");
    }
}

#[test]
fn friction_is_inactive_only_without_a_bearing_normal() {
    let n = |v| Normal::Entered(Read::One(v));
    assert_eq!(one(friction("f", n(TOL_F), TOL_F, State::Inactive, 2.0, Some(0.0))), Vec::<Law>::new());
    assert_eq!(one(friction("f", n(2.0 * TOL_F), 2.0 * TOL_F, State::Inactive, 2.0, Some(0.0))), [Law::FrictionInactiveWithNormal]);
    assert_eq!(one(friction("f", n(-5.0), -5.0, State::Inactive, 2.0, Some(0.0))), Vec::<Law>::new());
}

#[test]
fn a_sticking_support_has_not_slipped_and_holds_within_capacity() {
    let n = Normal::Entered(Read::One(1000.0));
    assert_eq!(one(friction("f", n, 1000.0, State::Sticking, TOL_U, Some(300.0 + 0.5 * TOL_F))), Vec::<Law>::new());
    assert_eq!(one(friction("f", n, 1000.0, State::Sticking, -TOL_U, Some(-300.0 - 0.5 * TOL_F))), Vec::<Law>::new());
    assert_eq!(one(friction("f", n, 1000.0, State::Sticking, 2.0 * TOL_U, Some(10.0))), [Law::StickingSlipped]);
    assert_eq!(one(friction("f", n, 1000.0, State::Sticking, -2.0 * TOL_U, Some(10.0))), [Law::StickingSlipped]);
    assert_eq!(one(friction("f", n, 1000.0, State::Sticking, 0.0, Some(300.0 + 2.0 * TOL_F))), [Law::StickingBeyondCapacity]);
    assert_eq!(one(friction("f", n, 1000.0, State::Sticking, 0.0, Some(-300.0 - 2.0 * TOL_F))), [Law::StickingBeyondCapacity]);
}

#[test]
fn a_sliding_support_carries_its_capacity_against_its_slip() {
    let n = Normal::Entered(Read::One(1000.0));
    assert_eq!(one(friction("f", n, 1000.0, State::Sliding, 0.4, Some(-300.0))), Vec::<Law>::new());
    assert_eq!(one(friction("f", n, 1000.0, State::Sliding, -0.4, Some(300.0 - 0.5 * TOL_F))), Vec::<Law>::new());
    assert_eq!(one(friction("f", n, 1000.0, State::Sliding, 0.4, Some(-300.0 - 2.0 * TOL_F))), [Law::SlidingNotAtCapacity]);
    assert_eq!(one(friction("f", n, 1000.0, State::Sliding, 0.4, Some(-300.0 + 2.0 * TOL_F))), [Law::SlidingNotAtCapacity]);
    assert_eq!(one(friction("f", n, 1000.0, State::Sliding, 0.4, Some(0.0))), [Law::SlidingNotAtCapacity]);
    // The wrong sign, each way.
    assert_eq!(one(friction("f", n, 1000.0, State::Sliding, 0.4, Some(300.0))), [Law::SlidingWithSlip]);
    assert_eq!(one(friction("f", n, 1000.0, State::Sliding, -0.4, Some(-300.0))), [Law::SlidingWithSlip]);
    // No slip at a capacity above zero, however small the capacity.
    assert_eq!(one(friction("f", n, 1000.0, State::Sliding, 0.0, Some(-300.0))), [Law::SlidingWithoutSlip, Law::SlidingWithSlip]);
    assert_eq!(one(friction("f", Normal::Entered(Read::One(1e-300)), 1e-300, State::Sliding, 0.0, Some(0.0))), [Law::SlidingWithoutSlip]);
    assert_eq!(one(friction("f", n, 1000.0, State::Sliding, 1e-300, Some(-300.0))), Vec::<Law>::new());
}

#[test]
fn a_zero_capacity_is_admitted_with_zero_force() {
    let zero = |state, delta, force| Support { normal: Read::One(1000.0), ..support("f", Kind::Friction { coefficient: Read::One(0.0), normal: Normal::Entered(Read::One(1000.0)) }, state, delta, force) };
    assert_eq!(one(zero(State::Sliding, 0.0, Some(0.0))), Vec::<Law>::new());
    assert_eq!(one(zero(State::Sliding, 0.2, Some(-TOL_F))), Vec::<Law>::new());
    assert_eq!(one(zero(State::Sticking, 0.0, Some(TOL_F))), Vec::<Law>::new());
    assert_eq!(one(zero(State::Sliding, 0.2, Some(-2.0 * TOL_F))), [Law::SlidingNotAtCapacity]);
    assert_eq!(one(zero(State::Sticking, 0.0, Some(2.0 * TOL_F))), [Law::StickingBeyondCapacity]);
    // A zero normal with a coefficient does not bear: such a support is inactive, and
    // published sliding it is refused (round two, C (ii)).
    assert_eq!(one(friction("f", Normal::Entered(Read::One(0.0)), 0.0, State::Sliding, 0.0, Some(0.0))), [Law::FrictionWithoutBearingNormal]);
}

#[test]
fn an_entered_normal_is_published_as_entered() {
    let n = Normal::Entered(Read::One(1000.0));
    assert_eq!(one(friction("f", n, 1000.0 + 0.5 * TOL_F, State::Sliding, 1.0, Some(-300.0))), Vec::<Law>::new());
    assert_eq!(one(friction("f", n, 1000.0 + 2.0 * TOL_F, State::Sliding, 1.0, Some(-300.0))), [Law::NormalNotEntered]);
    assert_eq!(one(friction("f", n, 1000.0 - 2.0 * TOL_F, State::Sliding, 1.0, Some(-300.0))), [Law::NormalNotEntered]);
}

#[test]
fn a_normal_from_a_bearing_source_is_its_own_force() {
    let shoe = |n: f64| friction("f", Normal::Bearing("rest"), n, State::Sticking, 0.0, Some(0.0));
    let rest = |kind, state, force| Support { id: "rest", dof: Dof::Uz, ..support("rest", kind, state, 0.0, force) };
    // Active and bearing, each sense.
    assert_eq!(laws(&case(vec![shoe(500.0), rest(UP, State::Active, Some(500.0))])), Vec::<Law>::new());
    assert_eq!(laws(&case(vec![shoe(500.0 + 0.5 * TOL_F), rest(UP, State::Active, Some(500.0))])), Vec::<Law>::new());
    assert_eq!(laws(&case(vec![shoe(500.0 + 2.0 * TOL_F), rest(UP, State::Active, Some(500.0))])), [Law::NormalNotSourceForce]);
    assert_eq!(laws(&case(vec![shoe(500.0), rest(DOWN, State::Active, Some(-500.0))])), Vec::<Law>::new());
    assert_eq!(laws(&case(vec![shoe(500.0), rest(DOWN, State::Active, Some(500.0))])), [Law::NormalNotSourceForce, Law::StopPulls]);
    // Released source: the normal is zero.
    assert_eq!(laws(&case(vec![Support { state: code(State::Inactive), ..shoe(0.0) }, rest(UP, State::Inactive, Some(0.0))])), Vec::<Law>::new());
    // A sticking support on a released source does not bear (round two, C (i)).
    assert_eq!(laws(&case(vec![shoe(200.0), rest(UP, State::Inactive, None)])), [Law::FrictionWithoutBearingNormal, Law::NormalNotSourceForce]);
    // A source whose force is withheld: the normal is not judged as a row.
    assert_eq!(laws(&case(vec![shoe(200.0), rest(UP, State::Active, None)])), Vec::<Law>::new());
    // No such source among the case's supports.
    assert_eq!(laws(&case(vec![shoe(200.0)])), [Law::NormalSourceAbsent]);
}

#[test]
fn a_normal_from_a_linear_source_is_its_published_component() {
    let shoe = |n: f64, published: Option<f64>| friction("f", Normal::Linear { source: "guide", dof: Dof::Uz, published: published.map_or(Read::Absent, Read::One), withheld: false }, n, State::Sticking, 0.0, Some(0.0));
    assert_eq!(one(shoe(800.0, Some(-800.0))), Vec::<Law>::new());
    assert_eq!(one(shoe(800.0, Some(800.0))), Vec::<Law>::new());
    assert_eq!(one(shoe(800.0 + 2.0 * TOL_F, Some(-800.0))), [Law::NormalNotSourceForce]);
    // A negative normal is not the source's magnitude; the capacity is the magnitude of muN.
    assert_eq!(one(shoe(-800.0, Some(-800.0))), [Law::NormalNotSourceForce, Law::FrictionWithoutBearingNormal]);
    // The source's component not published: the normal cannot be judged (round two).
    assert_eq!(one(shoe(800.0, None)), [Law::NotFinite]);
}

#[test]
fn a_state_not_of_its_class_is_named() {
    assert_eq!(one(support("g", GAP_UP, State::Sticking, 0.0, Some(0.0))), [Law::StateNotOfClass]);
    assert_eq!(one(support("s", UP, State::Sliding, 0.0, Some(0.0))), [Law::StateNotOfClass]);
    assert_eq!(one(friction("f", Normal::Entered(Read::One(1.0)), 1.0, State::Active, 0.0, Some(0.0))), [Law::StateNotOfClass]);
}

#[test]
fn the_published_forces_at_a_node_sum_to_its_total() {
    let pair = |a, b| case(vec![support("a", UP, State::Active, 0.0, a), support("b", GAP_DOWN, State::Inactive, 0.5, b)]);
    assert_eq!(laws(&with_total(pair(Some(5.0), Some(0.0)), Read::One(5.0 + 0.5 * TOL_F))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(pair(Some(5.0), Some(0.0)), Read::One(5.0 + 2.0 * TOL_F))), [Law::NodeOutOfBalance]);
    assert_eq!(laws(&with_total(pair(Some(5.0), Some(0.0)), Read::One(5.0 - 2.0 * TOL_F))), [Law::NodeOutOfBalance]);
    // Main's shared-DOF rows: each support publishes the whole reaction.
    assert_eq!(laws(&with_total(pair(Some(5.0), Some(5.0)), Read::One(5.0))), [Law::ReleasedCarriesForce, Law::NodeOutOfBalance]);
    // A withheld share: no balance is judged. A total that is not formable is refused
    // in an ordinary solve, and not judged in a held-status solve.
    assert_eq!(laws(&with_total(pair(Some(5.0), None), Read::One(9.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(pair(Some(5.0), Some(0.0)), Read::Absent)), [Law::TotalNotFormable]);
    assert_eq!(laws(&with_total(Case { held: true, ..pair(Some(5.0), Some(0.0)) }, Read::Absent)), Vec::<Law>::new());
    assert_eq!(laws(&pair(Some(5.0), Some(0.0))), Vec::<Law>::new());
    // Two holders at one position, statics undetermined: any admissible shares that balance pass.
    let holders = |a, b| case(vec![support("a", UP, State::Active, 0.0, Some(a)), support("b", UP, State::Active, 0.0, Some(b))]);
    assert_eq!(laws(&with_total(holders(10.0, 0.0), Read::One(10.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(holders(4.0, 6.0), Read::One(10.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(holders(10.0, 10.0), Read::One(10.0))), [Law::NodeOutOfBalance]);
    // A total on another node or DOF is not this group's.
    let mut other = pair(Some(5.0), Some(0.0));
    other.totals.push(NodeTotal { node: "node:2", dof: Dof::Uy, total: Read::One(99.0) });
    other.totals.push(NodeTotal { node: "node:1", dof: Dof::Uz, total: Read::One(99.0) });
    assert_eq!(laws(&other), Vec::<Law>::new());
}

#[test]
fn the_published_states_admit_the_node_total() {
    // The pressure-free route's withheld shares: the states are judged against the total.
    let stops = |up_state, gap_state| case(vec![support("a", UP, up_state, 0.0, None), support("b", GAP_UP, gap_state, if gap_state == State::Active { 1.0 } else { 0.0 }, None)]);
    assert_eq!(laws(&with_total(stops(State::Active, State::Inactive), Read::One(10.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(stops(State::Active, State::Inactive), Read::One(-TOL_F))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(stops(State::Active, State::Inactive), Read::One(-2.0 * TOL_F))), [Law::GroupInfeasible]);
    assert_eq!(laws(&with_total(stops(State::Inactive, State::Inactive), Read::One(2.0 * TOL_F))), [Law::GroupInfeasible]);
    assert_eq!(laws(&with_total(stops(State::Inactive, State::Inactive), Read::One(-2.0 * TOL_F))), [Law::GroupInfeasible]);
    // LIM-048's wrong state: a sliding shoe and a closed gap whose remainder would pull.
    let shoe = |delta| Support { force: Read::Absent, component: Read::Absent, withheld: true, ..friction("f", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sliding, delta, None) };
    let gap = support("g", GAP_UP, State::Active, 1.0, None);
    assert_eq!(laws(&with_total(case(vec![shoe(1.0), gap.clone()]), Read::One(-500.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![shoe(1.0), gap.clone()]), Read::One(-300.0 + 0.5 * TOL_F))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![shoe(1.0), gap.clone()]), Read::One(-300.0 + 2.0 * TOL_F))), [Law::GroupInfeasible]);
    assert_eq!(laws(&with_total(case(vec![shoe(1.0), gap.clone()]), Read::One(500.0))), [Law::GroupInfeasible]);
    // A sliding shoe's point set follows its slip's sign.
    assert_eq!(laws(&with_total(case(vec![shoe(-1.0)]), Read::One(300.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![shoe(-1.0)]), Read::One(-300.0))), [Law::GroupInfeasible]);
    // A sticking shoe's interval, both ends.
    let stick = Support { force: Read::Absent, component: Read::Absent, withheld: true, ..friction("f", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sticking, 0.0, None) };
    assert_eq!(laws(&with_total(case(vec![stick.clone()]), Read::One(300.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![stick.clone()]), Read::One(-300.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![stick.clone()]), Read::One(300.0 + 2.0 * TOL_F))), [Law::GroupInfeasible]);
    assert_eq!(laws(&with_total(case(vec![stick]), Read::One(-300.0 - 2.0 * TOL_F))), [Law::GroupInfeasible]);
    // A negative-sense stop and gap.
    let down = case(vec![support("a", DOWN, State::Active, 0.0, None)]);
    assert_eq!(laws(&with_total(down.clone(), Read::One(-4.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(down, Read::One(4.0))), [Law::GroupInfeasible]);
    let gap_down = case(vec![support("g", GAP_DOWN, State::Active, -1.0, None)]);
    assert_eq!(laws(&with_total(gap_down.clone(), Read::One(4.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(gap_down, Read::One(-4.0))), [Law::GroupInfeasible]);
    // A sliding shoe at zero slip and zero capacity: the set is {0}.
    // In a held-status solve, which publishes no derived normal, an absent normal
    // bounds nothing: any total is admitted. In an ordinary solve it is a finding.
    let unknown = Support { normal: Read::Absent, force: Read::Absent, component: Read::Absent, withheld: true, ..friction("f", Normal::Bearing("rest"), 0.0, State::Sliding, 1.0, None) };
    let rest = Support { dof: Dof::Uz, ..support("rest", UP, State::Active, 0.0, None) };
    let held_case = |supports| Case { held: true, ..case(supports) };
    assert_eq!(laws(&with_total(held_case(vec![unknown.clone(), rest.clone()]), Read::One(-2500.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![unknown.clone(), rest]), Read::One(-2500.0))), [Law::NormalUnpublished]);
    let unknown_stick = Support { state: code(State::Sticking), displacement: Read::One(0.0), nodal: Read::One(0.0), ..unknown };
    let source = Support { dof: Dof::Uz, ..support("rest", UP, State::Active, 0.0, None) };
    assert_eq!(laws(&with_total(held_case(vec![unknown_stick.clone(), source.clone()]), Read::One(7.0e6))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![unknown_stick, source]), Read::One(7.0e6))), [Law::NormalUnpublished]);
    // A frictionless slider (coefficient 0, normal bearing) at zero slip: the set is {0}.
    let idle = Support { kind: Kind::Friction { coefficient: Read::One(0.0), normal: Normal::Entered(Read::One(1000.0)) }, force: Read::Absent, component: Read::Absent, withheld: true, ..friction("f", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sliding, 0.0, None) };
    assert_eq!(laws(&with_total(case(vec![idle.clone()]), Read::One(0.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![idle]), Read::One(2.0 * TOL_F))), [Law::GroupInfeasible]);
}

#[test]
fn a_held_status_solve_suspends_admissibility_only_for_the_supports_it_names() {
    let held = |s: Support<'static>| Support { held_against_solution: true, ..s };
    // Named: its held state's admissibility is suspended.
    assert_eq!(one(held(support("s", UP, State::Active, 0.0, Some(-50.0)))), Vec::<Law>::new());
    assert_eq!(one(held(support("s", UP, State::Inactive, -3.0, Some(0.0)))), Vec::<Law>::new());
    assert_eq!(one(held(friction("f", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sticking, 0.0, Some(900.0)))), Vec::<Law>::new());
    // Not named: the same rows are refused.
    assert_eq!(one(support("s", UP, State::Active, 0.0, Some(-50.0))), [Law::StopPulls]);
    assert_eq!(one(support("s", UP, State::Inactive, -3.0, Some(0.0))), [Law::ReleasedPenetrates]);
    // The accounting laws hold for a named support.
    assert_eq!(one(held(support("s", UP, State::Inactive, 3.0, Some(7.0)))), [Law::ReleasedCarriesForce]);
    assert_eq!(one(held(friction("f", Normal::Entered(Read::One(1000.0)), 999.0, State::Sliding, 1.0, Some(-300.0)))), [Law::NormalNotEntered]);
    assert_eq!(one(held(support("g", GAP_UP, State::Sticking, 0.0, Some(0.0)))), [Law::StateNotOfClass]);
    let pair = case(vec![held(support("a", UP, State::Active, 0.0, Some(-50.0))), support("b", GAP_UP, State::Inactive, 0.0, Some(0.0))]);
    assert_eq!(laws(&with_total(pair.clone(), Read::One(-50.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(pair, Read::One(-49.0))), [Law::NodeOutOfBalance]);
    // A named holder's set is unbounded, a named released support's is {0}.
    let shares = case(vec![held(support("a", UP, State::Active, 0.0, None)), held(support("b", UP, State::Inactive, 3.0, None))]);
    assert_eq!(laws(&with_total(shares, Read::One(-80.0))), Vec::<Law>::new());
    let released = case(vec![held(support("b", UP, State::Inactive, 3.0, None))]);
    assert_eq!(laws(&with_total(released, Read::One(-80.0))), [Law::GroupInfeasible]);
    let named_shoe = held(Support { force: Read::Absent, component: Read::Absent, withheld: true, ..friction("f", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sliding, 1.0, None) });
    assert_eq!(laws(&with_total(case(vec![named_shoe]), Read::One(250.0))), Vec::<Law>::new());
}

#[test]
fn the_tolerance_is_relative_to_the_family_scale() {
    // A rotational stop is judged in N*m and rad, not in N and mm.
    let rot = |delta, force| Support { dof: Dof::Ry, ..support("r", UP, State::Inactive, delta, force) };
    let scaled = |s: Support<'static>, sc: Scale| laws(&Case { id: "c", held: false, supports: vec![s], holders: Vec::new(), totals: Vec::new(), scale: sc, rows: Vec::new(), free_row_report: Read::One(0.0), capacity_fraction: PHI });
    let small_moment = Scale { force: 1e12, moment: 1.0, translation: 1e12, rotation: 1.0 };
    assert_eq!(scaled(rot(0.0, Some(1e-9)), small_moment), Vec::<Law>::new());
    assert_eq!(scaled(rot(0.0, Some(2e-9)), small_moment), [Law::ReleasedCarriesForce]);
    assert_eq!(scaled(rot(-2e-9, Some(0.0)), small_moment), [Law::ReleasedPenetrates]);
    // A translational stop is judged in N and mm.
    let small_force = Scale { force: 1.0, moment: 1e12, translation: 1.0, rotation: 1e12 };
    assert_eq!(scaled(support("s", UP, State::Inactive, 0.0, Some(2e-9)), small_force), [Law::ReleasedCarriesForce]);
    assert_eq!(scaled(support("s", UP, State::Inactive, -2e-9, Some(0.0)), small_force), [Law::ReleasedPenetrates]);
    // A friction normal is judged in N whatever the scale of moments.
    let shoe = friction("f", Normal::Entered(Read::One(1.0)), 1.0 + 2e-9, State::Sticking, 0.0, Some(0.0));
    assert_eq!(scaled(shoe, Scale { force: 1.0, moment: 1e12, translation: 1.0, rotation: 1e12 }), [Law::NormalNotEntered]);
    // No floor: a case whose rows are all zero is judged exactly.
    assert_eq!(scaled(support("s", UP, State::Inactive, 0.0, Some(1e-300)), Scale::default()), [Law::ReleasedCarriesForce]);
    assert_eq!(scaled(support("s", UP, State::Inactive, 0.0, Some(0.0)), Scale::default()), Vec::<Law>::new());
    // muN and the clearance enter the scale.
    let big_capacity = friction("f", Normal::Entered(Read::One(1e9)), 1e9, State::Sliding, 1.0, Some(-3e8 - 0.2));
    assert_eq!(scaled(big_capacity, Scale::default()), Vec::<Law>::new());
    let wide_gap = support("g", Kind::Gap { sense: Sense::Positive, clearance: Read::One(1e6) }, State::Active, 1e6 + 5e-4, Some(0.0));
    assert_eq!(scaled(wide_gap, Scale::default()), Vec::<Law>::new());
}

#[test]
fn the_scale_admits_the_four_families_only() {
    let mut s = Scale::default();
    for (unit, value) in [("N", -3.0), ("N", 2.0), ("N*m", 4.0), ("mm", -5.0), ("rad", 6.0), ("Pa", 1e12), ("N", f64::NAN), ("N", f64::INFINITY), ("count", 9.0)] {
        s.admit(unit, value);
    }
    assert_eq!(s, Scale { force: 3.0, moment: 4.0, translation: 5.0, rotation: 6.0 });
}

#[test]
fn every_law_has_a_violating_fact_above() {
    // The tests above name each law; this keeps the list and the sentences whole.
    assert_eq!(LAWS.len(), 29);
    for law in LAWS {
        assert!(!law.sentence().is_empty());
    }
    let accounting: Vec<Law> = LAWS.into_iter().filter(|l| l.accounting()).collect();
    assert_eq!(accounting, [Law::ReleasedCarriesForce, Law::NormalNotEntered, Law::NormalNotSourceForce, Law::NormalSourceAbsent, Law::NormalUnpublished, Law::StateNotOfClass, Law::NodeOutOfBalance, Law::NotFinite, Law::StateUnknown, Law::HolderOnFreeRow, Law::ForceRowsDisagree, Law::TotalNotFormable, Law::RowOutOfPlace, Law::DisplacementRowsDisagree, Law::CapacityFractionInvalid]);
}

#[test]
fn the_message_names_the_case_the_first_finding_and_the_count() {
    let c = case(vec![support("support:rest", UP, State::Inactive, 0.0, Some(-5000.0))]);
    let findings = check(&c);
    let text = message("case:review", &findings[0], 2);
    assert_eq!(
        text,
        "Load case case:review: nonlinear support support:rest (one-way support bearing on a positive reaction, UY at node node:1) is published inactive; a released or open support carries no force: published force -5000 N against 0 N, tolerance 1.0e-6 N. Further findings in this case: 2. No result of this document is published."
    );
    let pair = with_total(case(vec![support("a", UP, State::Active, 0.0, Some(5.0)), support("b", UP, State::Active, 0.0, Some(5.0))]), Read::One(5.0));
    let group = check(&pair);
    assert_eq!(
        message("case:c", &group[0], 0),
        "Load case case:c: the nonlinear supports sharing UY at node node:1 (first a) are published as a group; the forces published at a node sum to the node's reaction total: published sum of forces 10 N against 5 N, tolerance 1.0e-6 N. Further findings in this case: 0. No result of this document is published."
    );
    assert_eq!(references("case:c", &group), ["case:c", "a", "b", "node:1"]);
    let mut both = check(&case(vec![support("x", UP, State::Inactive, 0.0, Some(1.0)), Support { node: "node:9", ..support("y", UP, State::Inactive, 0.0, Some(1.0)) }]));
    both.push(both[0].clone());
    assert_eq!(references("case:c", &both), ["case:c", "x", "y", "node:1", "node:9"]);
}

#[test]
fn numbers_are_printed_for_a_person_and_judged_in_full() {
    for (value, six, two) in [
        (0.0, "0", "0"),
        (-0.0, "0", "0"),
        (-5000.0, "-5000", "-5.0e3"),
        (300.0000002, "300", "3.0e2"),
        (1.0000000000000002e-6, "1.00000e-6", "1.0e-6"),
        (0.0001234567, "0.000123457", "0.00012"),
        (0.00001234567, "1.23457e-5", "1.2e-5"),
        (0.5, "0.5", "0.5"),
        (99999.95, "99999.9", "1.0e5"),
        (999999.5, "1.00000e6", "1.0e6"),
        (123456.7, "123457", "1.2e5"),
        (1e300, "1.00000e300", "1.0e300"),
        (f64::INFINITY, "inf", "inf"),
        (f64::NEG_INFINITY, "-inf", "-inf"),
        (f64::NAN, "none", "none"),
    ] {
        assert_eq!(number(value), six, "{value}");
        assert_eq!(tolerance_text(value), two, "{value}");
    }
    // Refused although the printed value equals the printed bound.
    let c = case(vec![friction("f", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sticking, 0.0, Some(300.0 + 2.0 * TOL_F))]);
    let findings = check(&c);
    assert_eq!(findings.iter().map(|f| f.law).collect::<Vec<_>>(), [Law::StickingBeyondCapacity]);
    let text = message("case:c", &findings[0], 0);
    assert!(text.contains("published force 300 N against 300 N, tolerance 1.0e-6 N."), "{text}");
}

#[test]
fn identifiers_are_clipped_at_a_character_boundary() {
    let exact = "a".repeat(ID_BYTES);
    assert_eq!(clip(&exact), exact);
    let long = "b".repeat(ID_BYTES + 1);
    assert_eq!(clip(&long), format!("{}...", "b".repeat(ID_BYTES - 3)));
    // A multi-byte character straddling the cut is dropped whole.
    let wide = format!("{}é{}", "c".repeat(ID_BYTES - 4), "d".repeat(10));
    let clipped = clip(&wide);
    assert!(clipped.len() <= ID_BYTES, "{}", clipped.len());
    assert_eq!(clipped, format!("{}...", "c".repeat(ID_BYTES - 4)));
}

/// The longest message: every slot at its longest, the longest kind, law,
/// quantity, unit and bound. Every other combination is no longer.
#[test]
fn the_message_is_at_most_its_bound_and_reaches_it() {
    let id: &'static str = Box::leak("i".repeat(ID_BYTES + 40).into_boxed_str());
    let widest = -1.2345678901234567e-300_f64;
    assert_eq!(number(widest), "-1.23457e-300");
    assert_eq!(tolerance_text(widest), "-1.2e-300");
    let kinds = [UP, DOWN, LIFT_UP, Kind::LiftOff(Sense::Negative), GAP_UP, GAP_DOWN, Kind::Friction { coefficient: Read::One(1.0), normal: Normal::Entered(Read::One(1.0)) }];
    let quantities = [Quantity::Force, Quantity::Displacement, Quantity::Slip, Quantity::Normal, Quantity::StateCode, Quantity::SumOfForces, Quantity::ReactionTotal, Quantity::RowBound];
    // Every other quantity (each fact by name, each row by kind and axis) is no
    // longer than the longest of these, so it is covered by them.
    let widest_quantity = quantities.iter().map(|q| q.text().len()).max().unwrap();
    let rows = [RowKind::State, RowKind::Displacement, RowKind::Relative, RowKind::Reaction, RowKind::NormalInput, RowKind::NormalDerived, RowKind::Component];
    let dofs = [None, Some(Dof::Ux), Some(Dof::Uy), Some(Dof::Uz), Some(Dof::Rx), Some(Dof::Ry), Some(Dof::Rz)];
    for q in FACTS.map(Quantity::Fact).into_iter().chain(rows.into_iter().flat_map(|k| dofs.map(|d| Quantity::Row(k, d)))) {
        assert!(q.text().len() <= widest_quantity, "{q:?}: {}", q.text());
    }
    let units = [Unit::Newton, Unit::NewtonMetre, Unit::Millimetre, Unit::Radian, Unit::Code];
    let bounds = [Bound::Value(widest), Bound::Interval(widest, widest), Bound::Codes("0, 2 or 3"), Bound::Codes("0 or 1"), Bound::Codes("a published normal row"), Bound::Codes("0, 1, 2 or 3"), Bound::Codes("a finite number"), Bound::Codes("a fixed degree of freedom"), Bound::Codes("a published support"), Bound::Codes("a formable total"), Bound::Codes("a published value"), Bound::Codes("one published value"), Bound::Codes("a row its kind publishes"), Bound::Codes("a nonlinear support's row")];
    let states = [Some(State::Inactive), Some(State::Active), Some(State::Sticking), Some(State::Sliding), Some(State::Unknown), None];
    let mut longest = 0;
    for law in LAWS {
        for kind in kinds {
            for subject in [Subject::Support { id, kind, dof: Dof::Ux, node: id }, Subject::Group { members: vec![id; 3], dof: Dof::Ux, node: id }, Subject::Named { id }] {
                for quantity in quantities {
                    for unit in units {
                        for bound in bounds {
                            for state in states {
                                let f = Finding { law, subject: subject.clone(), state, quantity, published: widest, bound, tolerance: widest, unit };
                                let text = message(id, &f, usize::MAX);
                                assert!(text.len() <= MESSAGE_BOUND, "{} > {MESSAGE_BOUND}: {text}", text.len());
                                longest = longest.max(text.len());
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(longest, MESSAGE_BOUND);
}

#[test]
fn state_codes_and_dof_tokens_map_one_to_one() {
    assert_eq!([0.0, 1.0, 2.0, 3.0].map(State::from_code), [Some(State::Inactive), Some(State::Active), Some(State::Sticking), Some(State::Sliding)]);
    assert_eq!(State::from_code(4.0), None);
    assert_eq!(State::from_code(0.5), None);
    for (token, dof, translational) in [("ux", Dof::Ux, true), ("UY", Dof::Uy, true), ("uz", Dof::Uz, true), ("RX", Dof::Rx, false), ("ry", Dof::Ry, false), ("Rz", Dof::Rz, false)] {
        assert_eq!(Dof::parse(token), Some(dof));
        assert_eq!(dof.token(), token.to_ascii_uppercase());
        assert_eq!(dof.translational(), translational);
    }
    assert_eq!(Dof::parse("UW"), None);
    assert_eq!([State::Inactive, State::Active, State::Sticking, State::Sliding].map(State::token), ["inactive", "active", "sticking", "sliding"]);
}

#[test]
fn a_released_force_on_a_free_row_is_judged_on_that_row_s_stated_bound() {
    // The case scale gives tolF = 1e-6 N; the row states 1e-3 N.
    let free = |f: f64| Support { free_row_bound: Read::One(1e-3), ..support("g", GAP_UP, State::Inactive, 0.0, Some(f)) };
    assert_eq!(one(free(1e-3)), Vec::<Law>::new());
    assert_eq!(one(free(-1e-3)), Vec::<Law>::new());
    assert_eq!(one(free(2e-3)), [Law::ReleasedCarriesForce]);
    // A row bound below the case's tolerance changes nothing: the larger holds.
    let tight = |f: f64| Support { free_row_bound: Read::One(1e-12), ..support("g", GAP_UP, State::Inactive, 0.0, Some(f)) };
    assert_eq!(one(tight(TOL_F)), Vec::<Law>::new());
    assert_eq!(one(tight(2.0 * TOL_F)), [Law::ReleasedCarriesForce]);
    // No free row (a held degree of freedom): the case scale alone.
    assert_eq!(one(support("g", GAP_UP, State::Inactive, 0.0, Some(2.0 * TOL_F))), [Law::ReleasedCarriesForce]);
    // A sliding support's force on a free row is that row's total too (round two, D1):
    // its capacity is judged within the row's bound, and beyond it refused.
    let slider = |f: f64| Support { free_row_bound: Read::One(1e-3), normal: Read::One(1000.0), ..support("f", Kind::Friction { coefficient: Read::One(0.3), normal: Normal::Entered(Read::One(1000.0)) }, State::Sliding, 0.4, Some(f)) };
    assert_eq!(one(slider(-300.0 - 2.0 * TOL_F)), Vec::<Law>::new());
    assert_eq!(one(slider(-300.0 - 1e-3)), Vec::<Law>::new());
    assert_eq!(one(slider(-300.0 - 2e-3)), [Law::SlidingNotAtCapacity]);
    // Nor an active one's.
    let active = Support { free_row_bound: Read::One(1e-3), ..support("s", UP, State::Active, 0.0, Some(-2.0 * TOL_F)) };
    assert_eq!(one(active), [Law::HolderOnFreeRow, Law::StopPulls]);
    // The balance at a free row takes the row's bound too, and only there.
    let released = |f: f64, bound: Option<f64>| Support { free_row_bound: bound.map_or(Read::Absent, Read::One), ..support("g", GAP_UP, State::Inactive, 0.0, Some(f)) };
    assert_eq!(laws(&with_total(case(vec![released(5e-4, Some(1e-3))]), Read::One(-4e-4))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![released(5e-4, Some(1e-3))]), Read::One(-2e-3))), [Law::NodeOutOfBalance, Law::GroupInfeasible]);
    // The feasibility at a free row: the total is the row's residual.
    assert_eq!(laws(&with_total(case(vec![released(5e-4, Some(1e-3))]), Read::One(1e-3))), Vec::<Law>::new());
    let withheld = |bound: Option<f64>| Support { free_row_bound: bound.map_or(Read::Absent, Read::One), ..support("g", GAP_UP, State::Inactive, 0.0, None) };
    assert_eq!(laws(&with_total(case(vec![withheld(Some(1e-3))]), Read::One(-1e-3))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![withheld(Some(1e-3))]), Read::One(-2e-3))), [Law::GroupInfeasible]);
    assert_eq!(laws(&with_total(case(vec![withheld(None)]), Read::One(-2.0 * TOL_F))), [Law::GroupInfeasible]);
    assert_eq!(laws(&with_total(case(vec![released(0.0, None)]), Read::One(2.0 * TOL_F))), [Law::NodeOutOfBalance, Law::GroupInfeasible]);
}

// Round 1 of the independent review (PR 657): each case below failed on the
// reviewed head (the reviewers' runs of the same facts are in the pull request).

/// The second reviewer's NaN facts (its `part_s5`), exactly: each support with a
/// NaN displacement, force and (friction) normal, and a NaN node total. Every one
/// is named [`Law::NotFinite`]; nothing passes.
#[test]
fn review_a_fact_that_is_not_finite_is_a_finding() {
    let sc = Scale { force: 1000.0, moment: 1000.0, translation: 10.0, rotation: 10.0 };
    let nan = |s: Support<'static>| Support { node: "n", displacement: Read::One(f64::NAN), force: Read::One(f64::NAN), component: Read::One(f64::NAN), ..s };
    let cases = [
        nan(support("s", UP, State::Inactive, 0.0, Some(0.0))),
        nan(support("s", UP, State::Active, 0.0, Some(0.0))),
        Support { normal: Read::One(f64::NAN), ..nan(friction("s", Normal::Entered(Read::One(1000.0)), 0.0, State::Sliding, 0.0, Some(0.0))) },
    ];
    for s in cases {
        let c = Case { id: "c", held: false, supports: vec![s], holders: Vec::new(), totals: vec![NodeTotal { node: "n", dof: Dof::Uy, total: Read::One(f64::NAN) }], scale: sc, rows: Vec::new(), free_row_report: Read::One(0.0), capacity_fraction: PHI };
        // The support's facts, then the group's total.
        assert_eq!(laws(&c), [Law::NotFinite, Law::NotFinite]);
    }
    // Each fact alone, and a total alone; an infinite value as a NaN; in a held-status
    // solve too (accounting).
    let base = || support("a", UP, State::Active, 0.0, Some(5.0));
    for s in [Support { displacement: Read::One(f64::INFINITY), ..base() }, Support { force: Read::One(f64::NEG_INFINITY), ..base() }, Support { free_row_bound: Read::One(f64::NAN), ..support("g", GAP_UP, State::Inactive, 0.0, Some(0.0)) },
              support("g", Kind::Gap { sense: Sense::Positive, clearance: Read::One(f64::NAN) }, State::Inactive, 0.0, Some(0.0)),
              friction("f", Normal::Entered(Read::One(f64::NAN)), 100.0, State::Sticking, 0.0, Some(0.0)), friction("f", Normal::Linear { source: "guide", dof: Dof::Uz, published: Read::One(f64::NAN), withheld: false }, 100.0, State::Sticking, 0.0, Some(0.0)),
              Support { kind: Kind::Friction { coefficient: Read::One(f64::NAN), normal: Normal::Entered(Read::One(100.0)) }, ..friction("f", Normal::Entered(Read::One(100.0)), 100.0, State::Sticking, 0.0, Some(0.0)) }] {
        assert_eq!(one(s.clone()), [Law::NotFinite], "{s:?}");
        let c = Case { held: true, ..case(vec![Support { held_against_solution: true, ..s }]) };
        assert_eq!(laws(&c), [Law::NotFinite]);
    }
    assert_eq!(laws(&with_total(case(vec![base()]), Read::One(f64::NAN))), [Law::NotFinite]);
}

/// The first reviewer's slip (its `continuous_law_edges` witness), exactly: an
/// entered 0.5 N normal at mu 0.25 (capacity 0.125 N), the force opposing the
/// smallest positive binary64 slip. Signs are compared, so it is admitted; in both
/// directions; and a force following that slip is refused.
#[test]
fn review_the_smallest_slip_is_judged_by_its_sign() {
    let tiny = f64::from_bits(1);
    let shoe = |delta: f64, force: f64| Support {
        displacement: Read::One(delta),
        nodal: Read::One(delta),
        force: Read::One(force),
        component: Read::One(force),
        withheld: false,
        normal: Read::One(0.5),
        kind: Kind::Friction { coefficient: Read::One(0.25), normal: Normal::Entered(Read::One(0.5)) },
        ..support("f", UP, State::Sliding, 0.0, None)
    };
    assert_eq!(one(shoe(tiny, -0.125)), Vec::<Law>::new());
    assert_eq!(one(shoe(-tiny, 0.125)), Vec::<Law>::new());
    assert_eq!(one(shoe(tiny, 0.125)), [Law::SlidingWithSlip]);
    assert_eq!(one(shoe(-tiny, -0.125)), [Law::SlidingWithSlip]);
}

/// An open gap's limit is its clearance plus the motion tolerance, not more: at
/// 0.99 of the tolerance past it the gap is admitted, at 1.01 refused (the first
/// reviewer's surviving mutant raised it to 1.5 times).
#[test]
fn review_an_open_gap_is_refused_just_past_its_tolerance() {
    let open = |delta: f64| support("g", GAP_UP, State::Inactive, delta, Some(0.0));
    assert_eq!(one(open(1.0 + 0.99 * TOL_U)), Vec::<Law>::new());
    assert_eq!(one(open(1.0 + 1.01 * TOL_U)), [Law::GapOpenPastClearance]);
    let down = |delta: f64| support("g", GAP_DOWN, State::Inactive, delta, Some(0.0));
    assert_eq!(one(down(-1.0 - 0.99 * TOL_U)), Vec::<Law>::new());
    assert_eq!(one(down(-1.0 - 1.01 * TOL_U)), [Law::GapOpenPastClearance]);
}

/// A support with no known state (a code outside 0 to 3) is a finding of its own,
/// in every solve, and leaves its group unjudged; a state that is not published is
/// the same finding, naming the state code as a fact.
#[test]
fn review_an_unknown_state_is_a_finding() {
    let unpublished = Support { state: Read::Absent, ..support("g", GAP_UP, State::Inactive, 0.0, Some(-3.0)) };
    assert_eq!(laws(&case(vec![unpublished.clone()])), [Law::StateUnknown]);
    assert_eq!(check(&case(vec![unpublished]))[0].quantity, Quantity::Fact(Fact::State));
    assert_eq!(one(support("g", GAP_UP, State::Unknown, 0.0, Some(-3.0))), [Law::StateUnknown]);
    let held = Case { held: true, ..case(vec![Support { held_against_solution: true, ..support("g", GAP_UP, State::Unknown, 0.0, Some(-3.0)) }]) };
    assert_eq!(laws(&held), [Law::StateUnknown]);
    assert_eq!(laws(&with_total(case(vec![support("g", GAP_UP, State::Unknown, 0.0, Some(-3.0))]), Read::One(-3.0))), [Law::StateUnknown]);
}

/// Its action component states the same force as its force row within the force
/// tolerance. A component published for a withheld force, or a row naming a
/// support the case does not publish, does not belong (part 3 of round two).
#[test]
fn review_every_row_of_a_support_s_own_force_agrees() {
    let restated = |component: f64| Support { component: Read::One(component), ..support("g", GAP_UP, State::Inactive, 0.0, Some(0.0)) };
    assert_eq!(one(restated(0.0)), Vec::<Law>::new());
    assert_eq!(one(restated(TOL_F)), Vec::<Law>::new());
    assert_eq!(one(restated(7.0)), [Law::ForceRowsDisagree]);
    assert_eq!(one(restated(2.0 * TOL_F)), [Law::ForceRowsDisagree]);
    let row = |support| Row { support, kind: RowKind::Component, dof: Some(Dof::Uy), value: 0.0 };
    let withheld = Case { rows: vec![row("g")], ..case(vec![support("g", GAP_UP, State::Inactive, 0.0, None)]) };
    assert_eq!(laws(&withheld), [Law::RowOutOfPlace]);
    let stranger = Case { rows: vec![row("nobody")], ..case(vec![]) };
    assert_eq!(laws(&stranger), [Law::RowOutOfPlace]);
}

/// Round two: the action component states the force row's number a second time, so
/// the two agree within the case tolerance even where the force is the total of a
/// row the final solve left free (REQ-014: a support's own published numbers
/// compared with each other stay on the case scale). The row's bound, 1e-3 N here,
/// never widens the comparison: a released and a sliding support on a free row pass
/// at the case tolerance and are refused just beyond it and inside the bound.
#[test]
fn round_two_the_component_agrees_with_the_force_row_on_the_case_scale_on_a_free_row() {
    let released = |c: f64| Support { free_row_bound: Read::One(1e-3), component: Read::One(c), ..support("g", GAP_UP, State::Inactive, 0.0, Some(0.0)) };
    assert_eq!(one(released(TOL_F)), Vec::<Law>::new());
    assert_eq!(one(released(-TOL_F)), Vec::<Law>::new());
    assert_eq!(one(released(2.0 * TOL_F)), [Law::ForceRowsDisagree]);
    assert_eq!(one(released(-2.0 * TOL_F)), [Law::ForceRowsDisagree]);
    assert_eq!(one(released(5e-4)), [Law::ForceRowsDisagree], "inside the row's bound");
    // Capacity 300 N against the slip, published at it; the component off by c.
    let slider = |c: f64| Support { free_row_bound: Read::One(1e-3), component: Read::One(-300.0 + c), ..friction("f", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sliding, 0.4, Some(-300.0)) };
    assert_eq!(one(slider(0.0)), Vec::<Law>::new());
    assert_eq!(one(slider(0.9 * TOL_F)), Vec::<Law>::new());
    assert_eq!(one(slider(-0.9 * TOL_F)), Vec::<Law>::new());
    assert_eq!(one(slider(1.1 * TOL_F)), [Law::ForceRowsDisagree]);
    assert_eq!(one(slider(-1.1 * TOL_F)), [Law::ForceRowsDisagree]);
    assert_eq!(one(slider(5e-4)), [Law::ForceRowsDisagree], "inside the row's bound");
}

/// A support published active or sticking on a degree of freedom the final solve
/// left free is a finding of its own (a holder fixes its DOF); a sliding or released
/// one there is not.
#[test]
fn review_a_holder_on_a_free_row_is_a_finding() {
    let free = |s: Support<'static>| Support { free_row_bound: Read::One(1e-3), ..s };
    assert_eq!(one(free(support("s", UP, State::Active, 0.0, Some(0.0)))), [Law::HolderOnFreeRow]);
    assert_eq!(one(free(friction("f", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sticking, 0.0, Some(0.0)))), [Law::HolderOnFreeRow]);
    assert_eq!(one(free(friction("f", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sliding, 0.4, Some(-300.0)))), Vec::<Law>::new());
    assert_eq!(one(free(support("g", GAP_UP, State::Inactive, 0.0, Some(0.0)))), Vec::<Law>::new());
    // Kept for a support a held-status report names: a holder fixes its DOF in any
    // solve (an accounting law, round two, D3).
    let named = Case { held: true, ..case(vec![Support { held_against_solution: true, ..free(support("s", UP, State::Active, 0.0, Some(0.0))) }]) };
    assert_eq!(laws(&named), [Law::HolderOnFreeRow]);
}

/// The row bound at a group (Agent 0's rule): it holds where the final solve left
/// the row free and no member is published active or sticking; a group with a
/// holder is judged on the case scale. A slider beside an open gap is a right case
/// within the bound; the same total with a holder is refused.
#[test]
fn review_the_row_bound_at_a_group_holds_only_without_a_holder() {
    let bound = Some(1e-3);
    let slider = Support { free_row_bound: bound.map_or(Read::Absent, Read::One), ..friction("f", Normal::Entered(Read::One(1e-4)), 1e-4, State::Sliding, 0.4, None) };
    let gap = Support { free_row_bound: bound.map_or(Read::Absent, Read::One), ..support("g", GAP_UP, State::Inactive, 0.0, None) };
    // Capacity 3e-5 N against the slip: the point -3e-5; a residual 0.5 mN beside it.
    assert_eq!(laws(&with_total(case(vec![slider.clone(), gap.clone()]), Read::One(-3e-5 + 5e-4))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![slider.clone(), gap.clone()]), Read::One(-3e-5 + 2e-3))), [Law::GroupInfeasible]);
    // Two released gaps: the bound holds.
    assert_eq!(laws(&with_total(case(vec![gap.clone(), Support { id: "h", ..gap.clone() }]), Read::One(9e-4))), Vec::<Law>::new());
    // With a holder in the group the case scale holds (and the holder is named).
    let holder = Support { free_row_bound: bound.map_or(Read::Absent, Read::One), ..support("s", UP, State::Active, 0.0, None) };
    assert_eq!(laws(&with_total(case(vec![holder, gap]), Read::One(-5e-4))), [Law::HolderOnFreeRow, Law::GroupInfeasible]);
    // A slider's own force on a free row is the row's total (D1): its capacity holds
    // within the row's bound, and its sign is judged only beyond it.
    let off = |f: f64| Support { free_row_bound: bound.map_or(Read::Absent, Read::One), ..friction("f", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sliding, 0.4, Some(f)) };
    assert_eq!(one(off(-300.0 - 2.0 * TOL_F)), Vec::<Law>::new());
    assert_eq!(one(off(-300.0 - 2e-3)), [Law::SlidingNotAtCapacity]);
    let small = |f: f64| Support { free_row_bound: bound.map_or(Read::Absent, Read::One), ..friction("f", Normal::Entered(Read::One(1e-4)), 1e-4, State::Sliding, 0.4, Some(f)) };
    // A capacity inside the bound: the sign is the row's rounding, but an entered
    // normal's capacity takes the bound only up to a hundredth of itself (Agent 0,
    // round two), so a force that far from it is refused.
    assert_eq!(one(small(5e-4)), [Law::SlidingNotAtCapacity], "a capacity inside the bound");
    assert_eq!(one(small(2e-3)), [Law::SlidingNotAtCapacity, Law::SlidingWithSlip]);
    // The reviewer's M2: a group with a sticking member is judged on the case scale.
    let sticker = Support { free_row_bound: bound.map_or(Read::Absent, Read::One), ..friction("f", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sticking, 0.0, None) };
    let open = Support { free_row_bound: bound.map_or(Read::Absent, Read::One), ..support("g", GAP_UP, State::Inactive, 0.0, None) };
    assert_eq!(laws(&with_total(case(vec![sticker, open]), Read::One(400.0))), [Law::HolderOnFreeRow, Law::GroupInfeasible]);
}

/// Agent 0, round two: an entered normal's sliding force against its capacity is
/// refused beyond the larger of the case tolerance and the smaller of its free
/// row's bound and a hundredth of the capacity. The family's own figure (2.42 N on
/// a capacity of 50,000 N against a bound of 1,190 N) passes; a force 600 N off
/// (beyond 500 N, inside the bound) is refused. Below the fraction's term the bound
/// governs; off a free row, or at a capacity of zero, the case tolerance alone. A
/// derived normal's term is the fraction alone, with no row bound
/// (`a_derived_normal_s_sliding_force_is_held_to_the_capacity_fraction`).
#[test]
fn round_two_an_entered_slider_s_bound_is_capped_at_a_hundredth_of_its_capacity() {
    let big = Scale { force: 200_000.0, ..scale() };
    let tol_f = 1e-9 * big.force;
    // N = 1e5 N, mu 0.5: capacity 50,000 N; a bound of 1,190 N above its hundredth (500 N).
    let slider = |f: f64, bound: Read, mu: f64| Support {
        free_row_bound: bound,
        normal: Read::One(1e5),
        ..support("f", Kind::Friction { coefficient: Read::One(mu), normal: Normal::Entered(Read::One(1e5)) }, State::Sliding, 0.4, Some(f))
    };
    let judge = |s: Support<'static>| laws(&Case { scale: big, ..case(vec![s]) });
    assert_eq!(judge(slider(-50_000.0 - 2.42, Read::One(1190.0), 0.5)), Vec::<Law>::new(), "the family's figure");
    assert_eq!(judge(slider(-50_000.0 - 499.0, Read::One(1190.0), 0.5)), Vec::<Law>::new(), "inside a hundredth");
    assert_eq!(judge(slider(-50_000.0 - 600.0, Read::One(1190.0), 0.5)), [Law::SlidingNotAtCapacity], "inside the bound, beyond a hundredth");
    // A bound below the hundredth governs.
    assert_eq!(judge(slider(-50_000.0 - 9.0, Read::One(10.0), 0.5)), Vec::<Law>::new());
    assert_eq!(judge(slider(-50_000.0 - 11.0, Read::One(10.0), 0.5)), [Law::SlidingNotAtCapacity]);
    // No free row: the case tolerance alone, an edge on each side.
    assert_eq!(judge(slider(-50_000.0 - 0.5 * tol_f, Read::Absent, 0.5)), Vec::<Law>::new());
    assert_eq!(judge(slider(-50_000.0 - 2.0 * tol_f, Read::Absent, 0.5)), [Law::SlidingNotAtCapacity]);
    // A coefficient of zero: the ceiling is zero and the case tolerance holds (kd5's
    // frictionless reference f1_mu0 publishes through the gate on this term:
    // core/product_physics/tests/support_law_gate.rs, COMMITTED).
    assert_eq!(judge(slider(-tol_f, Read::One(1190.0), 0.0)), Vec::<Law>::new());
    assert_eq!(judge(slider(-2.0 * tol_f, Read::One(1190.0), 0.0)), [Law::SlidingNotAtCapacity]);
    assert_eq!(entered_capacity_tolerance(&big, Dof::Uy, true, Some(1190.0), 50_000.0, PHI), PHI * 50_000.0);
    assert_eq!(entered_capacity_tolerance(&big, Dof::Uy, true, Some(1190.0), 0.0, PHI), tol_f);
    assert_eq!(entered_capacity_tolerance(&big, Dof::Uy, false, Some(1190.0), 50_000.0, PHI), tol_f);
    // A derived (linear-source) normal takes no row bound: 600 N off a capacity of
    // 50,000 N is past the fraction's 500 N, although inside the row's 1,190 N.
    let derived = Support {
        free_row_bound: Read::One(1190.0),
        normal: Read::One(1e5),
        ..support("f", Kind::Friction { coefficient: Read::One(0.5), normal: Normal::Linear { source: "guide", dof: Dof::Uz, published: Read::One(-1e5), withheld: false } }, State::Sliding, 0.4, Some(-50_600.0))
    };
    assert_eq!(judge(derived), [Law::SlidingNotAtCapacity]);
}

/// DEL-04-04, Convergence: with a normal derived from another support, a sliding
/// force is the law's when it agrees with its capacity within the larger of the case
/// tolerance and the capacity fraction of the capacity (at most `PHI` of it), with no
/// row bound, on a free row or off one; in a group the member's admissible point is
/// widened by the same on each side, and an entered normal's is not. An edge on each
/// side of each.
#[test]
fn a_derived_normal_s_sliding_force_is_held_to_the_capacity_fraction() {
    let big = Scale { force: 200_000.0, ..scale() };
    let tol_f = 1e-9 * big.force;
    // N = 1e5 N derived from a guide, mu 0.5: capacity 50,000 N, slip positive.
    let capacity = 50_000.0;
    let edge = PHI * capacity;
    let derived = |f: f64, bound: Read, mu: f64| Support {
        free_row_bound: bound,
        normal: Read::One(1e5),
        ..support("f", Kind::Friction { coefficient: Read::One(mu), normal: Normal::Linear { source: "guide", dof: Dof::Uz, published: Read::One(-1e5), withheld: false } }, State::Sliding, 0.4, Some(f))
    };
    let judge = |s: Support<'static>| laws(&Case { scale: big, ..case(vec![s]) });
    for bound in [Read::One(1190.0), Read::One(10.0), Read::Absent] {
        assert_eq!(judge(derived(-capacity - 0.99 * edge, bound, 0.5)), Vec::<Law>::new(), "{bound:?}");
        assert_eq!(judge(derived(-capacity + 0.99 * edge, bound, 0.5)), Vec::<Law>::new(), "{bound:?}");
        assert_eq!(judge(derived(-capacity - 1.01 * edge, bound, 0.5)), [Law::SlidingNotAtCapacity], "{bound:?}");
        assert_eq!(judge(derived(-capacity + 1.01 * edge, bound, 0.5)), [Law::SlidingNotAtCapacity], "{bound:?}");
    }
    // A coefficient of zero: the fraction's term is zero and the case tolerance holds.
    assert_eq!(judge(derived(-0.5 * tol_f, Read::Absent, 0.0)), Vec::<Law>::new());
    assert_eq!(judge(derived(-2.0 * tol_f, Read::Absent, 0.0)), [Law::SlidingNotAtCapacity]);
    assert_eq!(derived_capacity_tolerance(&big, Dof::Uy, capacity, PHI), edge);
    assert_eq!(derived_capacity_tolerance(&big, Dof::Uy, 0.0, PHI), tol_f);
    // In a group beside an open gap, every force published and balanced: the member's
    // set is its point widened by the fraction's term, so a force its own law admits
    // is feasible, and one past it is refused by both.
    let gap = support("g", GAP_UP, State::Inactive, 0.0, Some(0.0));
    let grouped = |s: Support<'static>, total: f64| laws(&with_total(Case { scale: big, ..case(vec![s, gap.clone()]) }, Read::One(total)));
    let f = -capacity - 0.99 * edge;
    assert_eq!(grouped(derived(f, Read::Absent, 0.5), f), Vec::<Law>::new());
    let f = -capacity + 0.99 * edge;
    assert_eq!(grouped(derived(f, Read::Absent, 0.5), f), Vec::<Law>::new());
    let f = -capacity - 1.01 * edge;
    assert_eq!(grouped(derived(f, Read::Absent, 0.5), f), [Law::SlidingNotAtCapacity, Law::GroupInfeasible]);
    // An entered normal's point is not widened: the same force is refused off a free
    // row by its own law and by the group.
    let entered = |f: f64| Support { normal: Read::One(1e5), ..support("f", Kind::Friction { coefficient: Read::One(0.5), normal: Normal::Entered(Read::One(1e5)) }, State::Sliding, 0.4, Some(f)) };
    let f = -capacity - 0.99 * edge;
    assert_eq!(grouped(entered(f), f), [Law::SlidingNotAtCapacity, Law::GroupInfeasible]);
}

/// J2 (third round): a sticking or sliding support's normal bears where it is above
/// zero on the published number, whatever its source (DEL-04-04, REQ-014). A
/// bearing source published active with zero force gives a normal of exactly zero:
/// the shoe sliding or sticking there is refused, carrying nothing (as the reader
/// built it) or carrying a force; inactive there it is admitted. The tie: a source a
/// hair on its bearing side gives a hair of a normal, which bears by the solve's own
/// test, and the shoe sliding at its hair of capacity, or sticking, is admitted.
#[test]
fn round_three_a_bearing_normal_bears_above_zero_whatever_its_source() {
    let rest = |state, f: f64| Support { id: "rest", dof: Dof::Uz, ..support("rest", UP, state, 0.0, Some(f)) };
    let shoe = |state, n: f64, delta: f64, f: f64| friction("f", Normal::Bearing("rest"), n, state, delta, Some(f));
    assert_eq!(laws(&case(vec![shoe(State::Sliding, 0.0, 0.4, 0.0), rest(State::Active, 0.0)])), [Law::FrictionWithoutBearingNormal]);
    assert_eq!(laws(&case(vec![shoe(State::Sticking, 0.0, 0.0, 0.0), rest(State::Active, 0.0)])), [Law::FrictionWithoutBearingNormal]);
    assert_eq!(laws(&case(vec![shoe(State::Sliding, 0.0, 0.4, -100.0), rest(State::Active, 0.0)])), [Law::FrictionWithoutBearingNormal, Law::SlidingNotAtCapacity]);
    assert_eq!(laws(&case(vec![shoe(State::Inactive, 0.0, 0.4, 0.0), rest(State::Active, 0.0)])), Vec::<Law>::new());
    let hair = 1e-12;
    assert!(hair < TOL_F);
    assert_eq!(laws(&case(vec![shoe(State::Sliding, hair, 0.4, -0.3 * hair), rest(State::Active, hair)])), Vec::<Law>::new());
    assert_eq!(laws(&case(vec![shoe(State::Sticking, hair, 0.0, 0.0), rest(State::Active, hair)])), Vec::<Law>::new());
}

/// The reviewer's M8: a sliding support's admissible set is the point opposing its
/// slip only where it has slipped. At zero slip (refused by its own law where the
/// capacity is above zero) the set is the whole capacity interval, so its group is
/// not refused a second time for a total inside it; with the slip condition removed
/// the set would be the point -capacity and a total of +capacity refused.
#[test]
fn review_2_a_sliding_support_s_set_is_its_slip_opposing_point_only_where_it_slipped() {
    let shoe = |delta: f64| friction("f", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sliding, delta, None);
    assert_eq!(laws(&with_total(case(vec![shoe(0.0)]), Read::One(300.0))), [Law::SlidingWithoutSlip]);
    assert_eq!(laws(&with_total(case(vec![shoe(0.0)]), Read::One(-300.0))), [Law::SlidingWithoutSlip]);
    // Slipped: the point -300 opposing a positive slip.
    assert_eq!(laws(&with_total(case(vec![shoe(1.0)]), Read::One(-300.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![shoe(1.0)]), Read::One(300.0))), [Law::GroupInfeasible]);
}

/// Round two, C (i): a friction support published sticking or sliding bears on its
/// normal, so a one-way or lift-off source is published active (DEL-04-04); the
/// reviewer's shoe with a zero normal relabelled sliding is refused. Suspended for a
/// support a held-status report names (an admissibility law).
#[test]
fn round_two_a_sticking_or_sliding_support_s_source_is_published_active() {
    let rest = |state| Support { id: "rest", dof: Dof::Uz, ..support("rest", UP, state, 0.0, Some(0.0)) };
    let shoe = |state, delta| friction("f", Normal::Bearing("rest"), 0.0, state, delta, Some(0.0));
    assert_eq!(laws(&case(vec![shoe(State::Inactive, 0.4), rest(State::Inactive)])), Vec::<Law>::new());
    assert_eq!(laws(&case(vec![shoe(State::Sliding, 0.4), rest(State::Inactive)])), [Law::FrictionWithoutBearingNormal]);
    assert_eq!(laws(&case(vec![shoe(State::Sticking, 0.0), rest(State::Inactive)])), [Law::FrictionWithoutBearingNormal]);
    let named = Support { held_against_solution: true, ..shoe(State::Sliding, 0.4) };
    assert_eq!(laws(&Case { held: true, ..case(vec![named, rest(State::Inactive)]) }), Vec::<Law>::new());
}

/// Round two, C (ii): an entered or linear-source normal bears where it is above zero
/// on the number itself, the solve's own test observed at the tie (0 inactive; 5e-324
/// and 1e-12 sticking or sliding; a negative entered normal inactive). A sticking or
/// sliding support at a zero or negative normal is refused; at the smallest positive
/// one it is not, nor at a capacity of zero for a coefficient of zero (kd5 f1_mu0).
#[test]
fn round_two_an_entered_or_linear_normal_bears_above_zero() {
    let entered = |n: f64, state, mu: f64| Support { kind: Kind::Friction { coefficient: Read::One(mu), normal: Normal::Entered(Read::One(n)) }, ..friction("f", Normal::Entered(Read::One(n)), n, state, if state == State::Sliding { 0.4 } else { 0.0 }, Some(0.0)) };
    for state in [State::Sticking, State::Sliding] {
        assert_eq!(one(entered(0.0, state, 0.3)), [Law::FrictionWithoutBearingNormal], "{state:?} at zero");
        assert_eq!(one(entered(-1.0, state, 0.3)).first(), Some(&Law::FrictionWithoutBearingNormal), "{state:?} below zero");
        assert_eq!(one(entered(5e-324, state, 0.3)), Vec::<Law>::new(), "{state:?} at the smallest positive normal");
        assert_eq!(one(entered(100.0, state, 0.0)), Vec::<Law>::new(), "{state:?}, a coefficient of zero");
    }
    assert_eq!(one(entered(0.0, State::Inactive, 0.3)), Vec::<Law>::new());
    let linear = |n: f64, state| friction("f", Normal::Linear { source: "guide", dof: Dof::Uz, published: Read::One(-n), withheld: false }, n, state, if state == State::Sliding { 0.4 } else { 0.0 }, Some(0.0));
    assert_eq!(one(linear(0.0, State::Sliding)), [Law::FrictionWithoutBearingNormal]);
    assert_eq!(one(linear(1e-12, State::Sliding)), Vec::<Law>::new());
}

/// A normal alone that is not a number is named [`Law::NotFinite`] (the displacement
/// and force finite).
#[test]
fn review_a_normal_alone_that_is_not_finite_is_a_finding() {
    let s = friction("f", Normal::Entered(Read::One(1000.0)), f64::NAN, State::Sliding, 0.4, Some(-300.0));
    assert_eq!(one(s), [Law::NotFinite]);
    let s = friction("f", Normal::Entered(Read::One(1000.0)), f64::INFINITY, State::Sticking, 0.0, Some(0.0));
    assert_eq!(one(s), [Law::NotFinite]);
}

/// A support that cannot be judged leaves its group unjudged: only its own finding
/// is named, though the total breaks the balance.
#[test]
fn review_an_unjudged_member_leaves_its_group_unjudged() {
    assert_eq!(laws(&with_total(case(vec![support("g", GAP_UP, State::Unknown, 0.0, Some(-3.0))]), Read::One(5.0))), [Law::StateUnknown]);
    assert_eq!(laws(&with_total(case(vec![support("g", GAP_UP, State::Inactive, f64::NAN, Some(0.0))]), Read::One(5.0))), [Law::NotFinite]);
}

/// A held-status solve's message ends with what it withholds; an ordinary one's with
/// the blocked document.
#[test]
fn review_the_held_message_says_what_it_withholds() {
    let c = case(vec![support("support:rest", UP, State::Inactive, 0.0, Some(-5000.0))]);
    let findings = check(&c);
    assert!(message_held("case:S", &findings[0], 0).ends_with("Further findings in this case: 0. The combination it serves is withheld"));
    assert!(message("case:S", &findings[0], 0).ends_with("Further findings in this case: 0. No result of this document is published."));
}

/// Round two, part 2: the table of facts, generated from [`FACTS`] and [`need`].
/// Every fact of every support kind that has it, in an ordinary and a held-status
/// solve, with the ground moved and not, published and withheld, made absent, not
/// a number, infinite either way and repeated, is a finding that names it (absent
/// only where the fact is required; an optional fact's absence has its own
/// meaning). A fact added to [`FACTS`] that no kind reads, or that none of these
/// faults refuses, fails here; `Support::read` and `read_mut` have no wildcard over
/// [`Fact`], so a fact without a reading does not compile.
#[test]
fn round_two_every_fact_absent_or_not_finite_is_a_finding() {
    // FACTS is every variant once, in declaration order (the index `check` uses).
    for (at, fact) in FACTS.into_iter().enumerate() {
        assert_eq!(fact as usize, at, "{fact:?}");
    }
    let rest = Support { dof: Dof::Uz, ..support("rest", UP, State::Active, 0.0, Some(1000.0)) };
    let bases: Vec<Support<'static>> = vec![
        support("one-way", UP, State::Active, 0.0, Some(5.0)),
        support("lift-off", LIFT_UP, State::Active, 0.0, Some(5.0)),
        support("gap", GAP_UP, State::Inactive, 0.5, Some(0.0)),
        friction("entered", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sticking, 0.0, Some(100.0)),
        friction("bearing", Normal::Bearing("rest"), 1000.0, State::Sticking, 0.0, Some(100.0)),
        friction("linear", Normal::Linear { source: "guide", dof: Dof::Uz, published: Read::One(-1000.0), withheld: false }, 1000.0, State::Sticking, 0.0, Some(100.0)),
    ];
    let faults = [Read::Absent, Read::One(f64::NAN), Read::One(f64::INFINITY), Read::One(f64::NEG_INFINITY), Read::Several(2)];
    let mut refused: std::collections::HashSet<Fact> = std::collections::HashSet::new();
    let mut pairs: std::collections::HashSet<Fact> = std::collections::HashSet::new();
    let mut shapes = 0;
    for base in &bases {
        for held in [false, true] {
            for moved in [false, true] {
                for withheld in [false, true] {
                    let mut s = base.clone();
                    if moved {
                        // The ground moved by 0.25: the relative row is the slip, the
                        // absolute row the slip plus the ground.
                        let delta = s.displacement.one().unwrap();
                        s.ground = Read::One(0.25);
                        (s.ground_published, s.published_ground) = (true, Read::One(0.25));
                        s.displacement = Read::One(delta + 0.25);
                        s.nodal = s.displacement;
                        s.relative = if held { Read::Absent } else { Read::One(delta) };
                    }
                    if withheld {
                        (s.force, s.component, s.withheld) = (Read::Absent, Read::Absent, true);
                    }
                    if held {
                        s.component = Read::Absent;
                    }
                    let right = Case { held, ..case(vec![s.clone(), rest.clone()]) };
                    assert_eq!(laws(&right), Vec::<Law>::new(), "{s:?} held {held}");
                    shapes += 1;
                    for fact in FACTS {
                        let need = need(fact, &s, held);
                        if need == Need::NotRead {
                            continue;
                        }
                        // A redundant statement made to disagree beyond its tolerance.
                        if let Some(law) = restates(fact, &s, held) {
                            let mut altered = s.clone();
                            let slot = altered.read_mut(fact).expect("a fact the law reads can be altered");
                            *slot = Read::One(slot.one().expect("a right shape publishes it") + 1.0);
                            let c = Case { held, ..case(vec![altered, rest.clone()]) };
                            assert!(laws(&c).contains(&law), "{fact:?} disagreeing, {} (held {held}, moved {moved}, withheld {withheld}): {:?}", s.id, laws(&c));
                            pairs.insert(fact);
                        }
                        for fault in faults {
                            if fault == Read::Absent && need == Need::Optional {
                                continue;
                            }
                            let mut altered = s.clone();
                            *altered.read_mut(fact).expect("a fact the law reads can be altered") = fault;
                            let c = Case { held, ..case(vec![altered, rest.clone()]) };
                            let named = check(&c).iter().any(|f| f.quantity == Quantity::Fact(fact) && matches!(f.subject, Subject::Support { id, .. } if id == s.id));
                            assert!(named, "{fact:?} {fault:?} of {} (held {held}, moved {moved}, withheld {withheld}): {:?}", s.id, laws(&c));
                            refused.insert(fact);
                        }
                    }
                }
            }
        }
    }
    assert_eq!(shapes, 48);
    // The group's total and the case's free-row report, each made absent, not a
    // number, infinite and repeated.
    for fault in faults {
        let c = with_total(case(vec![support("a", UP, State::Active, 0.0, Some(5.0))]), fault);
        assert!(check(&c).iter().any(|f| f.quantity == Quantity::Fact(Fact::Total)), "total {fault:?}");
        let held = Case { held: true, ..c.clone() };
        assert_eq!(check(&held).iter().any(|f| f.quantity == Quantity::Fact(Fact::Total)), fault != Read::Absent, "held total {fault:?}");
        let report = Case { free_row_report: fault, ..case(vec![support("a", UP, State::Active, 0.0, Some(5.0))]) };
        assert!(check(&report).iter().any(|f| f.quantity == Quantity::Fact(Fact::FreeRowReport)), "report {fault:?}");
        refused.extend([Fact::Total, Fact::FreeRowReport]);
    }
    let missing: Vec<Fact> = FACTS.into_iter().filter(|f| !refused.contains(f)).collect();
    assert!(missing.is_empty(), "facts no kind reads or no fault refuses: {missing:?}");
    // Every fact that restates another was made to disagree in some shape.
    assert_eq!(pairs, [Fact::Component, Fact::NodalDisplacement, Fact::Relative, Fact::PublishedGround, Fact::Normal].into_iter().collect(), "redundant statements exercised");
}

/// Round two, D1: the declared column (is this fact a free row's total) for every
/// fact, state, free or fixed row and group with or without a holder, against the
/// statement of it here: a released or sliding support's force, and a group's total
/// with no holder, on a free row; nothing else (the action component restating the
/// force is not: it is compared with the force row on the case scale). The tolerance of
/// every comparison follows from it: the row's bound where the column says so, the
/// case's tolerance elsewhere.
#[test]
fn round_two_the_free_row_column_decides_every_tolerance() {
    let states = [State::Inactive, State::Active, State::Sticking, State::Sliding];
    let mut rows = 0;
    for fact in FACTS {
        for state in states {
            for free in [false, true] {
                for holder in [false, true] {
                    let expected = match fact {
                        Fact::Force => free && matches!(state, State::Inactive | State::Sliding),
                        Fact::Total => free && !holder,
                        _ => false,
                    };
                    assert_eq!(free_row_total(fact, state, free, holder), expected, "{fact:?} {state:?} free {free} holder {holder}");
                    let t = tolerance(&scale(), fact, Dof::Uy, expected, Some(1e-3));
                    let case = tolerance(&scale(), fact, Dof::Uy, false, None);
                    assert_eq!(t, if expected { case.max(1e-3) } else { case });
                    rows += 1;
                }
            }
        }
    }
    assert_eq!(rows, FACTS.len() * 16);
}

/// Round two, part 3: a published row a support's kind does not publish, or on an
/// axis it neither acts on nor restrains (a component other than no force), or
/// naming no nonlinear support of the case, is a finding; each row it does publish
/// belongs.
#[test]
fn round_two_a_row_where_it_does_not_belong_is_a_finding() {
    let row = |support, kind, dof, value| Row { support, kind, dof, value };
    let with_rows = |s: Support<'static>, rows: Vec<Row<'static>>| laws(&Case { rows, ..case(vec![s]) });
    let stop = support("s", UP, State::Active, 0.0, Some(5.0));
    let uy = Some(Dof::Uy);
    // What a one-way support publishes belongs.
    let own = vec![row("s", RowKind::State, uy, 1.0), row("s", RowKind::Displacement, uy, 0.0), row("s", RowKind::Reaction, uy, 5.0), row("s", RowKind::Component, uy, 5.0), row("s", RowKind::Component, Some(Dof::Ux), 0.0)];
    assert_eq!(with_rows(stop.clone(), own), Vec::<Law>::new());
    // A force on an axis it does not have is exactly zero (a structural zero, Agent 0,
    // round two): +0 and -0 belong; the smallest force, even inside the force
    // tolerance, does not.
    assert_eq!(with_rows(stop.clone(), vec![row("s", RowKind::Component, Some(Dof::Ux), 2.0 * TOL_F)]), [Law::RowOutOfPlace]);
    assert_eq!(with_rows(stop.clone(), vec![row("s", RowKind::Component, Some(Dof::Rz), -1.0)]), [Law::RowOutOfPlace]);
    assert_eq!(with_rows(stop.clone(), vec![row("s", RowKind::Component, Some(Dof::Ux), TOL_F)]), [Law::RowOutOfPlace]);
    assert_eq!(with_rows(stop.clone(), vec![row("s", RowKind::Component, Some(Dof::Ux), 5e-324)]), [Law::RowOutOfPlace]);
    assert_eq!(with_rows(stop.clone(), vec![row("s", RowKind::Component, Some(Dof::Ux), -0.0)]), Vec::<Law>::new());
    assert_eq!(with_rows(stop.clone(), vec![row("s", RowKind::Component, Some(Dof::Ux), f64::NAN)]), [Law::RowOutOfPlace]);
    assert_eq!(with_rows(stop.clone(), vec![row("s", RowKind::Component, None, 0.0)]), [Law::RowOutOfPlace]);
    // An axis its own record restrains rigidly carries that restraint's force.
    let restrained = Support { restrains: vec![Dof::Uz], ..stop.clone() };
    assert_eq!(with_rows(restrained, vec![row("s", RowKind::Component, Some(Dof::Uz), 1835.0)]), Vec::<Law>::new());
    // A state, displacement or force row on another DOF.
    for kind in [RowKind::State, RowKind::Displacement, RowKind::Reaction, RowKind::Relative] {
        assert_eq!(with_rows(stop.clone(), vec![row("s", kind, Some(Dof::Ux), 0.0)]), [Law::RowOutOfPlace], "{kind:?}");
    }
    // A relative row where the ground does not move; where it does, it belongs.
    assert_eq!(with_rows(stop.clone(), vec![row("s", RowKind::Relative, uy, 0.0)]), [Law::RowOutOfPlace]);
    let moved = Support { ground: Read::One(0.25), relative: Read::One(0.0), displacement: Read::One(0.25), nodal: Read::One(0.25), ..stop.clone() };
    assert_eq!(with_rows(moved, vec![row("s", RowKind::Relative, uy, 0.0)]), Vec::<Law>::new());
    // A normal row for a kind that has no normal, or of the other source.
    assert_eq!(with_rows(stop.clone(), vec![row("s", RowKind::NormalInput, None, 0.0)]), [Law::RowOutOfPlace]);
    assert_eq!(with_rows(stop.clone(), vec![row("s", RowKind::NormalDerived, uy, 0.0)]), [Law::RowOutOfPlace]);
    let entered = friction("f", Normal::Entered(Read::One(1000.0)), 1000.0, State::Sticking, 0.0, Some(0.0));
    assert_eq!(with_rows(entered.clone(), vec![row("f", RowKind::NormalInput, None, 1000.0)]), Vec::<Law>::new());
    assert_eq!(with_rows(entered, vec![row("f", RowKind::NormalDerived, uy, 1000.0)]), [Law::RowOutOfPlace]);
    // A force row or own component of a force the route withholds.
    let withheld = support("w", GAP_UP, State::Inactive, 0.0, None);
    assert_eq!(with_rows(withheld.clone(), vec![row("w", RowKind::Reaction, uy, 0.0)]), [Law::RowOutOfPlace]);
    assert_eq!(with_rows(withheld.clone(), vec![row("w", RowKind::Component, uy, 0.0)]), [Law::RowOutOfPlace]);
    assert_eq!(with_rows(withheld.clone(), vec![row("w", RowKind::State, uy, 0.0)]), Vec::<Law>::new());
    // J3 (third round): a withheld support publishes no signed action row on any axis,
    // not where its record restrains, and no zero elsewhere; its state and its
    // displacement belong.
    let withheld_restraining = Support { restrains: vec![Dof::Uz], ..withheld.clone() };
    assert_eq!(with_rows(withheld_restraining.clone(), vec![row("w", RowKind::Component, Some(Dof::Uz), 99_999.0)]), [Law::RowOutOfPlace]);
    assert_eq!(with_rows(withheld_restraining.clone(), vec![row("w", RowKind::Component, Some(Dof::Uz), 0.0)]), [Law::RowOutOfPlace]);
    assert_eq!(with_rows(withheld_restraining.clone(), vec![row("w", RowKind::Component, Some(Dof::Ux), 0.0)]), [Law::RowOutOfPlace]);
    assert_eq!(with_rows(withheld_restraining, vec![row("w", RowKind::State, uy, 0.0), row("w", RowKind::Displacement, uy, 0.0)]), Vec::<Law>::new());
    // A row naming no nonlinear support of the case: named, with no node.
    let c = Case { rows: vec![row("nobody", RowKind::State, uy, 0.0)], ..case(vec![]) };
    let findings = check(&c);
    assert_eq!(findings.iter().map(|f| f.law).collect::<Vec<_>>(), [Law::RowOutOfPlace]);
    assert_eq!(references("case:c", &findings), ["case:c", "nobody"]);
    assert!(message("case:c", &findings[0], 0).contains("nobody, which is no nonlinear support of the case, is named by a row"), "{}", message("case:c", &findings[0], 0));
}

/// Round two, Agent 0's rule for a derived normal whose bearing source's force the
/// route withholds: where the source is its group's only member published active
/// or sticking, its share is the group's total less the others' determined shares
/// (a released member's 0, a slipped slider's point), and the normal is compared
/// with it; where another member also holds, the share is not determined and only
/// the source's state and the group's feasibility are judged (REQ-014's limit).
#[test]
fn round_two_a_withheld_source_s_share_is_its_group_total_where_it_alone_holds() {
    let at_uy = |s: Support<'static>| Support { dof: Dof::Uy, ..s };
    let source = at_uy(support("rest", UP, State::Active, 0.0, None));
    let open = at_uy(support("open", GAP_UP, State::Inactive, 0.0, None));
    let shoe = |n: f64| Support { dof: Dof::Uz, ..friction("shoe", Normal::Bearing("rest"), n, State::Sticking, 0.0, Some(0.0)) };
    let group = |supports, total| laws(&with_total(case(supports), Read::One(total)));
    // The only holder beside a released gap: its share is the total, 500 N.
    assert_eq!(group(vec![shoe(500.0), source.clone(), open.clone()], 500.0), Vec::<Law>::new());
    assert_eq!(group(vec![shoe(500.0 + 0.5 * TOL_F), source.clone(), open.clone()], 500.0), Vec::<Law>::new());
    assert_eq!(group(vec![shoe(600.0), source.clone(), open.clone()], 500.0), [Law::NormalNotSourceForce]);
    // Beside a slipped slider (capacity 30 N, slip +): the share is 500 + 30.
    let slider = Support { normal: Read::One(100.0), ..at_uy(friction("slider", Normal::Entered(Read::One(100.0)), 100.0, State::Sliding, 0.4, None)) };
    assert_eq!(group(vec![shoe(530.0), source.clone(), slider.clone()], 500.0), Vec::<Law>::new());
    assert_eq!(group(vec![shoe(500.0), source.clone(), slider], 500.0), [Law::NormalNotSourceForce]);
    // Beside another holder the share is not determined: not compared, but the
    // source's state is judged.
    let other = at_uy(support("rest-2", UP, State::Active, 0.0, None));
    assert_eq!(group(vec![shoe(600.0), source.clone(), other.clone()], 500.0), Vec::<Law>::new());
    let released = Support { state: code(State::Inactive), ..source };
    assert_eq!(group(vec![shoe(600.0), released, other], 500.0), [Law::FrictionWithoutBearingNormal, Law::NormalNotSourceForce]);
}

/// Round three, K1 (reader K's case): a withheld bearing source's share counts every
/// other member within its own admitted tolerance (REQ-014). A withheld one-way rest
/// on UY beside a slider whose normal is derived (10,000 N from a guide, capacity
/// 3,000 N, slipped +), and a shoe whose normal is the rest's. The rest carries
/// 10,000 N, so the shoe's normal is 10,000 N.
/// - The slider published at -2,985 N, 0.5% inside its capacity (its own law admits
///   it: 15 N within its 30 N): the total is 7,015 N and the share is the total less
///   the slider's published force, 10,000 N. Admitted; a shoe 1 N off it is refused
///   (the case tolerance, 1e-5 N here).
/// - The slider withheld too: its share is its point, -3,000 N, which it may miss by
///   30 N; the share is 10,015 N within 30 N. Admitted; a shoe 31 N off it is refused.
///   With an entered normal the slider's point is exact: a shoe 15 N off is refused.
///   No solve reaches this arrangement (an active rest holds the row the slider
///   shares at its seat, and a moved ground at a shared DOF is refused at input);
///   it is the law's own.
#[test]
fn round_three_a_withheld_source_s_share_counts_each_member_within_its_tolerance() {
    let at_uy = |s: Support<'static>| Support { dof: Dof::Uy, ..s };
    let rest = at_uy(support("rest", UP, State::Active, 0.0, None));
    let derived = Normal::Linear { source: "guide", dof: Dof::Uz, published: Read::One(-10_000.0), withheld: false };
    let slider = |force: Option<f64>| at_uy(friction("slider", derived, 10_000.0, State::Sliding, 0.4, force));
    let shoe = |n: f64| Support { dof: Dof::Uz, ..friction("shoe", Normal::Bearing("rest"), n, State::Sticking, 0.0, Some(0.0)) };
    let group = |supports, total| laws(&with_total(case(supports), Read::One(total)));
    // The slider's own law admits it 15 N inside its capacity.
    assert_eq!(group(vec![slider(Some(-2985.0))], -2985.0), Vec::<Law>::new());
    // Published: the share is 7,015 - (-2,985) = 10,000 N.
    assert_eq!(group(vec![shoe(10_000.0), rest.clone(), slider(Some(-2985.0))], 7015.0), Vec::<Law>::new());
    assert_eq!(group(vec![shoe(10_001.0), rest.clone(), slider(Some(-2985.0))], 7015.0), [Law::NormalNotSourceForce]);
    // Withheld: the share is 7,015 + 3,000 = 10,015 N, within PHI x 3,000 = 30 N.
    assert_eq!(30.0, PHI * 3000.0);
    assert_eq!(group(vec![shoe(10_000.0), rest.clone(), slider(None)], 7015.0), Vec::<Law>::new());
    assert_eq!(group(vec![shoe(10_015.0 - 29.0), rest.clone(), slider(None)], 7015.0), Vec::<Law>::new());
    assert_eq!(group(vec![shoe(10_015.0 - 31.0), rest.clone(), slider(None)], 7015.0), [Law::NormalNotSourceForce]);
    assert_eq!(group(vec![shoe(10_015.0 + 31.0), rest.clone(), slider(None)], 7015.0), [Law::NormalNotSourceForce]);
    // An entered normal's withheld slider is held to its point within the case
    // tolerance (REQ-014), so it widens nothing: at the same 3,000 N capacity a shoe
    // 15 N off the share, inside the derived slider's 30 N, is refused.
    let entered = |force: Option<f64>| at_uy(friction("slider", Normal::Entered(Read::One(10_000.0)), 10_000.0, State::Sliding, 0.4, force));
    assert_eq!(group(vec![shoe(10_000.0), rest.clone(), entered(None)], 7000.0), Vec::<Law>::new());
    assert_eq!(group(vec![shoe(10_015.0), rest.clone(), entered(None)], 7000.0), [Law::NormalNotSourceForce]);
}

/// Round three, reader M's M1: a withheld sliding member whose capacity is zero
/// carries 0 at any slip, zero included (its law: no capacity, no slip needed), so
/// the withheld source beside it has a determined share and its normal is compared.
/// M's case: a withheld rest and a withheld frictionless slider sliding at zero slip,
/// total 10,000 N; the shoe's normal written as 999,999 N is refused; 10,000 N is
/// admitted, at zero slip or at a slip. A slider with a capacity above zero at zero
/// slip leaves the share undetermined: SlidingWithoutSlip refuses it.
#[test]
fn round_three_m1_a_withheld_slider_of_zero_capacity_carries_zero_at_any_slip() {
    let at_uy = |s: Support<'static>| Support { dof: Dof::Uy, ..s };
    let rest = at_uy(support("rest", UP, State::Active, 0.0, None));
    let slider = |mu: f64, delta: f64| {
        let entered = Normal::Entered(Read::One(10_000.0));
        at_uy(Support { kind: Kind::Friction { coefficient: Read::One(mu), normal: entered }, ..friction("slider", entered, 10_000.0, State::Sliding, delta, None) })
    };
    let shoe = |n: f64| Support { dof: Dof::Uz, ..friction("shoe", Normal::Bearing("rest"), n, State::Sticking, 0.0, Some(0.0)) };
    let group = |supports, total| laws(&with_total(case(supports), Read::One(total)));
    assert_eq!(group(vec![shoe(999_999.0), rest.clone(), slider(0.0, 0.0)], 10_000.0), [Law::NormalNotSourceForce]);
    assert_eq!(group(vec![shoe(10_000.0), rest.clone(), slider(0.0, 0.0)], 10_000.0), Vec::<Law>::new());
    assert_eq!(group(vec![shoe(10_000.0), rest.clone(), slider(0.0, 0.4)], 10_000.0), Vec::<Law>::new());
    assert_eq!(group(vec![shoe(999_999.0), rest.clone(), slider(0.0, 0.4)], 10_000.0), [Law::NormalNotSourceForce]);
    assert_eq!(group(vec![shoe(10_000.0), rest.clone(), slider(0.3, 0.0)], 10_000.0), [Law::SlidingWithoutSlip]);
}

/// Round three, reader M's M2: where a withheld source's share is known only to
/// within a withheld derived slider's widening w, its normal is compared with the
/// interval the law gives over the share, [max(s·f − w, 0), max(s·f + w, 0)], within
/// the tolerance, never with the point max(s·f, 0) widened by w. M's case: a withheld
/// rest beside a withheld derived slider (capacity 3,000 N, slipped +, so w = 30 N),
/// total -3,015 N: the share is -15 N, and the normal lies in [0, 15] N. 29 N is
/// refused; 15 N and 1 N are admitted. Where the share is positive the interval is
/// [9,985, 10,045] N about 10,015 N (K1's case), and a released source's normal is
/// +0 with no widening.
#[test]
fn round_three_m2_a_withheld_share_s_normal_is_the_law_s_interval() {
    let at_uy = |s: Support<'static>| Support { dof: Dof::Uy, ..s };
    let rest = at_uy(support("rest", UP, State::Active, 0.0, None));
    let derived = Normal::Linear { source: "guide", dof: Dof::Uz, published: Read::One(-10_000.0), withheld: false };
    let slider = at_uy(friction("slider", derived, 10_000.0, State::Sliding, 0.4, None));
    let shoe = |n: f64| Support { dof: Dof::Uz, ..friction("shoe", Normal::Bearing("rest"), n, State::Sticking, 0.0, Some(0.0)) };
    let group = |supports, total| laws(&with_total(case(supports), Read::One(total)));
    assert_eq!(group(vec![shoe(29.0), rest.clone(), slider.clone()], -3015.0), [Law::NormalNotSourceForce]);
    assert_eq!(group(vec![shoe(15.0), rest.clone(), slider.clone()], -3015.0), Vec::<Law>::new());
    assert_eq!(group(vec![shoe(1.0), rest.clone(), slider.clone()], -3015.0), Vec::<Law>::new());
    assert_eq!(group(vec![shoe(9_985.0), rest.clone(), slider.clone()], 7015.0), Vec::<Law>::new());
    assert_eq!(group(vec![shoe(9_984.0), rest.clone(), slider.clone()], 7015.0), [Law::NormalNotSourceForce]);
    // A released withheld source beside the same slider: its normal is +0, not 0 ± w.
    let released = Support { state: code(State::Inactive), ..rest.clone() };
    let inactive_shoe = |n: f64| Support { dof: Dof::Uz, ..friction("shoe", Normal::Bearing("rest"), n, State::Inactive, 0.0, Some(0.0)) };
    assert_eq!(group(vec![inactive_shoe(0.0), released.clone(), slider.clone()], -3000.0), Vec::<Law>::new());
    assert!(group(vec![inactive_shoe(20.0), released, slider], -3000.0).contains(&Law::NormalNotSourceForce));
}

/// Round three, K3: the case's capacity fraction is a finite number from 0 to 1.
/// Any other (not a number, infinite either way, below 0 or above 1) is refused by
/// a case-level finding, held or not, and nothing else is judged with it: a case
/// whose slider is 600 N off a 3,000 N capacity, which 0.25 would admit, gives that
/// one finding. 0 and 1 themselves are judged as numbers.
#[test]
fn round_three_a_capacity_fraction_the_check_cannot_use_is_refused() {
    let slider = friction("slider", Normal::Bearing("rest"), 10_000.0, State::Sliding, 0.4, Some(-2400.0));
    let rest = Support { dof: Dof::Uz, ..support("rest", UP, State::Active, 0.0, Some(10_000.0)) };
    let with = |fraction: f64, held: bool| Case { held, capacity_fraction: fraction, ..case(vec![rest.clone(), slider.clone()]) };
    for held in [false, true] {
        for fraction in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.01, 1.01] {
            let found = check(&with(fraction, held));
            assert_eq!(found.iter().map(|f| f.law).collect::<Vec<_>>(), [Law::CapacityFractionInvalid], "{fraction} held {held}");
            assert_eq!(found[0].quantity, Quantity::CapacityFraction);
            assert!(found[0].published.to_bits() == fraction.to_bits(), "{fraction}");
        }
        assert_eq!(laws(&with(0.25, held)), Vec::<Law>::new(), "held {held}: 600 N inside 750 N");
        assert_eq!(laws(&with(0.0, held)), [Law::SlidingNotAtCapacity], "held {held}");
        assert_eq!(laws(&with(1.0, held)), Vec::<Law>::new(), "held {held}");
    }
    assert!(Law::CapacityFractionInvalid.accounting());
}

/// The published record of a moved ground is required wherever the record
/// publishes ground evidence and the model enters a moved ground: its absence is a
/// finding naming it, held or not (stated here apart from `need`, which the table
/// above reads its expectation from); where the record publishes none, it is not read.
#[test]
fn round_two_a_moved_ground_s_published_record_is_required() {
    for held in [false, true] {
        let mut s = support("one-way", UP, State::Active, 0.25, Some(5.0));
        s.ground = Read::One(0.25);
        s.relative = if held { Read::Absent } else { Read::One(0.0) };
        if held {
            s.component = Read::Absent;
        }
        (s.ground_published, s.published_ground) = (true, Read::One(0.25));
        assert_eq!(laws(&Case { held, ..case(vec![s.clone()]) }), Vec::<Law>::new(), "held {held}");
        s.published_ground = Read::Absent;
        let named = check(&Case { held, ..case(vec![s.clone()]) }).iter().any(|f| f.quantity == Quantity::Fact(Fact::PublishedGround));
        assert!(named, "held {held}");
        s.ground_published = false;
        assert_eq!(laws(&Case { held, ..case(vec![s]) }), Vec::<Law>::new(), "held {held}, no ground evidence");
        // A published ground motion where the model enters none states a motion the
        // model does not have.
        let mut s = support("one-way", UP, State::Active, 0.0, Some(5.0));
        if held {
            s.component = Read::Absent;
        }
        (s.ground_published, s.published_ground) = (true, Read::One(0.25));
        let found = check(&Case { held, ..case(vec![s]) });
        assert!(found.iter().any(|f| f.law == Law::DisplacementRowsDisagree && f.quantity == Quantity::Fact(Fact::PublishedGround)), "held {held}: {found:?}");
    }
}

/// Agent 0's rule for a linear source whose force the route withholds (c7): the
/// derived normal is compared with the reaction total at the source's degree of
/// freedom where the model's third list makes the source the only support whose
/// force is in it (a spring is no holder: it acts through the stiffness). It is
/// always compared. THE GUARD (a second rigid or nonlinear holder on the source's
/// degree of freedom, no holder entry, or no total there: refused) is UNREACHABLE
/// THROUGH THE MODEL BUILD TODAY: validation refuses two rigid records on one degree
/// of freedom (SUPPORT_INPUT_INVALID, "restrained DOF ... is repeated") and a rigid
/// record beside a nonlinear support (SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT). Both
/// refusals are pinned through the product beside it, in
/// core/product_physics/tests/support_law_gate.rs
/// (the_model_build_refuses_what_the_linear_source_guard_judges), so that if
/// validation is ever loosened this guard is what catches the case. Here it is pinned
/// on a constructed input.
#[test]
fn round_two_a_withheld_linear_source_is_compared_with_its_total_where_it_alone_holds() {
    let withheld = Normal::Linear { source: "guide", dof: Dof::Uz, published: Read::Absent, withheld: true };
    // A sliding shoe at mu N = 300 N on its normal 1,000 N.
    let shoe = |n: f64| friction("f", withheld, n, State::Sliding, 0.4, Some(-0.3 * n));
    let with = |s: Support<'static>, holders: Vec<Holder<'static>>, total: f64| Case {
        holders,
        totals: vec![NodeTotal { node: "node:1", dof: Dof::Uy, total: Read::One(-0.3 * s.normal.one().unwrap()) }, NodeTotal { node: "node:1", dof: Dof::Uz, total: Read::One(total) }],
        ..case(vec![s])
    };
    let guide = Holder { support: "guide", node: "node:1", dof: Dof::Uz };
    let other = Holder { support: "guide-2", node: "node:1", dof: Dof::Uz };
    // Alone: compared with |total| on the total's tolerance, either sign of the total.
    assert_eq!(laws(&with(shoe(1000.0), vec![guide], 1000.0)), Vec::<Law>::new());
    assert_eq!(laws(&with(shoe(1000.0), vec![guide], -1000.0)), Vec::<Law>::new());
    assert_eq!(laws(&with(shoe(1000.0), vec![guide], 1000.0 + 0.5 * TOL_F)), Vec::<Law>::new());
    assert_eq!(laws(&with(shoe(1000.0), vec![guide], 1000.0 + 2.0 * TOL_F)), [Law::NormalNotSourceForce]);
    assert_eq!(laws(&with(shoe(1000.0), vec![guide], 750.0)), [Law::NormalNotSourceForce]);
    // A holder on another degree of freedom or another node changes nothing.
    let elsewhere = vec![guide, Holder { support: "guide-2", node: "node:1", dof: Dof::Ux }, Holder { support: "anchor", node: "node:0", dof: Dof::Uz }];
    assert_eq!(laws(&with(shoe(1000.0), elsewhere, 750.0)), [Law::NormalNotSourceForce]);
    // The guard: a second rigid holder at the source's DOF, whatever the normal and
    // even with the total right for it alone, is refused.
    assert_eq!(laws(&with(shoe(1000.0), vec![guide, other], 1000.0)), [Law::NormalNotSourceForce]);
    // A nonlinear support at the source's DOF holds there too: refused.
    let mut beside = with(shoe(1000.0), vec![guide], 1000.0);
    beside.supports.push(Support { dof: Dof::Uz, ..support("stop", UP, State::Active, 0.0, None) });
    assert!(laws(&beside).contains(&Law::NormalNotSourceForce), "{:?}", laws(&beside));
    // No holder entry for the source at that DOF, or no total there: refused.
    assert_eq!(laws(&with(shoe(1000.0), vec![], 1000.0)), [Law::NormalNotSourceForce]);
    let mut no_total = with(shoe(1000.0), vec![guide], 1000.0);
    no_total.totals.retain(|t| t.dof != Dof::Uz);
    assert_eq!(laws(&no_total), [Law::NormalNotSourceForce]);
}

use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_integration;

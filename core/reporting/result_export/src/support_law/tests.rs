//! Each law with facts on both sides of its tolerance, each sense and state
//! branch, the held-status distinction, the scale and the message bound. The
//! case scale is 1,000 N and 10 mm throughout unless a test says otherwise, so
//! tolF = 1e-6 N and tolU = 1e-8 mm: a value at the tolerance passes and one at
//! twice the tolerance is refused, so a tolerance factor ten times larger or
//! smaller than 1e-9 fails a test.
use super::*;

const TOL_F: f64 = 1e-6;
const TOL_U: f64 = 1e-8;

fn scale() -> Scale {
    Scale { force: 1000.0, moment: 1000.0, translation: 10.0, rotation: 10.0 }
}

fn support<'a>(id: &'a str, kind: Kind<'a>, state: State, delta: f64, force: Option<f64>) -> Support<'a> {
    Support { id, node: "node:1", dof: Dof::Uy, kind, state, delta, force, normal: None, held_against_solution: false, free_row_bound: None }
}

fn friction<'a>(id: &'a str, normal_source: Normal<'a>, normal: f64, state: State, delta: f64, force: Option<f64>) -> Support<'a> {
    Support { normal: Some(normal), ..support(id, Kind::Friction { coefficient: 0.3, normal: normal_source }, state, delta, force) }
}

fn case<'a>(supports: Vec<Support<'a>>) -> Case<'a> {
    Case { id: "case:c", held: false, supports, totals: Vec::new(), scale: scale(), restated: Vec::new() }
}

fn with_total<'a>(mut c: Case<'a>, total: Total) -> Case<'a> {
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
const GAP_UP: Kind<'static> = Kind::Gap { sense: Sense::Positive, clearance: 1.0 };
const GAP_DOWN: Kind<'static> = Kind::Gap { sense: Sense::Negative, clearance: 1.0 };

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
    let n = Normal::Entered(0.0);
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
    let n = |v| Normal::Entered(v);
    assert_eq!(one(friction("f", n(TOL_F), TOL_F, State::Inactive, 2.0, Some(0.0))), Vec::<Law>::new());
    assert_eq!(one(friction("f", n(2.0 * TOL_F), 2.0 * TOL_F, State::Inactive, 2.0, Some(0.0))), [Law::FrictionInactiveWithNormal]);
    assert_eq!(one(friction("f", n(-5.0), -5.0, State::Inactive, 2.0, Some(0.0))), Vec::<Law>::new());
}

#[test]
fn a_sticking_support_has_not_slipped_and_holds_within_capacity() {
    let n = Normal::Entered(1000.0);
    assert_eq!(one(friction("f", n, 1000.0, State::Sticking, TOL_U, Some(300.0 + 0.5 * TOL_F))), Vec::<Law>::new());
    assert_eq!(one(friction("f", n, 1000.0, State::Sticking, -TOL_U, Some(-300.0 - 0.5 * TOL_F))), Vec::<Law>::new());
    assert_eq!(one(friction("f", n, 1000.0, State::Sticking, 2.0 * TOL_U, Some(10.0))), [Law::StickingSlipped]);
    assert_eq!(one(friction("f", n, 1000.0, State::Sticking, -2.0 * TOL_U, Some(10.0))), [Law::StickingSlipped]);
    assert_eq!(one(friction("f", n, 1000.0, State::Sticking, 0.0, Some(300.0 + 2.0 * TOL_F))), [Law::StickingBeyondCapacity]);
    assert_eq!(one(friction("f", n, 1000.0, State::Sticking, 0.0, Some(-300.0 - 2.0 * TOL_F))), [Law::StickingBeyondCapacity]);
}

#[test]
fn a_sliding_support_carries_its_capacity_against_its_slip() {
    let n = Normal::Entered(1000.0);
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
    assert_eq!(one(friction("f", Normal::Entered(1e-300), 1e-300, State::Sliding, 0.0, Some(0.0))), [Law::SlidingWithoutSlip]);
    assert_eq!(one(friction("f", n, 1000.0, State::Sliding, 1e-300, Some(-300.0))), Vec::<Law>::new());
}

#[test]
fn a_zero_capacity_is_admitted_with_zero_force() {
    let zero = |state, delta, force| Support { normal: Some(1000.0), ..support("f", Kind::Friction { coefficient: 0.0, normal: Normal::Entered(1000.0) }, state, delta, force) };
    assert_eq!(one(zero(State::Sliding, 0.0, Some(0.0))), Vec::<Law>::new());
    assert_eq!(one(zero(State::Sliding, 0.2, Some(-TOL_F))), Vec::<Law>::new());
    assert_eq!(one(zero(State::Sticking, 0.0, Some(TOL_F))), Vec::<Law>::new());
    assert_eq!(one(zero(State::Sliding, 0.2, Some(-2.0 * TOL_F))), [Law::SlidingNotAtCapacity]);
    assert_eq!(one(zero(State::Sticking, 0.0, Some(2.0 * TOL_F))), [Law::StickingBeyondCapacity]);
    // A zero normal with a coefficient: the same.
    assert_eq!(one(friction("f", Normal::Entered(0.0), 0.0, State::Sliding, 0.0, Some(0.0))), Vec::<Law>::new());
}

#[test]
fn an_entered_normal_is_published_as_entered() {
    let n = Normal::Entered(1000.0);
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
    assert_eq!(laws(&case(vec![Support { state: State::Inactive, ..shoe(0.0) }, rest(UP, State::Inactive, Some(0.0))])), Vec::<Law>::new());
    assert_eq!(laws(&case(vec![shoe(200.0), rest(UP, State::Inactive, None)])), [Law::NormalNotSourceForce]);
    // A source whose force is withheld: the normal is not judged as a row.
    assert_eq!(laws(&case(vec![shoe(200.0), rest(UP, State::Active, None)])), Vec::<Law>::new());
    // No such source among the case's supports.
    assert_eq!(laws(&case(vec![shoe(200.0)])), [Law::NormalSourceAbsent]);
}

#[test]
fn a_normal_from_a_linear_source_is_its_published_component() {
    let shoe = |n: f64, published| friction("f", Normal::Linear { source: "guide", published }, n, State::Sticking, 0.0, Some(0.0));
    assert_eq!(one(shoe(800.0, Some(-800.0))), Vec::<Law>::new());
    assert_eq!(one(shoe(800.0, Some(800.0))), Vec::<Law>::new());
    assert_eq!(one(shoe(800.0 + 2.0 * TOL_F, Some(-800.0))), [Law::NormalNotSourceForce]);
    // A negative normal is not the source's magnitude; the capacity is the magnitude of muN.
    assert_eq!(one(shoe(-800.0, Some(-800.0))), [Law::NormalNotSourceForce]);
    assert_eq!(one(shoe(800.0, None)), Vec::<Law>::new());
}

#[test]
fn a_state_not_of_its_class_is_named() {
    assert_eq!(one(support("g", GAP_UP, State::Sticking, 0.0, Some(0.0))), [Law::StateNotOfClass]);
    assert_eq!(one(support("s", UP, State::Sliding, 0.0, Some(0.0))), [Law::StateNotOfClass]);
    assert_eq!(one(friction("f", Normal::Entered(1.0), 1.0, State::Active, 0.0, Some(0.0))), [Law::StateNotOfClass]);
}

#[test]
fn the_published_forces_at_a_node_sum_to_its_total() {
    let pair = |a, b| case(vec![support("a", UP, State::Active, 0.0, a), support("b", GAP_DOWN, State::Inactive, 0.5, b)]);
    assert_eq!(laws(&with_total(pair(Some(5.0), Some(0.0)), Total::Formed(5.0 + 0.5 * TOL_F))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(pair(Some(5.0), Some(0.0)), Total::Formed(5.0 + 2.0 * TOL_F))), [Law::NodeOutOfBalance]);
    assert_eq!(laws(&with_total(pair(Some(5.0), Some(0.0)), Total::Formed(5.0 - 2.0 * TOL_F))), [Law::NodeOutOfBalance]);
    // Main's shared-DOF rows: each support publishes the whole reaction.
    assert_eq!(laws(&with_total(pair(Some(5.0), Some(5.0)), Total::Formed(5.0))), [Law::ReleasedCarriesForce, Law::NodeOutOfBalance]);
    // A withheld share: no balance is judged. A total that is not formable is refused
    // in an ordinary solve, and not judged in a held-status solve.
    assert_eq!(laws(&with_total(pair(Some(5.0), None), Total::Formed(9.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(pair(Some(5.0), Some(0.0)), Total::NotFormable)), [Law::TotalNotFormable]);
    assert_eq!(laws(&with_total(Case { held: true, ..pair(Some(5.0), Some(0.0)) }, Total::NotFormable)), Vec::<Law>::new());
    assert_eq!(laws(&pair(Some(5.0), Some(0.0))), Vec::<Law>::new());
    // Two holders at one position, statics undetermined: any admissible shares that balance pass.
    let holders = |a, b| case(vec![support("a", UP, State::Active, 0.0, Some(a)), support("b", UP, State::Active, 0.0, Some(b))]);
    assert_eq!(laws(&with_total(holders(10.0, 0.0), Total::Formed(10.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(holders(4.0, 6.0), Total::Formed(10.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(holders(10.0, 10.0), Total::Formed(10.0))), [Law::NodeOutOfBalance]);
    // A total on another node or DOF is not this group's.
    let mut other = pair(Some(5.0), Some(0.0));
    other.totals.push(NodeTotal { node: "node:2", dof: Dof::Uy, total: Total::Formed(99.0) });
    other.totals.push(NodeTotal { node: "node:1", dof: Dof::Uz, total: Total::Formed(99.0) });
    assert_eq!(laws(&other), Vec::<Law>::new());
}

#[test]
fn the_published_states_admit_the_node_total() {
    // The pressure-free route's withheld shares: the states are judged against the total.
    let stops = |up_state, gap_state| case(vec![support("a", UP, up_state, 0.0, None), support("b", GAP_UP, gap_state, if gap_state == State::Active { 1.0 } else { 0.0 }, None)]);
    assert_eq!(laws(&with_total(stops(State::Active, State::Inactive), Total::Formed(10.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(stops(State::Active, State::Inactive), Total::Formed(-TOL_F))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(stops(State::Active, State::Inactive), Total::Formed(-2.0 * TOL_F))), [Law::GroupInfeasible]);
    assert_eq!(laws(&with_total(stops(State::Inactive, State::Inactive), Total::Formed(2.0 * TOL_F))), [Law::GroupInfeasible]);
    assert_eq!(laws(&with_total(stops(State::Inactive, State::Inactive), Total::Formed(-2.0 * TOL_F))), [Law::GroupInfeasible]);
    // LIM-048's wrong state: a sliding shoe and a closed gap whose remainder would pull.
    let shoe = |delta| Support { force: None, ..friction("f", Normal::Entered(1000.0), 1000.0, State::Sliding, delta, None) };
    let gap = support("g", GAP_UP, State::Active, 1.0, None);
    assert_eq!(laws(&with_total(case(vec![shoe(1.0), gap.clone()]), Total::Formed(-500.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![shoe(1.0), gap.clone()]), Total::Formed(-300.0 + 0.5 * TOL_F))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![shoe(1.0), gap.clone()]), Total::Formed(-300.0 + 2.0 * TOL_F))), [Law::GroupInfeasible]);
    assert_eq!(laws(&with_total(case(vec![shoe(1.0), gap.clone()]), Total::Formed(500.0))), [Law::GroupInfeasible]);
    // A sliding shoe's point set follows its slip's sign.
    assert_eq!(laws(&with_total(case(vec![shoe(-1.0)]), Total::Formed(300.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![shoe(-1.0)]), Total::Formed(-300.0))), [Law::GroupInfeasible]);
    // A sticking shoe's interval, both ends.
    let stick = Support { force: None, ..friction("f", Normal::Entered(1000.0), 1000.0, State::Sticking, 0.0, None) };
    assert_eq!(laws(&with_total(case(vec![stick.clone()]), Total::Formed(300.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![stick.clone()]), Total::Formed(-300.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![stick.clone()]), Total::Formed(300.0 + 2.0 * TOL_F))), [Law::GroupInfeasible]);
    assert_eq!(laws(&with_total(case(vec![stick]), Total::Formed(-300.0 - 2.0 * TOL_F))), [Law::GroupInfeasible]);
    // A negative-sense stop and gap.
    let down = case(vec![support("a", DOWN, State::Active, 0.0, None)]);
    assert_eq!(laws(&with_total(down.clone(), Total::Formed(-4.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(down, Total::Formed(4.0))), [Law::GroupInfeasible]);
    let gap_down = case(vec![support("g", GAP_DOWN, State::Active, -1.0, None)]);
    assert_eq!(laws(&with_total(gap_down.clone(), Total::Formed(4.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(gap_down, Total::Formed(-4.0))), [Law::GroupInfeasible]);
    // A sliding shoe at zero slip and zero capacity: the set is {0}.
    // In a held-status solve, which publishes no derived normal, an absent normal
    // bounds nothing: any total is admitted. In an ordinary solve it is a finding.
    let unknown = Support { normal: None, force: None, ..friction("f", Normal::Bearing("rest"), 0.0, State::Sliding, 1.0, None) };
    let rest = Support { dof: Dof::Uz, ..support("rest", UP, State::Active, 0.0, None) };
    let held_case = |supports| Case { held: true, ..case(supports) };
    assert_eq!(laws(&with_total(held_case(vec![unknown.clone(), rest.clone()]), Total::Formed(-2500.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![unknown.clone(), rest]), Total::Formed(-2500.0))), [Law::NormalUnpublished]);
    let unknown_stick = Support { state: State::Sticking, delta: 0.0, ..unknown };
    let source = Support { dof: Dof::Uz, ..support("rest", UP, State::Active, 0.0, None) };
    assert_eq!(laws(&with_total(held_case(vec![unknown_stick.clone(), source.clone()]), Total::Formed(7.0e6))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![unknown_stick, source]), Total::Formed(7.0e6))), [Law::NormalUnpublished]);
    let idle = Support { force: None, ..friction("f", Normal::Entered(0.0), 0.0, State::Sliding, 0.0, None) };
    assert_eq!(laws(&with_total(case(vec![idle.clone()]), Total::Formed(0.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![idle]), Total::Formed(2.0 * TOL_F))), [Law::GroupInfeasible]);
}

#[test]
fn a_held_status_solve_suspends_admissibility_only_for_the_supports_it_names() {
    let held = |s: Support<'static>| Support { held_against_solution: true, ..s };
    // Named: its held state's admissibility is suspended.
    assert_eq!(one(held(support("s", UP, State::Active, 0.0, Some(-50.0)))), Vec::<Law>::new());
    assert_eq!(one(held(support("s", UP, State::Inactive, -3.0, Some(0.0)))), Vec::<Law>::new());
    assert_eq!(one(held(friction("f", Normal::Entered(1000.0), 1000.0, State::Sticking, 0.0, Some(900.0)))), Vec::<Law>::new());
    // Not named: the same rows are refused.
    assert_eq!(one(support("s", UP, State::Active, 0.0, Some(-50.0))), [Law::StopPulls]);
    assert_eq!(one(support("s", UP, State::Inactive, -3.0, Some(0.0))), [Law::ReleasedPenetrates]);
    // The accounting laws hold for a named support.
    assert_eq!(one(held(support("s", UP, State::Inactive, 3.0, Some(7.0)))), [Law::ReleasedCarriesForce]);
    assert_eq!(one(held(friction("f", Normal::Entered(1000.0), 999.0, State::Sliding, 1.0, Some(-300.0)))), [Law::NormalNotEntered]);
    assert_eq!(one(held(support("g", GAP_UP, State::Sticking, 0.0, Some(0.0)))), [Law::StateNotOfClass]);
    let pair = case(vec![held(support("a", UP, State::Active, 0.0, Some(-50.0))), support("b", GAP_UP, State::Inactive, 0.0, Some(0.0))]);
    assert_eq!(laws(&with_total(pair.clone(), Total::Formed(-50.0))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(pair, Total::Formed(-49.0))), [Law::NodeOutOfBalance]);
    // A named holder's set is unbounded, a named released support's is {0}.
    let shares = case(vec![held(support("a", UP, State::Active, 0.0, None)), held(support("b", UP, State::Inactive, 3.0, None))]);
    assert_eq!(laws(&with_total(shares, Total::Formed(-80.0))), Vec::<Law>::new());
    let released = case(vec![held(support("b", UP, State::Inactive, 3.0, None))]);
    assert_eq!(laws(&with_total(released, Total::Formed(-80.0))), [Law::GroupInfeasible]);
    let named_shoe = held(Support { force: None, ..friction("f", Normal::Entered(1000.0), 1000.0, State::Sliding, 1.0, None) });
    assert_eq!(laws(&with_total(case(vec![named_shoe]), Total::Formed(250.0))), Vec::<Law>::new());
}

#[test]
fn the_tolerance_is_relative_to_the_family_scale() {
    // A rotational stop is judged in N*m and rad, not in N and mm.
    let rot = |delta, force| Support { dof: Dof::Ry, ..support("r", UP, State::Inactive, delta, force) };
    let scaled = |s: Support<'static>, sc: Scale| laws(&Case { id: "c", held: false, supports: vec![s], totals: Vec::new(), scale: sc, restated: Vec::new() });
    let small_moment = Scale { force: 1e12, moment: 1.0, translation: 1e12, rotation: 1.0 };
    assert_eq!(scaled(rot(0.0, Some(1e-9)), small_moment), Vec::<Law>::new());
    assert_eq!(scaled(rot(0.0, Some(2e-9)), small_moment), [Law::ReleasedCarriesForce]);
    assert_eq!(scaled(rot(-2e-9, Some(0.0)), small_moment), [Law::ReleasedPenetrates]);
    // A translational stop is judged in N and mm.
    let small_force = Scale { force: 1.0, moment: 1e12, translation: 1.0, rotation: 1e12 };
    assert_eq!(scaled(support("s", UP, State::Inactive, 0.0, Some(2e-9)), small_force), [Law::ReleasedCarriesForce]);
    assert_eq!(scaled(support("s", UP, State::Inactive, -2e-9, Some(0.0)), small_force), [Law::ReleasedPenetrates]);
    // A friction normal is judged in N whatever the scale of moments.
    let shoe = friction("f", Normal::Entered(1.0), 1.0 + 2e-9, State::Sticking, 0.0, Some(0.0));
    assert_eq!(scaled(shoe, Scale { force: 1.0, moment: 1e12, translation: 1.0, rotation: 1e12 }), [Law::NormalNotEntered]);
    // No floor: a case whose rows are all zero is judged exactly.
    assert_eq!(scaled(support("s", UP, State::Inactive, 0.0, Some(1e-300)), Scale::default()), [Law::ReleasedCarriesForce]);
    assert_eq!(scaled(support("s", UP, State::Inactive, 0.0, Some(0.0)), Scale::default()), Vec::<Law>::new());
    // muN and the clearance enter the scale.
    let big_capacity = friction("f", Normal::Entered(1e9), 1e9, State::Sliding, 1.0, Some(-3e8 - 0.2));
    assert_eq!(scaled(big_capacity, Scale::default()), Vec::<Law>::new());
    let wide_gap = support("g", Kind::Gap { sense: Sense::Positive, clearance: 1e6 }, State::Active, 1e6 + 5e-4, Some(0.0));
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
    assert_eq!(LAWS.len(), 25);
    for law in LAWS {
        assert!(!law.sentence().is_empty());
    }
    let accounting: Vec<Law> = LAWS.into_iter().filter(|l| l.accounting()).collect();
    assert_eq!(accounting, [Law::ReleasedCarriesForce, Law::NormalNotEntered, Law::NormalNotSourceForce, Law::NormalSourceAbsent, Law::NormalUnpublished, Law::StateNotOfClass, Law::NodeOutOfBalance, Law::NotFinite, Law::StateUnknown, Law::ForceRowsDisagree, Law::TotalNotFormable]);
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
    let pair = with_total(case(vec![support("a", UP, State::Active, 0.0, Some(5.0)), support("b", UP, State::Active, 0.0, Some(5.0))]), Total::Formed(5.0));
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
    let c = case(vec![friction("f", Normal::Entered(1000.0), 1000.0, State::Sticking, 0.0, Some(300.0 + 2.0 * TOL_F))]);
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
    let kinds = [UP, DOWN, LIFT_UP, Kind::LiftOff(Sense::Negative), GAP_UP, GAP_DOWN, Kind::Friction { coefficient: 1.0, normal: Normal::Entered(1.0) }];
    let quantities = [Quantity::Force, Quantity::Displacement, Quantity::Slip, Quantity::Normal, Quantity::StateCode, Quantity::SumOfForces, Quantity::ReactionTotal, Quantity::Model, Quantity::RowBound];
    let units = [Unit::Newton, Unit::NewtonMetre, Unit::Millimetre, Unit::Radian, Unit::Code];
    let bounds = [Bound::Value(widest), Bound::Interval(widest, widest), Bound::Codes("0, 2 or 3"), Bound::Codes("0 or 1"), Bound::Codes("a published normal row"), Bound::Codes("0, 1, 2 or 3"), Bound::Codes("a finite number"), Bound::Codes("a fixed degree of freedom"), Bound::Codes("a published support"), Bound::Codes("a formable total")];
    let states = [Some(State::Inactive), Some(State::Active), Some(State::Sticking), Some(State::Sliding), Some(State::Unknown), None];
    let mut longest = 0;
    for law in LAWS {
        for kind in kinds {
            for subject in [Subject::Support { id, kind, dof: Dof::Ux, node: id }, Subject::Group { members: vec![id; 3], dof: Dof::Ux, node: id }] {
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
    let free = |f: f64| Support { free_row_bound: Some(1e-3), ..support("g", GAP_UP, State::Inactive, 0.0, Some(f)) };
    assert_eq!(one(free(1e-3)), Vec::<Law>::new());
    assert_eq!(one(free(-1e-3)), Vec::<Law>::new());
    assert_eq!(one(free(2e-3)), [Law::ReleasedCarriesForce]);
    // A row bound below the case's tolerance changes nothing: the larger holds.
    let tight = |f: f64| Support { free_row_bound: Some(1e-12), ..support("g", GAP_UP, State::Inactive, 0.0, Some(f)) };
    assert_eq!(one(tight(TOL_F)), Vec::<Law>::new());
    assert_eq!(one(tight(2.0 * TOL_F)), [Law::ReleasedCarriesForce]);
    // No free row (a held degree of freedom): the case scale alone.
    assert_eq!(one(support("g", GAP_UP, State::Inactive, 0.0, Some(2.0 * TOL_F))), [Law::ReleasedCarriesForce]);
    // The bound is a released support's only: a sliding support's capacity keeps tolF.
    let slider = Support { free_row_bound: Some(1e-3), normal: Some(1000.0), ..support("f", Kind::Friction { coefficient: 0.3, normal: Normal::Entered(1000.0) }, State::Sliding, 0.4, Some(-300.0 - 2.0 * TOL_F)) };
    assert_eq!(one(slider), [Law::SlidingNotAtCapacity]);
    // Nor an active one's.
    let active = Support { free_row_bound: Some(1e-3), ..support("s", UP, State::Active, 0.0, Some(-2.0 * TOL_F)) };
    assert_eq!(one(active), [Law::HolderOnFreeRow, Law::StopPulls]);
    // The balance at a free row takes the row's bound too, and only there.
    let released = |f: f64, bound| Support { free_row_bound: bound, ..support("g", GAP_UP, State::Inactive, 0.0, Some(f)) };
    assert_eq!(laws(&with_total(case(vec![released(5e-4, Some(1e-3))]), Total::Formed(-4e-4))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![released(5e-4, Some(1e-3))]), Total::Formed(-2e-3))), [Law::NodeOutOfBalance, Law::GroupInfeasible]);
    // The feasibility at a free row: the total is the row's residual.
    assert_eq!(laws(&with_total(case(vec![released(5e-4, Some(1e-3))]), Total::Formed(1e-3))), Vec::<Law>::new());
    let withheld = |bound| Support { force: None, free_row_bound: bound, ..support("g", GAP_UP, State::Inactive, 0.0, None) };
    assert_eq!(laws(&with_total(case(vec![withheld(Some(1e-3))]), Total::Formed(-1e-3))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![withheld(Some(1e-3))]), Total::Formed(-2e-3))), [Law::GroupInfeasible]);
    assert_eq!(laws(&with_total(case(vec![withheld(None)]), Total::Formed(-2.0 * TOL_F))), [Law::GroupInfeasible]);
    assert_eq!(laws(&with_total(case(vec![released(0.0, None)]), Total::Formed(2.0 * TOL_F))), [Law::NodeOutOfBalance, Law::GroupInfeasible]);
}

// Round 1 of the independent review (PR 657): each case below failed on the
// reviewed head (the reviewers' runs of the same facts are in the pull request).

/// The second reviewer's NaN facts (its `part_s5`), exactly: each support with a
/// NaN displacement, force and (friction) normal, and a NaN node total. Every one
/// is named [`Law::NotFinite`]; nothing passes.
#[test]
fn review_a_fact_that_is_not_finite_is_a_finding() {
    let sc = Scale { force: 1000.0, moment: 1000.0, translation: 10.0, rotation: 10.0 };
    let cases = [
        Support { id: "s", node: "n", dof: Dof::Uy, kind: Kind::OneWay(Sense::Positive), state: State::Inactive, delta: f64::NAN, force: Some(f64::NAN), normal: None, held_against_solution: false, free_row_bound: None },
        Support { id: "s", node: "n", dof: Dof::Uy, kind: Kind::OneWay(Sense::Positive), state: State::Active, delta: f64::NAN, force: Some(f64::NAN), normal: None, held_against_solution: false, free_row_bound: None },
        Support { id: "s", node: "n", dof: Dof::Uy, kind: Kind::Friction { coefficient: 0.3, normal: Normal::Entered(1000.0) }, state: State::Sliding, delta: f64::NAN, force: Some(f64::NAN), normal: Some(f64::NAN), held_against_solution: false, free_row_bound: None },
    ];
    for s in cases {
        let c = Case { id: "c", held: false, supports: vec![s], totals: vec![NodeTotal { node: "n", dof: Dof::Uy, total: Total::Formed(f64::NAN) }], scale: sc, restated: Vec::new() };
        // The support's facts, then the group's total.
        assert_eq!(laws(&c), [Law::NotFinite, Law::NotFinite]);
    }
    // Each fact alone, and a total alone; an infinite value as a NaN; in a held-status
    // solve too (accounting).
    let base = || support("a", UP, State::Active, 0.0, Some(5.0));
    for s in [Support { delta: f64::INFINITY, ..base() }, Support { force: Some(f64::NEG_INFINITY), ..base() }, Support { free_row_bound: Some(f64::NAN), ..support("g", GAP_UP, State::Inactive, 0.0, Some(0.0)) },
              support("g", Kind::Gap { sense: Sense::Positive, clearance: f64::NAN }, State::Inactive, 0.0, Some(0.0)),
              friction("f", Normal::Entered(f64::NAN), 100.0, State::Sticking, 0.0, Some(0.0)), friction("f", Normal::Linear { source: "guide", published: Some(f64::NAN) }, 100.0, State::Sticking, 0.0, Some(0.0)),
              Support { kind: Kind::Friction { coefficient: f64::NAN, normal: Normal::Entered(100.0) }, ..friction("f", Normal::Entered(100.0), 100.0, State::Sticking, 0.0, Some(0.0)) }] {
        assert_eq!(one(s.clone()), [Law::NotFinite], "{s:?}");
        let c = Case { held: true, ..case(vec![Support { held_against_solution: true, ..s }]) };
        assert_eq!(laws(&c), [Law::NotFinite]);
    }
    assert_eq!(laws(&with_total(case(vec![base()]), Total::Formed(f64::NAN))), [Law::NotFinite]);
}

/// The first reviewer's slip (its `continuous_law_edges` witness), exactly: an
/// entered 0.5 N normal at mu 0.25 (capacity 0.125 N), the force opposing the
/// smallest positive binary64 slip. Signs are compared, so it is admitted; in both
/// directions; and a force following that slip is refused.
#[test]
fn review_the_smallest_slip_is_judged_by_its_sign() {
    let tiny = f64::from_bits(1);
    let shoe = |delta: f64, force: f64| Support {
        delta,
        force: Some(force),
        normal: Some(0.5),
        kind: Kind::Friction { coefficient: 0.25, normal: Normal::Entered(0.5) },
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

/// A support with no known state (no state row, or a code outside 0 to 3) is a
/// finding of its own, in every solve, and leaves its group unjudged.
#[test]
fn review_an_unknown_state_is_a_finding() {
    assert_eq!(one(support("g", GAP_UP, State::Unknown, 0.0, Some(-3.0))), [Law::StateUnknown]);
    let held = Case { held: true, ..case(vec![Support { held_against_solution: true, ..support("g", GAP_UP, State::Unknown, 0.0, Some(-3.0)) }]) };
    assert_eq!(laws(&held), [Law::StateUnknown]);
    assert_eq!(laws(&with_total(case(vec![support("g", GAP_UP, State::Unknown, 0.0, Some(-3.0))]), Total::Formed(-3.0))), [Law::StateUnknown]);
}

/// Every further published row of a support's own force states the same force
/// within the force tolerance; a restatement of a withheld force, or of a support
/// the case does not publish, is a finding too.
#[test]
fn review_every_row_of_a_support_s_own_force_agrees() {
    let restated = |force: f64, row_force: Option<f64>| Case {
        restated: vec![Restated { support: "g", row: "support_reaction_component_v2", force }],
        ..case(vec![support("g", GAP_UP, State::Inactive, 0.0, row_force)])
    };
    assert_eq!(laws(&restated(0.0, Some(0.0))), Vec::<Law>::new());
    assert_eq!(laws(&restated(TOL_F, Some(0.0))), Vec::<Law>::new());
    assert_eq!(laws(&restated(7.0, Some(0.0))), [Law::ForceRowsDisagree]);
    assert_eq!(laws(&restated(2.0 * TOL_F, Some(0.0))), [Law::ForceRowsDisagree]);
    assert_eq!(laws(&restated(0.0, None)), [Law::ForceRowsDisagree]);
    let stranger = Case { restated: vec![Restated { support: "nobody", row: "support_reaction_component_v2", force: 0.0 }], ..case(vec![]) };
    assert_eq!(laws(&stranger), [Law::ForceRowsDisagree]);
}

/// A support published active or sticking on a degree of freedom the final solve
/// left free is a finding of its own (a holder fixes its DOF); a sliding or released
/// one there is not.
#[test]
fn review_a_holder_on_a_free_row_is_a_finding() {
    let free = |s: Support<'static>| Support { free_row_bound: Some(1e-3), ..s };
    assert_eq!(one(free(support("s", UP, State::Active, 0.0, Some(0.0)))), [Law::HolderOnFreeRow]);
    assert_eq!(one(free(friction("f", Normal::Entered(1000.0), 1000.0, State::Sticking, 0.0, Some(0.0)))), [Law::HolderOnFreeRow]);
    assert_eq!(one(free(friction("f", Normal::Entered(1000.0), 1000.0, State::Sliding, 0.4, Some(-300.0)))), Vec::<Law>::new());
    assert_eq!(one(free(support("g", GAP_UP, State::Inactive, 0.0, Some(0.0)))), Vec::<Law>::new());
    // Suspended for a support a held-status report names (an admissibility law).
    let named = Case { held: true, ..case(vec![Support { held_against_solution: true, ..free(support("s", UP, State::Active, 0.0, Some(0.0))) }]) };
    assert_eq!(laws(&named), Vec::<Law>::new());
}

/// The row bound at a group (Agent 0's rule): it holds where the final solve left
/// the row free and no member is published active or sticking; a group with a
/// holder is judged on the case scale. A slider beside an open gap is a right case
/// within the bound; the same total with a holder is refused.
#[test]
fn review_the_row_bound_at_a_group_holds_only_without_a_holder() {
    let bound = Some(1e-3);
    let slider = Support { free_row_bound: bound, ..friction("f", Normal::Entered(1e-4), 1e-4, State::Sliding, 0.4, None) };
    let gap = Support { free_row_bound: bound, ..support("g", GAP_UP, State::Inactive, 0.0, None) };
    // Capacity 3e-5 N against the slip: the point -3e-5; a residual 0.5 mN beside it.
    assert_eq!(laws(&with_total(case(vec![slider.clone(), gap.clone()]), Total::Formed(-3e-5 + 5e-4))), Vec::<Law>::new());
    assert_eq!(laws(&with_total(case(vec![slider.clone(), gap.clone()]), Total::Formed(-3e-5 + 2e-3))), [Law::GroupInfeasible]);
    // Two released gaps: the bound holds.
    assert_eq!(laws(&with_total(case(vec![gap.clone(), Support { id: "h", ..gap.clone() }]), Total::Formed(9e-4))), Vec::<Law>::new());
    // With a holder in the group the case scale holds (and the holder is named).
    let holder = Support { free_row_bound: bound, ..support("s", UP, State::Active, 0.0, None) };
    assert_eq!(laws(&with_total(case(vec![holder, gap]), Total::Formed(-5e-4))), [Law::HolderOnFreeRow, Law::GroupInfeasible]);
    // A slider's own laws stay on the case scale on a free row.
    let off = Support { free_row_bound: bound, ..friction("f", Normal::Entered(1000.0), 1000.0, State::Sliding, 0.4, Some(-300.0 - 2.0 * TOL_F)) };
    assert_eq!(one(off), [Law::SlidingNotAtCapacity]);
}

/// A normal alone that is not a number is named [`Law::NotFinite`] (the displacement
/// and force finite).
#[test]
fn review_a_normal_alone_that_is_not_finite_is_a_finding() {
    let s = friction("f", Normal::Entered(1000.0), f64::NAN, State::Sliding, 0.4, Some(-300.0));
    assert_eq!(one(s), [Law::NotFinite]);
    let s = friction("f", Normal::Entered(1000.0), f64::INFINITY, State::Sticking, 0.0, Some(0.0));
    assert_eq!(one(s), [Law::NotFinite]);
}

/// A support that cannot be judged leaves its group unjudged: only its own finding
/// is named, though the total breaks the balance.
#[test]
fn review_an_unjudged_member_leaves_its_group_unjudged() {
    assert_eq!(laws(&with_total(case(vec![support("g", GAP_UP, State::Unknown, 0.0, Some(-3.0))]), Total::Formed(5.0))), [Law::StateUnknown]);
    assert_eq!(laws(&with_total(case(vec![support("g", GAP_UP, State::Inactive, f64::NAN, Some(0.0))]), Total::Formed(5.0))), [Law::NotFinite]);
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

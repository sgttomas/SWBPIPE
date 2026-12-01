//! DEL-04-04, supports that share a DOF (`shared_dof`): first, that acceptance is
//! the group law's own test of the solved state and no transition can accept a
//! wrong one; then one test per path clause, each by a case that fails without it.
//!
//! The models are invented. Each is one Euler-Bernoulli member from a fully
//! restrained base (node 0) to a free tip (node 1) where the supports act. The
//! expected states and values are the independent enumeration's
//! (`shared-dof-repair/probes/law_enum.py`: every combination of per-support states
//! solved exactly and tested against each support's own law), restated here with
//! the case they belong to; they are not the transcription's and not this code's.

use crate::shared_dof::hooks::{self, Wrong};
use crate::shared_dof::Clause;
use crate::*;
use open_pipe_stress_frame_kernel::{FrameNode, FrameSection};
use open_pipe_stress_nonlinear_supports::{ActivationSense, GapDirection};

const UY: usize = 7;
const UZ: usize = 8;
const MODES: [LinearSolveMode; 2] = [LinearSolveMode::SparseInteractive, LinearSolveMode::DenseScrutiny];

/// A member whose tip has the 2x2 translation stiffness `k` in (UY, UZ) with the
/// tip rotations free: axial stiffness EA/L and bending stiffness 3EI/L^3 along the
/// eigenvectors of `k` (the member lies in the Y-Z plane along the stiffer one).
fn coupled_member(k: [[f64; 2]; 2]) -> FrameElement {
    let (a, b, c) = (k[0][0], k[0][1], k[1][1]);
    let mean = 0.5 * (a + c);
    let radius = (0.25 * (a - c) * (a - c) + b * b).sqrt();
    let (axial, bending) = (mean + radius, mean - radius);
    // The eigenvector of the axial stiffness: (b, axial - a), or (1, 0) when b = 0.
    let (dy, dz) = if b == 0.0 { if a >= c { (1.0, 0.0) } else { (0.0, 1.0) } } else { (b, axial - a) };
    let norm = (dy * dy + dz * dz).sqrt();
    let (dy, dz) = (dy / norm, dz / norm);
    let (length, modulus) = (12.0, 2.0e11);
    let area = axial * length / modulus;
    let inertia = bending * length.powi(3) / (3.0 * modulus);
    let section = FrameSection::new(modulus, 8.0e10, area, inertia, inertia, 2.0 * inertia).unwrap();
    FrameElement::new(
        FrameNode::new(0, [0.0; 3]).unwrap(),
        FrameNode::new(1, [0.0, length * dy, length * dz]).unwrap(),
        section,
        [1.0, 0.0, 0.0],
    )
    .unwrap()
}

/// The riser of the transcription's family: 12 m, D 0.25 m, t 1/64 m, E 2e11 Pa,
/// tilted `theta` from vertical towards +Y.
fn riser(theta: f64) -> FrameElement {
    let (d, t, e, length) = (0.25_f64, 1.0 / 64.0, 2.0e11, 12.0);
    let area = std::f64::consts::PI * t * (d - t);
    let inertia = std::f64::consts::PI / 64.0 * (d.powi(4) - (d - 2.0 * t).powi(4));
    let section = FrameSection::new(e, e / 2.5, area, inertia, inertia, 2.0 * inertia).unwrap();
    FrameElement::new(
        FrameNode::new(0, [0.0; 3]).unwrap(),
        FrameNode::new(1, [0.0, length * theta.sin(), length * theta.cos()]).unwrap(),
        section,
        [1.0, 0.0, 0.0],
    )
    .unwrap()
}

/// Point 1's member: 12 m along X, the reference package's TR section, so the tip's
/// lateral stiffness is k_EB = 27 551.6 N/m.
fn guide_member() -> FrameElement {
    let area = 15.0 / 4096.0 * std::f64::consts::PI;
    let inertia = 1695.0 / 67108864.0 * std::f64::consts::PI;
    let section = FrameSection::new(2.0e11, 8.0e10, area, inertia, inertia, 2.0 * inertia).unwrap();
    FrameElement::new(FrameNode::new(0, [0.0; 3]).unwrap(), FrameNode::new(1, [12.0, 0.0, 0.0]).unwrap(), section, [0.0, 1.0, 0.0]).unwrap()
}

fn input(element: FrameElement, loads: &[(usize, f64)], supports: Vec<NonlinearSupport>, starts: &[(&str, ActiveSetState)], explicit: &[(&str, f64)], derived: &[(&str, &str)]) -> NonlinearFrameSolveInput {
    let mut force = vec![0.0; 12];
    for &(dof, value) in loads {
        force[dof] = value;
    }
    NonlinearFrameSolveInput {
        node_count: 2,
        elements: vec![element],
        connectors: Vec::new(),
        curved_bend_elements: Vec::new(),
        force,
        base_restrained_dofs: (0..6).collect(),
        base_prescribed: Vec::new(),
        ground_motion: Vec::new(),
        nonlinear_supports: supports,
        initial_states: starts.iter().map(|(id, state)| SupportStateRecord::new(*id, *state)).collect(),
        friction_normal_reactions: explicit.iter().map(|(id, n)| FrictionNormalReaction::new(*id, *n).unwrap()).collect(),
        derived_friction_normal_reactions: derived
            .iter()
            .map(|(id, source)| DerivedFrictionNormalReaction::from_support_reaction(*id, 1, FrameDof::Uz, *source).unwrap())
            .collect(),
        convergence: ConvergenceControl::new("DEC-046-fixture-active-set-count-tightening", ConvergencePolicyStatus::Accepted, 0.0, 0.0, 12).unwrap(),
    }
}

fn guide(dof: FrameDof) -> Vec<NonlinearSupport> {
    vec![
        NonlinearSupport::gap("g+", 1, dof, 0.001, GapDirection::PositiveDisplacement).unwrap(),
        NonlinearSupport::gap("g-", 1, dof, 0.001, GapDirection::NegativeDisplacement).unwrap(),
    ]
}

/// The coupled supports: a lift-off bearing on UZ, friction mu on UY with the
/// lift-off as its normal, and a 1 mm guide on UY.
fn coupled_supports(mu: f64) -> Vec<NonlinearSupport> {
    let mut out = vec![
        NonlinearSupport::lift_off("lo", 1, FrameDof::Uz, ActivationSense::PositiveReaction),
        NonlinearSupport::friction("f", 1, FrameDof::Uy, mu).unwrap(),
    ];
    out.extend(guide(FrameDof::Uy));
    out
}

use ActiveSetState::{Active as A, Inactive as I, Sliding as Sl, Sticking as St};

/// One case: the input from a start, and the reference.
struct Case {
    name: &'static str,
    build: fn(&[(&str, ActiveSetState)]) -> NonlinearFrameSolveInput,
    /// Every admitted start: (support, states) in model order.
    admitted: &'static [(&'static str, &'static [ActiveSetState])],
    states: &'static [(&'static str, ActiveSetState)],
    displacement: [f64; 2],
    forces: &'static [(&'static str, f64)],
}

const GUIDE_ADMITTED: &[(&str, &[ActiveSetState])] = &[("g+", &[A, I]), ("g-", &[A, I]), ("f", &[St, Sl, I])];
const COUPLED_ADMITTED: &[(&str, &[ActiveSetState])] = &[("lo", &[A, I]), ("f", &[St, Sl, I]), ("g+", &[A, I]), ("g-", &[A, I])];

fn guide_input(starts: &[(&str, ActiveSetState)]) -> NonlinearFrameSolveInput {
    let mut supports = guide(FrameDof::Uy);
    supports.push(NonlinearSupport::friction("f", 1, FrameDof::Uy, 0.3).unwrap());
    input(guide_member(), &[(UY, 500.0)], supports, starts, &[("f", 10000.0)], &[])
}

fn liftoff_noreturn_input(starts: &[(&str, ActiveSetState)]) -> NonlinearFrameSolveInput {
    input(coupled_member([[1.0e5, -9.0e5], [-9.0e5, 1.0e7]]), &[(UY, 300.0), (UZ, -500.0)], coupled_supports(0.3), starts, &[], &[("f", "lo")])
}

fn liftoff_repeat_input(starts: &[(&str, ActiveSetState)]) -> NonlinearFrameSolveInput {
    input(coupled_member([[1.0e5, -9.0e5], [-9.0e5, 1.0e7]]), &[(UY, 100.0), (UZ, -2000.0)], coupled_supports(0.3), starts, &[], &[("f", "lo")])
}

fn riser_narrowing_input(starts: &[(&str, ActiveSetState)]) -> NonlinearFrameSolveInput {
    input(riser(0.05), &[(UY, -500.0), (UZ, -500.0)], coupled_supports(0.3), starts, &[], &[("f", "lo")])
}

fn riser_repeat_input(starts: &[(&str, ActiveSetState)]) -> NonlinearFrameSolveInput {
    input(riser(0.005), &[(UY, 100.0), (UZ, -1000.0)], coupled_supports(0.3), starts, &[], &[("f", "lo")])
}

/// Point 1: the guide, friction 3000 N, 500 N across: stick at 0, both gaps open.
const GUIDE: Case = Case {
    name: "guide 500 N",
    build: guide_input,
    admitted: GUIDE_ADMITTED,
    states: &[("g+", I), ("g-", I), ("f", St)],
    displacement: [0.0, 0.0],
    forces: &[("g+", 0.0), ("g-", 0.0), ("f", -500.0)],
};
/// The coupled lift-off family, k_yz = -9e5 N/m, W 500 N, 300 N across: the source
/// lifts, gap+ holds at 1 mm.
const LIFTOFF_NORETURN: Case = Case {
    name: "coupled lift-off, 300 N",
    build: liftoff_noreturn_input,
    admitted: COUPLED_ADMITTED,
    states: &[("lo", I), ("f", I), ("g+", A), ("g-", I)],
    displacement: [0.001, 4.0e-5],
    forces: &[("lo", 0.0), ("f", 0.0), ("g+", -236.0), ("g-", 0.0)],
};
/// The coupled lift-off family, k_yz = -9e5 N/m, W 2000 N, 100 N across: stick at 0.
const LIFTOFF_REPEAT: Case = Case {
    name: "coupled lift-off, 100 N",
    build: liftoff_repeat_input,
    admitted: COUPLED_ADMITTED,
    states: &[("lo", A), ("f", St), ("g+", I), ("g-", I)],
    displacement: [0.0, 0.0],
    forces: &[("lo", 2000.0), ("f", -100.0), ("g+", 0.0), ("g-", 0.0)],
};
/// The riser family, theta 0.05 rad, mu 0.3, W 500 N, -500 N across: the source
/// lifts, gap- holds at -1 mm.
const RISER_NARROWING: Case = Case {
    name: "riser 0.05 rad",
    build: riser_narrowing_input,
    admitted: COUPLED_ADMITTED,
    states: &[("lo", I), ("f", I), ("g+", I), ("g-", A)],
    displacement: [-0.001, 4.742037651894574e-5],
    forces: &[("lo", 0.0), ("f", 0.0), ("g+", 0.0), ("g-", 447.3621420749131)],
};
/// The riser family, theta 0.005 rad, mu 0.3, W 1000 N, 100 N across: stick at 0.
const RISER_REPEAT: Case = Case {
    name: "riser 0.005 rad",
    build: riser_repeat_input,
    admitted: COUPLED_ADMITTED,
    states: &[("lo", A), ("f", St), ("g+", I), ("g-", I)],
    displacement: [0.0, 0.0],
    forces: &[("lo", 1000.0), ("f", -100.0), ("g+", 0.0), ("g-", 0.0)],
};

fn solve(input: &NonlinearFrameSolveInput, mode: LinearSolveMode) -> NonlinearFrameSolveResult {
    solve_active_set_frame_with_mode(input, mode).expect("the loop runs")
}

/// Whether a converged result is the case's reference: every state, the tip's
/// displacement and every support's own force.
fn is_reference(case: &Case, result: &NonlinearFrameSolveResult) -> Result<(), String> {
    for (id, state) in case.states {
        let found = result.final_states.iter().find(|r| r.support_id == *id).map(|r| r.state);
        if found != Some(*state) {
            return Err(format!("{id}: {found:?} != {state:?}"));
        }
    }
    for (k, dof) in [UY, UZ].iter().enumerate() {
        let (u, e) = (result.displacements[*dof], case.displacement[k]);
        if (u - e).abs() > 1e-12 + 1e-9 * e.abs() {
            return Err(format!("u[{dof}] {u} != {e}"));
        }
    }
    let own = |id: &str| {
        result.shared_dof.iter().flat_map(|g| g.shares.iter()).find(|s| s.support_id == id).map(|s| s.own_force)
            .or_else(|| result.input_support_reaction(id))
    };
    for (id, f) in case.forces {
        let o = own(id).ok_or_else(|| format!("{id}: no own force"))?;
        if (o - f).abs() > 1e-6 * f.abs().max(1.0) {
            return Err(format!("{id}: own force {o} != {f}"));
        }
    }
    Ok(())
}

fn starts(case: &Case) -> Vec<Vec<(&'static str, ActiveSetState)>> {
    let mut out: Vec<Vec<(&'static str, ActiveSetState)>> = vec![Vec::new()];
    for (id, states) in case.admitted {
        out = out.into_iter().flat_map(|prefix| states.iter().map(move |s| {
            let mut next = prefix.clone();
            next.push((*id, *s));
            next
        })).collect();
    }
    out
}

/// What a lone support publishes: the loop's reaction at its DOF (the lift-off
/// source is alone on UZ in these models).
trait LoneReaction {
    fn input_support_reaction(&self, id: &str) -> Option<f64>;
}
impl LoneReaction for NonlinearFrameSolveResult {
    fn input_support_reaction(&self, id: &str) -> Option<f64> {
        (id == "lo").then(|| self.reactions[UZ])
    }
}

const CASES: [&Case; 5] = [&GUIDE, &LIFTOFF_NORETURN, &LIFTOFF_REPEAT, &RISER_NARROWING, &RISER_REPEAT];

/// The first statement a reviewer should attack: acceptance is the group law's own
/// test of the solved state, separate from the transition. With a wrong
/// transition in place (it never moves; it moves against the law's drive; it
/// returns to the start every pass), every converged result is still the
/// reference state, and a start the wrong transition cannot bring there is refused
/// at the cap: a wrong path costs a refusal, never a published wrong state.
///
/// The first transcription of the joint law did not keep the two apart: it
/// counted a pass as converged when the transition proposed no new state, so a
/// "never move" transition would have accepted the start's own state, wherever it
/// was (for the guide case from gap+ entered active, the pipe held at +1 mm with
/// gap+ pulling 2532.5 N).
#[test]
fn acceptance_is_the_laws_own_test() {
    let mut refused = 0usize;
    for wrong in [Wrong::NeverMove, Wrong::Inverted, Wrong::Absent] {
        hooks::set_wrong(wrong);
        for case in CASES {
            for start in starts(case) {
                for mode in MODES {
                    let result = solve(&(case.build)(&start), mode);
                    if result.converged {
                        if let Err(why) = is_reference(case, &result) {
                            panic!("{wrong:?} {} {start:?} {mode:?}: converged to a state that is not the reference: {why}", case.name);
                        }
                    } else {
                        refused += 1;
                    }
                }
            }
        }
    }
    hooks::set_wrong(Wrong::None);
    // The wrong transitions do refuse (they are wrong): from gap+ entered active the
    // guide case's first pass is not accepted, and a transition that never moves
    // never reaches an accepted pass.
    hooks::set_wrong(Wrong::NeverMove);
    let result = solve(&guide_input(&[("g+", A), ("g-", I), ("f", Sl)]), LinearSolveMode::DenseScrutiny);
    hooks::set_wrong(Wrong::None);
    assert!(!result.converged && result.is_blocked(), "never-move must be refused at the cap");
    assert!(refused > 0);
}

/// Every admitted start of every case reaches the reference state with all four
/// clauses, in both modes.
#[test]
fn every_admitted_start_reaches_the_reference() {
    hooks::set_off(&[]);
    for case in CASES {
        for start in starts(case) {
            for mode in MODES {
                let result = solve(&(case.build)(&start), mode);
                assert!(result.converged, "{} {start:?} {mode:?}: not converged: {:?}", case.name, result.diagnostics);
                is_reference(case, &result).unwrap_or_else(|why| panic!("{} {start:?} {mode:?}: {why}", case.name));
            }
        }
    }
}

/// The case `case` from `start` reaches the reference with every clause and stops
/// at the cap with `clause` switched off. The fallback after a repeat is off for
/// both solves: this pins what the clause does in the simultaneous phase.
fn pinned(case: &Case, start: &[(&str, ActiveSetState)], clause: Clause) {
    for mode in MODES {
        hooks::set_fallback_off(true);
        hooks::set_off(&[]);
        let with = solve(&(case.build)(start), mode);
        assert!(with.converged, "{} {mode:?}: not converged with every clause", case.name);
        is_reference(case, &with).unwrap();
        hooks::set_off(&[clause]);
        let without = solve(&(case.build)(start), mode);
        hooks::set_off(&[]);
        hooks::set_fallback_off(false);
        assert!(!without.converged, "{} {mode:?}: converged without {clause:?}", case.name);
    }
}

/// The case `case` from `start` reaches the reference with the fallback after a
/// repeat, and stops at the cap without it.
fn pinned_fallback(case: &Case, start: &[(&str, ActiveSetState)]) {
    for mode in MODES {
        let with = solve(&(case.build)(start), mode);
        assert!(with.converged, "{} {mode:?}: not converged with the fallback", case.name);
        is_reference(case, &with).unwrap();
        hooks::set_fallback_off(true);
        let without = solve(&(case.build)(start), mode);
        hooks::set_fallback_off(false);
        assert!(!without.converged, "{} {mode:?}: converged without the fallback", case.name);
    }
}

/// Clause 1: from gap+ entered active with the friction sliding, the guide case's
/// stop pulls on the first pass and the group goes straight to stuck at its seat,
/// converging on the second pass; without the clause it walks through the free
/// piece and converges on the third (no corpus stops at the cap without it: it
/// carries passes, not admission).
#[test]
fn release_to_seat_reaches_the_seat_in_one_step() {
    let start = [("g+", A), ("g-", I), ("f", Sl)];
    for mode in MODES {
        hooks::set_off(&[]);
        let with = solve(&guide_input(&start), mode);
        is_reference(&GUIDE, &with).unwrap();
        assert_eq!(with.iterations.len(), 2, "{mode:?}");
        hooks::set_off(&[Clause::ReleaseToSeat]);
        let without = solve(&guide_input(&start), mode);
        hooks::set_off(&[]);
        is_reference(&GUIDE, &without).unwrap();
        assert_eq!(without.iterations.len(), 3, "{mode:?}");
    }
}

/// Clause 2: the coupled lift-off family's free piece has no equilibrium (the
/// normal falls as the pipe slides, k_y + mu*k_yz < 0); without the clause the walk
/// returns behind the breakpoint and cycles (124 of the family's starts).
#[test]
fn no_return_is_needed_where_sliding_has_no_equilibrium() {
    pinned(&LIFTOFF_NORETURN, &[("lo", A), ("f", St), ("g+", A), ("g-", A)], Clause::NoReturn);
}

/// Clause 2's narrowing: on the riser, a pass that moved the group off gap- also
/// released the lift-off; read as evidence about the free piece, the no-return
/// entry sends the group the wrong way and the iteration cycles (530 of the riser
/// family's starts with the narrowing removed).
#[test]
fn the_no_return_entry_is_narrowed_to_passes_that_changed_nothing_else() {
    pinned(&RISER_NARROWING, &[("lo", A), ("f", St), ("g+", A), ("g-", A)], Clause::NarrowedEntry);
}

/// Clause 4: the group and its normal source change out of phase, coupled through
/// the structure; after the first repeat of the state part the group moves first
/// and the iteration ends (the riser family's 564 starts, and 12 of the coupled
/// lift-off family's, stop at the cap without it; the fallback is off for the pin).
#[test]
fn after_a_repeat_the_group_moves_first_ends_the_out_of_phase_cycle() {
    pinned(&RISER_REPEAT, &[("lo", I), ("f", Sl), ("g+", I), ("g-", A)], Clause::RepeatGroupFirst);
    pinned(&LIFTOFF_REPEAT, &[("lo", I), ("f", Sl), ("g+", A), ("g-", I)], Clause::RepeatGroupFirst);
}

/// Clause 3: entered states that hold at two positions (both gaps of the guide
/// active) are read as the seat: the first pass prescribes the DOF at 0. No corpus
/// stops at the cap without the clause (it is read as unforced instead); this pins
/// the reading.
#[test]
fn two_positions_are_read_as_the_seat() {
    hooks::set_off(&[]);
    let result = solve(&guide_input(&[("g+", A), ("g-", A), ("f", Sl)]), LinearSolveMode::DenseScrutiny);
    let first = &result.iterations[0];
    let at = first.active_restrained_dofs.iter().position(|d| *d == UY).expect("UY is held on the first pass");
    assert_eq!(first.active_prescribed_displacements[at], 0.0);
    is_reference(&GUIDE, &result).unwrap();
}

/// A model without a shared DOF never enters the group law: no group, no
/// publication, and the solve is the one the loop gave before (the same records as
/// the unchanged per-support path; the byte comparison with main is the runner's).
#[test]
fn a_model_without_a_shared_dof_has_no_group() {
    let lone = input(guide_member(), &[(UY, 500.0)], vec![NonlinearSupport::friction("f", 1, FrameDof::Uy, 0.3).unwrap()], &[("f", St)], &[("f", 10000.0)], &[]);
    let result = solve(&lone, LinearSolveMode::DenseScrutiny);
    assert!(result.shared_dof.is_empty());
    let groups = shared_dof::groups(&lone.nonlinear_supports);
    assert!(groups.is_empty() && groups.capacity() == 0, "no group, no allocation");
    // The no-group path borrows the supports: nothing new is cloned per pass.
    assert!(matches!(super::lone_supports(&lone, &[]), std::borrow::Cow::Borrowed(_)));
}

/// DEL-04-04 REQ-015: the loop's limit is one definition, read by the loop, by the
/// classifiers' non-convergence diagnostic inside the walk and by the product's completion
/// check: the cap for a model without a group; with a group, the cap for the simultaneous
/// phase and four walk passes per nonlinear support after it.
#[test]
fn the_loops_limit_is_the_cap_and_with_a_group_four_walk_passes_per_support() {
    let lone = input(guide_member(), &[(UY, 500.0)], vec![NonlinearSupport::gap("g+", 1, FrameDof::Uy, 0.001, GapDirection::PositiveDisplacement).unwrap()], &[("g+", I)], &[], &[]);
    assert!(shared_dof::groups(&lone.nonlinear_supports).is_empty());
    assert_eq!(loop_pass_limit(&lone), 12);
    let grouped = guide_input(&[("g+", I), ("g-", I), ("f", St)]);
    assert_eq!(shared_dof::groups(&grouped.nonlinear_supports).len(), 1);
    assert_eq!(loop_pass_limit(&grouped), 12 + FALLBACK_PASSES_PER_SUPPORT * 3);
}

/// The walk's bound counts the walk's passes only, from the pass that saw the repeat:
/// after 4·m − 1 of them it is not reached, at 4·m it is (and so 4·m + 1 is never run).
#[test]
fn the_walks_bound_counts_its_own_passes() {
    for (entered, m) in [(1, 1), (4, 4), (9, 8), (12, 8)] {
        let bound = FALLBACK_PASSES_PER_SUPPORT * m;
        let after = |passes: usize| entered + passes - 1;
        assert!(!fallback_bound_reached(entered, after(bound - 1), m), "entered {entered}, m {m}: 4m - 1 passes");
        assert!(fallback_bound_reached(entered, after(bound), m), "entered {entered}, m {m}: 4m passes");
        assert!(fallback_bound_reached(entered, after(bound + 1), m), "entered {entered}, m {m}: 4m + 1 passes");
    }
}

/// The exception's one condition: at a whole repeat before the cap, and only while the
/// clause has not yet acted at one, the clause may act first; at the cap no simultaneous
/// pass remains and the walk begins at once.
#[test]
fn the_clause_may_act_first_only_once_and_before_the_cap() {
    assert!(the_clause_may_act_first(false, 4, 12));
    assert!(the_clause_may_act_first(false, 11, 12));
    assert!(!the_clause_may_act_first(false, 12, 12), "at the cap the walk begins at once");
    assert!(!the_clause_may_act_first(true, 7, 12), "after the clause has acted, the next whole repeat begins the walk");
}

/// Each bit of the signature is its own: two passes differing only in the strict-gap
/// path, only in whether the clause has acted, only in a sliding force's sign, or only
/// in a derived normal's branch, are not a repeat. Their state parts are equal, which is
/// where the fourth clause acts.
#[test]
fn every_bit_of_the_signature_tells_two_passes_apart() {
    let states = vec![SupportStateRecord::new("g+", A), SupportStateRecord::new("g-", I), SupportStateRecord::new("f", Sl)];
    let groups = vec![shared_dof::Group { dof: UY, members: vec![0, 1, 2], piece: shared_dof::Piece::Held(0.001), start: shared_dof::Piece::Held(0.001), entry: None }];
    let slide = |force: f64| vec![AppliedSlidingFrictionForce { support_id: "f".into(), global_dof: UY, force }];
    let none = HashMap::new();
    let base = full_state(&states, &groups, &slide(-30.0), None, &none, false);
    let variants = [
        ("the strict-gap path", full_state(&states, &groups, &slide(-30.0), None, &none, true)),
        ("the clause has acted", FullState { clause_acted: true, ..base.clone() }),
        ("a sliding sign", full_state(&states, &groups, &slide(30.0), None, &none, false)),
        ("a derived normal's branch", FullState { senses: SensePart { branches: vec![("f".into(), -1)], ..base.senses.clone() }, ..base.clone() }),
    ];
    assert_eq!(base, full_state(&states, &groups, &slide(-12.5), None, &none, false), "a sign, not a magnitude, is in the signature");
    for (what, other) in variants {
        assert_ne!(other, base, "two passes differing only in {what} are not a repeat");
        assert_eq!(other.state, base.state, "{what}: the state part repeats, where the fourth clause acts");
    }
}

/// The coupled lift-off case under 100 N from the two starts at which the fourth clause
/// acts at the first whole repeat, pass 4 (the only starts in every measured corpus where
/// it does): the iteration goes on as at the head and reaches the reference with no walk
/// (the same solve with the walk switched off). Without the clause the walk begins at
/// that repeat and proves a cycle, which is the exception's reason; removing the exception
/// turns these pins into that refusal.
#[test]
fn where_the_clause_acts_at_the_first_whole_repeat_the_iteration_settles_without_the_walk() {
    for start in [[("lo", A), ("f", Sl), ("g+", I), ("g-", I)], [("lo", A), ("f", I), ("g+", I), ("g-", I)]] {
        for mode in MODES {
            hooks::set_off(&[]);
            let with = solve(&liftoff_repeat_input(&start), mode);
            assert!(with.converged, "{start:?} {mode:?}: {:?}", with.diagnostics);
            is_reference(&LIFTOFF_REPEAT, &with).unwrap_or_else(|why| panic!("{start:?} {mode:?}: {why}"));
            hooks::set_fallback_off(true);
            let no_walk = solve(&liftoff_repeat_input(&start), mode);
            hooks::set_fallback_off(false);
            assert!(no_walk.converged && no_walk.final_states == with.final_states && no_walk.iterations.len() == with.iterations.len(), "{start:?} {mode:?}: the walk took part");
            hooks::set_off(&[Clause::RepeatGroupFirst]);
            let without = solve(&liftoff_repeat_input(&start), mode);
            hooks::set_off(&[]);
            assert!(!without.converged, "{start:?} {mode:?}: converged without the clause");
            let message = &without.diagnostics.iter().find(|d| d.code == SolverDiagnosticCode::NonConvergence).expect("the walk's refusal").message;
            assert_eq!(
                message,
                concat!(
                    "solver did not converge: after a repeated support state at iteration 4 it changed one support at a time, and at iteration 7 a state ",
                    "repeated again, a cycle; from this starting state the iteration cannot end; active-set changed supports: lo; ",
                    "active-set states: f=sliding,g+=inactive,g-=inactive,lo=active",
                ),
                "{start:?} {mode:?}: the cycle's message names the walk's second whole repeat"
            );
        }
    }
}

/// DEL-04-04: the supports that share a DOF are checked against their group's law once
/// more before anything is published (`recheck_groups`, inside both the qualification of a
/// converged state and the inspection of an unqualified gap state, the two ways a converged
/// nonlinear case is published). A converged group passes; the same result with one
/// member's published force moved, with one member's final state changed, or with the total
/// at the DOF moved off what the group carries, passes neither, so the product refuses it.
#[test]
fn a_group_its_law_does_not_accept_at_publication_is_not_published() {
    let cases = [
        ("guide", guide_input(&[("g+", I), ("g-", I), ("f", St)])),
        ("coupled lift-off", liftoff_repeat_input(&[("lo", A), ("f", St), ("g+", I), ("g-", I)])),
    ];
    for mode in MODES {
        for (name, input) in &cases {
            let at = format!("{name} {mode:?}");
            let solved = solve(input, mode);
            assert!(solved.converged, "{at}");
            assert_eq!(solved.shared_dof.len(), 1, "{at}");
            let published = |s: &NonlinearFrameSolveResult| {
                product_selected_state_is_qualified(input, &[], s).unwrap() || product_unsupported_gap_state_is_inspectable(input, &[], s).unwrap()
            };
            assert!(published(&solved), "{at}: the converged group is published");
            let mut force = solved.clone();
            force.shared_dof[0].shares[0].own_force += 1.0;
            assert!(!published(&force), "{at}: a member's published force moved");
            let mut state = solved.clone();
            let id = state.shared_dof[0].shares[0].support_id.clone();
            let record = state.final_states.iter_mut().find(|r| r.support_id == id).unwrap();
            record.state = if record.state == ActiveSetState::Inactive { ActiveSetState::Active } else { ActiveSetState::Inactive };
            assert!(!published(&state), "{at}: a member's final state changed");
            let mut total = solved.clone();
            let dof = total.shared_dof[0].global_dof;
            total.reactions[dof] += 1.0e6;
            assert!(!published(&total), "{at}: the total at the DOF moved");
        }
    }
}

/// The sliding-force check's two amounts at their edges (DEL-04-04, Convergence). The
/// group is a 1 mm gap and a friction support on one DOF, on the free piece beyond the
/// seat, where the friction slides against +UY and the law's force is -cap. Each part is
/// shown alone: where the hundredth of the capacity is the larger amount it alone
/// admits a difference just inside it and refuses one just outside; where the case
/// tolerance is the larger amount (a capacity so small its hundredth is below it), the
/// same on the case tolerance. A member that does not slide carries no applied force,
/// within the case tolerance only.
#[test]
fn a_sliding_force_is_the_laws_within_the_larger_of_the_case_tolerance_and_the_hundredth() {
    use crate::shared_dof::{case_force_scale, sliding_forces_applied, Law, Piece, CASE_TOLERANCE_PART, SLIDING_FORCE_CAPACITY_FRACTION};
    use std::collections::BTreeMap;
    let supports = vec![
        NonlinearSupport::gap("g+", 1, FrameDof::Uy, 0.001, GapDirection::PositiveDisplacement).unwrap(),
        NonlinearSupport::friction("f", 1, FrameDof::Uy, 0.3).unwrap(),
    ];
    let members = [0, 1];
    let sliding = Piece::Free(0.0, f64::INFINITY);
    let applied = |id: &str, force: f64| vec![AppliedSlidingFrictionForce { support_id: id.to_string(), global_dof: UY, force }];
    let judged = |cap: f64, case_tolerance: f64, forces: &[AppliedSlidingFrictionForce]| {
        let capacity = BTreeMap::from([(1, (cap, true))]);
        let law = Law { supports: &supports, ground_motion: &[], members: &members, capacity: &capacity };
        sliding_forces_applied(&law, sliding, UY, forces, case_tolerance)
    };
    let (inside, outside) = (1.0 - 1.0e-9, 1.0 + 1.0e-9);

    // The hundredth governs: the case's scale is the capacity itself, the smallest it can be.
    let cap = 1024.0;
    let case_tolerance = CASE_TOLERANCE_PART * case_force_scale(&[0.0; 12], &[0.0; 12], &[], [(UY, cap)]);
    assert_eq!(case_tolerance, CASE_TOLERANCE_PART * cap);
    let hundredth = SLIDING_FORCE_CAPACITY_FRACTION * cap;
    assert!(judged(cap, case_tolerance, &applied("f", -cap)), "the law's own force");
    for sign in [1.0, -1.0] {
        assert!(judged(cap, case_tolerance, &applied("f", -cap + sign * inside * hundredth)), "just inside the hundredth ({sign})");
        assert!(!judged(cap, case_tolerance, &applied("f", -cap + sign * outside * hundredth)), "just outside the hundredth ({sign})");
        assert!(!judged(cap, 0.0, &applied("f", -cap + sign * outside * hundredth)), "the hundredth alone ({sign})");
        assert!(!judged(cap, case_tolerance, &applied("f", -cap + sign * outside * case_tolerance.max(hundredth))), "outside both ({sign})");
    }
    // ...and half the hundredth, which it admits, is far beyond the case tolerance alone.
    assert!(judged(cap, case_tolerance, &applied("f", -cap + 0.5 * hundredth)));
    assert!(0.5 * hundredth > 1.0e6 * case_tolerance);

    // The case tolerance governs: a capacity so small that its hundredth is below it.
    let scale = 1000.0;
    let case_tolerance = CASE_TOLERANCE_PART * scale;
    let cap = 1.0e-6;
    assert!(SLIDING_FORCE_CAPACITY_FRACTION * cap < case_tolerance);
    for sign in [1.0, -1.0] {
        assert!(judged(cap, case_tolerance, &applied("f", -cap + sign * inside * case_tolerance)), "just inside the case tolerance ({sign})");
        assert!(!judged(cap, case_tolerance, &applied("f", -cap + sign * outside * case_tolerance)), "just outside the case tolerance ({sign})");
        assert!(!judged(cap, 0.0, &applied("f", -cap + sign * inside * case_tolerance)), "the hundredth alone refuses it ({sign})");
    }

    // A member that does not slide: within the case tolerance, never the friction's hundredth.
    let cap = 1024.0;
    let case_tolerance = CASE_TOLERANCE_PART * cap;
    let both = |gap_force: f64| {
        let mut forces = applied("f", -cap);
        forces.extend(applied("g+", gap_force));
        forces
    };
    assert!(judged(cap, case_tolerance, &both(inside * case_tolerance)));
    assert!(!judged(cap, case_tolerance, &both(outside * case_tolerance)));
    assert!(!judged(cap, case_tolerance, &both(0.5 * SLIDING_FORCE_CAPACITY_FRACTION * cap)));
}

/// The case's force scale (DEL-04-04, Convergence) is the largest magnitude among the
/// translational nodal loads, the reactions on restrained rows and the groups'
/// capacities: a moment, a reaction on a free row and a capacity on a rotational DOF are
/// not read, whatever their size.
#[test]
fn the_case_force_scale_reads_translational_loads_restrained_reactions_and_capacities() {
    use crate::shared_dof::case_force_scale;
    let mut force = vec![0.0; 12];
    force[UY] = -40.0;
    force[9] = 1.0e9; // RX at the tip, a moment
    let mut reactions = vec![0.0; 12];
    reactions[0] = 70.0; // UX at the base, restrained
    reactions[4] = 1.0e9; // RY at the base, restrained but rotational
    reactions[UZ] = 1.0e9; // UZ at the tip, not restrained
    let restrained = [0, 1, 2, 3, 4, 5];
    assert_eq!(case_force_scale(&force, &reactions, &restrained, [(UY, 55.0), (10, 1.0e9)]), 70.0);
    assert_eq!(case_force_scale(&force, &reactions, &restrained, [(UY, 90.0)]), 90.0);
    assert_eq!(case_force_scale(&force, &[0.0; 12], &[], []), 40.0);
    assert_eq!(case_force_scale(&[0.0; 12], &[0.0; 12], &[], []), 0.0);
}

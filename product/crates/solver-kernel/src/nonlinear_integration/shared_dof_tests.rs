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

use crate::open_pipe_stress_nonlinear_integration::shared_dof::hooks::{self, Wrong};
use crate::open_pipe_stress_nonlinear_integration::shared_dof::Clause;
use crate::open_pipe_stress_nonlinear_integration::*;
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
const TWO_GROUP_ADMITTED: &[(&str, &[ActiveSetState])] = &[("lo", &[A, I]), ("gz+", &[A, I]), ("f", &[St, Sl, I]), ("g+", &[A, I]), ("g-", &[A, I])];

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

fn riser_lifts_input(starts: &[(&str, ActiveSetState)]) -> NonlinearFrameSolveInput {
    input(riser(0.05), &[(UY, -500.0), (UZ, -500.0)], coupled_supports(0.3), starts, &[], &[("f", "lo")])
}

fn riser_repeat_input(starts: &[(&str, ActiveSetState)]) -> NonlinearFrameSolveInput {
    input(riser(0.005), &[(UY, 100.0), (UZ, -1000.0)], coupled_supports(0.3), starts, &[], &[("f", "lo")])
}

/// The riser with a second group: a 2 mm gap on UZ beside the lift-off, so the
/// friction's normal source is itself a member of a group.
fn riser_two_groups_input(starts: &[(&str, ActiveSetState)]) -> NonlinearFrameSolveInput {
    let mut supports = coupled_supports(0.3);
    supports.insert(1, NonlinearSupport::gap("gz+", 1, FrameDof::Uz, 0.002, GapDirection::PositiveDisplacement).unwrap());
    input(riser(0.05), &[(UY, 300.0), (UZ, -500.0)], supports, starts, &[], &[("f", "lo")])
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
const RISER_LIFTS: Case = Case {
    name: "riser 0.05 rad",
    build: riser_lifts_input,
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
/// The two-group riser, theta 0.05 rad, mu 0.3, W 500 N, 300 N across: the
/// lift-off bears, the friction slides at its capacity, every gap is open. Of the
/// 48 combinations of per-support states this is the only one that every
/// support's own law accepts (scratch `shared-dof-repair/r3/pin/enum_two_group_riser.py`,
/// on the tip's 2x2 translational stiffness): u_y = (300 - 0.3 * 500) / (k_yy + 0.3 * k_zy),
/// the lift-off's reaction 500 + k_zy * u_y.
const RISER_TWO_GROUPS: Case = Case {
    name: "riser with two groups, 0.05 rad",
    build: riser_two_groups_input,
    admitted: TWO_GROUP_ADMITTED,
    states: &[("lo", A), ("gz+", I), ("f", Sl), ("g+", I), ("g-", I)],
    displacement: [4.441203938060546e-5, 0.0],
    forces: &[("lo", 925.0247117352599), ("gz+", 0.0), ("f", -277.5074135205779), ("g+", 0.0), ("g-", 0.0)],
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

const CASES: [&Case; 6] = [&GUIDE, &LIFTOFF_NORETURN, &LIFTOFF_REPEAT, &RISER_LIFTS, &RISER_REPEAT, &RISER_TWO_GROUPS];

/// The first statement a reviewer should attack: acceptance is the group law's own
/// test of the solved state, separate from the transition. With a wrong
/// transition in place (it never moves; it moves against the law's drive; it
/// returns to the start every pass), every converged result is still the
/// reference state, and a start the wrong transition cannot bring there is refused (with the
/// walk on, as the product runs it, each such start of these cases is refused as a cycle of a
/// walk begun at a repeat): a wrong path costs a refusal, never a published wrong state.
///
/// The first transcription of the joint law did not keep the two apart: it
/// counted a pass as converged when the transition proposed no new state, so a
/// "never move" transition would have accepted the start's own state, wherever it
/// was (for the guide case from gap+ entered active, the pipe held at +1 mm with
/// gap+ pulling 2532.5 N).
///
/// Each refusal is a non-convergence that ends as a cycle or at the walk's bound (DEL-04-04
/// AC-011), never at the cap: with the walk on, as the product runs it, every refused start of
/// these cases ends as a cycle.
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
                        let ends: Vec<&str> = result.diagnostics.iter().filter(|d| d.code == SolverDiagnosticCode::NonConvergence).map(|d| d.message.as_str()).collect();
                        assert!(
                            result.is_blocked() && ends.len() == 1 && (ends[0].contains("a cycle; the iteration does not settle") || ends[0].contains("reached its bound")),
                            "{wrong:?} {} {start:?} {mode:?}: refused otherwise than as a cycle or at the walk's bound: {ends:?}",
                            case.name
                        );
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
    assert!(!result.converged && result.is_blocked(), "never-move must be refused");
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
/// at the cap with `clause` switched off. The walk is off for both solves
/// (`hooks::set_fallback_off`): this pins what the clause does in the simultaneous phase.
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

/// Clause 2's narrowing: on the two-group riser from gap- holding with the lift-off
/// and its gap open, a pass moves the UY group off gap- while the UZ group changes
/// too. Read as evidence about the free piece, the no-return entry sends the UY
/// group on although the normal it slid against has changed; the iteration cycles
/// and is refused. With the narrowing the case settles in 4 passes, in both modes,
/// with the walk in place as the product runs it. The two starts
/// shown are the only two of the 48 that need it.
#[test]
fn the_no_return_entry_is_narrowed_to_passes_that_changed_nothing_else() {
    for start in [
        [("lo", I), ("gz+", I), ("f", Sl), ("g+", I), ("g-", A)],
        [("lo", I), ("gz+", I), ("f", I), ("g+", I), ("g-", A)],
    ] {
        for mode in MODES {
            hooks::set_off(&[]);
            let with = solve(&riser_two_groups_input(&start), mode);
            assert!(with.converged, "{start:?} {mode:?}: not converged with the narrowing");
            is_reference(&RISER_TWO_GROUPS, &with).unwrap();
            assert_eq!(with.iterations.len(), 4, "{start:?} {mode:?}");
            hooks::set_off(&[Clause::NarrowedEntry]);
            let without = solve(&riser_two_groups_input(&start), mode);
            hooks::set_off(&[]);
            assert!(!without.converged && without.is_blocked(), "{start:?} {mode:?}: converged without the narrowing");
        }
    }
}

/// The one-group riser no longer needs the narrowing: from every one of its 48
/// starts, in both modes, both riser cases reach their reference with the
/// narrowing switched off. (On the first transcription 530 of the riser family's
/// starts stopped at the cap without it; the case that needs it now is the
/// two-group riser above.)
#[test]
fn the_one_group_riser_settles_from_every_start_without_the_narrowing() {
    hooks::set_off(&[Clause::NarrowedEntry]);
    for case in [&RISER_LIFTS, &RISER_REPEAT] {
        for start in starts(case) {
            for mode in MODES {
                let result = solve(&(case.build)(&start), mode);
                assert!(result.converged, "{} {start:?} {mode:?}: not converged without the narrowing", case.name);
                is_reference(case, &result).unwrap_or_else(|why| panic!("{} {start:?} {mode:?}: {why}", case.name));
            }
        }
    }
    hooks::set_off(&[]);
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

/// The walk's bound counts the walk's passes only, from the pass at which the walk began (a
/// whole repeat, or the twelfth pass):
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

/// The cycle's message names what began the walk (DEL-04-04 REQ-015): a walk begun at the
/// twelfth pass opens on that pass and says "a state repeated"; a walk begun at a repeat opens
/// on the repeat and says "a state repeated again". The two are read whole here side by side; a
/// solve that ends in a cycle of a walk begun at the twelfth pass is read whole in the product test
/// `shared_dof_walk::a_cycle_of_a_walk_begun_at_the_twelfth_pass_is_refused_with_its_message`.
#[test]
fn the_cycle_message_names_what_began_the_walk() {
    let active_set = ActiveSetIteration {
        iteration: 15,
        states: vec![SupportStateRecord::new("g", I), SupportStateRecord::new("f", Sl)],
        changed_supports: vec!["f".to_string()],
        residual_norm: 1.0,
        converged: false,
        diagnostics: Vec::new(),
    };
    let cap = fallback_end_message(FallbackEnd::Cycle, FallbackBegan::Cap, 12, 15, 2, &active_set);
    assert_eq!(cap, concat!(
        "solver did not converge: after 12 iterations without settling it changed one support, or one group of supports that share a degree of freedom, ",
        "per pass, and at iteration 15 a state repeated, a cycle; the iteration does not settle from this starting state; ",
        "active-set changed supports: f; active-set states: g=inactive,f=sliding",
    ));
    let repeat = fallback_end_message(FallbackEnd::Cycle, FallbackBegan::Repeat, 9, 15, 2, &active_set);
    assert_eq!(repeat, concat!(
        "solver did not converge: after a repeated support state at iteration 9 it changed one support, or one group of supports that share a degree of freedom, ",
        "per pass, and at iteration 15 a state repeated again, a cycle; the iteration does not settle from this starting state; ",
        "active-set changed supports: f; active-set states: g=inactive,f=sliding",
    ));
    // The two differ only in the opening and in "again".
    assert_eq!(
        cap.replacen("after 12 iterations without settling", "OPENING", 1),
        repeat.replacen("after a repeated support state at iteration 9", "OPENING", 1).replacen("repeated again,", "repeated,", 1),
    );
}

/// The applied sliding force's sign is in the full state for a friction support alone on its
/// degree of freedom as for one in a group: two passes alike in every record, piece, branch and
/// flag, and differing only in one such sign, are not a repeat (DEL-04-04 REQ-015). The sign is
/// what the pass applied, not the slip direction a lone shoe's pass used: with a derived normal
/// both directions can give one sign, so the direction is carried apart
/// (`a_lone_shoes_direction_tells_two_passes_apart`).
#[test]
fn a_sliding_sign_alone_on_its_dof_or_in_a_group_tells_two_passes_apart() {
    let states = vec![SupportStateRecord::new("g+", A), SupportStateRecord::new("g-", I), SupportStateRecord::new("f", Sl), SupportStateRecord::new("z", Sl)];
    let groups = vec![shared_dof::Group { dof: UY, members: vec![0, 1, 2], piece: shared_dof::Piece::Held(0.001), start: shared_dof::Piece::Held(0.001), entry: None }];
    let applied = |grouped: f64, lone: f64| vec![AppliedSlidingFrictionForce { support_id: "f".into(), global_dof: UY, force: grouped }, AppliedSlidingFrictionForce { support_id: "z".into(), global_dof: UZ, force: lone }];
    let none = HashMap::new();
    let base = full_state(&states, &groups, &applied(-30.0, -20.0), &[], None, &none, false);
    let lone = full_state(&states, &groups, &applied(-30.0, 20.0), &[], None, &none, false);
    let grouped = full_state(&states, &groups, &applied(30.0, -20.0), &[], None, &none, false);
    assert_eq!(lone.state, base.state, "the records and pieces are alike");
    assert_eq!(grouped.state, base.state, "the records and pieces are alike");
    assert_ne!(lone, base, "a lone shoe's sliding sign alone tells two passes apart");
    assert_ne!(grouped, base, "a grouped shoe's sliding sign alone tells two passes apart");
}

/// The slip direction a lone sliding shoe's pass used is in the full state (DEL-04-04 REQ-015):
/// two passes alike in everything else the full state carries, the applied force's sign included,
/// and differing only in that direction, are not a repeat; nor are two that apply no force (a
/// force of zero carries no sign). With a normal derived from another support, a pass sliding one
/// way and a pass sliding the other can apply forces of one sign
/// (`shared_dof_walk::two_passes_alike_but_for_a_lone_shoes_direction_are_not_a_cycle`).
#[test]
fn a_lone_shoes_direction_tells_two_passes_apart() {
    let states = vec![SupportStateRecord::new("g+", A), SupportStateRecord::new("g-", I), SupportStateRecord::new("z", Sl)];
    let groups = vec![shared_dof::Group { dof: UY, members: vec![0, 1], piece: shared_dof::Piece::Held(0.001), start: shared_dof::Piece::Held(0.001), entry: None }];
    let applied = vec![AppliedSlidingFrictionForce { support_id: "z".into(), global_dof: UZ, force: -20.0 }];
    let none = HashMap::new();
    for force in [applied.as_slice(), &[]] {
        let up = full_state(&states, &groups, force, &[("z".into(), 1)], None, &none, false);
        let down = full_state(&states, &groups, force, &[("z".into(), -1)], None, &none, false);
        assert_eq!(up.state, down.state, "the records and pieces are alike");
        assert_eq!((&up.senses.sliding, &up.senses.branches, up.senses.strict_gap, up.clause_acted), (&down.senses.sliding, &down.senses.branches, down.senses.strict_gap, down.clause_acted), "the sliding signs, branches, strict-gap path and clause flag are alike");
        assert_ne!(up, down, "a lone shoe's direction alone tells two passes apart (applied forces {force:?})");
    }
}

/// Each bit of the signature is its own: two passes differing only in the strict-gap
/// path, only in whether the clause has acted, only in a sliding force's sign, only in a
/// lone shoe's direction, or only in a derived normal's branch, are not a repeat. Their state
/// parts are equal, which is where the fourth clause acts.
#[test]
fn every_bit_of_the_signature_tells_two_passes_apart() {
    let states = vec![SupportStateRecord::new("g+", A), SupportStateRecord::new("g-", I), SupportStateRecord::new("f", Sl)];
    let groups = vec![shared_dof::Group { dof: UY, members: vec![0, 1, 2], piece: shared_dof::Piece::Held(0.001), start: shared_dof::Piece::Held(0.001), entry: None }];
    let slide = |force: f64| vec![AppliedSlidingFrictionForce { support_id: "f".into(), global_dof: UY, force }];
    let none = HashMap::new();
    let base = full_state(&states, &groups, &slide(-30.0), &[], None, &none, false);
    let variants = [
        ("the strict-gap path", full_state(&states, &groups, &slide(-30.0), &[], None, &none, true)),
        ("the clause has acted", FullState { clause_acted: true, ..base.clone() }),
        ("a sliding sign", full_state(&states, &groups, &slide(30.0), &[], None, &none, false)),
        ("a lone shoe's direction", full_state(&states, &groups, &slide(-30.0), &[("z".into(), 1)], None, &none, false)),
        ("a derived normal's branch", FullState { senses: SensePart { branches: vec![("f".into(), -1)], ..base.senses.clone() }, ..base.clone() }),
    ];
    assert_eq!(base, full_state(&states, &groups, &slide(-12.5), &[], None, &none, false), "a sign, not a magnitude, is in the signature");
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
                    "solver did not converge: after a repeated support state at iteration 4 it changed one support, or one group of supports that share a degree of freedom, per pass, and at iteration 7 a state ",
                    "repeated again, a cycle; the iteration does not settle from this starting state; active-set changed supports: lo; ",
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

/// The recheck asks the law itself, not only for the publication again (DEL-04-04):
/// a published group whose shares the recheck rebuilds equal, field by field, but
/// which its law does not accept on its piece, is not published. The guide's
/// friction support sticks at its seat carrying the 500 N load within its capacity of
/// 0.3 x 10 000 N; read with a normal of 1000 N, its capacity is 300 N. A single seated
/// holder's share is the whole remainder at either capacity, so the rebuilt
/// publication is unchanged, and only the law's judgment refuses it.
#[test]
fn a_rebuilt_publication_its_law_does_not_accept_is_not_published() {
    for mode in MODES {
        let input = guide_input(&[("g+", I), ("g-", I), ("f", St)]);
        let solved = solve(&input, mode);
        assert!(solved.converged, "{mode:?}");
        let published = |input: &NonlinearFrameSolveInput| {
            product_selected_state_is_qualified(input, &[], &solved).unwrap() || product_unsupported_gap_state_is_inspectable(input, &[], &solved).unwrap()
        };
        assert!(published(&input), "{mode:?}: the converged group is published");
        let mut weaker = input.clone();
        weaker.friction_normal_reactions = vec![FrictionNormalReaction::new("f", 1000.0).unwrap()];
        let (normals, derived) = (friction_normal_map(&weaker).unwrap(), derived_friction_normal_map(&weaker).unwrap());
        let last = solved.iterations.last().unwrap();
        let (groups, holds, _) = recheck_groups(&weaker, &solved, last, &normals, &derived);
        let (evaluations, _) = evaluate_groups(&weaker, &solved.final_states, &groups, &solved.reactions, &last.applied_sliding_friction_forces, &normals, &derived);
        assert_eq!(evaluations[0].publication, solved.shared_dof[0], "{mode:?}: the recheck rebuilds the publication equal");
        assert!(!holds, "{mode:?}: the law does not accept 500 N on a seat of 300 N capacity");
        assert!(!published(&weaker), "{mode:?}: so it is not published");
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
    use crate::open_pipe_stress_nonlinear_integration::shared_dof::{case_force_scale, sliding_forces_applied, Law, Piece, CASE_TOLERANCE_PART, SLIDING_FORCE_CAPACITY_FRACTION};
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
    use crate::open_pipe_stress_nonlinear_integration::shared_dof::case_force_scale;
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

/// The guide at 5000 N across (the package's D-LIM-T-III-POS arrangement): the friction
/// (mu 0.3 on an entered 10 000 N) slides at -3000 N and gap+ holds at 1 mm, carrying
/// 2000 N less the tip stiffness times 1 mm; gap- is open with zero.
fn guide_sliding_input(starts: &[(&str, ActiveSetState)]) -> NonlinearFrameSolveInput {
    let mut supports = guide(FrameDof::Uy);
    supports.push(NonlinearSupport::friction("f", 1, FrameDof::Uy, 0.3).unwrap());
    input(guide_member(), &[(UY, 5000.0)], supports, starts, &[("f", 10000.0)], &[])
}

/// The construction check's rounding rule (DEL-04-04, own force), on each side of it:
/// |sum of own forces - total| <= 4 n eps (|total| + sum |own|). On a held piece a
/// write-back within the bound passes and one beyond it fails; on a free piece there is
/// no remainder and nothing is checked.
#[test]
fn the_shares_must_sum_to_the_total_within_the_stated_rounding() {
    use crate::open_pipe_stress_nonlinear_integration::shared_dof::{shares_balance, Piece};
    let share = |id: &str, own_force: f64| SharedDofShare { support_id: id.to_string(), own_force, share_range: None, state: ActiveSetState::Inactive };
    let publication = |total: f64| SharedDofPublication {
        global_dof: UY,
        total_reaction: total,
        shares: vec![share("f", -3000.0), share("g+", 500.0), share("g-", 2000.0)],
        shares_not_determined: false,
    };
    let held = Piece::Held(0.001);
    let size = 500.0 + 5500.0;
    let bound = 4.0 * 3.0 * f64::EPSILON * size;
    assert!(shares_balance(held, &publication(-500.0)), "exact");
    assert!(shares_balance(held, &publication(-500.0 + 0.5 * bound)), "just inside the bound");
    assert!(!shares_balance(held, &publication(-500.0 + 2.0 * bound)), "just outside it");
    assert!(!shares_balance(held, &publication(-500.0 + 2000.0)), "a dropped share");
    assert!(shares_balance(Piece::Free(-0.001, 0.001), &publication(-500.0 + 2000.0)), "a free piece has no remainder to drop");
}

/// The law's judgment of a held piece, on its publication's fields alone (DEL-04-04,
/// own force), and the transition on the same remainder. Two gaps of 1 mm at the tip's
/// UY: held at the lower stop, a remainder in its bearing sense (r >= 0) that the stop
/// carries is accepted; a remainder the stop would have to pull (r < 0) is not the law's,
/// and the transition, reading that same r, releases the stop upwards onto the free
/// piece; a stop asked to bear that the write left at zero is a broken construction.
#[test]
fn a_held_piece_is_judged_and_moved_on_the_remainder_its_publication_carries() {
    use crate::open_pipe_stress_nonlinear_integration::shared_dof::{judge, next_piece, Judgment, Law, Piece};
    use std::collections::BTreeMap;
    let supports = guide(FrameDof::Uy);
    let members = [0, 1];
    let capacity = BTreeMap::new();
    let law = Law { supports: &supports, ground_motion: &[], members: &members, capacity: &capacity };
    let lower = Piece::Held(-0.001);
    let share = |id: &str, own_force: f64, state: ActiveSetState| SharedDofShare { support_id: id.to_string(), own_force, share_range: None, state };
    let publication = |total: f64, lower_force: f64, lower_state: ActiveSetState| SharedDofPublication {
        global_dof: UY,
        total_reaction: total,
        shares: vec![share("g+", 0.0, I), share("g-", lower_force, lower_state)],
        shares_not_determined: false,
    };
    assert_eq!(judge(&law, lower, -0.001, &publication(250.0, 250.0, A)), Judgment::Accepted);
    assert_eq!(judge(&law, lower, -0.001, &publication(-250.0, 0.0, I)), Judgment::NotAccepted, "the lower stop cannot pull");
    assert_eq!(next_piece(&law, lower, None, -0.001, -250.0, true).0, Piece::Free(-0.001, 0.001), "released upwards on the same remainder");
    assert_eq!(judge(&law, lower, -0.001, &publication(250.0, 0.0, I)), Judgment::Broken, "a bearing remainder the write left at zero");
    assert_eq!(judge(&law, lower, -0.001, &publication(250.0, -250.0, A)), Judgment::Broken, "a share against the stop's bearing sense");
}

/// Shares that sum to the total are not enough (DEL-04-04, own force): each holder's
/// share must be one it can carry, and a member that does not hold carries nothing.
/// Two friction supports of 3000 N capacity each, seated at the tip's UY between two
/// 1 mm gaps, held at the seat with a remainder of -4000 N that the two can carry
/// together: split evenly it is accepted; split -3500 N and -500 N, the first share is
/// above its own capacity; with 100 N on a gap that does not hold there, the shares
/// still sum to the total. Both are broken constructions, though `shares_balance` passes.
#[test]
fn a_balanced_split_that_a_holder_cannot_carry_is_a_broken_construction() {
    use crate::open_pipe_stress_nonlinear_integration::shared_dof::{judge, shares_balance, Judgment, Law, Piece};
    use std::collections::BTreeMap;
    let mut supports = guide(FrameDof::Uy);
    supports.push(NonlinearSupport::friction("f1", 1, FrameDof::Uy, 0.3).unwrap());
    supports.push(NonlinearSupport::friction("f2", 1, FrameDof::Uy, 0.3).unwrap());
    let members = [0, 1, 2, 3];
    let capacity = BTreeMap::from([(2, (3000.0, true)), (3, (3000.0, true))]);
    let law = Law { supports: &supports, ground_motion: &[], members: &members, capacity: &capacity };
    let seat = Piece::Held(0.0);
    let share = |id: &str, own_force: f64, state: ActiveSetState| SharedDofShare { support_id: id.to_string(), own_force, share_range: None, state };
    let publication = |gap: f64, f1: f64, f2: f64| SharedDofPublication {
        global_dof: UY,
        total_reaction: -4000.0,
        shares: vec![share("g+", gap, I), share("g-", 0.0, I), share("f1", f1, St), share("f2", f2, St)],
        shares_not_determined: true,
    };
    assert_eq!(judge(&law, seat, 0.0, &publication(0.0, -2000.0, -2000.0)), Judgment::Accepted, "an even split within each capacity");
    let above = publication(0.0, -3500.0, -500.0);
    assert!(shares_balance(seat, &above), "the split sums to the total");
    assert_eq!(judge(&law, seat, 0.0, &above), Judgment::Broken, "a share above its holder's own capacity");
    let stray = publication(100.0, -2050.0, -2050.0);
    assert!(shares_balance(seat, &stray), "the shares sum to the total");
    assert_eq!(judge(&law, seat, 0.0, &stray), Judgment::Broken, "a share on a gap that does not hold");
}

/// A deliberately broken write-back (the remainder assigned to no holder) is refused by
/// name by the loop, never published: the guide's sticking friction holds the remainder
/// at its seat, the hook drops it, and the construction check stops the loop.
#[test]
fn a_write_back_that_drops_the_remainder_is_refused_by_name() {
    for mode in MODES {
        crate::open_pipe_stress_nonlinear_integration::shared_dof::hooks::set_drop_remainder(true);
        let result = solve_active_set_frame_with_mode(&guide_input(&[("g+", I), ("g-", I), ("f", St)]), mode);
        crate::open_pipe_stress_nonlinear_integration::shared_dof::hooks::set_drop_remainder(false);
        match result {
            Err(error @ NonlinearIntegrationError::SharedDofConstruction { .. }) => {
                let NonlinearIntegrationError::SharedDofConstruction { global_dof, ref support_ids, sum, total } = error else { unreachable!() };
                assert_eq!((global_dof, support_ids.as_slice(), sum, total), (UY, ["g+", "g-", "f"].map(String::from).as_slice(), 0.0, -500.0), "{mode:?}");
                assert_eq!(
                    error.to_string(),
                    "DEL-04-04 construction check: the shares written for the supports g+, g-, f at node index 1 UY sum to 0, not their total reaction -500; nothing is published",
                    "{mode:?}"
                );
            }
            other => panic!("{mode:?}: the broken write-back was not refused by name: {:?}", other.map(|r| r.converged)),
        }
        assert!(solve(&guide_input(&[("g+", I), ("g-", I), ("f", St)]), mode).converged, "{mode:?}: the unbroken write-back settles");
    }
}

/// The construction error's own text lists at most three supports and says how many more.
#[test]
fn the_construction_error_lists_three_supports_and_how_many_more() {
    let error = NonlinearIntegrationError::SharedDofConstruction { global_dof: 6 * 2 + 5, support_ids: (0..5).map(|i| format!("s{i}")).collect(), sum: 1.0, total: 2.0 };
    assert_eq!(error.to_string(), "DEL-04-04 construction check: the shares written for the supports s0, s1, s2 and 2 more at node index 2 RZ sum to 1, not their total reaction 2; nothing is published");
}

/// The publication-time check of the sliding forces (Finding 2 of the second review): the
/// converged result of the guide at 5000 N across (the friction sliding at -3000 N on an
/// entered 10 000 N) is published; the same result read against a normal of 11 000 N,
/// whose law gives -3300 N, is refused, because the applied -3000 N is no longer the law's
/// (300 N apart, outside the check's tolerance), while the solve's equilibrium, the
/// states, the publication and the total are unchanged. Deleting the sliding-force check
/// from the recheck publishes it.
#[test]
fn a_published_sliding_force_that_is_not_the_laws_is_refused_at_publication() {
    let start = [("g+", I), ("g-", I), ("f", Sl)];
    let input = guide_sliding_input(&start);
    let mut stiffer = guide_sliding_input(&start);
    for normal in stiffer.friction_normal_reactions.iter_mut().filter(|n| n.support_id == "f") {
        normal.normal_reaction = 11000.0;
    }
    for mode in MODES {
        let solved = solve(&input, mode);
        assert!(solved.converged, "{mode:?}");
        let published = |input: &NonlinearFrameSolveInput| {
            product_selected_state_is_qualified(input, &[], &solved).unwrap() || product_unsupported_gap_state_is_inspectable(input, &[], &solved).unwrap()
        };
        let f = solved.shared_dof[0].shares.iter().position(|share| share.support_id == "f").unwrap();
        assert_eq!(solved.shared_dof[0].shares[f].state, ActiveSetState::Sliding, "{mode:?}");
        assert_eq!(solved.shared_dof[0].shares[f].own_force, -3000.0, "{mode:?}: an entered normal applies mu N exactly");
        assert!(published(&input), "{mode:?}: the converged group is published");
        assert!(!published(&stiffer), "{mode:?}: the same force read against a law of -3300 N is refused at publication");
        // The group's own recheck says so itself, by the sliding-force check alone: the
        // publication, the states and the holder's share are those the law writes.
        let last = solved.iterations.last().unwrap();
        let holds = |input: &NonlinearFrameSolveInput| {
            let (normals, derived) = (friction_normal_map(input).unwrap(), derived_friction_normal_map(input).unwrap());
            recheck_groups(input, &solved, last, &normals, &derived).1
        };
        assert!(holds(&input), "{mode:?}: the group holds at publication");
        assert!(!holds(&stiffer), "{mode:?}: the group's recheck refuses a sliding force that is not the law's");
    }
}

/// The reader that names a rejected recheck's reason (DEL-04-04): a converged held group's
/// published shares sum to its total reaction; the same publication with one share moved
/// by 1 N does not, and the recheck refuses it.
#[test]
fn published_shares_that_do_not_sum_to_the_total_are_named() {
    let start = [("g+", I), ("g-", I), ("f", St)];
    let input = guide_input(&start);
    for mode in MODES {
        let solved = solve(&input, mode);
        assert!(solved.converged, "{mode:?}");
        let last = solved.iterations.last().unwrap();
        assert!(last.active_restrained_dofs.contains(&UY), "{mode:?}: the guide case is held at its seat");
        assert!(published_shares_sum_to_totals(&solved), "{mode:?}");
        let mut skewed = solved.clone();
        skewed.shared_dof[0].shares[2].own_force += 1.0;
        assert!(!published_shares_sum_to_totals(&skewed), "{mode:?}: a share moved by 1 N");
        let (normals, derived) = (friction_normal_map(&input).unwrap(), derived_friction_normal_map(&input).unwrap());
        assert!(!recheck_groups(&input, &skewed, skewed.iterations.last().unwrap(), &normals, &derived).1, "{mode:?}: the recheck refuses it");
    }
}

/// A slip that reverses within one pass cannot converge (DEL-04-04, own force): the force
/// applied on the old sense is -mu N where the law's on the new sense is +mu N, twice the
/// capacity apart, far outside the check's tolerance; so at convergence the applied and
/// the law's forces differ only by the conditioning of that pass's own coupled solve (the
/// survey's largest, beside a 2 mm fitting, 1.26e-3 of the capacity; DEL-04-04).
#[test]
fn a_slip_reversed_within_a_pass_is_not_the_laws_force() {
    use crate::open_pipe_stress_nonlinear_integration::shared_dof::{sliding_forces_applied, Law, Piece};
    use std::collections::BTreeMap;
    let supports = vec![
        NonlinearSupport::gap("g+", 1, FrameDof::Uy, 0.001, GapDirection::PositiveDisplacement).unwrap(),
        NonlinearSupport::friction("f", 1, FrameDof::Uy, 0.3).unwrap(),
    ];
    let members = [0, 1];
    let capacity = BTreeMap::from([(1, (3000.0, true))]);
    let law = Law { supports: &supports, ground_motion: &[], members: &members, capacity: &capacity };
    let applied = |force: f64| vec![AppliedSlidingFrictionForce { support_id: "f".to_string(), global_dof: UY, force }];
    let case_tolerance = 3000.0e-9;
    assert!(sliding_forces_applied(&law, Piece::Free(0.0, 0.001), UY, &applied(-3000.0), case_tolerance), "slipping up, -mu N");
    assert!(!sliding_forces_applied(&law, Piece::Free(-f64::INFINITY, 0.0), UY, &applied(-3000.0), case_tolerance), "the slip reversed: the old force is not the law's");
}

use crate::{open_pipe_stress_frame_kernel, open_pipe_stress_nonlinear_supports};

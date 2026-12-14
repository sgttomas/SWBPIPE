//! Nonlinear supports that share one node DOF (a *group*): judged together on the
//! one scalar law of that DOF and written back per support (DEL-04-04, "Supports
//! that share a degree of freedom"; LIM-048's repair).
//!
//! A support alone on its DOF never enters this module: [`groups`] returns only
//! DOFs with two or more nonlinear supports, and every caller keeps its existing
//! path when the list is empty.
//!
//! The law. Along the DOF's displacement u the group is a monotone law between u
//! and the total support force R on the pipe at the DOF:
//! - a *stop* (gap, one-way, lift-off) holds at its position: a gap closing in
//!   sigma at sigma*(its closing position), a one-way or lift-off support at its
//!   ground. A stop that resists positive motion (a gap closing positive; a one-way
//!   or lift-off support bearing with a negative reaction) is an *upper* stop and
//!   carries R <= 0; one that resists negative motion is a *lower* stop and carries
//!   R >= 0. Only the nearest upper stop (U, the smallest upper position) and the
//!   nearest lower stop (L, the largest lower position) can ever hold;
//! - a friction support with capacity c = mu*N holds at its seat (its ground) with
//!   any force in [-c, c], and elsewhere carries -c*sign(u - seat).
//!
//! The ordered *pieces* are the breakpoints (L, U and the seats in [L, U]) and the
//! open intervals between them. On a held piece the solve prescribes u = b (one
//! value at the DOF, whatever the number of supports holding there); on a free
//! piece each friction support carries its capacity in the sense of its slip.
//!
//! Acceptance is the law's own test of the solved piece ([`accepts`]): held, the
//! total reaction at b lies in what the supports there can carry; free, the solved
//! u lies strictly inside the piece. The transition ([`next_piece`]) is used only
//! when the solved piece is not accepted; it chooses which piece is solved next and
//! never what is accepted. The loop converges only on a pass every group accepts,
//! so a wrong transition can cost a refusal (as a cycle, or at the walk's bound) and cannot publish a state
//! the law does not accept (`shared_dof_tests::acceptance_is_the_laws_own_test`).
//!
//! # The four path clauses
//!
//! Each is one named function. Each changes only which piece is solved next.
//! Counts are starts that stop at the cap (12 passes) on the transcription when
//! the clause alone is removed (scratch `shared-dof-repair/probes/clauses.py`).
//!
//! | Clause | Reason | Shown on | Stops at the cap without it |
//! |---|---|---|---|
//! | [`release_to_seat`] | a stop that lets go leaves the DOF to the friction supports; the next position where the group can hold is their seat | the guide, 1 mm, friction 3000 N, k 32.5 N/mm, 500 N (point 1) | none in any corpus: it carries passes (point 1 converges in 2 passes, 3 without it; riser starts needing 5 or more passes 3 684, 5 006 without it) |
//! | [`no_return`] with [`narrowed_entry`] | on a free piece entered from a breakpoint by the load, a solve that lands behind that breakpoint shows the piece has no equilibrium (a normal that falls as the pipe slides), so the motion goes on; the inference holds only if nothing else in the model changed in the pass that entered the piece (no support alone on its DOF changed and no other group's piece moved) | the coupled lift-off family (124 starts cycle without the clause); the narrowing, the two-group riser (a lift-off beside a gap on UZ is the normal source of the friction support on UY; 2 of its 48 starts are refused without it, in both modes) | families 112, riser 3 696 |
//! | [`two_positions_read_as_seat`] | entered states that hold at two different positions name no one state; the pipe starts at its undeformed position, where the friction supports stick | the package's starts that hold twice | none in any corpus: it fixes the reading of such a start (without it the start is read as unforced; passes only) |
//! | [`after_a_repeat_the_group_moves_first`] | a full state seen again in one solve proves that changing everything at once oscillates; the group, whose law alone has the no-return and release properties, moves first for that pass | the riser family (564 starts stop with the narrowing alone; 530 with this rule alone; none with both) | families 12 (the coupled lift-off family), riser 564 |
//!
//! On the first transcription, without the narrowing of [`no_return`] (the clause
//! kept, its entry not narrowed) the riser left 530 starts at the cap, and the
//! narrowed entry and the repeat rule were a pair: the narrowing without the repeat
//! rule left the riser's 564 and the lift-off family's 12; the repeat rule without
//! the narrowing left 530; together no start stopped at the cap in any corpus
//! examined (the package's 539 starts, the point-2 families' 3 216, 400 randomized
//! models' 5 610, the riser's 26 880), at most 9 passes of 12. Those corpora were
//! built by the implementer who chose the path clauses.
//!
//! The narrowing was measured again where acceptance, the transition and the
//! recheck all read the group's one publication ([`write_back`]), with the
//! walk in place as the product then ran it (begun only at a repeat). The one-group riser
//! now settles from all 48 starts in both modes without it
//! (`shared_dof_tests::the_one_group_riser_settles_from_every_start_without_the_narrowing`).
//! It stays because a pass that moves one group while another group or a support
//! alone on its DOF also changes still needs it: the two-group riser
//! (`shared_dof_tests::the_no_return_entry_is_narrowed_to_passes_that_changed_nothing_else`).
//! Over the runner corpora (the method's four and the independent reviewers' own walks
//! and starts, 17 858 cases), without the narrowing 425 cases that settle with it are
//! refused, and 106 refused with it settle. Seven settle in a different state: one
//! shoe at a tie, published sliding at a slip of about 1e-19 m with the narrowing and
//! sticking without it, the same position to rounding. A case the narrowing costs is
//! refused, never published in a wrong state.

use crate::open_pipe_stress_nonlinear_integration::{exact_gap_closing_position, gap_sense, ground_offset, AppliedSlidingFrictionForce};
use open_pipe_stress_frame_kernel::{node_dof_index, FrameDof, DOF_PER_NODE};
use open_pipe_stress_nonlinear_supports::{
    ActivationSense, ActiveSetState, GapDirection, NonlinearSupport, NonlinearSupportBehavior,
    SupportStateRecord,
};
use std::collections::BTreeMap;

const INF: f64 = f64::INFINITY;

/// The four path clauses (module docs), named so that a test can switch one off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Clause {
    ReleaseToSeat,
    NoReturn,
    NarrowedEntry,
    TwoPositionsReadAsSeat,
    RepeatGroupFirst,
}

fn clause_on(clause: Clause) -> bool {
    #[cfg(test)]
    {
        !hooks::off(clause)
    }
    #[cfg(not(test))]
    {
        let _ = clause;
        true
    }
}

/// Tests only: a clause switched off, or a wrong transition substituted, to show
/// what each clause carries and that acceptance does not depend on the path.
#[cfg(test)]
pub(crate) mod hooks {
    use super::Clause;
    use std::cell::Cell;
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub(crate) enum Wrong {
        None,
        /// The transition returns the piece it was given.
        NeverMove,
        /// The transition moves to the adjacent piece against the law's drive.
        Inverted,
        /// Every pass returns to the group's starting piece.
        Absent,
    }
    thread_local! {
        static OFF: Cell<u8> = const { Cell::new(0) };
        static WRONG: Cell<Wrong> = const { Cell::new(Wrong::None) };
        static NO_FALLBACK: Cell<bool> = const { Cell::new(false) };
        static DROP_REMAINDER: Cell<bool> = const { Cell::new(false) };
    }
    /// A deliberately broken write-back that assigns a held piece's remainder to no
    /// holder, to show that the construction check refuses what it would publish.
    pub(crate) fn drop_remainder() -> bool {
        DROP_REMAINDER.with(Cell::get)
    }
    pub(crate) fn set_drop_remainder(on: bool) {
        DROP_REMAINDER.with(|cell| cell.set(on));
    }
    /// The walk switched off (at both its entries: a whole repeat and the cap's pass), to pin
    /// what a path clause does in the simultaneous phase alone.
    pub(crate) fn fallback_off() -> bool {
        NO_FALLBACK.with(Cell::get)
    }
    pub(crate) fn set_fallback_off(off: bool) {
        NO_FALLBACK.with(|cell| cell.set(off));
    }
    pub(crate) fn off(clause: Clause) -> bool {
        OFF.with(|cell| cell.get() & (1 << clause as u8) != 0)
    }
    pub(crate) fn set_off(clauses: &[Clause]) {
        OFF.with(|cell| cell.set(clauses.iter().fold(0, |bits, c| bits | (1 << *c as u8))));
    }
    pub(crate) fn wrong() -> Wrong {
        WRONG.with(Cell::get)
    }
    pub(crate) fn set_wrong(wrong: Wrong) {
        WRONG.with(|cell| cell.set(wrong));
    }
}

/// One state of a group's law.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Piece {
    /// The first pass from a start that holds nothing with a friction support
    /// entered sliding or inactive: solved with no friction force, as a sliding
    /// seed's first pass is.
    Unforced,
    /// Held at b.
    Held(f64),
    /// Free in (a, b); an end may be infinite.
    Free(f64, f64),
}

/// A group and where its iteration stands.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Group {
    pub(crate) dof: usize,
    /// Indices into `input.nonlinear_supports`, in model order.
    pub(crate) members: Vec<usize>,
    pub(crate) piece: Piece,
    /// The piece the group started from (tests: the `Absent` wrong transition).
    pub(crate) start: Piece,
    /// `Some(up)` while the group is on a free piece it entered from the held
    /// breakpoint at its lower end (`up`) or upper end (`!up`), driven by the load.
    pub(crate) entry: Option<bool>,
}

/// Per support: its share of the group's published reaction, with the range it
/// can take where statics does not determine it.
#[derive(Debug, Clone, PartialEq)]
pub struct SharedDofShare {
    pub support_id: String,
    /// The support's own force at the DOF (support on pipe, global sense).
    pub own_force: f64,
    /// Where two or more supports hold the DOF at one position: the closed range
    /// this support's share can take (bounds may be infinite). `None` otherwise.
    pub share_range: Option<(f64, f64)>,
    /// The support's state, decided with its force by the one allocation
    /// ([`write_back`]): the stop that carries the remainder is active, every other
    /// stop inactive; a friction support with a bearing normal sticks at its seat
    /// and slides elsewhere, and is inactive without one.
    pub state: ActiveSetState,
}

/// What a group publishes for one solved pass.
#[derive(Debug, Clone, PartialEq)]
pub struct SharedDofPublication {
    pub global_dof: usize,
    /// The total nonlinear support force at the DOF (support on pipe).
    pub total_reaction: f64,
    /// In model order.
    pub shares: Vec<SharedDofShare>,
    /// Two or more supports hold the DOF at one position and some share's range
    /// is not a single value: statics without loading history does not determine
    /// the shares (`NONLINEAR_SUPPORT_SHARES_NOT_DETERMINED`).
    pub shares_not_determined: bool,
}

/// The DOFs with two or more nonlinear supports, in DOF order, members in model order.
pub(crate) fn groups(supports: &[NonlinearSupport]) -> Vec<(usize, Vec<usize>)> {
    // Without a shared DOF nothing is allocated: the empty list costs no memory
    // and the loop's paths branch on it (a model without a group does main's work).
    let key = |support: &NonlinearSupport| node_dof_index(support.node_index, support.dof);
    let shared = supports.iter().enumerate().any(|(index, support)| supports[..index].iter().any(|other| key(other) == key(support)));
    if !shared {
        return Vec::new();
    }
    let mut by: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, support) in supports.iter().enumerate() {
        by.entry(node_dof_index(support.node_index, support.dof)).or_default().push(index);
    }
    by.into_iter().filter(|(_, members)| members.len() > 1).collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Upper,
    Lower,
}

fn side(support: &NonlinearSupport) -> Option<Side> {
    match support.behavior {
        NonlinearSupportBehavior::Gap { closes_when: GapDirection::PositiveDisplacement } => Some(Side::Upper),
        NonlinearSupportBehavior::Gap { closes_when: GapDirection::NegativeDisplacement } => Some(Side::Lower),
        NonlinearSupportBehavior::OneWay { active_when: sense } | NonlinearSupportBehavior::LiftOff { contact_when: sense } => {
            Some(match sense {
                ActivationSense::PositiveReaction => Side::Lower,
                ActivationSense::NegativeReaction => Side::Upper,
            })
        }
        NonlinearSupportBehavior::Friction => None,
    }
}

/// A stop's holding position, exactly as `prescribed_displacement_for_state`
/// prescribes it; `None` for a friction support or an inexact closing position.
fn position(support: &NonlinearSupport, ground_motion: &[(String, f64)]) -> Option<f64> {
    let ground = ground_offset(ground_motion, &support.support_id);
    match support.behavior {
        NonlinearSupportBehavior::Gap { closes_when } => {
            let gap = support.gap?;
            match ground {
                None => Some(match closes_when {
                    GapDirection::PositiveDisplacement => gap,
                    GapDirection::NegativeDisplacement => -gap,
                }),
                Some(ground) => {
                    let sigma = gap_sense(closes_when);
                    exact_gap_closing_position(gap, sigma, ground).map(|closing| sigma * closing)
                }
            }
        }
        NonlinearSupportBehavior::OneWay { .. } | NonlinearSupportBehavior::LiftOff { .. } => Some(ground.unwrap_or(0.0)),
        NonlinearSupportBehavior::Friction => None,
    }
}

fn seat(support: &NonlinearSupport, ground_motion: &[(String, f64)]) -> f64 {
    ground_offset(ground_motion, &support.support_id).unwrap_or(0.0)
}

fn is_friction(support: &NonlinearSupport) -> bool {
    matches!(support.behavior, NonlinearSupportBehavior::Friction)
}

fn sgn(x: f64) -> f64 {
    if x == 0.0 {
        0.0
    } else {
        x.signum()
    }
}

/// The group's context for one pass: its supports, the case's grounds, each
/// friction member's capacity mu*N (0 without a bearing normal) and whether its
/// normal bears.
pub(crate) struct Law<'a> {
    pub(crate) supports: &'a [NonlinearSupport],
    pub(crate) ground_motion: &'a [(String, f64)],
    pub(crate) members: &'a [usize],
    /// By member index: (capacity, normal bears).
    pub(crate) capacity: &'a BTreeMap<usize, (f64, bool)>,
}

impl Law<'_> {
    fn member(&self, index: usize) -> &NonlinearSupport {
        &self.supports[index]
    }

    fn cap(&self, index: usize) -> f64 {
        self.capacity.get(&index).map_or(0.0, |(c, _)| *c)
    }

    fn bears(&self, index: usize) -> bool {
        self.capacity.get(&index).is_some_and(|(_, b)| *b)
    }

    /// (L, U).
    pub(crate) fn bounds(&self) -> (f64, f64) {
        let mut lower = -INF;
        let mut upper = INF;
        for &index in self.members {
            let support = self.member(index);
            if let (Some(side), Some(p)) = (side(support), position(support, self.ground_motion)) {
                match side {
                    Side::Upper => upper = upper.min(p),
                    Side::Lower => lower = lower.max(p),
                }
            }
        }
        (lower, upper)
    }

    /// The seats of the friction members inside [L, U] (a breakpoint whether or not
    /// the normal bears in this pass, so the pieces do not change with a normal).
    fn seats(&self) -> Vec<f64> {
        self.seats_where(|_| true)
    }

    /// The seats where a friction member can hold this pass (capacity > 0).
    fn holding_seats(&self) -> Vec<f64> {
        self.seats_where(|i| self.cap(i) > 0.0)
    }

    fn seats_where(&self, keep: impl Fn(usize) -> bool) -> Vec<f64> {
        let (lower, upper) = self.bounds();
        let mut seats: Vec<f64> = self
            .members
            .iter()
            .copied()
            .filter(|&i| is_friction(self.member(i)) && keep(i))
            .map(|i| seat(self.member(i), self.ground_motion))
            .filter(|&z| lower <= z && z <= upper)
            .collect();
        seats.sort_by(f64::total_cmp);
        seats.dedup();
        seats
    }

    fn breakpoints(&self) -> Vec<f64> {
        let (lower, upper) = self.bounds();
        let mut points = self.seats();
        if lower > -INF {
            points.push(lower);
        }
        if upper < INF {
            points.push(upper);
        }
        points.sort_by(f64::total_cmp);
        points.dedup();
        points
    }

    /// The ordered pieces.
    pub(crate) fn pieces(&self) -> Vec<Piece> {
        let points = self.breakpoints();
        let (lower, upper) = self.bounds();
        if points.is_empty() {
            return vec![Piece::Free(-INF, INF)];
        }
        let mut out = Vec::with_capacity(2 * points.len() + 1);
        if lower == -INF {
            out.push(Piece::Free(-INF, points[0]));
        }
        for (i, &p) in points.iter().enumerate() {
            out.push(Piece::Held(p));
            match points.get(i + 1) {
                Some(&next) => out.push(Piece::Free(p, next)),
                None if upper == INF => out.push(Piece::Free(p, INF)),
                None => {}
            }
        }
        out
    }

    /// The stops that hold at b (b is L for lower stops, U for upper stops).
    fn stops_at(&self, b: f64) -> Vec<usize> {
        let (lower, upper) = self.bounds();
        self.members
            .iter()
            .copied()
            .filter(|&i| {
                let s = self.member(i);
                match (side(s), position(s, self.ground_motion)) {
                    (Some(Side::Upper), Some(p)) => p == b && b == upper,
                    (Some(Side::Lower), Some(p)) => p == b && b == lower,
                    _ => false,
                }
            })
            .collect()
    }

    fn frictions_at(&self, b: f64) -> Vec<usize> {
        self.members
            .iter()
            .copied()
            .filter(|&i| is_friction(self.member(i)) && seat(self.member(i), self.ground_motion) == b)
            .collect()
    }
    /// The capacity of the friction supports seated at b.
    fn seated_capacity(&self, b: f64) -> f64 {
        self.frictions_at(b).iter().map(|&i| self.cap(i)).sum()
    }

    /// Whether the supports holding at b can carry the remainder r: a stop at b that
    /// bears in r's sense (an upper stop r <= 0, a lower stop r >= 0), or the seated
    /// friction supports' capacity, |r| <= C.
    fn can_hold(&self, b: f64, r: f64) -> bool {
        let bears = self.stops_at(b).iter().any(|&i| match side(self.member(i)) {
            Some(Side::Upper) => r <= 0.0,
            Some(Side::Lower) => r >= 0.0,
            None => false,
        });
        bears || r.abs() <= self.seated_capacity(b)
    }

    /// Whether a group held at b with remainder r is driven up: the remainder lies below
    /// what the holders at b can carry (an upper bound carries any negative remainder).
    fn driven_up(&self, b: f64, r: f64) -> bool {
        let (_, upper) = self.bounds();
        b != upper && r < -self.seated_capacity(b)
    }
}

/// The slip sense of a friction support of a group on `piece`: +1, -1, or 0
/// (held at its seat: no slip; or unforced).
pub(crate) fn slip_sense(support: &NonlinearSupport, ground_motion: &[(String, f64)], piece: Piece) -> f64 {
    let z = seat(support, ground_motion);
    match piece {
        Piece::Unforced => 0.0,
        Piece::Held(b) => sgn(b - z),
        Piece::Free(a, b) => {
            // No seat lies inside the open piece, so any interior point decides.
            let inside = if a > -INF && b < INF {
                0.5 * a + 0.5 * b
            } else if a > -INF {
                a + 1.0
            } else if b < INF {
                b - 1.0
            } else {
                return 0.0;
            };
            sgn(inside - z)
        }
    }
}

/// The case tolerance's part of the case's force scale: one part in 10^9 (DEL-04-04,
/// Convergence). Below it a friction force is not distinguishable from nothing on the
/// case's scale.
pub(crate) const CASE_TOLERANCE_PART: f64 = 1e-9;

/// The part of a sliding friction support's capacity mu*N within which the force the
/// solve applied is the law's (DEL-04-04, Convergence): one hundredth. With a normal
/// derived from another support, the applied force and mu times the recovered normal
/// come from separate solves and differ. DEL-04-04 states what was surveyed of that
/// difference, on one host and one arrangement, and why one hundredth lies far inside
/// what a friction coefficient is known to.
/// The one definition: the check and its edge
/// tests read it from here.
pub const SLIDING_FORCE_CAPACITY_FRACTION: f64 = 1e-2;

/// The case's force scale (DEL-04-04, Convergence): the largest magnitude among the
/// case's nodal loads, its restrained rows' reactions and its groups' capacities,
/// translational, in newtons. `capacities` pairs each group's DOF with a capacity of
/// one of its members; a rotational DOF's entries are not read.
pub(crate) fn case_force_scale(force: &[f64], reactions: &[f64], restrained: &[usize], capacities: impl IntoIterator<Item = (usize, f64)>) -> f64 {
    let translational = |dof: usize| [FrameDof::Ux, FrameDof::Uy, FrameDof::Uz].iter().any(|d| d.local_index() == dof % DOF_PER_NODE);
    let loads = force.iter().enumerate().filter(|(dof, _)| translational(*dof)).map(|(_, f)| f.abs());
    let held = restrained.iter().filter(|dof| translational(**dof)).filter_map(|dof| reactions.get(*dof)).map(|r| r.abs());
    let caps = capacities.into_iter().filter(|(dof, _)| translational(*dof)).map(|(_, c)| c.abs());
    loads.chain(held).chain(caps).fold(0.0, f64::max)
}

/// The sliding forces the solve applied at the group's DOF are the law's own (DEL-04-04,
/// own force): each friction member that slides on `piece` carries mu*N against its
/// slip, within the larger of `case_tolerance` (the case tolerance,
/// [`CASE_TOLERANCE_PART`] of [`case_force_scale`]) and
/// [`SLIDING_FORCE_CAPACITY_FRACTION`] of its capacity; every other member carries no
/// applied force, within the case tolerance. The law's capacity is this pass's (the
/// normal the solve formed); a pass that applied something else (a first pass that
/// could not yet form a derived normal's force, or one whose force was formed from a
/// source's record that the pass then changed) is not the law's state: it does not
/// converge, and it is not published. It says nothing against the piece.
///
/// Its result enters no choice of state: it is ANDed into the loop's convergence and the
/// recheck's verdict, and neither [`judge`] nor [`next_piece`] reads it. A pass it refuses
/// is solved again on the same piece with forces formed afresh. At convergence the applied
/// and the law's forces can differ only by the conditioning of that pass's own coupled
/// solve: convergence needs every record unchanged, so a source whose record changed in
/// the pass cannot converge; a reversed slip or a flipped normal branch keeps the record
/// but puts the two twice the capacity apart; an entered normal applies mu*N exactly. The
/// survey's largest such difference (DEL-04-04), beside a 2 mm fitting, was 1.26e-3 of
/// the capacity.
pub(crate) fn sliding_forces_applied(law: &Law<'_>, piece: Piece, global_dof: usize, applied: &[AppliedSlidingFrictionForce], case_tolerance: f64) -> bool {
    law.members.iter().all(|&i| {
        let support = law.member(i);
        let got = applied.iter().find(|a| a.support_id == support.support_id && a.global_dof == global_dof).map_or(0.0, |a| a.force);
        let want = if is_friction(support) && law.bears(i) { -law.cap(i) * slip_sense(support, law.ground_motion, piece) } else { 0.0 };
        (got - want).abs() <= case_tolerance.max(SLIDING_FORCE_CAPACITY_FRACTION * want.abs())
    })
}

/// The case tolerance of one pass (DEL-04-04, Convergence): [`CASE_TOLERANCE_PART`] of
/// the case's force scale, whose capacities are every group's members' for this pass.
pub(crate) fn case_tolerance<'a>(force: &[f64], reactions: &[f64], restrained: &[usize], groups: impl IntoIterator<Item = (usize, &'a BTreeMap<usize, (f64, bool)>)>) -> f64 {
    let capacities = groups.into_iter().flat_map(|(dof, capacity)| capacity.values().map(move |(c, _)| (dof, *c)));
    CASE_TOLERANCE_PART * case_force_scale(force, reactions, restrained, capacities)
}

/// What the law makes of a solved piece, asked of the publication [`write_back`] built
/// for it, the one structure that is published (DEL-04-04, own force).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Judgment {
    /// The piece is the law's: held, its holders carry the remainder within their own
    /// laws and the shares sum to the total; free, u lies strictly inside it.
    Accepted,
    /// The piece is not the law's: held, no holder at b can carry the remainder (a stop
    /// asked to pull, or a remainder beyond the seated capacity); free, u reached or
    /// passed a breakpoint. The transition moves on, reading the same remainder.
    NotAccepted,
    /// Held, the holders can carry the remainder but the write did not hold it within
    /// their laws or the shares do not sum to the total: a fault of construction, never
    /// a state of the law. The loop stops with a named error; nothing is published.
    Broken,
}

/// The law's own test of a solved piece, on the publication's fields only: held at b,
/// the remainder r = total − (the own forces of the members that do not hold at b),
/// which is what [`write_back`] split, is judged against the holders there
/// ([`held_remainder`], [`holds_its_shares`], [`shares_balance`]); free, the solved u
/// against the piece. No force is formed here a second time.
pub(crate) fn judge(law: &Law<'_>, piece: Piece, displacement: f64, publication: &SharedDofPublication) -> Judgment {
    match piece {
        Piece::Unforced => Judgment::NotAccepted,
        Piece::Held(b) => {
            let r = held_remainder(law, b, publication);
            if !law.can_hold(b, r) {
                Judgment::NotAccepted
            } else if holds_its_shares(law, b, publication) && shares_balance(piece, publication) {
                Judgment::Accepted
            } else {
                Judgment::Broken
            }
        }
        Piece::Free(a, b) => {
            if a < displacement && displacement < b {
                Judgment::Accepted
            } else {
                Judgment::NotAccepted
            }
        }
    }
}

/// [`judge`]'s verdict is [`Judgment::Accepted`].
pub(crate) fn accepts(law: &Law<'_>, piece: Piece, displacement: f64, publication: &SharedDofPublication) -> bool {
    judge(law, piece, displacement, publication) == Judgment::Accepted
}

/// The remainder of a group held at b, read from its publication: the total reaction
/// less the own forces of the members that do not hold at b (the sliding members'
/// applied forces; every other stop's exact zero), summed in member order as
/// [`write_back`] sums the applied forces, so it is that function's remainder.
pub(crate) fn held_remainder(law: &Law<'_>, b: f64, publication: &SharedDofPublication) -> f64 {
    let stops = law.stops_at(b);
    let seated = law.frictions_at(b);
    let others: f64 = law.members.iter().zip(&publication.shares).filter(|(i, _)| !stops.contains(i) && !seated.contains(i)).map(|(_, share)| share.own_force).sum();
    publication.total_reaction - others
}

/// The piece that contains `u` (u at or beyond a bound holds there).
pub(crate) fn locate(law: &Law<'_>, u: f64) -> Piece {
    let pieces = law.pieces();
    for piece in &pieces {
        match *piece {
            Piece::Held(b) if u == b => return *piece,
            Piece::Free(a, b) if a < u && u < b => return *piece,
            _ => {}
        }
    }
    let (lower, upper) = law.bounds();
    if u >= upper {
        Piece::Held(upper)
    } else {
        Piece::Held(lower)
    }
}

/// The next piece when the solved `piece` is not accepted, and the new entry.
///
/// Held at b, the load drives the group up (the remainder, [`held_remainder`], the one
/// acceptance judged, is below what the supports there can carry) or down: [`release_to_seat`] where a stop lets go,
/// else the adjacent piece. Free on (a, b): [`no_return`], else the first
/// breakpoint the solved displacement reached or passed.
/// `paths` is false inside the walk, however it began (DEL-04-04 REQ-015): every
/// path clause is off there, and the group moves one piece, one stop or seat.
pub(crate) fn next_piece(law: &Law<'_>, piece: Piece, entry: Option<bool>, displacement: f64, remainder: f64, paths: bool) -> (Piece, Option<bool>) {
    #[cfg(test)]
    if let Some(wrong) = wrong_transition(law, piece, entry, displacement, remainder) {
        return wrong;
    }
    let pieces = law.pieces();
    let Some(index) = pieces.iter().position(|p| *p == piece) else {
        return (locate(law, displacement), None);
    };
    match piece {
        Piece::Unforced => (locate(law, displacement), None),
        Piece::Held(b) => {
            let up = law.driven_up(b, remainder);
            if let Some(next) = release_to_seat(law, b, up).filter(|_| paths) {
                return (next, None);
            }
            let target = if up { index + 1 } else { index.wrapping_sub(1) };
            match pieces.get(target) {
                Some(&next @ Piece::Free(..)) => (next, Some(up)),
                Some(&next) => (next, None),
                None => (piece, None),
            }
        }
        Piece::Free(a, b) => {
            if let Some(next) = no_return(entry, a, b, displacement).filter(|_| paths) {
                return (next, None);
            }
            if displacement >= b {
                (Piece::Held(b), None)
            } else if displacement <= a {
                (Piece::Held(a), None)
            } else {
                (piece, entry)
            }
        }
    }
}

/// Clause 1, release to the seat. A stop at b that lets go (the group is held at
/// its lower bound and driven up, or at its upper bound and driven down) leaves the
/// DOF to the friction supports; the next position where the group can hold is the
/// nearest seat, in the driven sense, of a friction support with capacity this
/// pass. `None`: no stop let go, or no such seat.
pub(crate) fn release_to_seat(law: &Law<'_>, b: f64, up: bool) -> Option<Piece> {
    if !clause_on(Clause::ReleaseToSeat) {
        return None;
    }
    let (lower, upper) = law.bounds();
    let stop_released = (b == lower && up) || (b == upper && !up);
    if !stop_released {
        return None;
    }
    let seats = law.holding_seats();
    let next = if up { seats.iter().copied().find(|&z| z > b) } else { seats.iter().copied().rev().find(|&z| z < b) };
    next.map(Piece::Held)
}

/// Clause 2, no return. On a free piece entered from its lower end driven up
/// (`entry == Some(true)`) a solved displacement at or behind that end, or from its
/// upper end driven down a displacement at or beyond it, shows that the piece has
/// no equilibrium (the friction force grows with the motion faster than the
/// structure resists it, as with a normal that falls while the pipe slides): the
/// motion goes on to the far breakpoint. The entry is recorded only as
/// [`narrowed_entry`] allows.
pub(crate) fn no_return(entry: Option<bool>, a: f64, b: f64, displacement: f64) -> Option<Piece> {
    if !clause_on(Clause::NoReturn) {
        return None;
    }
    match entry {
        Some(true) if displacement <= a && b < INF => Some(Piece::Held(b)),
        Some(false) if displacement >= b && a > -INF => Some(Piece::Held(a)),
        _ => None,
    }
}

/// Clause 2's narrowing. A free piece's entry is kept only when the pass that
/// moved the group onto it changed no support outside the group, neither a support
/// alone on its DOF nor another group's piece: if one did (a normal source lifting,
/// say, or seating in its own group), the next solve is of a changed law, and
/// landing behind the breakpoint is no evidence about this piece.
pub(crate) fn narrowed_entry(entry: Option<bool>, outside_changed: bool) -> Option<bool> {
    if clause_on(Clause::NarrowedEntry) && outside_changed {
        None
    } else {
        entry
    }
}

/// Clause 4, after a repeat the group moves first. When the state part of the full
/// state at a pass (every support's record and every group's piece) equals one seen
/// in this solve while the senses differ, changing everything at once is
/// oscillating; for that pass a group that moves moves, and the supports outside every
/// group keep their states. (A repeat of the whole full state begins the walk, as does the
/// cap's pass where it has not begun by then; inside the walk the clauses are off.)
pub(crate) fn after_a_repeat_the_group_moves_first(repeated: bool, a_group_moves: bool, outside_changed: bool) -> bool {
    clause_on(Clause::RepeatGroupFirst) && repeated && a_group_moves && outside_changed
}

/// The fallback's order (DEL-04-04 REQ-015): the member of least model index whose
/// own law the solved pass breaks, read from the group's piece and the solved u: on
/// a held piece, the supports holding there; on a free piece, the stop or seat at the
/// breakpoint the solve reached or passed.
pub(crate) fn violated_member(law: &Law<'_>, piece: Piece, displacement: f64) -> usize {
    let at = |b: f64| {
        law.members
            .iter()
            .copied()
            .filter(|&i| {
                let s = law.member(i);
                if is_friction(s) { seat(s, law.ground_motion) == b } else { position(s, law.ground_motion) == Some(b) }
            })
            .min()
    };
    let first = law.members.iter().copied().min().unwrap_or(usize::MAX);
    match piece {
        Piece::Held(b) => at(b).unwrap_or(first),
        Piece::Free(_, b) if displacement >= b => at(b).unwrap_or(first),
        Piece::Free(a, _) if displacement <= a => at(a).unwrap_or(first),
        _ => first,
    }
}

/// Tests only: a wrong transition in place of [`next_piece`]'s.
#[cfg(test)]
fn wrong_transition(law: &Law<'_>, piece: Piece, entry: Option<bool>, displacement: f64, remainder: f64) -> Option<(Piece, Option<bool>)> {
    let pieces = law.pieces();
    match hooks::wrong() {
        hooks::Wrong::None => None,
        hooks::Wrong::NeverMove | hooks::Wrong::Absent => Some((piece, entry)),
        hooks::Wrong::Inverted => {
            let index = pieces.iter().position(|p| *p == piece)?;
            let up = match piece {
                Piece::Held(b) => !law.driven_up(b, remainder),
                Piece::Free(_, b) => displacement < b,
                Piece::Unforced => return Some((piece, entry)),
            };
            let target = if up { index + 1 } else { index.wrapping_sub(1) };
            Some((pieces.get(target).copied().unwrap_or(piece), None))
        }
    }
}

fn holds(support: &NonlinearSupport, state: ActiveSetState) -> bool {
    match support.behavior {
        NonlinearSupportBehavior::Friction => state == ActiveSetState::Sticking,
        _ => state == ActiveSetState::Active,
    }
}

/// The group state an entered start names: the one position its holding entries
/// name (a stop entered active beyond the nearest stop of its sense is read at that
/// nearest stop); entries that hold at two different positions are read as the
/// seat nearest zero where a friction support can stick, else as unforced or free.
pub(crate) fn start_piece(law: &Law<'_>, entered: &[SupportStateRecord]) -> Piece {
    let (lower, upper) = law.bounds();
    let state_of = |id: &str| entered.iter().find(|s| s.support_id == id).map(|s| s.state);
    let mut positions: Vec<f64> = Vec::new();
    for &i in law.members {
        let s = law.member(i);
        if state_of(&s.support_id).is_some_and(|state| holds(s, state)) {
            let p = if is_friction(s) { seat(s, law.ground_motion) } else { position(s, law.ground_motion).unwrap_or(0.0).max(lower).min(upper) };
            if lower <= p && p <= upper && !positions.contains(&p) {
                positions.push(p);
            }
        }
    }
    if let [p] = positions.as_slice() {
        return Piece::Held(*p);
    }
    if positions.len() > 1 {
        if let Some(seat) = two_positions_read_as_seat(law) {
            return Piece::Held(seat);
        }
    }
    if law.members.iter().any(|&i| is_friction(law.member(i))) {
        Piece::Unforced
    } else {
        locate(law, 0.0)
    }
}

/// Clause 3, two positions read as the seat. Entered states that hold at two
/// different positions name no one state of the law; the pipe starts at its
/// undeformed position, where the friction supports stick: the start is read as
/// the seat nearest zero. `None`: no friction support in the group.
pub(crate) fn two_positions_read_as_seat(law: &Law<'_>) -> Option<f64> {
    if !clause_on(Clause::TwoPositionsReadAsSeat) {
        return None;
    }
    law.seats().into_iter().min_by(|x, y| x.abs().total_cmp(&y.abs()))
}

/// Per-member states for a piece: on a held piece the first stop holding there in
/// model order is active and each friction support seated there is sticking; every
/// other stop is inactive; every other friction support slides, or is inactive
/// without a bearing normal.
pub(crate) fn states_for(law: &Law<'_>, piece: Piece) -> Vec<(usize, ActiveSetState)> {
    let (stops, seated) = match piece {
        Piece::Held(b) => (law.stops_at(b), law.frictions_at(b)),
        _ => (Vec::new(), Vec::new()),
    };
    law.members
        .iter()
        .map(|&i| {
            let s = law.member(i);
            let state = if is_friction(s) {
                if !law.bears(i) {
                    ActiveSetState::Inactive
                } else if seated.contains(&i) {
                    ActiveSetState::Sticking
                } else {
                    ActiveSetState::Sliding
                }
            } else if stops.first() == Some(&i) {
                ActiveSetState::Active
            } else {
                ActiveSetState::Inactive
            };
            (i, state)
        })
        .collect()
}

/// Each member's own force for a solved piece, and the publication record.
///
/// A member's published sliding force is the force the pass APPLIED; the held piece's
/// acceptance ([`judge`]), the shares written here and the recheck all read that one
/// number. The law's own force (the coefficient times the normal formed after the pass)
/// is read only by [`sliding_forces_applied`], the check that the applied force is the
/// law's within its tolerance, and for nothing else.
///
/// Sliding friction members: their applied force (mu*N opposing slip). On a held
/// piece the remainder (the total reaction less the sliding forces) belongs to
/// the supports holding there: one alone carries it; two or more share it by the
/// stated convention (DEL-04-04): the first stop in model order whose bearing
/// sense the remainder has carries all of it; otherwise the friction supports
/// seated there share it in proportion to their capacities. Every other member
/// carries exactly zero.
pub(crate) fn write_back(
    law: &Law<'_>,
    piece: Piece,
    global_dof: usize,
    total_reaction: f64,
    applied: &[AppliedSlidingFrictionForce],
) -> SharedDofPublication {
    let applied_of = |id: &str| applied.iter().find(|a| a.support_id == id && a.global_dof == global_dof).map(|a| a.force);
    let mut own: BTreeMap<usize, f64> = law.members.iter().map(|&i| (i, applied_of(&law.member(i).support_id).unwrap_or(0.0))).collect();
    let mut ranges: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
    let mut not_determined = false;
    // Every stop is inactive and every friction support slides (or is inactive
    // without a bearing normal) unless the held piece below says otherwise.
    let mut states: BTreeMap<usize, ActiveSetState> = law
        .members
        .iter()
        .map(|&i| {
            let state = if is_friction(law.member(i)) && law.bears(i) { ActiveSetState::Sliding } else { ActiveSetState::Inactive };
            (i, state)
        })
        .collect();
    if let Piece::Held(b) = piece {
        let stops = law.stops_at(b);
        let seated = law.frictions_at(b);
        let sliding: f64 = law.members.iter().filter(|i| !seated.contains(i)).map(|i| own[i]).sum();
        let remainder = total_reaction - sliding;
        for i in stops.iter().chain(&seated) {
            own.insert(*i, 0.0);
        }
        let bearing = |i: usize| match side(law.member(i)) {
            Some(Side::Upper) => remainder <= 0.0,
            Some(Side::Lower) => remainder >= 0.0,
            None => false,
        };
        // A seated friction support holds only with a bearing normal; without one it is
        // inactive and free (DEL-04-04), carries exactly zero and is no holder.
        let holders: Vec<usize> = stops.iter().chain(seated.iter().filter(|&&i| law.bears(i))).copied().collect();
        for &i in &seated {
            if law.bears(i) {
                states.insert(i, ActiveSetState::Sticking);
            }
        }
        #[cfg(test)]
        let remainder = if hooks::drop_remainder() { 0.0 } else { remainder };
        if let Some(&first) = stops.iter().find(|&&i| bearing(i)) {
            own.insert(first, remainder);
            states.insert(first, ActiveSetState::Active);
        } else {
            let capacity: f64 = seated.iter().map(|&i| law.cap(i)).sum();
            for &i in &seated {
                own.insert(i, if capacity > 0.0 { remainder * (law.cap(i) / capacity) } else { 0.0 });
            }
        }
        if holders.len() > 1 {
            // Each holder's interval: an upper stop (-inf, 0], a lower stop
            // [0, inf), a seated friction support [-c, c]. Its share's range is
            // [max(lo_i, r - sum_{j != i} hi_j), min(hi_i, r - sum_{j != i} lo_j)].
            let interval = |i: usize| match side(law.member(i)) {
                Some(Side::Upper) => (-INF, 0.0),
                Some(Side::Lower) => (0.0, INF),
                None => (-law.cap(i), law.cap(i)),
            };
            for &i in &holders {
                let (lo_i, hi_i) = interval(i);
                let others_hi: f64 = holders.iter().filter(|&&j| j != i).map(|&j| interval(j).1).sum();
                let others_lo: f64 = holders.iter().filter(|&&j| j != i).map(|&j| interval(j).0).sum();
                let range = (lo_i.max(remainder - others_hi), hi_i.min(remainder - others_lo));
                not_determined |= range.0 < range.1;
                ranges.insert(i, range);
            }
        }
    }
    SharedDofPublication {
        global_dof,
        total_reaction,
        shares: law
            .members
            .iter()
            .map(|&i| SharedDofShare {
                support_id: law.member(i).support_id.clone(),
                own_force: own[&i],
                share_range: ranges.get(&i).copied(),
                state: states[&i],
            })
            .collect(),
        shares_not_determined: not_determined,
    }
}

/// Each member of a group held at b against its own law, read from the publication:
/// a stop at b that the write made active carries its share in its bearing sense (an
/// upper stop R <= 0, a lower stop R >= 0) and one it left inactive carries exactly
/// zero; a friction support seated at b carries at most its capacity, where its share
/// r·(c_i/C) is formed with two roundings, so |share| <= c_i(1 + 2ε) whenever |r| <= C;
/// every other stop carries exactly zero. A sliding member's force is the pass's
/// applied force by construction, and whether that is the law's is
/// [`sliding_forces_applied`]'s question.
pub(crate) fn holds_its_shares(law: &Law<'_>, b: f64, publication: &SharedDofPublication) -> bool {
    let stops = law.stops_at(b);
    let seated = law.frictions_at(b);
    law.members.iter().zip(&publication.shares).all(|(&i, share)| {
        let own = share.own_force;
        if stops.contains(&i) {
            match (share.state, side(law.member(i))) {
                (ActiveSetState::Active, Some(Side::Upper)) => own <= 0.0,
                (ActiveSetState::Active, Some(Side::Lower)) => own >= 0.0,
                (ActiveSetState::Inactive, _) => own == 0.0,
                _ => false,
            }
        } else if seated.contains(&i) {
            own.abs() <= law.cap(i) * (1.0 + 2.0 * f64::EPSILON)
        } else if !is_friction(law.member(i)) {
            own == 0.0
        } else {
            true
        }
    })
}

/// The construction check that a held piece's remainder is never dropped (DEL-04-04,
/// own force): the shares [`write_back`] writes sum to the group's total reaction. On a
/// held piece the shares are the sliding members' applied forces, exact as given, and
/// the holders' part of r = total − S, S their binary64 sum: one stop carries r itself,
/// seated friction supports r·c_i/C each. Rounding enters through S (at most (n − 1)ε of
/// the sum of magnitudes for n members), r (ε|r|), the capacity shares (2ε each) and the
/// sum formed here ((n − 1)ε), so 4nε(|total| + Σ|own|) bounds a balanced write-back,
/// while a remainder assigned to no holder misses it by |r|. On a free or unforced piece
/// there is no remainder: every member's own force is its applied force or zero, and the
/// total there is the solve's own (its residual at a free DOF), so nothing is checked.
pub(crate) fn shares_balance(piece: Piece, publication: &SharedDofPublication) -> bool {
    if !matches!(piece, Piece::Held(_)) {
        return true;
    }
    let n = publication.shares.len().max(1) as f64;
    let sum: f64 = publication.shares.iter().map(|share| share.own_force).sum();
    let size = publication.total_reaction.abs() + publication.shares.iter().map(|share| share.own_force.abs()).sum::<f64>();
    (sum - publication.total_reaction).abs() <= 4.0 * n * f64::EPSILON * size
}

use crate::{open_pipe_stress_frame_kernel, open_pipe_stress_nonlinear_supports};

//! The one statement of the nonlinear support laws a published case must meet
//! (DEL-04-04, "State", "State-switched test" and "Friction law"), checked on
//! the facts a case publishes, apart from the code that decides support states
//! or assigns forces. Plain facts in, named findings out; nothing here reads a
//! solver type, and this crate does not depend on the nonlinear solver or its
//! classifier, so the check cannot share a function with them.
//!
//! **Who fills the facts.** The producer's gate (`core/product_physics`,
//! `support_law_gate`) fills them from a case's formed rows before anything of
//! the case is published, and refuses the document with [`CODE`] on any
//! finding. A reader can fill the same facts from an envelope's rows and its
//! model: every field is a published row's value or a model value, and the node
//! total is optional ([`Total::NotFormable`] where the reader cannot form it).
//!
//! **Facts per support** ([`Support`]): its kind and sense, a gap's clearance, a
//! friction support's coefficient and normal source (model); its published state
//! code; its slip or separation `delta`, the published displacement at its DOF
//! less its ground (the relative-displacement row where the case moves the
//! ground, else the displacement row), in mm or rad; its own force as published
//! at its DOF, support on pipe, in N or N·m, or `None` where the route does not
//! publish it (the pressure-free route withholds the force rows of supports that
//! share a degree of freedom: a withheld force is not judged as a row, but the
//! group's states are judged against the node total, below); a friction
//! support's published normal; and whether a held-status solve's report names
//! the support as held against its own solution.
//!
//! **The node total** ([`NodeTotal`]) is the total reaction of the degree of
//! freedom: what the supports there carry together. The producer takes it from
//! the reaction vector of the case's publication basis at that degree of
//! freedom: the residual of the solved equilibrium at a restrained row, formed
//! from the displacements and the loads before any row is written. It is
//! independent of the shares because the shares are an assignment of that one
//! number among the supports, which is the step under test; nothing in the total
//! depends on how it is divided, and the balance law below compares the
//! published shares with it. A reader may form it from the published element
//! global end actions, the nodal loads and the other supports' rows, or give
//! [`Total::NotFormable`].
//!
//! **The laws.** `sigma` is +1 for the positive sense and −1 for the negative;
//! `tolF` and `tolU` are the tolerances below; `F` the own force, `delta` the
//! slip or separation, `N` the published normal, `muN` the coefficient times
//! `N`.
//!
//! Admissibility (suspended for a support a held-status report names):
//! - one-way or lift-off, active: `|delta| <= tolU` ([`Law::ActiveNotAtSeat`])
//!   and `sigma·F >= −tolF` ([`Law::StopPulls`]);
//! - one-way or lift-off, inactive: `sigma·delta >= −tolU`
//!   ([`Law::ReleasedPenetrates`]);
//! - gap closing in `sigma` with clearance `c`, active:
//!   `|sigma·delta − c| <= tolU` ([`Law::GapClosedNotAtClearance`]) and
//!   `sigma·F <= tolF` ([`Law::GapClosedPulls`]); inactive:
//!   `sigma·delta <= c + tolU` ([`Law::GapOpenPastClearance`]);
//! - friction, inactive: `N <= tolF` ([`Law::FrictionInactiveWithNormal`]);
//!   sticking: `|delta| <= tolU` ([`Law::StickingSlipped`]) and
//!   `|F| <= muN + tolF` ([`Law::StickingBeyondCapacity`]); sliding:
//!   `||F| − muN| <= tolF` ([`Law::SlidingNotAtCapacity`]), `delta != 0`
//!   exactly when `muN > 0` ([`Law::SlidingWithoutSlip`]) and `F·delta < 0`
//!   when `|F| > tolF` ([`Law::SlidingWithSlip`]). Sliding or sticking with
//!   `muN = 0` is admitted with zero force (within `tolF`);
//! - the group at a node and degree of freedom: the node total lies in the sum
//!   of the members' admissible force sets, widened by `tolF`
//!   ([`Law::GroupInfeasible`]). A member's set follows its state: `{0}`
//!   released; `[0, ∞)·sigma` an active one-way or lift-off support;
//!   `(−∞, 0]·sigma` a closed gap; `[−muN, muN]` sticking; `{−sign(delta)·muN}`
//!   sliding (`[−muN, muN]` at zero slip), and `(−∞, ∞)` for friction whose
//!   normal is not published (a held-status solve publishes no derived normal);
//!   `(−∞, ∞)` a support a held-status report names, unless it is published
//!   inactive. Where every share is
//!   published, balance and the per-support laws imply it; where the route
//!   withholds the shares it is what the states can be judged by. Where statics
//!   does not determine the shares (several holders at one position), this and
//!   the balance are all that is checked: no convention of division is blessed.
//!
//! Accounting (held in every solve, a held-status solve's named supports
//! included):
//! - a support published inactive carries no force: `|F| <= tolR`
//!   ([`Law::ReleasedCarriesForce`]);
//! - where every member's force is published and the total is formed, the
//!   published forces sum to it: `|ΣF − R| <= tolR` ([`Law::NodeOutOfBalance`]),
//!   and the group law above takes `tolR` too;
//! - in an ordinary solve a friction support's normal is published
//!   ([`Law::NormalUnpublished`]); a held-status solve publishes no derived normal
//!   by design, and there an absent normal bounds nothing (its group set is
//!   unbounded and its friction law is not judged);
//! - an entered normal is published as entered, `|N − N_entered| <= tolF`
//!   ([`Law::NormalNotEntered`]); a normal derived from a one-way or lift-off
//!   source is that source's own published force in its bearing sense while the
//!   source is active and bears (`max(sigma_s·F_s, 0)`), and 0 while it is
//!   inactive ([`Law::NormalNotSourceForce`]); a normal derived from a linear
//!   source is the absolute value of that source's published component at the
//!   source DOF ([`Law::NormalNotSourceForce`]); a derived normal's source is
//!   among the case's supports ([`Law::NormalSourceAbsent`]). Where the source's
//!   force is not published, its normal is not judged as a row;
//! - a support's published state is one of its class ([`Law::StateNotOfClass`]):
//!   inactive or active for a one-way, lift-off or gap support; inactive,
//!   sticking or sliding for friction.
//!
//! A friction normal taken from a gap or a friction support is refused at model
//! validation (`NONLINEAR_FRICTION_NORMAL_SOURCE_INVALID`, `core/product_physics`
//! `derived_friction_normal_source`, pinned by `friction_one_way_normal_source.rs`
//! `the_remaining_normal_sources_are_refused_by_name`), so no such case is ever
//! published and no law is stated for it.
//!
//! **Tolerance.** `tolR = max(tolF, B)` for a released support's force and the
//! balance at its degree of freedom, where `B` is, when that degree of freedom is
//! a free row of the case's final solve, that row's own stated bound: the
//! `target` (64·γ(n), n the row's operation count) times the `denominator` that
//! the final iteration's free-row equilibrium report (`ProductEquilibriumReport`,
//! the record behind `nonlinear_support_observed_free_dof_force_residual` and its
//! `observed_compliance`) states for that row, read and multiplied, not
//! recomputed. A released support's published force is that row's residual, whose
//! terms can cancel far below the case's other rows (an independent reference
//! test, a 1,000 m inclined member under a 1e-6 N load, publishes −3.3e-15 N
//! against a row denominator of 20.7 N), so the case scale alone would refuse a
//! right row. A degree of freedom another support holds is no free row and takes
//! `tolF` alone, so nothing of a shared group's shares is loosened. **A reader
//! cannot form `B` from the rows:** the envelope publishes the case's largest
//! free-row residual and the compliance flag, not each row's denominator or
//! target; a reader's adapter gives `free_row_bound: None` and so judges a
//! released force on the case scale alone (stricter), unless a later contract
//! publishes the per-row bound.
//!
//! `tolF = 1e-9 · scale` in the support's force family (N for a
//! translational DOF and for every friction normal, N·m for a rotational DOF) and
//! `tolU = 1e-9 · scale` in its motion family (mm or rad). 1e-9 is the relative
//! criterion the product already states for these rows (kd5's 1e-9, which the
//! exact route's reader `nonlinear_support_evidence` applies, and the formation
//! guard's member-relative RD(1e-9)). The scale of a family ([`Scale`]) is the
//! largest magnitude among every published row of the case whose unit is that
//! family's (N, N*m, mm, rad), together with `|muN|` of each friction support
//! (N) and each gap's clearance (its DOF's unit); there is no floor, so a case
//! whose published rows are all zero is judged exactly. This is broader than
//! today's reader's scale (the largest published support component and nodal
//! row): it also takes element actions, nonlinear rows and normals. On the case
//! that would break a narrow scale (every nonlinear support released, the load
//! carried by rigid restraints) both scales are the restraints' reactions and
//! agree; the broad one is stated here so that a case whose supports carry little
//! of a large load is not judged on noise.
//!
//! **What this restates of today's reader** (`nonlinear_support_evidence`'s
//! model checks, exact route only): active at seat or clearance and pushing
//! (`MODEL_COMPLEMENTARITY`); not past seat or clearance; friction capacity
//! (`MODEL_FRICTION_CAPACITY`), no slip while sticking (`MODEL_STICK`), sliding
//! at capacity against a nonzero slip (`MODEL_SLIDE`); an entered normal as
//! entered and a bearing source's normal (`MODEL_NORMAL`). **What it adds:** a
//! released support's force; the node balance and the group's feasibility; the
//! derived normal judged on the source's own force rather than its published
//! row alone; the held-status distinction; the pressure-free route (whose
//! readers state no law today). The reader's exact-bit rules (`MODEL_SLIDE_EXACT`
//! on a Passed case, the displacement row's identity with the node row) are
//! publication identities, not laws, and stay with the reader.

/// The blocking diagnostic code of a case that breaks a law.
pub const CODE: &str = "NONLINEAR_SUPPORT_LAW_UNMET";

/// The relative tolerance (module docs, "Tolerance").
pub const RELATIVE: f64 = 1e-9;

/// The largest number of bytes an identifier occupies in the message: a longer
/// one is cut at a character boundary to at most `ID_BYTES - 3` bytes and ends in
/// `...`. The references carry every identifier whole.
pub const ID_BYTES: usize = 64;

/// The largest length in bytes of [`message`]'s text, for every finding and
/// count; a test builds a message of exactly this length.
pub const MESSAGE_BOUND: usize = 607;

/// A degree of freedom of a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Dof {
    Ux,
    Uy,
    Uz,
    Rx,
    Ry,
    Rz,
}

impl Dof {
    pub fn translational(self) -> bool {
        matches!(self, Self::Ux | Self::Uy | Self::Uz)
    }
    pub fn token(self) -> &'static str {
        match self {
            Self::Ux => "UX",
            Self::Uy => "UY",
            Self::Uz => "UZ",
            Self::Rx => "RX",
            Self::Ry => "RY",
            Self::Rz => "RZ",
        }
    }
    /// A DOF from its token in either case (`ux`, `UX`).
    pub fn parse(token: &str) -> Option<Self> {
        Some(match token.to_ascii_uppercase().as_str() {
            "UX" => Self::Ux,
            "UY" => Self::Uy,
            "UZ" => Self::Uz,
            "RX" => Self::Rx,
            "RY" => Self::Ry,
            "RZ" => Self::Rz,
            _ => return None,
        })
    }
}

/// The sense in which a support bears (one-way, lift-off) or closes (gap).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sense {
    Positive,
    Negative,
}

impl Sense {
    fn sigma(self) -> f64 {
        match self {
            Self::Positive => 1.0,
            Self::Negative => -1.0,
        }
    }
}

/// Where a friction support's normal comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Normal<'a> {
    /// An entered normal, in N.
    Entered(f64),
    /// A one-way or lift-off support of the same case, by id.
    Bearing(&'a str),
    /// A linear support's restrained DOF: its published component there, in N,
    /// or `None` where it is not published.
    Linear { source: &'a str, published: Option<f64> },
}

/// A nonlinear support's class, with what defines its law (model).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind<'a> {
    /// Bears on a reaction of this sense.
    OneWay(Sense),
    /// In contact on a reaction of this sense.
    LiftOff(Sense),
    /// Closes on a displacement of this sense at this clearance (mm or rad, >= 0).
    Gap { sense: Sense, clearance: f64 },
    /// Coefficient and normal source.
    Friction { coefficient: f64, normal: Normal<'a> },
}

/// A published state (`nonlinear_support_active_set_state_code` 0 to 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Inactive,
    Active,
    Sticking,
    Sliding,
    /// No state row is published, or its code is none of 0 to 3.
    Unknown,
}

impl State {
    pub fn from_code(code: f64) -> Option<Self> {
        Some(match code {
            c if c == 0.0 => Self::Inactive,
            c if c == 1.0 => Self::Active,
            c if c == 2.0 => Self::Sticking,
            c if c == 3.0 => Self::Sliding,
            _ => return None,
        })
    }
    pub fn token(self) -> &'static str {
        match self {
            Self::Inactive => "inactive",
            Self::Active => "active",
            Self::Sticking => "sticking",
            Self::Sliding => "sliding",
            Self::Unknown => "unknown",
        }
    }
}

/// One nonlinear support's facts in one case (module docs, "Facts per support").
#[derive(Debug, Clone, PartialEq)]
pub struct Support<'a> {
    pub id: &'a str,
    pub node: &'a str,
    pub dof: Dof,
    pub kind: Kind<'a>,
    pub state: State,
    /// Published displacement at the DOF less the ground, mm or rad.
    pub delta: f64,
    /// Own force as published, support on pipe, N or N·m; `None` if not published.
    pub force: Option<f64>,
    /// A friction support's published normal, N; `None` if not published.
    pub normal: Option<f64>,
    /// A held-status solve's report names it as held against its solution.
    pub held_against_solution: bool,
    /// Where its degree of freedom is a free row of the final solve, that row's
    /// stated bound on its residual (module docs, "Tolerance"), N or N·m.
    pub free_row_bound: Option<f64>,
}

/// The node total of a degree of freedom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Total {
    Formed(f64),
    NotFormable,
}

/// The total reaction at one node and degree of freedom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeTotal<'a> {
    pub node: &'a str,
    pub dof: Dof,
    pub total: Total,
}

/// The case's scale per family (module docs, "Tolerance").
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Scale {
    pub force: f64,
    pub moment: f64,
    pub translation: f64,
    pub rotation: f64,
}

impl Scale {
    /// Admits one published row's value in its unit; other units are not a
    /// family of this check, and a non-finite value enters nothing.
    pub fn admit(&mut self, unit: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        let slot = match unit {
            "N" => &mut self.force,
            "N*m" => &mut self.moment,
            "mm" => &mut self.translation,
            "rad" => &mut self.rotation,
            _ => return,
        };
        *slot = slot.max(value.abs());
    }
}

/// One case's facts.
#[derive(Debug, Clone, PartialEq)]
pub struct Case<'a> {
    pub id: &'a str,
    /// A held-status solve, which publishes no derived friction normal.
    pub held: bool,
    pub supports: Vec<Support<'a>>,
    pub totals: Vec<NodeTotal<'a>>,
    /// The published rows' scale; [`check`] adds `|muN|` and the clearances.
    pub scale: Scale,
    /// Every further published row that states a support's own force at its
    /// degree of freedom (beside [`Support::force`]), each held equal to it.
    pub restated: Vec<Restated<'a>>,
}

/// A further published statement of a support's own force at its DOF.
#[derive(Debug, Clone, PartialEq)]
pub struct Restated<'a> {
    pub support: &'a str,
    /// The published row's kind.
    pub row: &'a str,
    pub force: f64,
}

/// The law a finding breaks (module docs, "The laws").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Law {
    ReleasedCarriesForce,
    ActiveNotAtSeat,
    StopPulls,
    ReleasedPenetrates,
    GapClosedNotAtClearance,
    GapClosedPulls,
    GapOpenPastClearance,
    FrictionInactiveWithNormal,
    StickingSlipped,
    StickingBeyondCapacity,
    SlidingNotAtCapacity,
    SlidingWithoutSlip,
    SlidingWithSlip,
    NormalNotEntered,
    NormalNotSourceForce,
    NormalSourceAbsent,
    NormalUnpublished,
    StateNotOfClass,
    NodeOutOfBalance,
    GroupInfeasible,
    NotFinite,
    StateUnknown,
    HolderOnFreeRow,
    ForceRowsDisagree,
    TotalNotFormable,
}

pub const LAWS: [Law; 25] = [
    Law::ReleasedCarriesForce,
    Law::ActiveNotAtSeat,
    Law::StopPulls,
    Law::ReleasedPenetrates,
    Law::GapClosedNotAtClearance,
    Law::GapClosedPulls,
    Law::GapOpenPastClearance,
    Law::FrictionInactiveWithNormal,
    Law::StickingSlipped,
    Law::StickingBeyondCapacity,
    Law::SlidingNotAtCapacity,
    Law::SlidingWithoutSlip,
    Law::SlidingWithSlip,
    Law::NormalNotEntered,
    Law::NormalNotSourceForce,
    Law::NormalSourceAbsent,
    Law::NormalUnpublished,
    Law::StateNotOfClass,
    Law::NodeOutOfBalance,
    Law::GroupInfeasible,
    Law::NotFinite,
    Law::StateUnknown,
    Law::HolderOnFreeRow,
    Law::ForceRowsDisagree,
    Law::TotalNotFormable,
];

impl Law {
    /// The law in words, as the message states it.
    pub fn sentence(self) -> &'static str {
        match self {
            Self::ReleasedCarriesForce => "a released or open support carries no force",
            Self::ActiveNotAtSeat => "an active one-way or lift-off support stays at its seat",
            Self::StopPulls => "an active one-way or lift-off support pushes in its bearing sense",
            Self::ReleasedPenetrates => "a released one-way or lift-off support has not passed its seat",
            Self::GapClosedNotAtClearance => "a closed gap is at its clearance",
            Self::GapClosedPulls => "a closed gap pushes against its closing motion",
            Self::GapOpenPastClearance => "an open gap is within its clearance",
            Self::FrictionInactiveWithNormal => "a friction support is inactive only while its normal does not bear",
            Self::StickingSlipped => "a sticking support has not slipped",
            Self::StickingBeyondCapacity => "a sticking support holds at most its coefficient times its normal",
            Self::SlidingNotAtCapacity => "a sliding support carries its coefficient times its normal",
            Self::SlidingWithoutSlip => "a sliding support with a capacity above zero has slipped",
            Self::SlidingWithSlip => "a sliding support's force opposes its slip",
            Self::NormalNotEntered => "an entered friction normal is published as entered",
            Self::NormalNotSourceForce => "a derived friction normal is its source's own force",
            Self::NormalSourceAbsent => "a derived friction normal's source is a support of the case",
            Self::NormalUnpublished => "a friction support's normal is published",
            Self::StateNotOfClass => "a support's state is one its class has",
            Self::NodeOutOfBalance => "the forces published at a node sum to the node's reaction total",
            Self::GroupInfeasible => "the published states admit forces that sum to the node's reaction total",
            Self::NotFinite => "every judged fact is published and finite",
            Self::StateUnknown => "a published nonlinear support has a known state",
            Self::HolderOnFreeRow => "an active or sticking support is on a degree of freedom the solve fixed",
            Self::ForceRowsDisagree => "every published row of a support's own force states the same force",
            Self::TotalNotFormable => "a group's reaction total can be formed",
        }
    }
    /// Whether a held-status solve keeps the law for a support its report names.
    pub fn accounting(self) -> bool {
        matches!(
            self,
            Self::ReleasedCarriesForce
                | Self::NodeOutOfBalance
                | Self::NormalNotEntered
                | Self::NormalNotSourceForce
                | Self::NormalSourceAbsent
                | Self::NormalUnpublished
                | Self::StateNotOfClass
                | Self::NotFinite
                | Self::StateUnknown
                | Self::ForceRowsDisagree
                | Self::TotalNotFormable
        )
    }
}

/// What a finding states as published.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    Force,
    Displacement,
    Slip,
    Normal,
    StateCode,
    SumOfForces,
    ReactionTotal,
    /// A model value the law reads (a clearance, coefficient or entered normal).
    Model,
    /// The free-row bound of its degree of freedom.
    RowBound,
}

impl Quantity {
    fn text(self) -> &'static str {
        match self {
            Self::Force => "force",
            Self::Displacement => "displacement from its ground",
            Self::Slip => "slip",
            Self::Normal => "normal",
            Self::StateCode => "state code",
            Self::SumOfForces => "sum of forces",
            Self::ReactionTotal => "reaction total",
            Self::Model => "model value",
            Self::RowBound => "free-row bound",
        }
    }
}

/// The units a finding's numbers are in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Newton,
    NewtonMetre,
    Millimetre,
    Radian,
    Code,
}

impl Unit {
    fn text(self) -> &'static str {
        match self {
            Self::Newton => "N",
            Self::NewtonMetre => "N*m",
            Self::Millimetre => "mm",
            Self::Radian => "rad",
            Self::Code => "",
        }
    }
}

/// The bound a published value is held to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bound {
    Value(f64),
    Interval(f64, f64),
    /// The state codes a class has.
    Codes(&'static str),
}

/// Whose law it is.
#[derive(Debug, Clone, PartialEq)]
pub enum Subject<'a> {
    Support { id: &'a str, kind: Kind<'a>, dof: Dof, node: &'a str },
    Group { members: Vec<&'a str>, dof: Dof, node: &'a str },
}

/// One broken law.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding<'a> {
    pub law: Law,
    pub subject: Subject<'a>,
    /// The published state; `None` for a group.
    pub state: Option<State>,
    pub quantity: Quantity,
    pub published: f64,
    pub bound: Bound,
    pub tolerance: f64,
    pub unit: Unit,
}

fn force_unit(dof: Dof) -> Unit {
    if dof.translational() {
        Unit::Newton
    } else {
        Unit::NewtonMetre
    }
}

fn motion_unit(dof: Dof) -> Unit {
    if dof.translational() {
        Unit::Millimetre
    } else {
        Unit::Radian
    }
}

/// Whether a group whose total cannot be formed is refused in an ordinary solve
/// (DEL-04-07/REQ-014: what the check cannot judge is refused, never passed). A
/// held-status solve's group without a formable total is not judged.
pub const REFUSE_UNFORMABLE: bool = true;

/// A friction support's capacity, its coefficient times the magnitude of its
/// normal (DEL-04-04's friction law); the one definition every law uses.
pub fn capacity(coefficient: f64, normal: f64) -> f64 {
    (coefficient * normal).abs()
}

/// Whether a force strictly opposes a slip: their signs compared, never their
/// product, so the smallest slip of either sign is judged as any other.
fn opposes(force: f64, slip: f64) -> bool {
    (force < 0.0 && slip > 0.0) || (force > 0.0 && slip < 0.0)
}

/// Every law each published support of the case breaks, in support order, then
/// each group's, in the order of the first support of each group. Every test is
/// written as the condition that holds, negated, so that a fact that is not a
/// number (NaN) fails it even where [`Law::NotFinite`] did not name it first.
pub fn check<'a>(case: &Case<'a>) -> Vec<Finding<'a>> {
    let mut scale = case.scale;
    for s in &case.supports {
        match s.kind {
            Kind::Friction { coefficient, .. } => {
                if let Some(n) = s.normal {
                    scale.admit("N", capacity(coefficient, n));
                }
            }
            Kind::Gap { clearance, .. } => scale.admit(motion_unit(s.dof).text(), clearance),
            _ => {}
        }
    }
    let tol_force = |dof: Dof| RELATIVE * if dof.translational() { scale.force } else { scale.moment };
    let tol_normal = RELATIVE * scale.force;
    let tol_motion = |dof: Dof| RELATIVE * if dof.translational() { scale.translation } else { scale.rotation };
    let mut out = Vec::new();
    // Supports with a fact that is not finite: named once, then not judged further.
    let mut unjudged: Vec<&str> = Vec::new();
    for s in &case.supports {
        let subject = Subject::Support { id: s.id, kind: s.kind, dof: s.dof, node: s.node };
        let tf = tol_force(s.dof);
        let tu = tol_motion(s.dof);
        let mut push = |law: Law, quantity: Quantity, published: f64, bound: Bound, tolerance: f64, unit: Unit| {
            if s.held_against_solution && !law.accounting() {
                return;
            }
            out.push(Finding { law, subject: subject.clone(), state: Some(s.state), quantity, published, bound, tolerance, unit });
        };
        // Every fact the laws read must be a finite number (accounting).
        let (model_value, model_unit) = match s.kind {
            Kind::Gap { clearance, .. } => (clearance, motion_unit(s.dof)),
            Kind::Friction { coefficient, normal } => match normal {
                Normal::Entered(entered) if !entered.is_finite() => (entered, Unit::Newton),
                Normal::Linear { published: Some(r), .. } if !r.is_finite() => (r, Unit::Newton),
                _ => (coefficient, Unit::Code),
            },
            _ => (0.0, Unit::Code),
        };
        let facts = [
            (Quantity::Displacement, s.delta, motion_unit(s.dof)),
            (Quantity::Force, s.force.unwrap_or(0.0), force_unit(s.dof)),
            (Quantity::Normal, s.normal.unwrap_or(0.0), Unit::Newton),
            (Quantity::Model, model_value, model_unit),
            (Quantity::RowBound, s.free_row_bound.unwrap_or(0.0), force_unit(s.dof)),
        ];
        if let Some((quantity, value, unit)) = facts.into_iter().find(|(_, v, _)| !v.is_finite()) {
            push(Law::NotFinite, quantity, value, Bound::Codes("a finite number"), 0.0, unit);
            unjudged.push(s.id);
            continue;
        }
        if s.state == State::Unknown {
            push(Law::StateUnknown, Quantity::StateCode, f64::NAN, Bound::Codes("0, 1, 2 or 3"), 0.0, Unit::Code);
            unjudged.push(s.id);
            continue;
        }
        let friction = matches!(s.kind, Kind::Friction { .. });
        let of_class = match s.state {
            State::Inactive => true,
            State::Active => !friction,
            State::Sticking | State::Sliding => friction,
            State::Unknown => false,
        };
        if !of_class {
            let code = match s.state {
                State::Inactive => 0.0,
                State::Active => 1.0,
                State::Sticking => 2.0,
                State::Sliding => 3.0,
                State::Unknown => f64::NAN,
            };
            push(Law::StateNotOfClass, Quantity::StateCode, code, Bound::Codes(if friction { "0, 2 or 3" } else { "0 or 1" }), 0.0, Unit::Code);
            continue;
        }
        // A holder fixes its degree of freedom: the final solve cannot have left it free.
        if matches!(s.state, State::Active | State::Sticking) {
            if let Some(bound) = s.free_row_bound {
                push(Law::HolderOnFreeRow, Quantity::RowBound, bound, Bound::Codes("a fixed degree of freedom"), 0.0, force_unit(s.dof));
            }
        }
        // Every further published row of its own force states the same force (accounting).
        for r in case.restated.iter().filter(|r| r.support == s.id) {
            let agrees = s.force.is_some_and(|f| (r.force - f).abs() <= tf);
            if !agrees {
                push(Law::ForceRowsDisagree, Quantity::Force, r.force, Bound::Value(s.force.unwrap_or(f64::NAN)), tf, force_unit(s.dof));
            }
        }
        if s.state == State::Inactive {
            // A released support on a free row: its force is that row's residual.
            let tr = tf.max(s.free_row_bound.unwrap_or(0.0));
            if let Some(f) = s.force {
                if !(f.abs() <= tr) {
                    push(Law::ReleasedCarriesForce, Quantity::Force, f, Bound::Value(0.0), tr, force_unit(s.dof));
                }
            }
        }
        match s.kind {
            Kind::OneWay(sense) | Kind::LiftOff(sense) => {
                let sigma = sense.sigma();
                if s.state == State::Active {
                    if !(s.delta.abs() <= tu) {
                        push(Law::ActiveNotAtSeat, Quantity::Displacement, s.delta, Bound::Value(0.0), tu, motion_unit(s.dof));
                    }
                    if let Some(f) = s.force {
                        if !(sigma * f >= -tf) {
                            push(Law::StopPulls, Quantity::Force, f, Bound::Value(0.0), tf, force_unit(s.dof));
                        }
                    }
                } else if !(sigma * s.delta >= -tu) {
                    push(Law::ReleasedPenetrates, Quantity::Displacement, s.delta, Bound::Value(0.0), tu, motion_unit(s.dof));
                }
            }
            Kind::Gap { sense, clearance } => {
                let sigma = sense.sigma();
                if s.state == State::Active {
                    if !((sigma * s.delta - clearance).abs() <= tu) {
                        push(Law::GapClosedNotAtClearance, Quantity::Displacement, s.delta, Bound::Value(sigma * clearance), tu, motion_unit(s.dof));
                    }
                    if let Some(f) = s.force {
                        if !(sigma * f <= tf) {
                            push(Law::GapClosedPulls, Quantity::Force, f, Bound::Value(0.0), tf, force_unit(s.dof));
                        }
                    }
                } else if !(sigma * s.delta <= clearance + tu) {
                    push(Law::GapOpenPastClearance, Quantity::Displacement, s.delta, Bound::Value(sigma * clearance), tu, motion_unit(s.dof));
                }
            }
            Kind::Friction { coefficient, normal } => {
                // The normal (accounting).
                match normal {
                    Normal::Entered(entered) => {
                        if let Some(n) = s.normal {
                            if !((n - entered).abs() <= tol_normal) {
                                push(Law::NormalNotEntered, Quantity::Normal, n, Bound::Value(entered), tol_normal, Unit::Newton);
                            }
                        }
                    }
                    Normal::Bearing(source) => match case.supports.iter().find(|x| x.id == source) {
                        None => {
                            push(Law::NormalSourceAbsent, Quantity::Normal, s.normal.unwrap_or(f64::NAN), Bound::Value(0.0), tol_normal, Unit::Newton);
                        }
                        Some(src) => {
                            let sigma_s = match src.kind {
                                Kind::OneWay(sense) | Kind::LiftOff(sense) => Some(sense.sigma()),
                                _ => None,
                            };
                            let expected = match (sigma_s, src.state, src.force) {
                                (Some(_), State::Inactive, _) => Some(0.0),
                                (Some(sg), State::Active, Some(f)) => Some((sg * f).max(0.0)),
                                _ => None,
                            };
                            if let (Some(n), Some(e)) = (s.normal, expected) {
                                if !((n - e).abs() <= tol_normal) {
                                    push(Law::NormalNotSourceForce, Quantity::Normal, n, Bound::Value(e), tol_normal, Unit::Newton);
                                }
                            }
                        }
                    },
                    Normal::Linear { published, .. } => {
                        if let (Some(n), Some(r)) = (s.normal, published) {
                            if !((n - r.abs()).abs() <= tol_normal) {
                                push(Law::NormalNotSourceForce, Quantity::Normal, n, Bound::Value(r.abs()), tol_normal, Unit::Newton);
                            }
                        }
                    }
                }
                let Some(n) = s.normal else {
                    // A held-status solve publishes no derived normal by design; an
                    // ordinary solve's friction support is judged on its normal.
                    if !case.held {
                        push(Law::NormalUnpublished, Quantity::Normal, f64::NAN, Bound::Codes("a published normal row"), 0.0, Unit::Newton);
                    }
                    continue;
                };
                let capacity = capacity(coefficient, n);
                match s.state {
                    State::Inactive => {
                        if !(n <= tol_normal) {
                            push(Law::FrictionInactiveWithNormal, Quantity::Normal, n, Bound::Value(0.0), tol_normal, Unit::Newton);
                        }
                    }
                    State::Sticking => {
                        if !(s.delta.abs() <= tu) {
                            push(Law::StickingSlipped, Quantity::Slip, s.delta, Bound::Value(0.0), tu, motion_unit(s.dof));
                        }
                        if let Some(f) = s.force {
                            if !(f.abs() <= capacity + tf) {
                                push(Law::StickingBeyondCapacity, Quantity::Force, f, Bound::Value(capacity), tf, force_unit(s.dof));
                            }
                        }
                    }
                    State::Sliding => {
                        if capacity > 0.0 && !(s.delta != 0.0) {
                            push(Law::SlidingWithoutSlip, Quantity::Slip, s.delta, Bound::Value(0.0), 0.0, motion_unit(s.dof));
                        }
                        if let Some(f) = s.force {
                            if !((f.abs() - capacity).abs() <= tf) {
                                push(Law::SlidingNotAtCapacity, Quantity::Force, f, Bound::Value(capacity), tf, force_unit(s.dof));
                            }
                            if !(f.abs() <= tf) && !opposes(f, s.delta) {
                                push(Law::SlidingWithSlip, Quantity::Force, f, Bound::Value(s.delta), tf, force_unit(s.dof));
                            }
                        }
                    }
                    State::Active | State::Unknown => {}
                }
            }
        }
    }
    // Every restated force names a published support of the case (accounting).
    for r in &case.restated {
        if !case.supports.iter().any(|s| s.id == r.support) {
            out.push(Finding {
                law: Law::ForceRowsDisagree,
                subject: Subject::Group { members: vec![r.support], dof: Dof::Ux, node: "" },
                state: None,
                quantity: Quantity::Force,
                published: r.force,
                bound: Bound::Codes("a published support"),
                tolerance: 0.0,
                unit: Unit::Newton,
            });
        }
    }
    // Groups, in the order of their first support.
    let mut groups: Vec<(&str, Dof, Vec<&Support<'a>>)> = Vec::new();
    for s in &case.supports {
        match groups.iter_mut().find(|(n, d, _)| *n == s.node && *d == s.dof) {
            Some((_, _, members)) => members.push(s),
            None => groups.push((s.node, s.dof, vec![s])),
        }
    }
    for (node, dof, members) in groups {
        let tf = tol_force(dof);
        let subject = Subject::Group { members: members.iter().map(|m| m.id).collect(), dof, node };
        // A caller that forms no total for a group (a reader today) judges no group
        // law there; the producer's gate gives every group a total or `NotFormable`.
        let total = match case.totals.iter().find(|t| t.node == node && t.dof == dof).map(|t| t.total) {
            None => continue,
            Some(Total::Formed(v)) => v,
            Some(Total::NotFormable) => {
                if REFUSE_UNFORMABLE && !case.held {
                    out.push(Finding { law: Law::TotalNotFormable, subject, state: None, quantity: Quantity::ReactionTotal, published: f64::NAN, bound: Bound::Codes("a formable total"), tolerance: 0.0, unit: force_unit(dof) });
                }
                continue;
            }
        };
        if !total.is_finite() {
            out.push(Finding { law: Law::NotFinite, subject, state: None, quantity: Quantity::ReactionTotal, published: total, bound: Bound::Codes("a finite number"), tolerance: 0.0, unit: force_unit(dof) });
            continue;
        }
        // A member already named as not judgeable leaves its group unjudged.
        if members.iter().any(|m| unjudged.contains(&m.id)) {
            continue;
        }
        // On a row the final solve left free, with no member published active or
        // sticking, the total and the published forces are that row's residual (with
        // any sliding force): the row's stated bound holds there. Elsewhere the case scale.
        let holder = members.iter().any(|m| matches!(m.state, State::Active | State::Sticking));
        let tb = if holder { tf } else { members.iter().filter_map(|m| m.free_row_bound).fold(tf, f64::max) };
        if members.iter().all(|m| m.force.is_some()) {
            let sum: f64 = members.iter().map(|m| m.force.unwrap_or(0.0)).sum();
            if !((sum - total).abs() <= tb) {
                out.push(Finding { law: Law::NodeOutOfBalance, subject: subject.clone(), state: None, quantity: Quantity::SumOfForces, published: sum, bound: Bound::Value(total), tolerance: tb, unit: force_unit(dof) });
            }
        }
        let (mut lo, mut hi) = (0.0_f64, 0.0_f64);
        for m in &members {
            let (a, b) = admissible_set(m);
            lo += a;
            hi += b;
        }
        if !(total >= lo - tb && total <= hi + tb) {
            out.push(Finding { law: Law::GroupInfeasible, subject, state: None, quantity: Quantity::ReactionTotal, published: total, bound: Bound::Interval(lo, hi), tolerance: tb, unit: force_unit(dof) });
        }
    }
    out
}

/// A member's admissible force set in its published state (module docs, the
/// group law).
fn admissible_set(m: &Support<'_>) -> (f64, f64) {
    const INF: f64 = f64::INFINITY;
    if m.state == State::Inactive {
        return (0.0, 0.0);
    }
    if m.held_against_solution {
        return (-INF, INF);
    }
    match (m.kind, m.state) {
        (Kind::OneWay(sense) | Kind::LiftOff(sense), State::Active) => match sense {
            Sense::Positive => (0.0, INF),
            Sense::Negative => (-INF, 0.0),
        },
        (Kind::Gap { sense, .. }, State::Active) => match sense {
            Sense::Positive => (-INF, 0.0),
            Sense::Negative => (0.0, INF),
        },
        (Kind::Friction { coefficient, .. }, State::Sticking | State::Sliding) => {
            // A normal that is not published bounds nothing.
            let Some(normal) = m.normal else {
                return (-INF, INF);
            };
            let capacity = capacity(coefficient, normal);
            if m.state == State::Sliding && m.delta != 0.0 {
                let force = -capacity.copysign(m.delta);
                (force, force)
            } else {
                (-capacity, capacity)
            }
        }
        // A state not of its class: [`Law::StateNotOfClass`] names it; no set.
        _ => (-INF, INF),
    }
}

/// `text` cut to at most [`ID_BYTES`] bytes (module docs).
pub fn clip(text: &str) -> std::borrow::Cow<'_, str> {
    if text.len() <= ID_BYTES {
        return text.into();
    }
    let mut end = ID_BYTES - 3;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &text[..end]).into()
}

/// `value` to `digits` significant figures for a person: plain decimal, trailing
/// zeros dropped, where the rounded exponent `e` has `-4 <= e < digits`, else
/// exponent form with every digit kept (`1.0e-6`); zero as `0`; an infinite
/// bound as `inf` or `-inf`. Only the message rounds: every verdict is taken on
/// the full value.
fn rounded(value: f64, digits: usize) -> String {
    if value.is_nan() {
        return "none".to_string();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    if !value.is_finite() {
        return format!("{value}");
    }
    let exponent_form = format!("{:.*e}", digits - 1, value);
    let exponent: i32 = exponent_form.rsplit('e').next().and_then(|e| e.parse().ok()).unwrap_or(0);
    if (-4..digits as i32).contains(&exponent) {
        let decimals = (digits as i32 - 1 - exponent).max(0) as usize;
        let plain = format!("{value:.decimals$}");
        if plain.contains('.') {
            plain.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            plain
        }
    } else {
        exponent_form
    }
}

fn number(value: f64) -> String {
    rounded(value, 6)
}

fn tolerance_text(value: f64) -> String {
    rounded(value, 2)
}

fn kind_text(kind: &Kind<'_>) -> &'static str {
    match kind {
        Kind::OneWay(Sense::Positive) => "one-way support bearing on a positive reaction",
        Kind::OneWay(Sense::Negative) => "one-way support bearing on a negative reaction",
        Kind::LiftOff(Sense::Positive) => "lift-off support in contact on a positive reaction",
        Kind::LiftOff(Sense::Negative) => "lift-off support in contact on a negative reaction",
        Kind::Gap { sense: Sense::Positive, .. } => "gap closing on a positive displacement",
        Kind::Gap { sense: Sense::Negative, .. } => "gap closing on a negative displacement",
        Kind::Friction { .. } => "friction support",
    }
}

/// The diagnostic message of a refused case: the case, the first finding in
/// full and the number of further findings; at most [`MESSAGE_BOUND`] bytes. The
/// published value and the bound are printed to six significant figures and the
/// tolerance to two ([`rounded`]); the verdict was taken on the full values, so a
/// refused value can print equal to its bound.
pub fn message(case: &str, first: &Finding<'_>, further: usize) -> String {
    message_ending(case, first, further, "No result of this document is published.")
}

/// [`message`] with its last sentence for a held-status solve, whose finding
/// withholds the combination it serves while the document's own cases publish.
pub fn message_held(case: &str, first: &Finding<'_>, further: usize) -> String {
    message_ending(case, first, further, "The combination it serves is withheld")
}

fn message_ending(case: &str, first: &Finding<'_>, further: usize, ending: &str) -> String {
    let subject = match &first.subject {
        Subject::Support { id, kind, dof, node } => {
            format!("nonlinear support {} ({}, {} at node {})", clip(id), kind_text(kind), dof.token(), clip(node))
        }
        Subject::Group { members, dof, node } => format!(
            "the nonlinear supports sharing {} at node {} (first {})",
            dof.token(),
            clip(node),
            clip(members.first().copied().unwrap_or(""))
        ),
    };
    let published_as = match first.state {
        Some(state) => format!("is published {}", state.token()),
        None => "are published as a group".to_string(),
    };
    let unit = first.unit.text();
    let bound = match first.bound {
        Bound::Value(v) => number(v),
        Bound::Interval(lo, hi) => format!("[{}, {}]", number(lo), number(hi)),
        Bound::Codes(codes) => codes.to_string(),
    };
    format!(
        "Load case {}: {subject} {published_as}; {}: published {} {} {unit} against {bound} {unit}, tolerance {} {unit}. Further findings in this case: {further}. {ending}",
        clip(case),
        first.law.sentence(),
        first.quantity.text(),
        number(first.published),
        tolerance_text(first.tolerance),
    )
}

/// The diagnostic's references: the case, then every support the findings name
/// and every node, each once, in the order the findings name them.
pub fn references(case: &str, findings: &[Finding<'_>]) -> Vec<String> {
    let mut supports: Vec<&str> = Vec::new();
    let mut nodes: Vec<&str> = Vec::new();
    for f in findings {
        let (ids, node): (Vec<&str>, &str) = match &f.subject {
            Subject::Support { id, node, .. } => (vec![*id], node),
            Subject::Group { members, node, .. } => (members.clone(), node),
        };
        for id in ids {
            if !supports.contains(&id) {
                supports.push(id);
            }
        }
        if !nodes.contains(&node) {
            nodes.push(node);
        }
    }
    std::iter::once(case).chain(supports).chain(nodes).map(str::to_string).collect()
}

#[cfg(test)]
mod tests;

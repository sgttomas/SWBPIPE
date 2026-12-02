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
//! code; its published displacement at its DOF and, where the case moves its
//! ground, the moved ground and the published relative displacement, in mm or
//! rad (its slip or separation `delta` is the relative row, or in a held-status
//! solve, which publishes none, the displacement less the ground); its own force
//! as published at its DOF, support on pipe, in N or N·m, and its action component
//! there, unless the route withholds its force (the pressure-free route withholds
//! every reaction and action row of a support whose own record also rigidly
//! restrains a degree of freedom a spring or hanger acts on, DEL-04-04; supports
//! that share a degree of freedom publish each their own force on both routes: a
//! withheld force is not judged as a row, but the states at its degree of freedom
//! are judged against the node total, below); a friction support's published normal; whether a held-status solve's
//! report names the support as held against its own solution; the free-row bound
//! of its DOF where the final solve left it free; and the DOFs its own record
//! restrains rigidly.
//!
//! **Reading the facts.** Every fact is given as the caller read it ([`Read`]):
//! not there, once, or more than once; the caller counts and never supplies a
//! value of its own. [`FACTS`] lists every fact a law reads, once; [`need`] states
//! which a support of each kind needs in which solve (required, optional with a
//! stated meaning for its absence, or not read), and [`obtain`] is the one way a
//! law reads one: a required fact that is absent, or any fact that is not finite
//! or is stated more than once, cannot be judged and is a finding that names it
//! ([`Law::NotFinite`]; an absent state is [`Law::StateUnknown`], an absent
//! friction normal [`Law::NormalUnpublished`], an absent total
//! [`Law::TotalNotFormable`]). The optional facts: the moved ground (absent: the
//! ground does not move, and no relative row is read), the free-row bound
//! (absent: the DOF is no free row), a held-status solve's friction normal
//! (absent: the entered normal, or none for a derived one) and a held-status
//! solve's total.
//!
//! **A source whose force the route withholds.** A derived normal is compared
//! with its source's force; where the route withholds that force, with the
//! reaction total at the source's degree of freedom, where the source is the only
//! support whose force is in that total. That is decided from the model (the third
//! list: [`Case::holders`], the model's rigid restraints, and the case's nonlinear
//! supports), never from which rows are published: every other support there acts
//! through the stiffness or the loads (a spring, a variable spring hanger, a
//! constant-effort support). A linear source ([`Normal::Linear`] `withheld`) is
//! always compared with that total on its column's tolerance: it is the only
//! support whose force is in that row's total, because validation refuses a second
//! rigid support (`SUPPORT_INPUT_INVALID`, a repeated restrained degree of freedom)
//! or a nonlinear support (`SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT`) on its degree of
//! freedom, and a spring, a variable spring hanger or a constant-effort support there
//! acts through the stiffness or the loads. Where the law's input has a second holder
//! all the same, or no total (unreachable through the model build today), the normal
//! cannot be judged and is refused. A one-way or lift-off source published active
//! whose force the route withholds is compared with its group's total less what
//! every other member carries, each within its own admitted tolerance: a published
//! force as published; a withheld member's determined share (a released member's
//! 0, a sliding member's 0 where its capacity is zero, a slipped slider's point);
//! a slipped derived normal's slider may miss its point by the capacity fraction of
//! its capacity, as in the group's set, so the normal is compared with the interval
//! the law gives over that share. Where
//! another member that holds shares the degree of freedom, its share is not
//! determined (REQ-014's stated limit): its state and its group's feasibility are
//! judged.
//!
//! **Where a row belongs** ([`belongs`]). Every published row that names a
//! nonlinear support is one its kind publishes: its state, displacement and force
//! rows at its own DOF (no force row where the route withholds its force); a
//! relative row only where the case moves its ground; an entered normal row only
//! for friction with an entered normal, a derived one only for friction with a
//! derived normal; and action components only at its own DOF and the DOFs its
//! record restrains, any other component being exactly no force (a structural
//! zero has no rounding, so no tolerance is taken). A row that does not belong, or that names no nonlinear support of
//! the case, is a finding ([`Law::RowOutOfPlace`]).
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
//!   when `|F| > tolF` ([`Law::SlidingWithSlip`]). Sticking or sliding needs a
//!   bearing normal, `N > 0` on the published number, whatever its source
//!   ([`Law::FrictionWithoutBearingNormal`]; strictly above zero, the solve's own
//!   test: it gives no sticking or sliding label at a normal of exactly zero, and a
//!   normal a hair above zero bears). With a bearing normal and a coefficient of
//!   zero (`muN = 0`) it is admitted with zero force (within `tolF`);
//! - the group at a node and degree of freedom: the node total lies in the sum
//!   of the members' admissible force sets, widened by `tolF`
//!   ([`Law::GroupInfeasible`]). A member's set follows its state: `{0}`
//!   released; `[0, ∞)·sigma` an active one-way or lift-off support;
//!   `(−∞, 0]·sigma` a closed gap; `[−muN, muN]` sticking; `{−sign(delta)·muN}`
//!   sliding, widened by `phi·muN` on each side where the normal is derived (the
//!   same term its own law admits; Tolerance), and `[−muN, muN]` at zero slip;
//!   `(−∞, ∞)` for friction whose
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
//! A friction normal taken from a gap or a friction support, or from a support that
//! acts through the stiffness or the loads (a spring, a spring hanger, a variable
//! spring hanger, a constant-effort support or a snubber, whose reaction at its
//! degree of freedom is not its force), is refused at model validation
//! (`NONLINEAR_FRICTION_NORMAL_SOURCE_INVALID`, `core/product_physics`
//! `derived_friction_normal_source`, pinned by `friction_one_way_normal_source.rs`
//! `the_remaining_normal_sources_are_refused_by_name` and `tests/support_law_gate.rs`
//! `a_friction_normal_is_drawn_only_from_a_rigid_or_bearing_source`), so no such case
//! is ever published and no law is stated for it.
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
//! A sliding support's force against its capacity takes the same form: the larger
//! of `tolF` and a term in the capacity, `phi·muN`, where `phi` is the case's
//! [`Case::capacity_fraction`] (DEL-04-04, Convergence, states the number and its
//! reason). For a derived normal the term is `phi·muN` itself
//! ([`derived_capacity_tolerance`]); no row bound enters it. For an entered normal on
//! a free row the term is the smaller of that row's `B` and `phi·muN`
//! ([`entered_capacity_tolerance`]): a published sliding force that far from its
//! capacity is not the friction law's answer to anyone who will use the row. Off a
//! free row an entered normal's term is `tolF` alone. Never below `tolF`, so a
//! frictionless slider keeps `tolF`.
//!
//! **Where `phi` lives.** This module declares no such number. `phi` is
//! `open_pipe_stress_nonlinear_integration::SLIDING_FORCE_CAPACITY_FRACTION`, the
//! one constant by which the solve's own convergence test judges a sliding force.
//! The producer's gate passes it in as a required field of [`Case`], so that the
//! check and the solve read one number, and so that a reporting crate need not
//! depend on the solver. Do not declare it here.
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
    /// An entered normal, in N (model).
    Entered(Read),
    /// A one-way or lift-off support of the same case, by id.
    Bearing(&'a str),
    /// A linear support's restrained DOF `dof`: its published component there, in
    /// N; where the route withholds the source's force (`withheld`), the reaction
    /// total at that DOF, where the model's third list makes the source the only
    /// support whose force is in it ([`check`]).
    Linear { source: &'a str, dof: Dof, published: Read, withheld: bool },
}

/// A nonlinear support's class, with what defines its law (model).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind<'a> {
    /// Bears on a reaction of this sense.
    OneWay(Sense),
    /// In contact on a reaction of this sense.
    LiftOff(Sense),
    /// Closes on a displacement of this sense at this clearance (mm or rad, >= 0).
    Gap { sense: Sense, clearance: Read },
    /// Coefficient and normal source.
    Friction { coefficient: Read, normal: Normal<'a> },
}

/// A published state (`nonlinear_support_active_set_state_code` 0 to 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Inactive,
    Active,
    Sticking,
    Sliding,
    /// A published code that is none of 0 to 3.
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
    /// The published code of a state (`Unknown` has none: NaN).
    pub fn code(self) -> f64 {
        match self {
            Self::Inactive => 0.0,
            Self::Active => 1.0,
            Self::Sticking => 2.0,
            Self::Sliding => 3.0,
            Self::Unknown => f64::NAN,
        }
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

/// How a caller found one judged fact: not there, once, or more than once (a
/// repeated row, or two records of one input). The caller only counts; what the
/// law makes of it is [`obtain`]'s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Read {
    Absent,
    One(f64),
    Several(usize),
}

impl Read {
    /// The read of every value that states one fact.
    pub fn of(values: impl IntoIterator<Item = f64>) -> Self {
        let mut values = values.into_iter();
        match values.next() {
            None => Self::Absent,
            Some(first) => match values.count() {
                0 => Self::One(first),
                more => Self::Several(more + 1),
            },
        }
    }
    /// The value where exactly one is published (finite or not).
    pub fn one(self) -> Option<f64> {
        match self {
            Self::One(value) => Some(value),
            Self::Absent | Self::Several(_) => None,
        }
    }
}

/// Every fact a law reads (module docs, "Reading the facts"). The one list:
/// [`check`] obtains each through [`obtain`] as [`need`] states, the producer's
/// gate reads each through one function, and the tests' table is generated from
/// it, so a fact added here without a way to read it fails a test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fact {
    /// The published state code (a held-status solve: the held state).
    State,
    /// The published absolute displacement at the DOF.
    Displacement,
    /// The node's own published displacement row at the support's DOF (an ordinary
    /// solve: a second statement of the displacement).
    NodalDisplacement,
    /// The case's moved ground of the support (absent where it does not move); read
    /// before the relative row, whose need it decides.
    Ground,
    /// The moved ground as the exact route's load-state record publishes it (the
    /// envelope's contract evidence, formed before the gate): a second statement of
    /// the ground.
    PublishedGround,
    /// The published displacement less the moved ground (where the case moves it).
    Relative,
    /// The support's own force row (a held-status solve: its action component).
    Force,
    /// The support's own action component at its DOF, restating its force.
    Component,
    /// A friction support's published normal.
    Normal,
    /// A friction support's coefficient (model).
    Coefficient,
    /// A friction support's entered normal (model).
    EnteredNormal,
    /// The published component of a linear support a derived normal names.
    SourceComponent,
    /// A gap's clearance (model).
    Clearance,
    /// The free-row bound of the support's DOF (absent where the row is not free).
    RowBound,
    /// A group's reaction total.
    Total,
    /// The final solve's free-row report.
    FreeRowReport,
}

/// [`Fact`]'s every variant, once.
pub const FACTS: [Fact; 16] = [
    Fact::State,
    Fact::Displacement,
    Fact::NodalDisplacement,
    Fact::Ground,
    Fact::PublishedGround,
    Fact::Relative,
    Fact::Force,
    Fact::Component,
    Fact::Normal,
    Fact::Coefficient,
    Fact::EnteredNormal,
    Fact::SourceComponent,
    Fact::Clearance,
    Fact::RowBound,
    Fact::Total,
    Fact::FreeRowReport,
];

impl Fact {
    /// The fact named in a message.
    pub fn text(self) -> &'static str {
        match self {
            Self::State => "state code",
            Self::Displacement => "displacement row",
            Self::NodalDisplacement => "node's displacement row",
            Self::Relative => "relative displacement row",
            Self::Ground => "moved ground",
            Self::PublishedGround => "published ground motion",
            Self::Force => "force row",
            Self::Component => "action component at its DOF",
            Self::Normal => "friction normal row",
            Self::Coefficient => "friction coefficient",
            Self::EnteredNormal => "entered normal",
            Self::SourceComponent => "normal source's component",
            Self::Clearance => "clearance",
            Self::RowBound => "free-row bound",
            Self::Total => "reaction total",
            Self::FreeRowReport => "free-row report's row count",
        }
    }
    fn unit(self, dof: Dof) -> Unit {
        match self {
            Self::State | Self::Coefficient | Self::FreeRowReport => Unit::Code,
            Self::Displacement | Self::NodalDisplacement | Self::Relative | Self::Ground | Self::PublishedGround | Self::Clearance => motion_unit(dof),
            Self::Force | Self::Component | Self::RowBound | Self::Total => force_unit(dof),
            Self::Normal | Self::EnteredNormal | Self::SourceComponent => Unit::Newton,
        }
    }
}

/// What a law needs of a fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// Published once and finite, or the support is refused.
    Required,
    /// May be absent (its absence has a meaning the law states); if published, once and finite.
    Optional,
    /// Not read for this support or in this solve.
    NotRead,
}

/// Why a fact cannot be judged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fault {
    Absent,
    NotFinite(f64),
    Several(usize),
}

/// What the laws need of `fact` for support `s` (module docs, "Reading the
/// facts"): the one statement of which facts each kind has, in which solve.
pub fn need(fact: Fact, s: &Support<'_>, held: bool) -> Need {
    let required = |yes: bool| if yes { Need::Required } else { Need::NotRead };
    match fact {
        Fact::State | Fact::Displacement => Need::Required,
        // A held-status solve's displacement is the node's row itself.
        Fact::NodalDisplacement => required(!held),
        // An ordinary solve publishes a relative row exactly where the case moves
        // the ground; a held-status solve publishes none (its delta is the
        // displacement less the ground).
        Fact::Relative => required(!held && s.ground != Read::Absent),
        Fact::Ground => Need::Optional,
        // Where the route publishes the ground, it is published for a moved one.
        Fact::PublishedGround => match (s.ground_published, s.ground) {
            (false, _) => Need::NotRead,
            (true, Read::Absent) => Need::Optional,
            (true, _) => Need::Required,
        },
        Fact::Force => required(!s.withheld),
        Fact::Component => required(!s.withheld && !held),
        Fact::Normal => match (s.kind, held) {
            (Kind::Friction { .. }, false) => Need::Required,
            // A held-status solve publishes no derived normal; an entered one is the model's.
            (Kind::Friction { .. }, true) => Need::Optional,
            (Kind::OneWay(_) | Kind::LiftOff(_) | Kind::Gap { .. }, _) => Need::NotRead,
        },
        Fact::Coefficient => required(matches!(s.kind, Kind::Friction { .. })),
        Fact::EnteredNormal => required(matches!(s.kind, Kind::Friction { normal: Normal::Entered(_), .. })),
        Fact::SourceComponent => required(matches!(s.kind, Kind::Friction { normal: Normal::Linear { withheld: false, .. }, .. })),
        Fact::Clearance => required(matches!(s.kind, Kind::Gap { .. })),
        Fact::RowBound => Need::Optional,
        Fact::Total | Fact::FreeRowReport => Need::NotRead,
    }
}

/// What the laws need of a group's or the case's fact ([`Fact::Total`],
/// [`Fact::FreeRowReport`]); a support's fact is not read here.
pub fn need_of_case(fact: Fact, held: bool) -> Need {
    match fact {
        // A held-status solve's group without a formable total is not judged.
        Fact::Total => {
            if REFUSE_UNFORMABLE && !held {
                Need::Required
            } else {
                Need::Optional
            }
        }
        Fact::FreeRowReport => Need::Required,
        Fact::State
        | Fact::Displacement
        | Fact::NodalDisplacement
        | Fact::Relative
        | Fact::Ground
        | Fact::PublishedGround
        | Fact::Force
        | Fact::Component
        | Fact::Normal
        | Fact::Coefficient
        | Fact::EnteredNormal
        | Fact::SourceComponent
        | Fact::Clearance
        | Fact::RowBound => Need::NotRead,
    }
}

/// The one way a law reads a fact: its value; `None` where the fact is not read,
/// or may be absent and is; or why it cannot be judged.
pub fn obtain(read: Read, need: Need) -> Result<Option<f64>, Fault> {
    match (need, read) {
        (Need::NotRead, _) | (Need::Optional, Read::Absent) => Ok(None),
        (Need::Required, Read::Absent) => Err(Fault::Absent),
        (Need::Required | Need::Optional, Read::One(value)) if value.is_finite() => Ok(Some(value)),
        (Need::Required | Need::Optional, Read::One(value)) => Err(Fault::NotFinite(value)),
        (Need::Required | Need::Optional, Read::Several(count)) => Err(Fault::Several(count)),
    }
}

/// The declared column of the facts (round two, D1): whether `fact`, as a support
/// published in `state` states it, is the total of a row the final solve left free
/// (`free_row`: the support's DOF is a free row of that solve; `holder`: a member of
/// its group is published active or sticking). A released or sliding support's
/// force is that row's total (a sliding support's capacity is applied as a load and
/// its published force is the row's total); an active or sticking support's force is
/// a fixed DOF's reaction; a group's total is the row's total where no member holds
/// the row. No other fact is a row's total: the action component states the force
/// row's number a second time, so it is compared with it on the case scale (REQ-014:
/// a support's own published numbers compared with each other stay on the case
/// scale); a derived normal's source is active (a fixed DOF), linear (rigid) or
/// released (its normal is published as +0, not as the row's total). Every
/// comparison's tolerance follows from this column alone ([`tolerance`]).
pub fn free_row_total(fact: Fact, state: State, free_row: bool, holder: bool) -> bool {
    match fact {
        Fact::Force => free_row && matches!(state, State::Inactive | State::Sliding),
        Fact::Total => free_row && !holder,
        Fact::Component
        | Fact::State
        | Fact::Displacement
        | Fact::NodalDisplacement
        | Fact::Ground
        | Fact::PublishedGround
        | Fact::Relative
        | Fact::Normal
        | Fact::Coefficient
        | Fact::EnteredNormal
        | Fact::SourceComponent
        | Fact::Clearance
        | Fact::RowBound
        | Fact::FreeRowReport => false,
    }
}

/// The law that holds `fact` equal to another published statement of the same fact
/// (round two, part B: every redundant published statement of one fact agrees), for
/// support `s` in this solve; `None` where the fact restates nothing or is not read.
/// The comparisons in [`check`] are these; the tests' table alters each.
pub fn restates(fact: Fact, s: &Support<'_>, held: bool) -> Option<Law> {
    let read = need(fact, s, held) != Need::NotRead;
    match fact {
        // The signed action component restates the force row.
        Fact::Component => read.then_some(Law::ForceRowsDisagree),
        // The node's row, and the relative row with the moved ground, restate the
        // displacement row.
        Fact::NodalDisplacement | Fact::Relative | Fact::PublishedGround => read.then_some(Law::DisplacementRowsDisagree),
        // The published normal restates the entered normal, the linear source's
        // published component, or the bearing source's published force.
        Fact::Normal => match s.kind {
            Kind::Friction { normal: Normal::Entered(_), .. } => read.then_some(Law::NormalNotEntered),
            Kind::Friction { normal: Normal::Linear { .. } | Normal::Bearing(_), .. } => read.then_some(Law::NormalNotSourceForce),
            Kind::OneWay(_) | Kind::LiftOff(_) | Kind::Gap { .. } => None,
        },
        Fact::State
        | Fact::Displacement
        | Fact::Ground
        | Fact::Force
        | Fact::Coefficient
        | Fact::EnteredNormal
        | Fact::SourceComponent
        | Fact::Clearance
        | Fact::RowBound
        | Fact::Total
        | Fact::FreeRowReport => None,
    }
}

/// The tolerance of every comparison that reads `fact` (module docs, "Tolerance"):
/// 1e-9 of the case's scale in the fact's unit family, or, where the fact is a free
/// row's total ([`free_row_total`]), the larger of that and the row's stated bound.
pub fn tolerance(scale: &Scale, fact: Fact, dof: Dof, total_of_free_row: bool, bound: Option<f64>) -> f64 {
    let family = match fact.unit(dof) {
        Unit::Newton => scale.force,
        Unit::NewtonMetre => scale.moment,
        Unit::Millimetre => scale.translation,
        Unit::Radian => scale.rotation,
        Unit::Code => 0.0,
    };
    let case = RELATIVE * family;
    match (total_of_free_row, bound) {
        (true, Some(bound)) => case.max(bound),
        _ => case,
    }
}

/// The tolerance of an entered normal's sliding force against its capacity
/// (module docs, "Tolerance"): the larger of the case tolerance and, where the
/// force is a free row's total ([`free_row_total`]), the smaller of the row's
/// stated bound and `fraction` of the capacity ([`Case::capacity_fraction`]). The
/// fraction limits only what the row's bound adds, never the case's own tolerance,
/// so a capacity of zero (a coefficient of zero) keeps the case tolerance.
pub fn entered_capacity_tolerance(scale: &Scale, dof: Dof, total_of_free_row: bool, bound: Option<f64>, capacity: f64, fraction: f64) -> f64 {
    let case = tolerance(scale, Fact::Force, dof, false, None);
    match (total_of_free_row, bound) {
        (true, Some(bound)) => case.max(bound.min(fraction * capacity.abs())),
        _ => case,
    }
}

/// The tolerance of a derived normal's sliding force against its capacity (module
/// docs, "Tolerance"): the larger of the case tolerance and `fraction` of the
/// capacity ([`Case::capacity_fraction`]); no row bound enters it.
pub fn derived_capacity_tolerance(scale: &Scale, dof: Dof, capacity: f64, fraction: f64) -> f64 {
    tolerance(scale, Fact::Force, dof, false, None).max(fraction * capacity.abs())
}

/// One nonlinear support's facts in one case (module docs, "Facts per support"),
/// each as its caller read it.
#[derive(Debug, Clone, PartialEq)]
pub struct Support<'a> {
    pub id: &'a str,
    pub node: &'a str,
    pub dof: Dof,
    pub kind: Kind<'a>,
    /// The published state code (a held-status solve: its held state's code).
    pub state: Read,
    /// The published displacement at the DOF, mm or rad.
    pub displacement: Read,
    /// The node's own published displacement row at the DOF, mm or rad.
    pub nodal: Read,
    /// The published displacement less the moved ground, mm or rad.
    pub relative: Read,
    /// The case's moved ground, mm or rad; absent where the case does not move it.
    pub ground: Read,
    /// The route publishes the moved grounds (the exact route's load-state record).
    pub ground_published: bool,
    /// The moved ground as that record publishes it, mm or rad.
    pub published_ground: Read,
    /// Own force as published, support on pipe, N or N·m.
    pub force: Read,
    /// The route withholds the support's force rows: its force is not judged as a row.
    pub withheld: bool,
    /// Its signed action component at its DOF, restating the force.
    pub component: Read,
    /// A friction support's published normal, N.
    pub normal: Read,
    /// A held-status solve's report names it as held against its solution.
    pub held_against_solution: bool,
    /// Where its degree of freedom is a free row of the final solve, that row's
    /// stated bound on its residual (module docs, "Tolerance"), N or N·m.
    pub free_row_bound: Read,
    /// The degrees of freedom its own record also restrains rigidly.
    pub restrains: Vec<Dof>,
}

impl Support<'_> {
    /// The read of one of its facts: the one accessor [`check`] and the tests use.
    /// A fact its kind does not have is absent ([`need`] does not read it).
    pub fn read(&self, fact: Fact) -> Read {
        match fact {
            Fact::State => self.state,
            Fact::Displacement => self.displacement,
            Fact::NodalDisplacement => self.nodal,
            Fact::Relative => self.relative,
            Fact::Ground => self.ground,
            Fact::PublishedGround => self.published_ground,
            Fact::Force => self.force,
            Fact::Component => self.component,
            Fact::Normal => self.normal,
            Fact::Coefficient => match self.kind {
                Kind::Friction { coefficient, .. } => coefficient,
                Kind::OneWay(_) | Kind::LiftOff(_) | Kind::Gap { .. } => Read::Absent,
            },
            Fact::EnteredNormal => match self.kind {
                Kind::Friction { normal: Normal::Entered(entered), .. } => entered,
                _ => Read::Absent,
            },
            Fact::SourceComponent => match self.kind {
                Kind::Friction { normal: Normal::Linear { published, .. }, .. } => published,
                _ => Read::Absent,
            },
            Fact::Clearance => match self.kind {
                Kind::Gap { clearance, .. } => clearance,
                Kind::OneWay(_) | Kind::LiftOff(_) | Kind::Friction { .. } => Read::Absent,
            },
            Fact::RowBound => self.free_row_bound,
            Fact::Total | Fact::FreeRowReport => Read::Absent,
        }
    }
    /// The same fact to alter (tests); `None` where its kind does not have it.
    pub fn read_mut(&mut self, fact: Fact) -> Option<&mut Read> {
        match fact {
            Fact::State => Some(&mut self.state),
            Fact::Displacement => Some(&mut self.displacement),
            Fact::NodalDisplacement => Some(&mut self.nodal),
            Fact::Relative => Some(&mut self.relative),
            Fact::Ground => Some(&mut self.ground),
            Fact::PublishedGround => Some(&mut self.published_ground),
            Fact::Force => Some(&mut self.force),
            Fact::Component => Some(&mut self.component),
            Fact::Normal => Some(&mut self.normal),
            Fact::Coefficient => match &mut self.kind {
                Kind::Friction { coefficient, .. } => Some(coefficient),
                _ => None,
            },
            Fact::EnteredNormal => match &mut self.kind {
                Kind::Friction { normal: Normal::Entered(entered), .. } => Some(entered),
                _ => None,
            },
            Fact::SourceComponent => match &mut self.kind {
                Kind::Friction { normal: Normal::Linear { published, .. }, .. } => Some(published),
                _ => None,
            },
            Fact::Clearance => match &mut self.kind {
                Kind::Gap { clearance, .. } => Some(clearance),
                _ => None,
            },
            Fact::RowBound => Some(&mut self.free_row_bound),
            Fact::Total | Fact::FreeRowReport => None,
        }
    }
}

/// A rigid restraint of the model (the third list): a linear record's rigidly
/// restrained degree of freedom (an anchor's, guide's, line stop's, vertical
/// support's or imposed displacement's), or a nonlinear record's own rigid one.
/// A spring, a variable spring hanger or a constant-effort support is none: it acts
/// through the stiffness or the loads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Holder<'a> {
    pub support: &'a str,
    pub node: &'a str,
    pub dof: Dof,
}

/// The total reaction at one node and degree of freedom ([`Fact::Total`]);
/// absent where it cannot be formed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeTotal<'a> {
    pub node: &'a str,
    pub dof: Dof,
    pub total: Read,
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
    /// family of this check, and a non-finite value enters nothing (a judged
    /// fact that is not finite is refused by [`obtain`], never by its scale).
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

/// What a published row that names a support states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    State,
    Displacement,
    Relative,
    Reaction,
    NormalInput,
    NormalDerived,
    /// A signed action component on an axis.
    Component,
}

impl RowKind {
    fn text(self, dof: Option<Dof>) -> &'static str {
        const COMPONENT: [&str; 6] = ["Fx component row", "Fy component row", "Fz component row", "Mx component row", "My component row", "Mz component row"];
        match self {
            Self::State => "state row",
            Self::Displacement => "displacement row",
            Self::Relative => "relative displacement row",
            Self::Reaction => "force row",
            Self::NormalInput => "entered normal row",
            Self::NormalDerived => "derived normal row",
            Self::Component => match dof {
                Some(d) => COMPONENT[d as usize],
                None => "component row on no axis",
            },
        }
    }
}

/// One published row that names a support (its id), as the producer found it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row<'a> {
    pub support: &'a str,
    pub kind: RowKind,
    /// The DOF the row states (a nonlinear row's location, a component's axis);
    /// `None` where it states none (an entered normal's location is `normal`).
    pub dof: Option<Dof>,
    pub value: f64,
}

/// Whether support `s` publishes such a row (module docs, "Where a row
/// belongs"): the one statement of what each kind can publish. A component on
/// an axis the support neither acts on nor restrains belongs only as exactly no
/// force (+0 or -0): it is a structural zero, which carries no rounding.
pub fn belongs(s: &Support<'_>, row: &Row<'_>) -> bool {
    let at_dof = row.dof == Some(s.dof);
    match row.kind {
        RowKind::State | RowKind::Displacement => at_dof,
        // A force the route withholds is published in no row.
        RowKind::Reaction => at_dof && !s.withheld,
        RowKind::Relative => at_dof && s.ground != Read::Absent,
        RowKind::NormalInput => matches!(s.kind, Kind::Friction { normal: Normal::Entered(_), .. }),
        RowKind::NormalDerived => matches!(s.kind, Kind::Friction { normal: Normal::Bearing(_) | Normal::Linear { .. }, .. }),
        // A support whose force the route withholds publishes no signed action row on
        // any axis: none at its own DOF, none where its record restrains, no zero
        // elsewhere (DEL-04-04, the withholding term; LIM-048: "none of its reaction or
        // action rows"). What it does publish, and what belongs, is its state, its
        // displacement and, where its ground moves, its relative displacement, and a
        // friction support's normal row; its final reaction row is out of place above.
        RowKind::Component if s.withheld => false,
        RowKind::Component => match row.dof {
            Some(axis) if axis == s.dof => true,
            Some(axis) if s.restrains.contains(&axis) => true,
            Some(_) => row.value == 0.0,
            None => false,
        },
    }
}

/// One case's facts.
#[derive(Debug, Clone, PartialEq)]
pub struct Case<'a> {
    pub id: &'a str,
    /// A held-status solve, which publishes no derived friction normal.
    pub held: bool,
    pub supports: Vec<Support<'a>>,
    /// The model's rigid restraints (the third list; [`Holder`]).
    pub holders: Vec<Holder<'a>>,
    pub totals: Vec<NodeTotal<'a>>,
    /// The published rows' scale; [`check`] adds `|muN|` and the clearances.
    pub scale: Scale,
    /// Every published row that names a nonlinear support, or names a support
    /// with a nonlinear support's row kind, for [`belongs`].
    pub rows: Vec<Row<'a>>,
    /// The final solve's free-row report ([`Fact::FreeRowReport`]): the number of
    /// free rows it states, absent where the solve states none.
    pub free_row_report: Read,
    /// `phi`, the part of a sliding support's capacity within which its force is the
    /// friction law's (module docs, "Tolerance" and "Where `phi` lives"). Required:
    /// the caller states the number it judges with, and the producer's gate passes
    /// the solve's own constant. A finite number from 0 to 1; any other is refused
    /// ([`Law::CapacityFractionInvalid`]) and nothing else of the case is judged.
    pub capacity_fraction: f64,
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
    RowOutOfPlace,
    DisplacementRowsDisagree,
    FrictionWithoutBearingNormal,
    CapacityFractionInvalid,
}

pub const LAWS: [Law; 29] = [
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
    Law::RowOutOfPlace,
    Law::DisplacementRowsDisagree,
    Law::FrictionWithoutBearingNormal,
    Law::CapacityFractionInvalid,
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
            Self::NotFinite => "every judged fact is published once and is finite",
            Self::StateUnknown => "a published nonlinear support has a known state",
            Self::HolderOnFreeRow => "an active or sticking support is on a degree of freedom the solve fixed",
            Self::ForceRowsDisagree => "every published row of a support's own force states the same force",
            Self::TotalNotFormable => "a group's reaction total can be formed",
            Self::RowOutOfPlace => "a support publishes only rows its kind has, at its degree of freedom",
            Self::DisplacementRowsDisagree => "every published statement of a support's motion states the same motion",
            Self::FrictionWithoutBearingNormal => "a sticking or sliding support's normal bears",
            Self::CapacityFractionInvalid => "the case's capacity fraction is a finite number from 0 to 1",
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
                | Self::RowOutOfPlace
                | Self::HolderOnFreeRow
                | Self::DisplacementRowsDisagree
                | Self::CapacityFractionInvalid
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
    /// The free-row bound of its degree of freedom.
    RowBound,
    /// A fact that cannot be judged, by name.
    Fact(Fact),
    /// A published row that does not belong, by its kind and DOF.
    Row(RowKind, Option<Dof>),
    /// The case's capacity fraction ([`Case::capacity_fraction`]).
    CapacityFraction,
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
            Self::RowBound => "free-row bound",
            Self::Fact(fact) => fact.text(),
            Self::Row(kind, dof) => kind.text(dof),
            Self::CapacityFraction => "capacity fraction",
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
    /// An id a published nonlinear support's row names that is no nonlinear support of the case.
    Named { id: &'a str },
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

/// One support's facts as [`obtain`] gave them: every value read is finite.
struct Judged<'s, 'a> {
    s: &'s Support<'a>,
    state: State,
    /// The slip or separation: the relative row where an ordinary solve publishes
    /// one, else the displacement less the moved ground (if any).
    delta: f64,
    displacement: f64,
    /// The node's row (an ordinary solve), and the relative row with its ground.
    nodal: Option<f64>,
    relative: Option<(f64, f64)>,
    ground: Option<f64>,
    published_ground: Option<f64>,
    /// `None` where the route withholds the force.
    force: Option<f64>,
    /// `None` where it is not read (withheld, or a held-status solve's force).
    component: Option<f64>,
    /// `None` only in a held-status solve with no published or entered normal.
    normal: Option<f64>,
    bound: Option<f64>,
}

/// A fact that cannot be judged, as the finding that names it.
fn fault_finding<'a>(fact: Fact, fault: Fault, subject: Subject<'a>, state: Option<State>, dof: Dof) -> Finding<'a> {
    let (law, published, bound, unit) = match (fact, fault) {
        (Fact::Total, Fault::Absent) => (Law::TotalNotFormable, f64::NAN, Bound::Codes("a formable total"), fact.unit(dof)),
        (Fact::State, Fault::Absent) => (Law::StateUnknown, f64::NAN, Bound::Codes("0, 1, 2 or 3"), Unit::Code),
        (Fact::Normal, Fault::Absent) => (Law::NormalUnpublished, f64::NAN, Bound::Codes("a published normal row"), Unit::Newton),
        (_, Fault::Absent) => (Law::NotFinite, f64::NAN, Bound::Codes("a published value"), fact.unit(dof)),
        (_, Fault::NotFinite(value)) => (Law::NotFinite, value, Bound::Codes("a finite number"), fact.unit(dof)),
        (_, Fault::Several(count)) => (Law::NotFinite, count as f64, Bound::Codes("one published value"), Unit::Code),
    };
    Finding { law, subject, state, quantity: Quantity::Fact(fact), published, bound, tolerance: 0.0, unit }
}

/// Every law each published support of the case breaks, in support order, then
/// each row that does not belong, then each group's, in the order of the first
/// support of each group, and last the case's free-row report. Every fact is
/// obtained through [`obtain`] as [`need`] states before any law reads it, and
/// a support with a fact that cannot be judged is named once and not judged
/// further. Every test is written as the condition that holds, negated.
pub fn check<'a>(case: &Case<'a>) -> Vec<Finding<'a>> {
    // The capacity fraction every sliding force is judged with (round three, K3): one
    // the check cannot judge with (not a number, infinite, or outside 0 to 1) is
    // refused, never passed, since `min` and `max` would pass over a NaN and an
    // infinite one would admit any sliding force. Nothing else is judged with it.
    if !(case.capacity_fraction >= 0.0 && case.capacity_fraction <= 1.0) {
        let members = case.supports.iter().map(|s| s.id).collect();
        let (node, dof) = case.supports.first().map_or(("", Dof::Ux), |s| (s.node, s.dof));
        return vec![Finding {
            law: Law::CapacityFractionInvalid,
            subject: Subject::Group { members, dof, node },
            state: None,
            quantity: Quantity::CapacityFraction,
            published: case.capacity_fraction,
            bound: Bound::Interval(0.0, 1.0),
            tolerance: 0.0,
            unit: Unit::Code,
        }];
    }
    let mut out = Vec::new();
    // Each support's facts, through `obtain` alone.
    let mut judged: Vec<Option<Judged<'_, 'a>>> = Vec::new();
    for s in &case.supports {
        let subject = Subject::Support { id: s.id, kind: s.kind, dof: s.dof, node: s.node };
        let mut values = [None; FACTS.len()];
        let mut fault = None;
        for fact in FACTS {
            match obtain(s.read(fact), need(fact, s, case.held)) {
                Ok(value) => values[fact as usize] = value,
                Err(f) => {
                    fault = Some((fact, f));
                    break;
                }
            }
        }
        if let Some((fact, f)) = fault {
            out.push(fault_finding(fact, f, subject, None, s.dof));
            judged.push(None);
            continue;
        }
        let value = |fact: Fact| values[fact as usize];
        // A required fact is `Some` here: `obtain` refused it otherwise.
        let Some(code) = value(Fact::State) else {
            unreachable!("obtain requires a state");
        };
        let Some(state) = State::from_code(code) else {
            out.push(Finding { law: Law::StateUnknown, subject, state: Some(State::Unknown), quantity: Quantity::StateCode, published: code, bound: Bound::Codes("0, 1, 2 or 3"), tolerance: 0.0, unit: Unit::Code });
            judged.push(None);
            continue;
        };
        let (Some(displacement), relative, ground) = (value(Fact::Displacement), value(Fact::Relative), value(Fact::Ground)) else {
            unreachable!("obtain requires a displacement");
        };
        let delta = match (relative, ground) {
            (Some(relative), _) => relative,
            (None, Some(ground)) => displacement - ground,
            (None, None) => displacement,
        };
        let normal = value(Fact::Normal).or(if case.held { value(Fact::EnteredNormal) } else { None });
        let relative_row = relative.zip(ground);
        judged.push(Some(Judged { s, state, delta, displacement, nodal: value(Fact::NodalDisplacement), relative: relative_row, ground, published_ground: value(Fact::PublishedGround), force: value(Fact::Force), component: value(Fact::Component), normal, bound: value(Fact::RowBound) }));
    }
    // The scale: the published rows', each capacity and each clearance (obtained).
    let mut scale = case.scale;
    for (s, j) in case.supports.iter().zip(&judged) {
        match (s.kind, j) {
            (Kind::Friction { coefficient: Read::One(mu), .. }, Some(Judged { normal: Some(n), .. })) => scale.admit("N", capacity(mu, *n)),
            (Kind::Gap { clearance: Read::One(c), .. }, Some(_)) => scale.admit(motion_unit(s.dof).text(), c),
            _ => {}
        }
    }
    // A withheld support's share of its group's total, where it is the group's only
    // member published active or sticking: the total less what every other member
    // carries, each within its own admitted tolerance (REQ-014; round three, K1). A
    // member whose force is published counts by that force, which its own laws judge;
    // a withheld one by its determined share: a released member's 0, a sliding
    // member's 0 where its capacity is zero, a slipped slider's point opposing its
    // slip, which a derived normal's slider may miss by
    // the capacity fraction of its capacity (as in the group's set, `admissible_set`)
    // and an entered normal's may not. The result is the share and that widening,
    // which bounds the interval the normal is compared with; `None` where another
    // member holds, or a share or the total is unknown.
    let withheld_share = |at: usize| -> Option<(f64, f64)> {
        let s = &case.supports[at];
        // A rigid restraint of the model at the same degree of freedom holds there too.
        if case.holders.iter().any(|h| h.node == s.node && h.dof == s.dof) {
            return None;
        }
        let total = case.totals.iter().find(|t| t.node == s.node && t.dof == s.dof)?.total.one().filter(|v| v.is_finite())?;
        let (mut others, mut widen) = (0.0, 0.0);
        for (other, j) in case.supports.iter().zip(&judged).enumerate().filter(|(i, (o, _))| *i != at && o.node == s.node && o.dof == s.dof).map(|(_, x)| x) {
            let j = j.as_ref()?;
            others += match (j.state, other.kind, j.force) {
                (State::Inactive | State::Sliding, _, Some(force)) => force,
                (State::Inactive, _, None) => 0.0,
                (State::Sliding, Kind::Friction { coefficient: Read::One(mu), normal }, None) => {
                    let capacity = capacity(mu, j.normal?);
                    if capacity == 0.0 {
                        // Its capacity is zero: it carries 0 at any slip, zero
                        // included (round three, M1).
                        0.0
                    } else if j.delta != 0.0 {
                        if matches!(normal, Normal::Linear { .. } | Normal::Bearing(_)) {
                            widen += case.capacity_fraction * capacity;
                        }
                        -capacity.copysign(j.delta)
                    } else {
                        // Sliding with a capacity above zero and no slip:
                        // [`Law::SlidingWithoutSlip`] refuses it; its share is not determined.
                        return None;
                    }
                }
                _ => return None,
            };
        }
        Some((total - others, widen))
    };
    for j in judged.iter().flatten() {
        let s = j.s;
        let subject = Subject::Support { id: s.id, kind: s.kind, dof: s.dof, node: s.node };
        // Every comparison's tolerance follows from the declared column alone.
        let tol = |fact: Fact| tolerance(&scale, fact, s.dof, free_row_total(fact, j.state, j.bound.is_some(), false), j.bound);
        let (tf, tu, tol_normal) = (tol(Fact::Force), tol(Fact::Displacement), tol(Fact::Normal));
        let mut push = |law: Law, quantity: Quantity, published: f64, bound: Bound, tolerance: f64, unit: Unit| {
            if s.held_against_solution && !law.accounting() {
                return;
            }
            out.push(Finding { law, subject: subject.clone(), state: Some(j.state), quantity, published, bound, tolerance, unit });
        };
        let friction = matches!(s.kind, Kind::Friction { .. });
        let of_class = match j.state {
            State::Inactive => true,
            State::Active => !friction,
            State::Sticking | State::Sliding => friction,
            State::Unknown => false,
        };
        if !of_class {
            push(Law::StateNotOfClass, Quantity::StateCode, j.state.code(), Bound::Codes(if friction { "0, 2 or 3" } else { "0 or 1" }), 0.0, Unit::Code);
            continue;
        }
        // A holder fixes its degree of freedom: the final solve cannot have left it free.
        if matches!(j.state, State::Active | State::Sticking) {
            if let Some(bound) = j.bound {
                push(Law::HolderOnFreeRow, Quantity::RowBound, bound, Bound::Codes("a fixed degree of freedom"), 0.0, force_unit(s.dof));
            }
        }
        // Every published statement of one fact agrees (accounting): its action
        // component with its force row; the node's displacement row and the relative
        // row (with its moved ground) with its displacement row.
        if let (Some(c), Some(f)) = (j.component, j.force) {
            let tc = tol(Fact::Component);
            if !((c - f).abs() <= tc) {
                push(Law::ForceRowsDisagree, Quantity::Force, c, Bound::Value(f), tc, force_unit(s.dof));
            }
        }
        if let Some(nodal) = j.nodal {
            if !((nodal - j.displacement).abs() <= tu) {
                push(Law::DisplacementRowsDisagree, Quantity::Fact(Fact::NodalDisplacement), nodal, Bound::Value(j.displacement), tu, motion_unit(s.dof));
            }
        }
        if let Some(published) = j.published_ground {
            match j.ground {
                Some(ground) if (published - ground).abs() <= tu => {}
                Some(ground) => push(Law::DisplacementRowsDisagree, Quantity::Fact(Fact::PublishedGround), published, Bound::Value(ground), tu, motion_unit(s.dof)),
                None => push(Law::DisplacementRowsDisagree, Quantity::Fact(Fact::PublishedGround), published, Bound::Codes("no moved ground"), tu, motion_unit(s.dof)),
            }
        }
        if let Some((relative, ground)) = j.relative {
            if !((relative - (j.displacement - ground)).abs() <= tu) {
                push(Law::DisplacementRowsDisagree, Quantity::Fact(Fact::Relative), relative, Bound::Value(j.displacement - ground), tu, motion_unit(s.dof));
            }
        }
        if j.state == State::Inactive {
            // A released support on a free row: its force is that row's total.
            if let Some(f) = j.force {
                if !(f.abs() <= tf) {
                    push(Law::ReleasedCarriesForce, Quantity::Force, f, Bound::Value(0.0), tf, force_unit(s.dof));
                }
            }
        }
        match s.kind {
            Kind::OneWay(sense) | Kind::LiftOff(sense) => {
                let sigma = sense.sigma();
                if j.state == State::Active {
                    if !(j.delta.abs() <= tu) {
                        push(Law::ActiveNotAtSeat, Quantity::Displacement, j.delta, Bound::Value(0.0), tu, motion_unit(s.dof));
                    }
                    if let Some(f) = j.force {
                        if !(sigma * f >= -tf) {
                            push(Law::StopPulls, Quantity::Force, f, Bound::Value(0.0), tf, force_unit(s.dof));
                        }
                    }
                } else if !(sigma * j.delta >= -tu) {
                    push(Law::ReleasedPenetrates, Quantity::Displacement, j.delta, Bound::Value(0.0), tu, motion_unit(s.dof));
                }
            }
            Kind::Gap { sense, clearance } => {
                let sigma = sense.sigma();
                let Read::One(clearance) = clearance else { unreachable!("obtain requires a clearance") };
                if j.state == State::Active {
                    if !((sigma * j.delta - clearance).abs() <= tu) {
                        push(Law::GapClosedNotAtClearance, Quantity::Displacement, j.delta, Bound::Value(sigma * clearance), tu, motion_unit(s.dof));
                    }
                    if let Some(f) = j.force {
                        if !(sigma * f <= tf) {
                            push(Law::GapClosedPulls, Quantity::Force, f, Bound::Value(0.0), tf, force_unit(s.dof));
                        }
                    }
                } else if !(sigma * j.delta <= clearance + tu) {
                    push(Law::GapOpenPastClearance, Quantity::Displacement, j.delta, Bound::Value(sigma * clearance), tu, motion_unit(s.dof));
                }
            }
            Kind::Friction { coefficient, normal } => {
                let Read::One(coefficient) = coefficient else { unreachable!("obtain requires a coefficient") };
                // The normal (accounting).
                // Set where a bearing source is published other than active (C (i)):
                // its normal is then +0 by the scope's own formula, and the support is
                // refused once, on its source's state, not again on that +0.
                let mut source_not_bearing = false;
                match normal {
                    Normal::Entered(entered) => {
                        let Read::One(entered) = entered else { unreachable!("obtain requires an entered normal") };
                        if let Some(n) = j.normal {
                            if !((n - entered).abs() <= tol_normal) {
                                push(Law::NormalNotEntered, Quantity::Normal, n, Bound::Value(entered), tol_normal, Unit::Newton);
                            }
                        }
                    }
                    Normal::Bearing(source) => match case.supports.iter().position(|x| x.id == source) {
                        None => {
                            push(Law::NormalSourceAbsent, Quantity::Normal, j.normal.unwrap_or(f64::NAN), Bound::Value(0.0), tol_normal, Unit::Newton);
                        }
                        Some(at) => {
                            // A source that cannot be judged is already refused.
                            if let Some(src) = &judged[at] {
                                // A sticking or sliding support bears on its normal: a
                                // one-way or lift-off source is published active (DEL-04-04).
                                if matches!(j.state, State::Sticking | State::Sliding) && src.state != State::Active {
                                    push(Law::FrictionWithoutBearingNormal, Quantity::StateCode, src.state.code(), Bound::Codes("1"), 0.0, Unit::Code);
                                    source_not_bearing = true;
                                }
                                let sigma_s = match src.s.kind {
                                    Kind::OneWay(sense) | Kind::LiftOff(sense) => Some(sense.sigma()),
                                    Kind::Gap { .. } | Kind::Friction { .. } => None,
                                };
                                // The source's force: its own row, or where the route
                                // withholds it, its share of its group's total when it is
                                // the group's only holder (round two, Agent 0's rule).
                                let share = if src.force.is_some() { None } else { withheld_share(at) };
                                let force = src.force.or(share.map(|(f, _)| f));
                                // The normal the law gives over the force's interval: a
                                // withheld share is known to within what its withheld
                                // sliders may miss their points by (`widen`), so the normal
                                // lies in [max(s·f − widen, 0), max(s·f + widen, 0)]; a
                                // published force, or a released source's +0, is a point
                                // (round three, M2: the bound is the interval, never a
                                // point widened).
                                let widen = share.map_or(0.0, |(_, widen)| widen);
                                let expected = match (sigma_s, src.state, force) {
                                    (Some(_), State::Inactive, _) => Some((0.0, 0.0)),
                                    (Some(sg), State::Active, Some(f)) => Some(((sg * f - widen).max(0.0), (sg * f + widen).max(0.0))),
                                    // A withheld source beside another holder: its share is
                                    // not determined; its state and its group's feasibility
                                    // are judged (REQ-014's stated limit).
                                    _ => None,
                                };
                                if let (Some(n), Some((lo, hi))) = (j.normal, expected) {
                                    // The tolerance of the force it is compared with: the
                                    // source's own (a fixed DOF), or its group's total.
                                    let te = if src.force.is_some() { tol_normal } else { tolerance(&scale, Fact::Total, src.s.dof, false, None).max(tol_normal) };
                                    if !(n >= lo - te && n <= hi + te) {
                                        let bound = if lo == hi { Bound::Value(lo) } else { Bound::Interval(lo, hi) };
                                        push(Law::NormalNotSourceForce, Quantity::Normal, n, bound, te, Unit::Newton);
                                    }
                                }
                            }
                        }
                    },
                    // A linear source whose force the route withholds is always compared:
                    // with the reaction total at its degree of freedom, the model making it
                    // the only support whose force is in that total (Agent 0, round two).
                    // Validation refuses a second rigid record (SUPPORT_INPUT_INVALID) or a
                    // nonlinear support (SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT) there, so the
                    // guard below is unreachable through the model build today; where it is
                    // reached, the normal cannot be judged and the case is refused.
                    Normal::Linear { source, dof, withheld: true, .. } => {
                        let at = case.holders.iter().find(|h| h.support == source && h.dof == dof).map(|h| h.node);
                        let alone = at.is_some_and(|node| {
                            case.holders.iter().all(|h| !(h.node == node && h.dof == dof) || h.support == source) && !case.supports.iter().any(|x| x.node == node && x.dof == dof)
                        });
                        let total = at.and_then(|node| case.totals.iter().find(|t| t.node == node && t.dof == dof)).and_then(|t| t.total.one()).filter(|v| v.is_finite());
                        // The total's tolerance from the column: a rigidly held row's total.
                        let te = tolerance(&scale, Fact::Total, dof, free_row_total(Fact::Total, State::Active, false, true), None).max(tol_normal);
                        match (alone, j.normal, total) {
                            (true, Some(n), Some(r)) => {
                                if !((n - r.abs()).abs() <= te) {
                                    push(Law::NormalNotSourceForce, Quantity::Normal, n, Bound::Value(r.abs()), te, Unit::Newton);
                                }
                            }
                            // Only a held-status solve reaches here without a normal: it bounds nothing.
                            (_, None, _) => {}
                            (false, Some(n), _) => push(Law::NormalNotSourceForce, Quantity::Normal, n, Bound::Codes("its source alone holding the degree of freedom"), te, Unit::Newton),
                            (true, Some(n), None) => push(Law::NormalNotSourceForce, Quantity::Normal, n, Bound::Codes("the reaction total at its source's degree of freedom"), te, Unit::Newton),
                        }
                    }
                    Normal::Linear { published, withheld: false, .. } => {
                        let Read::One(r) = published else { unreachable!("obtain requires the source's component") };
                        if let Some(n) = j.normal {
                            if !((n - r.abs()).abs() <= tol_normal) {
                                push(Law::NormalNotSourceForce, Quantity::Normal, n, Bound::Value(r.abs()), tol_normal, Unit::Newton);
                            }
                        }
                    }
                }
                // Only a held-status solve reaches here without a normal: it bounds nothing there.
                let Some(n) = j.normal else {
                    continue;
                };
                // A normal bears where it is above zero, on the published number itself,
                // whatever its source (DEL-04-04: a friction support is inactive while its
                // normal does not bear; REQ-014: by the solve's own test of that normal), and
                // a sticking or sliding support's must (round two, C (ii)). Strictly above
                // zero, not "not below the tolerance": the solve gives a one-way or lift-off
                // source's normal as exactly +0 whenever s·R is not above zero, and an
                // entered or linear one as the number itself, and then labels the friction
                // support inactive; so no solver output is sticking or sliding at a normal of
                // exactly zero, while a normal a hair above zero (within the case tolerance)
                // bears by the solve's test and is admitted, at its hair of capacity. A
                // bearing source is also published active (C (i), above); a support refused
                // there is not refused again here.
                if matches!(j.state, State::Sticking | State::Sliding) && !(n > 0.0) && !source_not_bearing {
                    push(Law::FrictionWithoutBearingNormal, Quantity::Normal, n, Bound::Codes("above zero"), 0.0, Unit::Newton);
                }
                let capacity = capacity(coefficient, n);
                match j.state {
                    State::Inactive => {
                        if !(n <= tol_normal) {
                            push(Law::FrictionInactiveWithNormal, Quantity::Normal, n, Bound::Value(0.0), tol_normal, Unit::Newton);
                        }
                    }
                    State::Sticking => {
                        if !(j.delta.abs() <= tu) {
                            push(Law::StickingSlipped, Quantity::Slip, j.delta, Bound::Value(0.0), tu, motion_unit(s.dof));
                        }
                        if let Some(f) = j.force {
                            if !(f.abs() <= capacity + tf) {
                                push(Law::StickingBeyondCapacity, Quantity::Force, f, Bound::Value(capacity), tf, force_unit(s.dof));
                            }
                        }
                    }
                    State::Sliding => {
                        if capacity > 0.0 && !(j.delta != 0.0) {
                            push(Law::SlidingWithoutSlip, Quantity::Slip, j.delta, Bound::Value(0.0), 0.0, motion_unit(s.dof));
                        }
                        if let Some(f) = j.force {
                            // phi of the capacity (module docs, "Tolerance"): an entered
                            // normal's free row adds its bound only up to it; a derived
                            // normal's force is held to it with no row bound.
                            let tc = match normal {
                                Normal::Entered(_) => entered_capacity_tolerance(&scale, s.dof, free_row_total(Fact::Force, j.state, j.bound.is_some(), false), j.bound, capacity, case.capacity_fraction),
                                Normal::Linear { .. } | Normal::Bearing(_) => derived_capacity_tolerance(&scale, s.dof, capacity, case.capacity_fraction),
                            };
                            if !((f.abs() - capacity).abs() <= tc) {
                                push(Law::SlidingNotAtCapacity, Quantity::Force, f, Bound::Value(capacity), tc, force_unit(s.dof));
                            }
                            if !(f.abs() <= tf) && !opposes(f, j.delta) {
                                push(Law::SlidingWithSlip, Quantity::Force, f, Bound::Value(j.delta), tf, force_unit(s.dof));
                            }
                        }
                    }
                    State::Active | State::Unknown => {}
                }
            }
        }
    }
    // Every published row that names a support is one its kind publishes (accounting).
    for row in &case.rows {
        let quantity = Quantity::Row(row.kind, row.dof);
        match case.supports.iter().zip(&judged).find(|(s, _)| s.id == row.support) {
            None => out.push(Finding { law: Law::RowOutOfPlace, subject: Subject::Named { id: row.support }, state: None, quantity, published: row.value, bound: Bound::Codes("a nonlinear support's row"), tolerance: 0.0, unit: Unit::Code }),
            Some((s, j)) => {
                if !belongs(s, row) {
                    let state = j.as_ref().map(|j| j.state);
                    out.push(Finding { law: Law::RowOutOfPlace, subject: Subject::Support { id: s.id, kind: s.kind, dof: s.dof, node: s.node }, state, quantity, published: row.value, bound: Bound::Codes("a row its kind publishes"), tolerance: 0.0, unit: Unit::Code });
                }
            }
        }
    }
    // Groups, in the order of their first support.
    let mut groups: Vec<(&str, Dof, Vec<usize>)> = Vec::new();
    for (at, s) in case.supports.iter().enumerate() {
        match groups.iter_mut().find(|(n, d, _)| *n == s.node && *d == s.dof) {
            Some((_, _, members)) => members.push(at),
            None => groups.push((s.node, s.dof, vec![at])),
        }
    }
    for (node, dof, members) in groups {
        let subject = Subject::Group { members: members.iter().map(|&m| case.supports[m].id).collect(), dof, node };
        // A caller that forms no total for a group (a reader today) judges no group
        // law there; the producer's gate gives every group its total's read.
        let Some(read) = case.totals.iter().find(|t| t.node == node && t.dof == dof).map(|t| t.total) else {
            continue;
        };
        let total = match obtain(read, need_of_case(Fact::Total, case.held)) {
            Ok(Some(total)) => total,
            // A held-status solve's group without a total is not judged.
            Ok(None) => continue,
            Err(fault) => {
                out.push(fault_finding(Fact::Total, fault, subject, None, dof));
                continue;
            }
        };
        // A member not judged leaves its group unjudged (it is refused already).
        let Some(members) = members.iter().map(|&m| judged[m].as_ref()).collect::<Option<Vec<_>>>() else {
            continue;
        };
        // On a row the final solve left free, with no member published active or
        // sticking, the total and the published forces are that row's residual (with
        // any sliding force): the row's stated bound holds there. Elsewhere the case scale.
        let holder = members.iter().any(|m| matches!(m.state, State::Active | State::Sticking));
        let bound = members.iter().filter_map(|m| m.bound).reduce(f64::max);
        let tb = tolerance(&scale, Fact::Total, dof, free_row_total(Fact::Total, State::Inactive, bound.is_some(), holder), bound);
        // The balance where every member's force is published.
        if let Some(forces) = members.iter().map(|m| m.force).collect::<Option<Vec<f64>>>() {
            let sum: f64 = forces.iter().sum();
            if !((sum - total).abs() <= tb) {
                out.push(Finding { law: Law::NodeOutOfBalance, subject: subject.clone(), state: None, quantity: Quantity::SumOfForces, published: sum, bound: Bound::Value(total), tolerance: tb, unit: force_unit(dof) });
            }
        }
        let (mut lo, mut hi) = (0.0_f64, 0.0_f64);
        for m in &members {
            let (a, b) = admissible_set(m, case.capacity_fraction);
            lo += a;
            hi += b;
        }
        if !(total >= lo - tb && total <= hi + tb) {
            out.push(Finding { law: Law::GroupInfeasible, subject, state: None, quantity: Quantity::ReactionTotal, published: total, bound: Bound::Interval(lo, hi), tolerance: tb, unit: force_unit(dof) });
        }
    }
    // The case's free-row report.
    if let Err(fault) = obtain(case.free_row_report, need_of_case(Fact::FreeRowReport, case.held)) {
        let members = case.supports.iter().map(|s| s.id).collect();
        let (node, dof) = case.supports.first().map_or(("", Dof::Ux), |s| (s.node, s.dof));
        out.push(fault_finding(Fact::FreeRowReport, fault, Subject::Group { members, dof, node }, None, dof));
    }
    out
}

/// A member's admissible force set in its published state (module docs, the
/// group law); `fraction` is [`Case::capacity_fraction`].
fn admissible_set(m: &Judged<'_, '_>, fraction: f64) -> (f64, f64) {
    const INF: f64 = f64::INFINITY;
    if m.state == State::Inactive {
        return (0.0, 0.0);
    }
    if m.s.held_against_solution {
        return (-INF, INF);
    }
    match (m.s.kind, m.state) {
        (Kind::OneWay(sense) | Kind::LiftOff(sense), State::Active) => match sense {
            Sense::Positive => (0.0, INF),
            Sense::Negative => (-INF, 0.0),
        },
        (Kind::Gap { sense, .. }, State::Active) => match sense {
            Sense::Positive => (-INF, 0.0),
            Sense::Negative => (0.0, INF),
        },
        (Kind::Friction { coefficient: Read::One(coefficient), normal: published_normal }, State::Sticking | State::Sliding) => {
            // Only a held-status solve has no normal here: it bounds nothing.
            let Some(normal) = m.normal else {
                return (-INF, INF);
            };
            let capacity = capacity(coefficient, normal);
            if m.state == State::Sliding && m.delta != 0.0 {
                let force = -capacity.copysign(m.delta);
                // A derived normal's sliding force is the law's within phi of its
                // capacity (module docs, "Tolerance"); an entered one's is the point.
                let widen = match published_normal {
                    Normal::Entered(_) => 0.0,
                    Normal::Linear { .. } | Normal::Bearing(_) => fraction * capacity.abs(),
                };
                (force - widen, force + widen)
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
        Subject::Named { id } => format!("{}, which is no nonlinear support of the case,", clip(id)),
    };
    let published_as = match (&first.subject, first.state) {
        (Subject::Named { .. }, _) => "is named by a row".to_string(),
        (_, Some(state)) => format!("is published {}", state.token()),
        (_, None) => "are published as a group".to_string(),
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
        let (ids, node): (Vec<&str>, Option<&str>) = match &f.subject {
            Subject::Support { id, node, .. } => (vec![*id], Some(node)),
            Subject::Group { members, node, .. } => (members.clone(), Some(node)),
            Subject::Named { id } => (vec![*id], None),
        };
        for id in ids {
            if !supports.contains(&id) {
                supports.push(id);
            }
        }
        if let Some(node) = node.filter(|node| !nodes.contains(node)) {
            nodes.push(node);
        }
    }
    std::iter::once(case).chain(supports).chain(nodes).map(str::to_string).collect()
}

#[cfg(test)]
mod tests;

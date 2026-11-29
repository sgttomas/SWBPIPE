//! Nonlinear support active-set mechanics.
//!
//! This crate classifies nonlinear support states for iterative mechanics
//! solves. It does not assemble a global solve, encode design-code checks,
//! provide support catalog defaults, or make professional approval claims.

use open_pipe_stress_linear_supports::{
    CanonicalDimension, FrameDof, QuantityUnitMetadata, UnitSystemRef,
};
use open_pipe_stress_solver_diagnostics::{
    convergence_diagnostic, DiagnosticSeverity, DiagnosticSource, SolverDiagnostic,
    SolverDiagnosticCode,
};
use std::collections::HashSet;
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationSense {
    PositiveReaction,
    NegativeReaction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapDirection {
    PositiveDisplacement,
    NegativeDisplacement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NonlinearSupportBehavior {
    OneWay { active_when: ActivationSense },
    Gap { closes_when: GapDirection },
    LiftOff { contact_when: ActivationSense },
    Friction,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NonlinearSupport {
    pub support_id: String,
    pub node_index: usize,
    pub dof: FrameDof,
    pub behavior: NonlinearSupportBehavior,
    pub gap: Option<f64>,
    pub friction_coefficient: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NonlinearSupportUnitMetadata {
    pub unit_system_ref: UnitSystemRef,
    pub displacement_unit: QuantityUnitMetadata,
    pub reaction_unit: QuantityUnitMetadata,
    pub friction_coefficient_unit: QuantityUnitMetadata,
}

impl NonlinearSupportUnitMetadata {
    pub fn new(
        unit_system_ref: UnitSystemRef,
        displacement_unit: QuantityUnitMetadata,
        reaction_unit: QuantityUnitMetadata,
        friction_coefficient_unit: QuantityUnitMetadata,
    ) -> Option<Self> {
        let metadata = Self {
            unit_system_ref,
            displacement_unit,
            reaction_unit,
            friction_coefficient_unit,
        };
        metadata.has_expected_dimensions().then_some(metadata)
    }

    pub fn has_expected_dimensions(&self) -> bool {
        self.displacement_unit.dimension == CanonicalDimension::Displacement
            && self.reaction_unit.dimension == CanonicalDimension::Force
            && self.friction_coefficient_unit.dimension == CanonicalDimension::Dimensionless
    }
}

impl NonlinearSupport {
    pub fn one_way(
        support_id: impl Into<String>,
        node_index: usize,
        dof: FrameDof,
        active_when: ActivationSense,
    ) -> Self {
        Self {
            support_id: support_id.into(),
            node_index,
            dof,
            behavior: NonlinearSupportBehavior::OneWay { active_when },
            gap: None,
            friction_coefficient: None,
        }
    }

    pub fn gap(
        support_id: impl Into<String>,
        node_index: usize,
        dof: FrameDof,
        clearance: f64,
        closes_when: GapDirection,
    ) -> Result<Self, NonlinearSupportError> {
        validate_nonnegative_finite("gap clearance", clearance)?;
        Ok(Self {
            support_id: support_id.into(),
            node_index,
            dof,
            behavior: NonlinearSupportBehavior::Gap { closes_when },
            gap: Some(clearance),
            friction_coefficient: None,
        })
    }

    pub fn lift_off(
        support_id: impl Into<String>,
        node_index: usize,
        dof: FrameDof,
        contact_when: ActivationSense,
    ) -> Self {
        Self {
            support_id: support_id.into(),
            node_index,
            dof,
            behavior: NonlinearSupportBehavior::LiftOff { contact_when },
            gap: None,
            friction_coefficient: None,
        }
    }

    pub fn friction(
        support_id: impl Into<String>,
        node_index: usize,
        dof: FrameDof,
        friction_coefficient: f64,
    ) -> Result<Self, NonlinearSupportError> {
        validate_nonnegative_finite("friction coefficient", friction_coefficient)?;
        Ok(Self {
            support_id: support_id.into(),
            node_index,
            dof,
            behavior: NonlinearSupportBehavior::Friction,
            gap: None,
            friction_coefficient: Some(friction_coefficient),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveSetState {
    Active,
    Inactive,
    Sticking,
    Sliding,
}

impl ActiveSetState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Inactive => "inactive",
            Self::Sticking => "sticking",
            Self::Sliding => "sliding",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrialSupportState {
    pub support_id: String,
    pub displacement: f64,
    pub reaction: f64,
    pub normal_reaction: Option<f64>,
    pub tangential_reaction: Option<f64>,
}

impl TrialSupportState {
    pub fn new(
        support_id: impl Into<String>,
        displacement: f64,
        reaction: f64,
    ) -> Result<Self, NonlinearSupportError> {
        validate_finite("displacement", displacement)?;
        validate_finite("reaction", reaction)?;
        Ok(Self {
            support_id: support_id.into(),
            displacement,
            reaction,
            normal_reaction: None,
            tangential_reaction: None,
        })
    }

    pub fn with_friction_reactions(
        mut self,
        normal_reaction: f64,
        tangential_reaction: f64,
    ) -> Result<Self, NonlinearSupportError> {
        validate_finite("normal reaction", normal_reaction)?;
        validate_finite("tangential reaction", tangential_reaction)?;
        self.normal_reaction = Some(normal_reaction);
        self.tangential_reaction = Some(tangential_reaction);
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SupportStateRecord {
    pub support_id: String,
    pub state: ActiveSetState,
}

impl SupportStateRecord {
    pub fn new(support_id: impl Into<String>, state: ActiveSetState) -> Self {
        Self {
            support_id: support_id.into(),
            state,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveSetIterationInput {
    pub iteration: usize,
    pub max_iterations: usize,
    pub tolerance: f64,
    pub supports: Vec<NonlinearSupport>,
    pub trial_states: Vec<TrialSupportState>,
    pub prior_states: Vec<SupportStateRecord>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveSetIteration {
    pub iteration: usize,
    pub states: Vec<SupportStateRecord>,
    pub changed_supports: Vec<String>,
    pub residual_norm: f64,
    pub converged: bool,
    pub diagnostics: Vec<SolverDiagnostic>,
}

impl ActiveSetIteration {
    pub fn is_blocked(&self) -> bool {
        self.diagnostics.iter().any(|diagnostic| {
            matches!(
                diagnostic.severity,
                DiagnosticSeverity::Blocking | DiagnosticSeverity::Failure
            )
        })
    }

    pub fn to_report_record(
        &self,
        input: &ActiveSetIterationInput,
    ) -> Result<ActiveSetReportRecord, NonlinearSupportError> {
        validate_nonnegative_finite("tolerance", input.tolerance)?;
        Ok(ActiveSetReportRecord {
            iteration: self.iteration,
            max_iterations: input.max_iterations,
            tolerance: input.tolerance,
            residual_norm: self.residual_norm,
            converged: self.converged,
            support_states: self
                .states
                .iter()
                .map(|state| {
                    ActiveSetSupportReportState::new(
                        state.support_id.clone(),
                        state.state,
                        self.changed_supports.contains(&state.support_id),
                    )
                })
                .collect(),
            changed_supports: self.changed_supports.clone(),
            diagnostics: self.diagnostics.clone(),
            assumptions: active_set_report_assumptions(),
            limitations: active_set_report_limitations(),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveSetSupportReportState {
    pub support_id: String,
    pub state: ActiveSetState,
    pub changed: bool,
}

impl ActiveSetSupportReportState {
    pub fn new(support_id: impl Into<String>, state: ActiveSetState, changed: bool) -> Self {
        Self {
            support_id: support_id.into(),
            state,
            changed,
        }
    }

    pub fn state_label(&self) -> &'static str {
        self.state.as_str()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveSetReportRecord {
    pub iteration: usize,
    pub max_iterations: usize,
    pub tolerance: f64,
    pub residual_norm: f64,
    pub converged: bool,
    pub support_states: Vec<ActiveSetSupportReportState>,
    pub changed_supports: Vec<String>,
    pub diagnostics: Vec<SolverDiagnostic>,
    pub assumptions: Vec<String>,
    pub limitations: Vec<String>,
}

impl ActiveSetReportRecord {
    pub fn support_state(&self, support_id: &str) -> Option<&ActiveSetSupportReportState> {
        self.support_states
            .iter()
            .find(|state| state.support_id == support_id)
    }
}

pub fn active_set_report_assumptions() -> Vec<String> {
    vec![
        "Trial displacement and reaction facts are supplied by an external mechanics solve."
            .to_string(),
        "Active-set residual norm is the count of support states changed in this bounded iteration record."
            .to_string(),
        "Support sign conventions are those encoded on each nonlinear support behavior.".to_string(),
        "Unilateral supports use the DEC-067 state-switched complementarity test: engaged supports (including closed gaps) classify on trial reaction sign, released supports classify on trial displacement penetration toward the support or explicit clearance."
            .to_string(),
        "Friction states are classified from the current trial; an assembled integration loop may supply validated current-branch friction states before convergence and diagnostics are formed."
            .to_string(),
    ]
}

pub fn active_set_report_limitations() -> Vec<String> {
    vec![
        "This crate does not assemble or solve the global nonlinear system.".to_string(),
        "Production tolerance policy, sparse solver selection, final constraint strategy, and result-envelope integration remain outside this bounded crate."
            .to_string(),
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub enum NonlinearSupportError {
    NonFiniteInput { name: &'static str, value: f64 },
    NegativeInput { name: &'static str, value: f64 },
    MissingGap { support_id: String },
    MissingFrictionCoefficient { support_id: String },
    MissingTrialState { support_id: String },
    MissingFrictionData { support_id: String },
}

impl fmt::Display for NonlinearSupportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { name, value } => {
                write!(f, "{name} must be finite, got {value}")
            }
            Self::NegativeInput { name, value } => {
                write!(f, "{name} must be nonnegative, got {value}")
            }
            Self::MissingGap { support_id } => {
                write!(
                    f,
                    "missing gap clearance for nonlinear support {support_id}"
                )
            }
            Self::MissingFrictionCoefficient { support_id } => {
                write!(
                    f,
                    "missing friction coefficient for nonlinear support {support_id}"
                )
            }
            Self::MissingTrialState { support_id } => {
                write!(f, "missing trial state for nonlinear support {support_id}")
            }
            Self::MissingFrictionData { support_id } => {
                write!(
                    f,
                    "missing friction reaction data for nonlinear support {support_id}"
                )
            }
        }
    }
}

impl Error for NonlinearSupportError {}

pub fn diagnostic_from_nonlinear_support_error(error: &NonlinearSupportError) -> SolverDiagnostic {
    match error {
        NonlinearSupportError::MissingGap { support_id } => SolverDiagnostic::new(
            SolverDiagnosticCode::InvalidRestraint,
            DiagnosticSeverity::Blocking,
            DiagnosticSource::ModelValidation,
            format!("missing gap clearance for nonlinear support {support_id}"),
        )
        .with_affected_ref(support_id.clone())
        .with_remediation("Provide explicit gap clearance before active-set classification."),
        NonlinearSupportError::MissingFrictionCoefficient { support_id } => SolverDiagnostic::new(
            SolverDiagnosticCode::InvalidRestraint,
            DiagnosticSeverity::Blocking,
            DiagnosticSource::ModelValidation,
            format!("missing friction coefficient for nonlinear support {support_id}"),
        )
        .with_affected_ref(support_id.clone())
        .with_remediation(
            "Provide an explicit friction coefficient before friction support classification.",
        ),
        NonlinearSupportError::MissingTrialState { support_id } => SolverDiagnostic::new(
            SolverDiagnosticCode::InvalidRestraint,
            DiagnosticSeverity::Blocking,
            DiagnosticSource::ModelValidation,
            format!("missing trial state for nonlinear support {support_id}"),
        )
        .with_affected_ref(support_id.clone())
        .with_remediation(
            "Provide trial displacement and reaction facts before active-set classification.",
        ),
        NonlinearSupportError::MissingFrictionData { support_id } => SolverDiagnostic::new(
            SolverDiagnosticCode::InvalidRestraint,
            DiagnosticSeverity::Blocking,
            DiagnosticSource::ModelValidation,
            format!("missing friction reaction data for nonlinear support {support_id}"),
        )
        .with_affected_ref(support_id.clone())
        .with_remediation(
            "Provide normal and tangential reaction facts for friction support classification.",
        ),
        NonlinearSupportError::NonFiniteInput { .. }
        | NonlinearSupportError::NegativeInput { .. } => SolverDiagnostic::new(
            SolverDiagnosticCode::InvalidNumericInput,
            DiagnosticSeverity::Blocking,
            DiagnosticSource::ModelValidation,
            error.to_string(),
        )
        .with_remediation("Correct nonlinear support numeric inputs before mechanics solve use."),
    }
}

pub fn evaluate_active_set_iteration(
    input: &ActiveSetIterationInput,
) -> Result<ActiveSetIteration, NonlinearSupportError> {
    evaluate_active_set_iteration_with_resolved_friction_states(input, &[])
}

/// Evaluate one active-set iteration after applying integration-resolved
/// friction states. The override slice is deliberately separate from the
/// public iteration input so branch evidence remains private to the assembled
/// integration loop.
pub fn evaluate_active_set_iteration_with_resolved_friction_states(
    input: &ActiveSetIterationInput,
    resolved_friction_states: &[SupportStateRecord],
) -> Result<ActiveSetIteration, NonlinearSupportError> {
    validate_nonnegative_finite("tolerance", input.tolerance)?;
    validate_resolved_friction_states(&input.supports, resolved_friction_states)?;

    let mut states = Vec::with_capacity(input.supports.len());
    let mut changed_supports = Vec::new();

    for support in &input.supports {
        let trial = input
            .trial_states
            .iter()
            .find(|candidate| candidate.support_id == support.support_id)
            .ok_or_else(|| NonlinearSupportError::MissingTrialState {
                support_id: support.support_id.clone(),
            })?;

        let prior_state = input
            .prior_states
            .iter()
            .find(|prior| prior.support_id == support.support_id)
            .map(|prior| prior.state);
        let classified_state = classify_support_state(support, trial, prior_state)?;
        let state = resolved_friction_states
            .iter()
            .find(|resolved| resolved.support_id == support.support_id)
            .map_or(classified_state, |resolved| resolved.state);
        let changed = prior_state.is_none_or(|prior| prior != state);

        if changed {
            changed_supports.push(support.support_id.clone());
        }

        states.push(SupportStateRecord::new(support.support_id.clone(), state));
    }

    states.sort_by(|left, right| left.support_id.cmp(&right.support_id));
    changed_supports.sort();

    let residual_norm = changed_supports.len() as f64;
    let mut diagnostics = Vec::new();
    if let Some(diagnostic) = convergence_diagnostic(
        input.iteration,
        input.max_iterations,
        residual_norm,
        input.tolerance,
    )
    .map_err(|error| match error {
        open_pipe_stress_solver_diagnostics::DiagnosticsError::NonFiniteInput { name, value } => {
            NonlinearSupportError::NonFiniteInput { name, value }
        }
        open_pipe_stress_solver_diagnostics::DiagnosticsError::NegativeInput { name, value } => {
            NonlinearSupportError::NegativeInput { name, value }
        }
        open_pipe_stress_solver_diagnostics::DiagnosticsError::InvalidThresholds { .. } => {
            NonlinearSupportError::NegativeInput {
                name: "tolerance",
                value: input.tolerance,
            }
        }
    })? {
        diagnostics.push(with_active_set_context(
            diagnostic,
            &changed_supports,
            &states,
        ));
    }

    Ok(ActiveSetIteration {
        iteration: input.iteration,
        states,
        changed_supports,
        residual_norm,
        converged: residual_norm <= input.tolerance,
        diagnostics,
    })
}

fn validate_resolved_friction_states(
    supports: &[NonlinearSupport],
    resolved_friction_states: &[SupportStateRecord],
) -> Result<(), NonlinearSupportError> {
    let mut seen = HashSet::new();
    for resolved in resolved_friction_states {
        if !seen.insert(resolved.support_id.as_str()) {
            return Err(NonlinearSupportError::MissingFrictionData {
                support_id: resolved.support_id.clone(),
            });
        }
        let Some(support) = supports
            .iter()
            .find(|support| support.support_id == resolved.support_id)
        else {
            return Err(NonlinearSupportError::MissingFrictionData {
                support_id: resolved.support_id.clone(),
            });
        };
        if !matches!(support.behavior, NonlinearSupportBehavior::Friction)
            || resolved.state == ActiveSetState::Active
        {
            return Err(NonlinearSupportError::MissingFrictionData {
                support_id: resolved.support_id.clone(),
            });
        }
    }
    Ok(())
}

pub fn evaluate_active_set_report(
    input: &ActiveSetIterationInput,
) -> Result<ActiveSetReportRecord, NonlinearSupportError> {
    evaluate_active_set_iteration(input)?.to_report_record(input)
}

/// State-switched complementarity classification (DEC-067).
///
/// Engaged unilateral supports (prior state `Active`, including closed gaps)
/// classify on the sign of the trial reaction: contact persists only while the
/// reaction bears in the sense the support can supply (including zero reaction
/// at a closed gap). Released supports
/// (prior state `Inactive`, or an unseeded support) classify on the trial
/// displacement: contact re-engages when the free displacement penetrates into
/// the support (or reaches the explicit gap clearance). This pairing means
/// re-engagement of a lifted support and lift-off of a closed gap are both
/// observable, and the converged state does not depend on which admissible
/// initial state was seeded.
///
/// Friction classifies on the normal first: a normal that is not positive is
/// `Inactive`. With a positive normal, a support whose prior state is
/// `Inactive` was released in this iterate: it carried no tangential
/// restraint, so its trial tangential reaction is zero by construction and
/// cannot tell stick from slip. Such a support classifies, like a released
/// unilateral support, on its free trial displacement (measured from its
/// ground, W-16): displaced (nonzero) it is `Sliding`, and the next iterate
/// applies the bounded force against that displacement; at rest it is
/// `Sticking`. A support with any other prior state (`Sticking`, or an
/// unseeded support whose caller supplies the restrained tangential reaction)
/// classifies on |T| against mu N. A prior `Sliding` support is resolved by
/// the integration loop's branch evidence, which overrides this result.
pub fn classify_support_state(
    support: &NonlinearSupport,
    trial: &TrialSupportState,
    prior_state: Option<ActiveSetState>,
) -> Result<ActiveSetState, NonlinearSupportError> {
    // Public fields permit callers to bypass TrialSupportState constructors.
    validate_finite("displacement", trial.displacement)?;
    validate_finite("reaction", trial.reaction)?;
    if let Some(normal) = trial.normal_reaction {
        validate_finite("normal reaction", normal)?;
    }
    if let Some(tangential) = trial.tangential_reaction {
        validate_finite("tangential reaction", tangential)?;
    }
    let engaged = prior_state == Some(ActiveSetState::Active);
    match support.behavior {
        NonlinearSupportBehavior::OneWay { active_when } => {
            if engaged {
                Ok(state_from_sense(trial.reaction, active_when))
            } else {
                Ok(state_from_penetration(trial.displacement, active_when))
            }
        }
        NonlinearSupportBehavior::Gap { closes_when } => {
            let gap = support
                .gap
                .ok_or_else(|| NonlinearSupportError::MissingGap {
                    support_id: support.support_id.clone(),
                })?;
            validate_nonnegative_finite("gap clearance", gap)?;
            if engaged {
                // A closed gap bears against further motion in the closing
                // direction. Zero reaction is admissible at exact touching,
                // consistent with the released-gap clearance equality below.
                // A reaction that would have to pull
                // the node onto the stop means lift-off of the closed gap.
                let bearing = match closes_when {
                    GapDirection::PositiveDisplacement => trial.reaction <= 0.0,
                    GapDirection::NegativeDisplacement => trial.reaction >= 0.0,
                };
                return Ok(if bearing {
                    ActiveSetState::Active
                } else {
                    ActiveSetState::Inactive
                });
            }
            let closed = match closes_when {
                GapDirection::PositiveDisplacement => trial.displacement >= gap,
                GapDirection::NegativeDisplacement => trial.displacement <= -gap,
            };
            Ok(if closed {
                ActiveSetState::Active
            } else {
                ActiveSetState::Inactive
            })
        }
        NonlinearSupportBehavior::LiftOff { contact_when } => {
            if engaged {
                Ok(state_from_sense(trial.reaction, contact_when))
            } else {
                Ok(state_from_penetration(trial.displacement, contact_when))
            }
        }
        NonlinearSupportBehavior::Friction => {
            let normal = trial.normal_reaction.ok_or_else(|| {
                NonlinearSupportError::MissingFrictionData {
                    support_id: support.support_id.clone(),
                }
            })?;
            let tangential = trial.tangential_reaction.ok_or_else(|| {
                NonlinearSupportError::MissingFrictionData {
                    support_id: support.support_id.clone(),
                }
            })?;
            validate_finite("normal reaction", normal)?;
            validate_finite("tangential reaction", tangential)?;

            if normal <= 0.0 {
                return Ok(ActiveSetState::Inactive);
            }

            let coefficient = support.friction_coefficient.ok_or_else(|| {
                NonlinearSupportError::MissingFrictionCoefficient {
                    support_id: support.support_id.clone(),
                }
            })?;
            validate_nonnegative_finite("friction coefficient", coefficient)?;
            if prior_state == Some(ActiveSetState::Inactive) {
                return Ok(if trial.displacement != 0.0 {
                    ActiveSetState::Sliding
                } else {
                    ActiveSetState::Sticking
                });
            }
            let limit = coefficient * normal.abs();
            if tangential.abs() <= limit {
                Ok(ActiveSetState::Sticking)
            } else {
                Ok(ActiveSetState::Sliding)
            }
        }
    }
}

fn with_active_set_context(
    mut diagnostic: SolverDiagnostic,
    changed_supports: &[String],
    states: &[SupportStateRecord],
) -> SolverDiagnostic {
    if diagnostic.code != SolverDiagnosticCode::NonConvergence {
        return diagnostic;
    }

    let changed = if changed_supports.is_empty() {
        "none".to_string()
    } else {
        changed_supports.join(",")
    };
    let state_summary = if states.is_empty() {
        "none".to_string()
    } else {
        states
            .iter()
            .map(|record| format!("{}={}", record.support_id, record.state.as_str()))
            .collect::<Vec<_>>()
            .join(",")
    };

    diagnostic.message = format!(
        "{}; active-set changed supports: {}; active-set states: {}",
        diagnostic.message, changed, state_summary
    );
    if !changed_supports.is_empty() {
        diagnostic.affected_ref = Some(format!("active-set:{changed}"));
    }
    diagnostic
}

pub fn nonconvergence_code(iteration: &ActiveSetIteration) -> Option<SolverDiagnosticCode> {
    iteration
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == SolverDiagnosticCode::NonConvergence)
        .map(|diagnostic| diagnostic.code)
}

fn state_from_sense(reaction: f64, active_when: ActivationSense) -> ActiveSetState {
    let active = match active_when {
        ActivationSense::PositiveReaction => reaction > 0.0,
        ActivationSense::NegativeReaction => reaction < 0.0,
    };
    if active {
        ActiveSetState::Active
    } else {
        ActiveSetState::Inactive
    }
}

/// Released-support re-engagement test: a support that supplies reaction in
/// the `active_when` sense occupies the opposite displacement side, so the
/// free trial displacement penetrating that side re-engages contact.
fn state_from_penetration(displacement: f64, active_when: ActivationSense) -> ActiveSetState {
    let penetrating = match active_when {
        ActivationSense::PositiveReaction => displacement < 0.0,
        ActivationSense::NegativeReaction => displacement > 0.0,
    };
    if penetrating {
        ActiveSetState::Active
    } else {
        ActiveSetState::Inactive
    }
}

fn validate_finite(name: &'static str, value: f64) -> Result<(), NonlinearSupportError> {
    if !value.is_finite() {
        return Err(NonlinearSupportError::NonFiniteInput { name, value });
    }
    Ok(())
}

fn validate_nonnegative_finite(
    name: &'static str,
    value: f64,
) -> Result<(), NonlinearSupportError> {
    validate_finite(name, value)?;
    if value < 0.0 {
        return Err(NonlinearSupportError::NegativeInput { name, value });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_nonfinite_literal_trials_are_rejected_for_every_behavior() {
        let supports = [
            NonlinearSupport::one_way("s", 0, FrameDof::Ux, ActivationSense::PositiveReaction),
            NonlinearSupport::lift_off("s", 0, FrameDof::Ux, ActivationSense::PositiveReaction),
            NonlinearSupport::gap(
                "s",
                0,
                FrameDof::Ux,
                0.05,
                GapDirection::PositiveDisplacement,
            )
            .unwrap(),
            NonlinearSupport::friction("s", 0, FrameDof::Ux, 0.3).unwrap(),
        ];
        for support in supports {
            for prior in [
                None,
                Some(ActiveSetState::Active),
                Some(ActiveSetState::Inactive),
            ] {
                for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                    for field in 0..4 {
                        let mut trial = TrialSupportState::new("s", 0.0, 0.0)
                            .unwrap()
                            .with_friction_reactions(1.0, 0.0)
                            .unwrap();
                        match field {
                            0 => trial.displacement = value,
                            1 => trial.reaction = value,
                            2 => trial.normal_reaction = Some(value),
                            _ => trial.tangential_reaction = Some(value),
                        }
                        assert!(matches!(
                            classify_support_state(&support, &trial, prior),
                            Err(NonlinearSupportError::NonFiniteInput { .. })
                        ));
                    }
                }
            }
        }
    }

    #[test]
    fn engaged_one_way_support_classifies_on_explicit_reaction_sense() {
        let support = NonlinearSupport::one_way(
            "one-way-1",
            0,
            FrameDof::Uz,
            ActivationSense::PositiveReaction,
        );
        let active_trial = TrialSupportState::new("one-way-1", 0.0, 12.0).unwrap();
        let inactive_trial = TrialSupportState::new("one-way-1", 0.0, -1.0).unwrap();

        assert_eq!(
            classify_support_state(&support, &active_trial, Some(ActiveSetState::Active)).unwrap(),
            ActiveSetState::Active
        );
        assert_eq!(
            classify_support_state(&support, &inactive_trial, Some(ActiveSetState::Active))
                .unwrap(),
            ActiveSetState::Inactive
        );
    }

    #[test]
    fn released_one_way_support_re_engages_on_penetrating_displacement() {
        let support = NonlinearSupport::one_way(
            "one-way-1",
            0,
            FrameDof::Uz,
            ActivationSense::PositiveReaction,
        );
        let penetrating_trial = TrialSupportState::new("one-way-1", -0.02, 0.0).unwrap();
        let separated_trial = TrialSupportState::new("one-way-1", 0.02, 0.0).unwrap();
        let boundary_trial = TrialSupportState::new("one-way-1", 0.0, 0.0).unwrap();

        assert_eq!(
            classify_support_state(&support, &penetrating_trial, Some(ActiveSetState::Inactive))
                .unwrap(),
            ActiveSetState::Active
        );
        assert_eq!(
            classify_support_state(&support, &separated_trial, Some(ActiveSetState::Inactive))
                .unwrap(),
            ActiveSetState::Inactive
        );
        assert_eq!(
            classify_support_state(&support, &boundary_trial, None).unwrap(),
            ActiveSetState::Inactive
        );
    }

    #[test]
    fn gap_support_closes_only_after_explicit_clearance() {
        let support = NonlinearSupport::gap(
            "gap-1",
            0,
            FrameDof::Ux,
            0.25,
            GapDirection::PositiveDisplacement,
        )
        .unwrap();

        let open_trial = TrialSupportState::new("gap-1", 0.20, 0.0).unwrap();
        let closed_trial = TrialSupportState::new("gap-1", 0.25, 0.0).unwrap();

        assert_eq!(
            classify_support_state(&support, &open_trial, Some(ActiveSetState::Inactive)).unwrap(),
            ActiveSetState::Inactive
        );
        assert_eq!(
            classify_support_state(&support, &closed_trial, Some(ActiveSetState::Inactive))
                .unwrap(),
            ActiveSetState::Active
        );
    }

    #[test]
    fn closed_gap_support_classifies_on_bearing_reaction_sign() {
        let support = NonlinearSupport::gap(
            "gap-1",
            0,
            FrameDof::Ux,
            0.25,
            GapDirection::PositiveDisplacement,
        )
        .unwrap();

        let bearing_trial = TrialSupportState::new("gap-1", 0.25, -5.0).unwrap();
        let pulling_trial = TrialSupportState::new("gap-1", 0.25, 4.0).unwrap();
        let touching_trial = TrialSupportState::new("gap-1", 0.25, 0.0).unwrap();

        assert_eq!(
            classify_support_state(&support, &bearing_trial, Some(ActiveSetState::Active)).unwrap(),
            ActiveSetState::Active
        );
        assert_eq!(
            classify_support_state(&support, &pulling_trial, Some(ActiveSetState::Active)).unwrap(),
            ActiveSetState::Inactive
        );
        assert_eq!(
            classify_support_state(&support, &touching_trial, Some(ActiveSetState::Active))
                .unwrap(),
            ActiveSetState::Active
        );
    }

    #[test]
    fn gap_support_without_clearance_is_blocking_model_error() {
        let support = NonlinearSupport {
            support_id: "gap-missing".to_string(),
            node_index: 0,
            dof: FrameDof::Ux,
            behavior: NonlinearSupportBehavior::Gap {
                closes_when: GapDirection::PositiveDisplacement,
            },
            gap: None,
            friction_coefficient: None,
        };
        let trial = TrialSupportState::new("gap-missing", 0.20, 0.0).unwrap();

        let error = classify_support_state(&support, &trial, None).unwrap_err();

        assert_eq!(
            error,
            NonlinearSupportError::MissingGap {
                support_id: "gap-missing".to_string()
            }
        );
        let diagnostic = diagnostic_from_nonlinear_support_error(&error);
        assert_eq!(diagnostic.code, SolverDiagnosticCode::InvalidRestraint);
        assert_eq!(diagnostic.severity, DiagnosticSeverity::Blocking);
        assert_eq!(diagnostic.affected_ref.as_deref(), Some("gap-missing"));
    }

    #[test]
    fn lift_off_support_deactivates_when_contact_reaction_is_lost() {
        let support = NonlinearSupport::lift_off(
            "lift-1",
            0,
            FrameDof::Uz,
            ActivationSense::NegativeReaction,
        );
        let contact_trial = TrialSupportState::new("lift-1", 0.0, -3.0).unwrap();
        let lifted_trial = TrialSupportState::new("lift-1", 0.0, 0.0).unwrap();

        assert_eq!(
            classify_support_state(&support, &contact_trial, Some(ActiveSetState::Active)).unwrap(),
            ActiveSetState::Active
        );
        assert_eq!(
            classify_support_state(&support, &lifted_trial, Some(ActiveSetState::Active)).unwrap(),
            ActiveSetState::Inactive
        );
    }

    #[test]
    fn friction_support_classifies_sticking_and_sliding() {
        let support = NonlinearSupport::friction("friction-1", 0, FrameDof::Ux, 0.30).unwrap();
        let sticking_trial = TrialSupportState::new("friction-1", 0.0, 0.0)
            .unwrap()
            .with_friction_reactions(10.0, 2.5)
            .unwrap();
        let sliding_trial = TrialSupportState::new("friction-1", 0.0, 0.0)
            .unwrap()
            .with_friction_reactions(10.0, 3.5)
            .unwrap();

        assert_eq!(
            classify_support_state(&support, &sticking_trial, None).unwrap(),
            ActiveSetState::Sticking
        );
        assert_eq!(
            classify_support_state(&support, &sliding_trial, None).unwrap(),
            ActiveSetState::Sliding
        );
    }

    #[test]
    fn released_friction_support_classifies_on_its_free_displacement() {
        let support = NonlinearSupport::friction("friction-1", 0, FrameDof::Ux, 0.30).unwrap();
        // Released in the iterate: the tangential reaction is zero by
        // construction, so |T| <= mu N would always say sticking.
        let displaced = TrialSupportState::new("friction-1", -0.042, 0.0)
            .unwrap()
            .with_friction_reactions(5056.0, 0.0)
            .unwrap();
        let at_rest = TrialSupportState::new("friction-1", 0.0, 0.0)
            .unwrap()
            .with_friction_reactions(5056.0, 0.0)
            .unwrap();
        let no_normal = TrialSupportState::new("friction-1", -0.042, 0.0)
            .unwrap()
            .with_friction_reactions(0.0, 0.0)
            .unwrap();
        let released = Some(ActiveSetState::Inactive);

        assert_eq!(
            classify_support_state(&support, &displaced, released).unwrap(),
            ActiveSetState::Sliding
        );
        assert_eq!(
            classify_support_state(&support, &at_rest, released).unwrap(),
            ActiveSetState::Sticking
        );
        assert_eq!(
            classify_support_state(&support, &no_normal, released).unwrap(),
            ActiveSetState::Inactive
        );
    }

    #[test]
    fn sticking_friction_support_still_classifies_on_its_restrained_reaction() {
        let support = NonlinearSupport::friction("friction-1", 0, FrameDof::Ux, 0.30).unwrap();
        // A stuck support's trial displacement is its prescribed ground value;
        // its restrained tangential reaction decides stick or slip.
        let within = TrialSupportState::new("friction-1", 0.0, 2.5)
            .unwrap()
            .with_friction_reactions(10.0, 2.5)
            .unwrap();
        let beyond = TrialSupportState::new("friction-1", 0.0, -3.5)
            .unwrap()
            .with_friction_reactions(10.0, -3.5)
            .unwrap();
        let unloaded = TrialSupportState::new("friction-1", 0.0, 2.5)
            .unwrap()
            .with_friction_reactions(0.0, 2.5)
            .unwrap();
        let stuck = Some(ActiveSetState::Sticking);

        assert_eq!(
            classify_support_state(&support, &within, stuck).unwrap(),
            ActiveSetState::Sticking
        );
        assert_eq!(
            classify_support_state(&support, &beyond, stuck).unwrap(),
            ActiveSetState::Sliding
        );
        assert_eq!(
            classify_support_state(&support, &unloaded, stuck).unwrap(),
            ActiveSetState::Inactive
        );
    }

    #[test]
    fn friction_support_without_contact_is_inactive() {
        let support = NonlinearSupport::friction("friction-1", 0, FrameDof::Ux, 0.30).unwrap();
        let trial = TrialSupportState::new("friction-1", 0.0, 0.0)
            .unwrap()
            .with_friction_reactions(0.0, 1.0)
            .unwrap();

        assert_eq!(
            classify_support_state(&support, &trial, None).unwrap(),
            ActiveSetState::Inactive
        );
    }

    #[test]
    fn friction_support_negative_contact_reaction_is_inactive() {
        let support = NonlinearSupport::friction("friction-1", 0, FrameDof::Ux, 0.30).unwrap();
        let trial = TrialSupportState::new("friction-1", 0.0, 0.0)
            .unwrap()
            .with_friction_reactions(-10.0, 99.0)
            .unwrap();

        assert_eq!(
            classify_support_state(&support, &trial, None).unwrap(),
            ActiveSetState::Inactive
        );
    }

    #[test]
    fn friction_support_without_coefficient_is_blocking_model_error() {
        let support = NonlinearSupport {
            support_id: "friction-missing".to_string(),
            node_index: 0,
            dof: FrameDof::Ux,
            behavior: NonlinearSupportBehavior::Friction,
            gap: None,
            friction_coefficient: None,
        };
        let trial = TrialSupportState::new("friction-missing", 0.0, 0.0)
            .unwrap()
            .with_friction_reactions(10.0, 1.0)
            .unwrap();

        let error = classify_support_state(&support, &trial, None).unwrap_err();

        assert_eq!(
            error,
            NonlinearSupportError::MissingFrictionCoefficient {
                support_id: "friction-missing".to_string()
            }
        );
        let diagnostic = diagnostic_from_nonlinear_support_error(&error);
        assert_eq!(diagnostic.code, SolverDiagnosticCode::InvalidRestraint);
        assert_eq!(diagnostic.severity, DiagnosticSeverity::Blocking);
        assert_eq!(diagnostic.affected_ref.as_deref(), Some("friction-missing"));
    }

    #[test]
    fn friction_support_rejects_nonfinite_public_coefficient() {
        let support = NonlinearSupport {
            support_id: "friction-nan".to_string(),
            node_index: 0,
            dof: FrameDof::Ux,
            behavior: NonlinearSupportBehavior::Friction,
            gap: None,
            friction_coefficient: Some(f64::NAN),
        };
        let trial = TrialSupportState::new("friction-nan", 0.0, 0.0)
            .unwrap()
            .with_friction_reactions(10.0, 1.0)
            .unwrap();

        let error = classify_support_state(&support, &trial, None).unwrap_err();

        match error {
            NonlinearSupportError::NonFiniteInput { name, value } => {
                assert_eq!(name, "friction coefficient");
                assert!(value.is_nan());
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn nonlinear_unit_metadata_uses_explicit_canonical_dimensions() {
        let metadata = NonlinearSupportUnitMetadata::new(
            UnitSystemRef::new("fixture-unit-system").unwrap(),
            QuantityUnitMetadata::new("fixture-displacement", CanonicalDimension::Displacement)
                .unwrap(),
            QuantityUnitMetadata::new("fixture-force", CanonicalDimension::Force).unwrap(),
            QuantityUnitMetadata::new(
                "fixture-friction-coefficient",
                CanonicalDimension::Dimensionless,
            )
            .unwrap(),
        )
        .unwrap();

        assert!(metadata.has_expected_dimensions());
        assert_eq!(metadata.displacement_unit.dimension_id(), "displacement");
        assert_eq!(
            metadata.friction_coefficient_unit.dimension_id(),
            "dimensionless"
        );
    }

    #[test]
    fn nonlinear_missing_data_errors_map_to_solver_diagnostics() {
        let diagnostic =
            diagnostic_from_nonlinear_support_error(&NonlinearSupportError::MissingFrictionData {
                support_id: "friction-1".to_string(),
            });

        assert_eq!(diagnostic.code, SolverDiagnosticCode::InvalidRestraint);
        assert_eq!(diagnostic.severity, DiagnosticSeverity::Blocking);
        assert_eq!(diagnostic.source, DiagnosticSource::ModelValidation);
        assert_eq!(diagnostic.affected_ref.as_deref(), Some("friction-1"));
        assert!(diagnostic.remediation.is_some());
    }

    #[test]
    fn active_set_iteration_converges_when_states_do_not_change() {
        let support = NonlinearSupport::one_way(
            "one-way-1",
            0,
            FrameDof::Uz,
            ActivationSense::PositiveReaction,
        );
        let input = ActiveSetIterationInput {
            iteration: 2,
            max_iterations: 10,
            tolerance: 0.0,
            supports: vec![support],
            trial_states: vec![TrialSupportState::new("one-way-1", 0.0, 5.0).unwrap()],
            prior_states: vec![SupportStateRecord::new("one-way-1", ActiveSetState::Active)],
        };

        let iteration = evaluate_active_set_iteration(&input).unwrap();

        assert!(iteration.converged);
        assert!(iteration.changed_supports.is_empty());
        assert!(iteration.diagnostics.is_empty());
    }

    #[test]
    fn active_set_iteration_uses_current_friction_classification_without_persistence() {
        let support = NonlinearSupport::friction("friction-slide", 0, FrameDof::Ux, 0.30).unwrap();
        let trial = TrialSupportState::new("friction-slide", 0.12, 0.0)
            .unwrap()
            .with_friction_reactions(10.0, 0.0)
            .unwrap();
        assert_eq!(
            classify_support_state(&support, &trial, None).unwrap(),
            ActiveSetState::Sticking
        );

        let input = ActiveSetIterationInput {
            iteration: 2,
            max_iterations: 4,
            tolerance: 0.0,
            supports: vec![support],
            trial_states: vec![trial],
            prior_states: vec![SupportStateRecord::new(
                "friction-slide",
                ActiveSetState::Sliding,
            )],
        };

        let iteration = evaluate_active_set_iteration(&input).unwrap();

        assert!(!iteration.converged);
        assert_eq!(
            iteration.states,
            vec![SupportStateRecord::new(
                "friction-slide",
                ActiveSetState::Sticking
            )]
        );
        assert_eq!(iteration.changed_supports, vec!["friction-slide"]);
    }

    #[test]
    fn active_set_iteration_applies_resolved_friction_state_before_convergence() {
        let support = NonlinearSupport::friction("friction-slide", 0, FrameDof::Ux, 0.30).unwrap();
        let input = ActiveSetIterationInput {
            iteration: 1,
            max_iterations: 4,
            tolerance: 0.0,
            supports: vec![support],
            trial_states: vec![TrialSupportState::new("friction-slide", 0.12, 0.0)
                .unwrap()
                .with_friction_reactions(10.0, 0.0)
                .unwrap()],
            prior_states: vec![SupportStateRecord::new(
                "friction-slide",
                ActiveSetState::Sliding,
            )],
        };

        let iteration = evaluate_active_set_iteration_with_resolved_friction_states(
            &input,
            &[SupportStateRecord::new(
                "friction-slide",
                ActiveSetState::Sliding,
            )],
        )
        .unwrap();

        assert!(iteration.converged);
        assert_eq!(
            iteration.states,
            vec![SupportStateRecord::new(
                "friction-slide",
                ActiveSetState::Sliding
            )]
        );
        assert!(iteration.changed_supports.is_empty());
        assert!(iteration.diagnostics.is_empty());
    }

    #[test]
    fn resolved_friction_states_reject_unknown_duplicate_and_nonfriction_rows() {
        let friction = NonlinearSupport::friction("friction", 0, FrameDof::Ux, 0.30).unwrap();
        let one_way = NonlinearSupport::one_way(
            "one-way",
            0,
            FrameDof::Uy,
            ActivationSense::PositiveReaction,
        );
        let input = ActiveSetIterationInput {
            iteration: 1,
            max_iterations: 4,
            tolerance: 0.0,
            supports: vec![friction, one_way],
            trial_states: vec![
                TrialSupportState::new("friction", 0.0, 0.0)
                    .unwrap()
                    .with_friction_reactions(10.0, 0.0)
                    .unwrap(),
                TrialSupportState::new("one-way", 0.0, 0.0).unwrap(),
            ],
            prior_states: vec![
                SupportStateRecord::new("friction", ActiveSetState::Sticking),
                SupportStateRecord::new("one-way", ActiveSetState::Inactive),
            ],
        };

        for overrides in [
            vec![SupportStateRecord::new("unknown", ActiveSetState::Sliding)],
            vec![
                SupportStateRecord::new("friction", ActiveSetState::Sliding),
                SupportStateRecord::new("friction", ActiveSetState::Sticking),
            ],
            vec![SupportStateRecord::new("one-way", ActiveSetState::Inactive)],
            vec![SupportStateRecord::new("friction", ActiveSetState::Active)],
        ] {
            assert!(evaluate_active_set_iteration_with_resolved_friction_states(
                &input, &overrides
            )
            .is_err());
        }
    }

    #[test]
    fn active_set_iteration_reports_nonconvergence_at_iteration_limit() {
        let support = NonlinearSupport::one_way(
            "one-way-1",
            0,
            FrameDof::Uz,
            ActivationSense::PositiveReaction,
        );
        let input = ActiveSetIterationInput {
            iteration: 3,
            max_iterations: 3,
            tolerance: 0.0,
            supports: vec![support],
            trial_states: vec![TrialSupportState::new("one-way-1", -0.02, 0.0).unwrap()],
            prior_states: vec![SupportStateRecord::new(
                "one-way-1",
                ActiveSetState::Inactive,
            )],
        };

        let iteration = evaluate_active_set_iteration(&input).unwrap();

        assert!(!iteration.converged);
        assert!(iteration.is_blocked());
        assert_eq!(
            nonconvergence_code(&iteration),
            Some(SolverDiagnosticCode::NonConvergence)
        );
        assert_eq!(
            iteration.diagnostics[0].affected_ref.as_deref(),
            Some("active-set:one-way-1")
        );
        assert!(iteration.diagnostics[0]
            .message
            .contains("active-set changed supports: one-way-1"));
        assert!(iteration.diagnostics[0]
            .message
            .contains("one-way-1=active"));
    }

    #[test]
    fn active_set_iteration_converts_to_report_record_with_explicit_fields() {
        let support = NonlinearSupport::one_way(
            "one-way-1",
            0,
            FrameDof::Uz,
            ActivationSense::PositiveReaction,
        );
        let input = ActiveSetIterationInput {
            iteration: 1,
            max_iterations: 5,
            tolerance: 0.0,
            supports: vec![support],
            trial_states: vec![TrialSupportState::new("one-way-1", -0.02, 0.0).unwrap()],
            prior_states: vec![SupportStateRecord::new(
                "one-way-1",
                ActiveSetState::Inactive,
            )],
        };

        let iteration = evaluate_active_set_iteration(&input).unwrap();
        let report = iteration.to_report_record(&input).unwrap();
        let support_report = report.support_state("one-way-1").unwrap();

        assert_eq!(report.iteration, 1);
        assert_eq!(report.max_iterations, 5);
        assert_eq!(report.tolerance, 0.0);
        assert_eq!(report.residual_norm, 1.0);
        assert!(!report.converged);
        assert_eq!(report.changed_supports, vec!["one-way-1".to_string()]);
        assert_eq!(support_report.state, ActiveSetState::Active);
        assert_eq!(support_report.state_label(), "active");
        assert!(support_report.changed);
        assert_eq!(
            report.diagnostics[0].code,
            SolverDiagnosticCode::NonConvergence
        );
        assert!(report
            .assumptions
            .iter()
            .any(|assumption| assumption.contains("residual norm")));
        assert!(report
            .limitations
            .iter()
            .any(|limitation| limitation.contains("does not assemble")));
    }

    #[test]
    fn active_set_report_preserves_nonconvergence_as_structured_diagnostic() {
        let support = NonlinearSupport::one_way(
            "one-way-1",
            0,
            FrameDof::Uz,
            ActivationSense::PositiveReaction,
        );
        let input = ActiveSetIterationInput {
            iteration: 3,
            max_iterations: 3,
            tolerance: 0.0,
            supports: vec![support],
            trial_states: vec![TrialSupportState::new("one-way-1", -0.02, 0.0).unwrap()],
            prior_states: vec![SupportStateRecord::new(
                "one-way-1",
                ActiveSetState::Inactive,
            )],
        };

        let report = evaluate_active_set_report(&input).unwrap();
        let diagnostic = &report.diagnostics[0];
        let support_report = report.support_state("one-way-1").unwrap();

        assert_eq!(report.iteration, 3);
        assert_eq!(report.max_iterations, 3);
        assert_eq!(report.residual_norm, 1.0);
        assert!(!report.converged);
        assert_eq!(support_report.state, ActiveSetState::Active);
        assert!(support_report.changed);
        assert_eq!(diagnostic.code, SolverDiagnosticCode::NonConvergence);
        assert_eq!(diagnostic.severity, DiagnosticSeverity::Failure);
        assert_eq!(
            diagnostic.affected_ref.as_deref(),
            Some("active-set:one-way-1")
        );
        assert!(report
            .limitations
            .iter()
            .any(|limitation| limitation.contains("does not assemble")));
    }

    #[test]
    fn invalid_numeric_inputs_are_rejected() {
        let error = NonlinearSupport::gap(
            "gap-1",
            0,
            FrameDof::Ux,
            f64::NAN,
            GapDirection::PositiveDisplacement,
        )
        .unwrap_err();

        match error {
            NonlinearSupportError::NonFiniteInput { name, value } => {
                assert_eq!(name, "gap clearance");
                assert!(value.is_nan());
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }
}

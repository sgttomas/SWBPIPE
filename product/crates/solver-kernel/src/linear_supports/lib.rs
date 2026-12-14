//! Linear support and restraint mechanics-boundary models.
//!
//! This crate prepares explicit linear support data for the frame-kernel DOF
//! boundary. It does not implement nonlinear support behavior, code checks,
//! protected standards content, or professional approval.

use open_pipe_stress_frame_kernel::restraint_basis::{
    axis_name, BasisFinding, DirectionError, RestraintBasis, SkewDirection, SkewSpring, SkewStop,
};
use open_pipe_stress_frame_kernel::{
    node_dof_index, reduce_system_with_prescribed_displacements, DenseMatrix, DenseVector,
    FrameKernelError, ReducedSystem, DOF_PER_NODE,
};
pub use open_pipe_stress_frame_kernel::{
    CanonicalDimension, FrameDof, QuantityUnitMetadata, UnitSystemRef,
};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupportFamily {
    Anchor,
    Guide,
    LineStop,
    VerticalSupport,
    Spring,
    ImposedDisplacement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantityDimension {
    TranslationalStiffness,
    RotationalStiffness,
    Displacement,
    Rotation,
}

impl QuantityDimension {
    pub fn canonical_dimension(self) -> CanonicalDimension {
        match self {
            Self::TranslationalStiffness => CanonicalDimension::LinearStiffness,
            Self::RotationalStiffness => CanonicalDimension::RotationalStiffness,
            Self::Displacement => CanonicalDimension::Displacement,
            Self::Rotation => CanonicalDimension::Rotation,
        }
    }

    pub fn canonical_dimension_id(self) -> &'static str {
        self.canonical_dimension().as_str()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SupportQuantity {
    pub value: f64,
    pub dimension: QuantityDimension,
    pub unit_system_ref: Option<UnitSystemRef>,
    pub unit_metadata: Option<QuantityUnitMetadata>,
}

impl SupportQuantity {
    pub fn new(value: f64, dimension: QuantityDimension) -> Result<Self, LinearSupportError> {
        validate_finite("support quantity", value)?;
        Ok(Self {
            value,
            dimension,
            unit_system_ref: None,
            unit_metadata: None,
        })
    }

    pub fn positive(value: f64, dimension: QuantityDimension) -> Result<Self, LinearSupportError> {
        validate_positive_finite("support quantity", value)?;
        Ok(Self {
            value,
            dimension,
            unit_system_ref: None,
            unit_metadata: None,
        })
    }

    pub fn with_unit_metadata(
        mut self,
        unit_system_ref: UnitSystemRef,
        unit_metadata: QuantityUnitMetadata,
    ) -> Result<Self, LinearSupportError> {
        let expected = self.dimension.canonical_dimension();
        if unit_metadata.dimension != expected {
            return Err(LinearSupportError::UnitDimensionMismatch {
                expected,
                actual: unit_metadata.dimension,
            });
        }
        self.unit_system_ref = Some(unit_system_ref);
        self.unit_metadata = Some(unit_metadata);
        Ok(self)
    }

    pub fn has_explicit_unit_metadata(&self) -> bool {
        self.unit_system_ref.is_some() && self.unit_metadata.is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeDof {
    pub node_index: usize,
    pub dof: FrameDof,
}

impl NodeDof {
    pub fn new(node_index: usize, dof: FrameDof) -> Self {
        Self { node_index, dof }
    }

    pub fn global_index(&self) -> usize {
        node_dof_index(self.node_index, self.dof)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinearSupport {
    pub support_id: String,
    pub family: SupportFamily,
    pub node_index: usize,
    pub restrained_dofs: Vec<FrameDof>,
    pub stiffness: Option<SupportQuantity>,
    pub imposed_displacement: Option<SupportQuantity>,
}

impl LinearSupport {
    pub fn anchor(support_id: impl Into<String>, node_index: usize) -> Self {
        Self {
            support_id: support_id.into(),
            family: SupportFamily::Anchor,
            node_index,
            restrained_dofs: vec![
                FrameDof::Ux,
                FrameDof::Uy,
                FrameDof::Uz,
                FrameDof::Rx,
                FrameDof::Ry,
                FrameDof::Rz,
            ],
            stiffness: None,
            imposed_displacement: None,
        }
    }

    pub fn guide(
        support_id: impl Into<String>,
        node_index: usize,
        restrained_translations: Vec<FrameDof>,
    ) -> Self {
        Self {
            support_id: support_id.into(),
            family: SupportFamily::Guide,
            node_index,
            restrained_dofs: restrained_translations,
            stiffness: None,
            imposed_displacement: None,
        }
    }

    pub fn line_stop(support_id: impl Into<String>, node_index: usize, dof: FrameDof) -> Self {
        Self {
            support_id: support_id.into(),
            family: SupportFamily::LineStop,
            node_index,
            restrained_dofs: vec![dof],
            stiffness: None,
            imposed_displacement: None,
        }
    }

    pub fn vertical_support(support_id: impl Into<String>, node_index: usize) -> Self {
        Self {
            support_id: support_id.into(),
            family: SupportFamily::VerticalSupport,
            node_index,
            restrained_dofs: vec![FrameDof::Uz],
            stiffness: None,
            imposed_displacement: None,
        }
    }

    pub fn spring(
        support_id: impl Into<String>,
        node_index: usize,
        dof: FrameDof,
        stiffness: Option<SupportQuantity>,
    ) -> Self {
        Self {
            support_id: support_id.into(),
            family: SupportFamily::Spring,
            node_index,
            restrained_dofs: vec![dof],
            stiffness,
            imposed_displacement: None,
        }
    }

    pub fn imposed_displacement(
        support_id: impl Into<String>,
        node_index: usize,
        dof: FrameDof,
        displacement: Option<SupportQuantity>,
    ) -> Self {
        Self {
            support_id: support_id.into(),
            family: SupportFamily::ImposedDisplacement,
            node_index,
            restrained_dofs: vec![dof],
            stiffness: None,
            imposed_displacement: displacement,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpringEntry {
    pub support_id: String,
    pub node_dof: NodeDof,
    pub stiffness: SupportQuantity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImposedDisplacementEntry {
    pub support_id: String,
    pub node_dof: NodeDof,
    pub displacement: SupportQuantity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingCode {
    MissingSupportDof,
    MissingSupportStiffness,
    MissingImposedDisplacement,
    InvalidSupportDof,
    InvalidSupportDimension,
    RepeatedRestrainedDof,
    NodeOutOfRange,
    /// R-7 (DEL-04-03 Work `skew-restraints.md` §4.2): a skewed direction
    /// whose canonical scaling has a subnormal component
    /// (`SUPPORT_DIRECTION_RANGE_UNSUPPORTED`).
    SkewDirectionRange,
    /// §2.2 item 7: two or more skewed stops at one node
    /// (`SUPPORT_SKEW_STOPS_PER_NODE_UNSUPPORTED`; S-K2 removes it).
    SkewStopsPerNode,
    /// §2.2 item 8: the node's exact constraint rank is below its row count
    /// (`SUPPORT_CONSTRAINT_REDUNDANT`).
    ConstraintRedundant,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SupportFinding {
    pub code: FindingCode,
    pub support_id: String,
    pub message: String,
}

impl SupportFinding {
    fn new(code: FindingCode, support_id: &str, message: impl Into<String>) -> Self {
        Self {
            code,
            support_id: support_id.to_string(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoundaryPreparation {
    pub restrained_dofs: Vec<usize>,
    pub springs: Vec<SpringEntry>,
    pub imposed_displacements: Vec<ImposedDisplacementEntry>,
    pub findings: Vec<SupportFinding>,
}

impl BoundaryPreparation {
    pub fn is_blocked(&self) -> bool {
        !self.findings.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SupportApplication {
    pub prepared_boundary: BoundaryPreparation,
    pub stiffness_with_springs: DenseMatrix,
    pub prescribed_dofs: Vec<usize>,
    pub prescribed_displacements: DenseVector,
    pub reduced_system: ReducedSystem,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LinearSupportError {
    NonFiniteInput {
        name: &'static str,
        value: f64,
    },
    NonPositiveInput {
        name: &'static str,
        value: f64,
    },
    UnitDimensionMismatch {
        expected: CanonicalDimension,
        actual: CanonicalDimension,
    },
}

impl fmt::Display for LinearSupportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { name, value } => {
                write!(f, "{name} must be finite, got {value}")
            }
            Self::NonPositiveInput { name, value } => {
                write!(f, "{name} must be positive, got {value}")
            }
            Self::UnitDimensionMismatch { expected, actual } => write!(
                f,
                "support quantity unit dimension must be {}, got {}",
                expected.as_str(),
                actual.as_str()
            ),
        }
    }
}

impl Error for LinearSupportError {}

#[derive(Debug, Clone, PartialEq)]
pub enum SupportApplicationError {
    FrameKernel(FrameKernelError),
    BlockingSupportFindings {
        findings: Vec<SupportFinding>,
    },
    DofCountNotNodeAligned {
        total_dofs: usize,
        dof_per_node: usize,
    },
    SupportDofOutOfRange {
        dof: usize,
        total_dofs: usize,
    },
    PreparedBoundaryMismatch {
        dof: usize,
    },
}

impl fmt::Display for SupportApplicationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrameKernel(error) => {
                write!(f, "frame-kernel boundary validation failed: {error}")
            }
            Self::BlockingSupportFindings { findings } => write!(
                f,
                "support preparation produced {} blocking finding(s)",
                findings.len()
            ),
            Self::DofCountNotNodeAligned {
                total_dofs,
                dof_per_node,
            } => write!(
                f,
                "global DOF count {total_dofs} is not divisible by frame node DOF count {dof_per_node}"
            ),
            Self::SupportDofOutOfRange { dof, total_dofs } => {
                write!(f, "support DOF {dof} is outside total DOF count {total_dofs}")
            }
            Self::PreparedBoundaryMismatch { dof } => write!(
                f,
                "imposed displacement DOF {dof} is not present in prepared boundary DOFs"
            ),
        }
    }
}

impl Error for SupportApplicationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::FrameKernel(error) => Some(error),
            Self::BlockingSupportFindings { .. }
            | Self::DofCountNotNodeAligned { .. }
            | Self::SupportDofOutOfRange { .. }
            | Self::PreparedBoundaryMismatch { .. } => None,
        }
    }
}

impl From<FrameKernelError> for SupportApplicationError {
    fn from(error: FrameKernelError) -> Self {
        Self::FrameKernel(error)
    }
}

pub fn prepare_boundary(node_count: usize, supports: &[LinearSupport]) -> BoundaryPreparation {
    let mut restrained_dofs = Vec::new();
    let mut springs = Vec::new();
    let mut imposed_displacements = Vec::new();
    let mut findings = Vec::new();

    for support in supports {
        if support.node_index >= node_count {
            findings.push(SupportFinding::new(
                FindingCode::NodeOutOfRange,
                &support.support_id,
                format!(
                    "node index {} is outside node count {}",
                    support.node_index, node_count
                ),
            ));
            continue;
        }

        match support.family {
            SupportFamily::Anchor
            | SupportFamily::Guide
            | SupportFamily::LineStop
            | SupportFamily::VerticalSupport => {
                prepare_rigid_support(support, &mut restrained_dofs, &mut findings)
            }
            SupportFamily::Spring => {
                prepare_spring(support, &mut springs, &mut findings);
            }
            SupportFamily::ImposedDisplacement => prepare_imposed_displacement(
                support,
                &mut restrained_dofs,
                &mut imposed_displacements,
                &mut findings,
            ),
        }
    }

    restrained_dofs.sort_unstable();
    BoundaryPreparation {
        restrained_dofs,
        springs,
        imposed_displacements,
        findings,
    }
}

/// R-6/R-7: a skewed record (DEL-04-03 Work `skew-restraints.md` §3.2). It
/// never enters `LinearSupport`: its single DOF token states only that it is
/// translational (§6.4), and `direction` alone governs.
#[derive(Debug, Clone, PartialEq)]
pub struct SkewSupport {
    pub support_id: String,
    pub family: SkewFamily,
    pub node_index: usize,
    /// The authored global vector, as stored (never normalized).
    pub direction: [f64; 3],
    /// A spring's explicit translational stiffness; `None` for a stop.
    pub stiffness: Option<SupportQuantity>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkewFamily {
    LineStop,
    Spring,
}

/// The skewed records' constraint basis beside `prepare_boundary` (which is
/// unchanged): the axis rows are `prepared.restrained_dofs`. Record-level
/// findings come first, in record order (node range, direction, stiffness);
/// if there are none, the per-node findings of `RestraintBasis::build`
/// (§2.2 items 7 and 8, ascending nodes, every node reported). Called only
/// when the lowered model holds a skewed record.
pub fn prepare_skew_boundary(
    node_count: usize,
    prepared: &BoundaryPreparation,
    skew: &[SkewSupport],
) -> Result<RestraintBasis, Vec<SupportFinding>> {
    let mut findings = Vec::new();
    let mut stops = Vec::new();
    let mut springs = Vec::new();
    for support in skew {
        let id = &support.support_id;
        if support.node_index >= node_count {
            findings.push(SupportFinding::new(
                FindingCode::NodeOutOfRange,
                id,
                format!("node index {} is outside node count {}", support.node_index, node_count),
            ));
            continue;
        }
        let direction = match SkewDirection::new(support.direction) {
            Ok(direction) => direction,
            Err(DirectionError::RangeUnsupported { components, scale_exponent }) => {
                let named: Vec<&str> = (0..3).filter(|&i| components[i]).map(axis_name).collect();
                findings.push(SupportFinding::new(
                    FindingCode::SkewDirectionRange,
                    id,
                    format!(
                        "direction component(s) {} are subnormal after the exact canonical scaling 2^{scale_exponent}; \
                         an axis-aligned direction is the authored form if that axis is meant",
                        named.join(", ")
                    ),
                ));
                continue;
            }
            Err(error) => {
                findings.push(SupportFinding::new(
                    FindingCode::InvalidSupportDof,
                    id,
                    format!("a skewed record needs two or more nonzero finite direction components ({error:?})"),
                ));
                continue;
            }
        };
        match support.family {
            SkewFamily::LineStop => {
                if support.stiffness.is_some() {
                    findings.push(SupportFinding::new(
                        FindingCode::InvalidSupportDimension,
                        id,
                        "a skewed line stop is rigid and takes no stiffness",
                    ));
                    continue;
                }
                stops.push(SkewStop { support_id: id.clone(), node: support.node_index, direction });
            }
            SkewFamily::Spring => {
                let Some(stiffness) = &support.stiffness else {
                    findings.push(SupportFinding::new(
                        FindingCode::MissingSupportStiffness,
                        id,
                        "spring support requires explicit stiffness",
                    ));
                    continue;
                };
                if !stiffness.value.is_finite() || stiffness.value < 0.0 {
                    findings.push(SupportFinding::new(
                        FindingCode::MissingSupportStiffness,
                        id,
                        "spring support requires finite nonnegative stiffness",
                    ));
                    continue;
                }
                if stiffness.dimension != QuantityDimension::TranslationalStiffness {
                    findings.push(SupportFinding::new(
                        FindingCode::InvalidSupportDimension,
                        id,
                        "a skewed spring's stiffness must be translational",
                    ));
                    continue;
                }
                springs.push(SkewSpring {
                    support_id: id.clone(),
                    node: support.node_index,
                    direction,
                    stiffness: stiffness.value,
                });
            }
        }
    }
    if !findings.is_empty() {
        return Err(findings);
    }
    RestraintBasis::build(node_count, &prepared.restrained_dofs, stops, springs).map_err(|found| {
        found
            .into_iter()
            .map(|finding| match finding {
                BasisFinding::StopsPerNode { node, supports } => SupportFinding::new(
                    FindingCode::SkewStopsPerNode,
                    &supports[0],
                    format!("node {node} carries {} skewed stops ({})", supports.len(), supports.join(", ")),
                ),
                BasisFinding::Redundant { node, supports } => SupportFinding::new(
                    FindingCode::ConstraintRedundant,
                    &supports[0],
                    format!(
                        "skewed stop {} restrains nothing beyond node {node}'s axis restraints: \
                         its direction has no component on the free translations",
                        supports.join(", ")
                    ),
                ),
                BasisFinding::InvalidInput(detail) => {
                    SupportFinding::new(FindingCode::InvalidSupportDof, "", format!("skew boundary input: {detail}"))
                }
            })
            .collect()
    })
}

pub fn apply_linear_supports(
    global_stiffness: &DenseMatrix,
    force: &DenseVector,
    supports: &[LinearSupport],
) -> Result<SupportApplication, SupportApplicationError> {
    let total_dofs = validate_global_system(global_stiffness, force)?;
    if total_dofs % DOF_PER_NODE != 0 {
        return Err(SupportApplicationError::DofCountNotNodeAligned {
            total_dofs,
            dof_per_node: DOF_PER_NODE,
        });
    }

    let node_count = total_dofs / DOF_PER_NODE;
    let prepared_boundary = prepare_boundary(node_count, supports);
    if prepared_boundary.is_blocked() {
        return Err(SupportApplicationError::BlockingSupportFindings {
            findings: prepared_boundary.findings,
        });
    }

    let mut stiffness_with_springs = global_stiffness.clone();
    for spring in &prepared_boundary.springs {
        let global_dof = spring.node_dof.global_index();
        if global_dof >= total_dofs {
            return Err(SupportApplicationError::SupportDofOutOfRange {
                dof: global_dof,
                total_dofs,
            });
        }
        stiffness_with_springs[global_dof][global_dof] += spring.stiffness.value;
    }

    let prescribed_dofs = prepared_boundary.restrained_dofs.clone();
    let prescribed_displacements =
        prescribed_displacements_for_boundary(&prepared_boundary, &prescribed_dofs)?;
    let reduced_system = reduce_system_with_prescribed_displacements(
        &stiffness_with_springs,
        force,
        &prescribed_dofs,
        &prescribed_displacements,
    )?;

    Ok(SupportApplication {
        prepared_boundary,
        stiffness_with_springs,
        prescribed_dofs,
        prescribed_displacements,
        reduced_system,
    })
}

fn validate_global_system(
    global_stiffness: &DenseMatrix,
    force: &DenseVector,
) -> Result<usize, SupportApplicationError> {
    let validated = reduce_system_with_prescribed_displacements(global_stiffness, force, &[], &[])?;
    Ok(validated.free_dofs.len())
}

fn prescribed_displacements_for_boundary(
    prepared_boundary: &BoundaryPreparation,
    prescribed_dofs: &[usize],
) -> Result<DenseVector, SupportApplicationError> {
    let mut prescribed_displacements = vec![0.0; prescribed_dofs.len()];
    for imposed in &prepared_boundary.imposed_displacements {
        let global_dof = imposed.node_dof.global_index();
        let Some(position) = prescribed_dofs
            .iter()
            .position(|&candidate| candidate == global_dof)
        else {
            return Err(SupportApplicationError::PreparedBoundaryMismatch { dof: global_dof });
        };
        prescribed_displacements[position] = imposed.displacement.value;
    }
    Ok(prescribed_displacements)
}

fn prepare_rigid_support(
    support: &LinearSupport,
    restrained_dofs: &mut Vec<usize>,
    findings: &mut Vec<SupportFinding>,
) {
    if support.restrained_dofs.is_empty() {
        findings.push(SupportFinding::new(
            FindingCode::MissingSupportDof,
            &support.support_id,
            "linear restraint support requires at least one affected DOF",
        ));
        return;
    }

    for &dof in &support.restrained_dofs {
        if !dof_allowed_for_family(support.family, dof) {
            findings.push(SupportFinding::new(
                FindingCode::InvalidSupportDof,
                &support.support_id,
                format!("{:?} is not valid for {:?}", dof, support.family),
            ));
            continue;
        }
        add_restrained_dof(support, dof, restrained_dofs, findings);
    }
}

fn prepare_spring(
    support: &LinearSupport,
    springs: &mut Vec<SpringEntry>,
    findings: &mut Vec<SupportFinding>,
) {
    let Some(&dof) = support.restrained_dofs.first() else {
        findings.push(SupportFinding::new(
            FindingCode::MissingSupportDof,
            &support.support_id,
            "spring support requires one affected DOF",
        ));
        return;
    };

    if support.restrained_dofs.len() != 1 {
        findings.push(SupportFinding::new(
            FindingCode::InvalidSupportDof,
            &support.support_id,
            "scalar spring support requires exactly one affected DOF",
        ));
        return;
    }

    let Some(stiffness) = support.stiffness.clone() else {
        findings.push(SupportFinding::new(
            FindingCode::MissingSupportStiffness,
            &support.support_id,
            "spring support requires explicit stiffness",
        ));
        return;
    };

    if !stiffness.value.is_finite() || stiffness.value < 0.0 {
        findings.push(SupportFinding::new(
            FindingCode::MissingSupportStiffness,
            &support.support_id,
            "spring support requires finite nonnegative stiffness",
        ));
        return;
    }

    if !dimension_matches_dof(stiffness.dimension, dof, true) {
        findings.push(SupportFinding::new(
            FindingCode::InvalidSupportDimension,
            &support.support_id,
            "spring stiffness dimension must match translational or rotational DOF",
        ));
        return;
    }

    springs.push(SpringEntry {
        support_id: support.support_id.clone(),
        node_dof: NodeDof::new(support.node_index, dof),
        stiffness,
    });
}

fn prepare_imposed_displacement(
    support: &LinearSupport,
    restrained_dofs: &mut Vec<usize>,
    imposed_displacements: &mut Vec<ImposedDisplacementEntry>,
    findings: &mut Vec<SupportFinding>,
) {
    let Some(&dof) = support.restrained_dofs.first() else {
        findings.push(SupportFinding::new(
            FindingCode::MissingSupportDof,
            &support.support_id,
            "imposed displacement requires one affected DOF",
        ));
        return;
    };

    let Some(displacement) = support.imposed_displacement.clone() else {
        findings.push(SupportFinding::new(
            FindingCode::MissingImposedDisplacement,
            &support.support_id,
            "imposed displacement requires explicit displacement or rotation",
        ));
        return;
    };

    if !dimension_matches_dof(displacement.dimension, dof, false) {
        findings.push(SupportFinding::new(
            FindingCode::InvalidSupportDimension,
            &support.support_id,
            "imposed value dimension must match translational or rotational DOF",
        ));
        return;
    }

    add_restrained_dof(support, dof, restrained_dofs, findings);
    imposed_displacements.push(ImposedDisplacementEntry {
        support_id: support.support_id.clone(),
        node_dof: NodeDof::new(support.node_index, dof),
        displacement,
    });
}

fn add_restrained_dof(
    support: &LinearSupport,
    dof: FrameDof,
    restrained_dofs: &mut Vec<usize>,
    findings: &mut Vec<SupportFinding>,
) {
    let global_dof = NodeDof::new(support.node_index, dof).global_index();
    if restrained_dofs.contains(&global_dof) {
        findings.push(SupportFinding::new(
            FindingCode::RepeatedRestrainedDof,
            &support.support_id,
            format!("restrained DOF {global_dof} is repeated"),
        ));
        return;
    }
    restrained_dofs.push(global_dof);
}

fn dof_allowed_for_family(family: SupportFamily, dof: FrameDof) -> bool {
    match family {
        SupportFamily::Anchor => true,
        SupportFamily::Guide => dof_is_translational(dof),
        SupportFamily::LineStop => dof_is_translational(dof),
        SupportFamily::VerticalSupport => dof == FrameDof::Uz,
        SupportFamily::Spring | SupportFamily::ImposedDisplacement => true,
    }
}

fn dimension_matches_dof(dimension: QuantityDimension, dof: FrameDof, stiffness: bool) -> bool {
    match (stiffness, dof_is_translational(dof), dimension) {
        (true, true, QuantityDimension::TranslationalStiffness) => true,
        (true, false, QuantityDimension::RotationalStiffness) => true,
        (false, true, QuantityDimension::Displacement) => true,
        (false, false, QuantityDimension::Rotation) => true,
        _ => false,
    }
}

fn dof_is_translational(dof: FrameDof) -> bool {
    matches!(dof, FrameDof::Ux | FrameDof::Uy | FrameDof::Uz)
}

fn validate_finite(name: &'static str, value: f64) -> Result<(), LinearSupportError> {
    if !value.is_finite() {
        return Err(LinearSupportError::NonFiniteInput { name, value });
    }
    Ok(())
}

fn validate_positive_finite(name: &'static str, value: f64) -> Result<(), LinearSupportError> {
    validate_finite(name, value)?;
    if value <= 0.0 {
        return Err(LinearSupportError::NonPositiveInput { name, value });
    }
    Ok(())
}

#[cfg(test)]
mod skew_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use open_pipe_stress_frame_kernel::{RX, RY, RZ, UX, UY, UZ};

    #[test]
    fn audit_spring_literals_are_validated_without_rejecting_zero() {
        for value in [-1., f64::NAN, f64::INFINITY] {
            let support = LinearSupport::spring(
                "s",
                0,
                FrameDof::Ux,
                Some(SupportQuantity {
                    value,
                    dimension: QuantityDimension::TranslationalStiffness,
                    unit_system_ref: None,
                    unit_metadata: None,
                }),
            );
            assert!(prepare_boundary(1, &[support]).is_blocked());
        }
        let mut support = LinearSupport::spring(
            "s",
            0,
            FrameDof::Ux,
            Some(SupportQuantity::new(0., QuantityDimension::TranslationalStiffness).unwrap()),
        );
        assert!(!prepare_boundary(1, &[support.clone()]).is_blocked());
        support.restrained_dofs.push(FrameDof::Uy);
        assert!(prepare_boundary(1, &[support]).is_blocked());
    }

    #[test]
    fn frame_dof_reexport_matches_frame_kernel_boundary() {
        let dof: open_pipe_stress_frame_kernel::FrameDof = FrameDof::Ry;

        assert_eq!(
            NodeDof::new(2, FrameDof::Ry).global_index(),
            open_pipe_stress_frame_kernel::node_dof_index(2, dof)
        );
        assert_eq!(
            open_pipe_stress_frame_kernel::NODE_DOF_ORDER,
            [
                FrameDof::Ux,
                FrameDof::Uy,
                FrameDof::Uz,
                FrameDof::Rx,
                FrameDof::Ry,
                FrameDof::Rz,
            ]
        );
    }

    #[test]
    fn anchor_maps_all_six_node_dofs() {
        let support = LinearSupport::anchor("anchor-1", 1);
        let prepared = prepare_boundary(2, &[support]);

        assert!(!prepared.is_blocked());
        assert_eq!(prepared.restrained_dofs, vec![6, 7, 8, 9, 10, 11]);
        assert!(prepared.springs.is_empty());
    }

    #[test]
    fn support_families_map_expected_linear_dofs() {
        let supports = vec![
            LinearSupport::guide("guide-1", 0, vec![FrameDof::Uy, FrameDof::Uz]),
            LinearSupport::line_stop("stop-1", 1, FrameDof::Ux),
            LinearSupport::vertical_support("vertical-1", 2),
        ];
        let prepared = prepare_boundary(3, &supports);

        assert!(!prepared.is_blocked());
        assert_eq!(prepared.restrained_dofs, vec![1, 2, 6, 14]);
    }

    #[test]
    fn invalid_family_dof_produces_finding_not_default() {
        let support = LinearSupport::guide("guide-1", 0, vec![FrameDof::Ry]);
        let prepared = prepare_boundary(1, &[support]);

        assert!(prepared.is_blocked());
        assert_eq!(prepared.findings[0].code, FindingCode::InvalidSupportDof);
        assert!(prepared.restrained_dofs.is_empty());
    }

    #[test]
    fn spring_requires_explicit_matching_stiffness() {
        let missing = LinearSupport::spring("spring-1", 0, FrameDof::Ux, None);
        let prepared = prepare_boundary(1, &[missing]);

        assert_eq!(
            prepared.findings[0].code,
            FindingCode::MissingSupportStiffness
        );

        let stiffness =
            SupportQuantity::positive(1200.0, QuantityDimension::TranslationalStiffness).unwrap();
        let spring = LinearSupport::spring("spring-2", 0, FrameDof::Ux, Some(stiffness.clone()));
        let prepared = prepare_boundary(1, &[spring]);

        assert!(!prepared.is_blocked());
        assert_eq!(prepared.springs[0].node_dof.global_index(), 0);
        assert_eq!(prepared.springs[0].stiffness, stiffness);
    }

    #[test]
    fn rotational_spring_requires_rotational_stiffness_dimension() {
        let stiffness =
            SupportQuantity::positive(1200.0, QuantityDimension::TranslationalStiffness).unwrap();
        let support = LinearSupport::spring("spring-1", 0, FrameDof::Rz, Some(stiffness));
        let prepared = prepare_boundary(1, &[support]);

        assert_eq!(
            prepared.findings[0].code,
            FindingCode::InvalidSupportDimension
        );
    }

    #[test]
    fn support_quantity_carries_explicit_canonical_unit_metadata() {
        let quantity = SupportQuantity::positive(1200.0, QuantityDimension::TranslationalStiffness)
            .unwrap()
            .with_unit_metadata(
                UnitSystemRef::new("fixture-unit-system").unwrap(),
                QuantityUnitMetadata::new(
                    "fixture-linear-stiffness",
                    CanonicalDimension::LinearStiffness,
                )
                .unwrap(),
            )
            .unwrap();

        assert!(quantity.has_explicit_unit_metadata());
        assert_eq!(
            quantity.dimension.canonical_dimension_id(),
            "linear_stiffness"
        );
        assert_eq!(
            quantity.unit_metadata.as_ref().unwrap().dimension_id(),
            "linear_stiffness"
        );

        let mismatch = SupportQuantity::new(0.003, QuantityDimension::Displacement)
            .unwrap()
            .with_unit_metadata(
                UnitSystemRef::new("fixture-unit-system").unwrap(),
                QuantityUnitMetadata::new("fixture-angle", CanonicalDimension::Rotation).unwrap(),
            );
        assert!(matches!(
            mismatch,
            Err(LinearSupportError::UnitDimensionMismatch {
                expected: CanonicalDimension::Displacement,
                actual: CanonicalDimension::Rotation
            })
        ));
    }

    #[test]
    fn imposed_displacement_restrains_dof_and_records_value() {
        let value = SupportQuantity::new(0.003, QuantityDimension::Displacement).unwrap();
        let support = LinearSupport::imposed_displacement(
            "settlement-1",
            0,
            FrameDof::Uz,
            Some(value.clone()),
        );
        let prepared = prepare_boundary(1, &[support]);

        assert!(!prepared.is_blocked());
        assert_eq!(prepared.restrained_dofs, vec![2]);
        assert_eq!(prepared.imposed_displacements[0].displacement, value);
    }

    #[test]
    fn repeated_restrained_dof_is_reported() {
        let supports = vec![
            LinearSupport::vertical_support("vertical-1", 0),
            LinearSupport::line_stop("stop-1", 0, FrameDof::Uz),
        ];
        let prepared = prepare_boundary(1, &supports);

        assert!(prepared.is_blocked());
        assert_eq!(
            prepared.findings[0].code,
            FindingCode::RepeatedRestrainedDof
        );
        assert_eq!(prepared.restrained_dofs, vec![2]);
    }

    #[test]
    fn node_out_of_range_is_reported() {
        let support = LinearSupport::anchor("anchor-1", 2);
        let prepared = prepare_boundary(2, &[support]);

        assert!(prepared.is_blocked());
        assert_eq!(prepared.findings[0].code, FindingCode::NodeOutOfRange);
        assert!(prepared.restrained_dofs.is_empty());
    }

    #[test]
    fn application_adds_spring_stiffness_to_global_diagonal() {
        let mut stiffness = dense_fixture(DOF_PER_NODE * 2);
        stiffness[DOF_PER_NODE + RY][DOF_PER_NODE + RY] = 40.0;
        let force = vec![0.0; DOF_PER_NODE * 2];
        let spring_stiffness =
            SupportQuantity::positive(15.0, QuantityDimension::RotationalStiffness).unwrap();
        let support = LinearSupport::spring("spring-ry", 1, FrameDof::Ry, Some(spring_stiffness));

        let application = apply_linear_supports(&stiffness, &force, &[support]).unwrap();

        assert_close(
            application.stiffness_with_springs[DOF_PER_NODE + RY][DOF_PER_NODE + RY],
            55.0,
        );
        assert_close(
            application.reduced_system.stiffness[DOF_PER_NODE + RY][DOF_PER_NODE + RY],
            55.0,
        );
        assert_close(stiffness[DOF_PER_NODE + RY][DOF_PER_NODE + RY], 40.0);
    }

    #[test]
    fn imposed_displacement_application_adjusts_force_through_frame_kernel_boundary() {
        let mut stiffness = dense_fixture(DOF_PER_NODE * 2);
        stiffness[UX][UY] = 2.0;
        stiffness[UY][UX] = 2.0;
        stiffness[UZ][UY] = 4.0;
        stiffness[UY][UZ] = 4.0;
        let mut force = vec![0.0; DOF_PER_NODE * 2];
        force[UX] = 100.0;
        force[UZ] = 300.0;
        let displacement = SupportQuantity::new(5.0, QuantityDimension::Displacement).unwrap();
        let support = LinearSupport::imposed_displacement(
            "settlement-uy",
            0,
            FrameDof::Uy,
            Some(displacement),
        );

        let application = apply_linear_supports(&stiffness, &force, &[support]).unwrap();

        assert_eq!(application.prescribed_dofs, vec![UY]);
        assert_eq!(application.prescribed_displacements, vec![5.0]);
        assert_eq!(application.reduced_system.free_dofs[0], UX);
        assert_eq!(application.reduced_system.free_dofs[1], UZ);
        assert_close(application.reduced_system.force[0], 90.0);
        assert_close(application.reduced_system.force[1], 280.0);
    }

    #[test]
    fn rigid_support_application_matches_zero_displacement_reduction() {
        let mut stiffness = dense_fixture(DOF_PER_NODE * 2);
        stiffness[DOF_PER_NODE + UX][UX] = 3.0;
        stiffness[UX][DOF_PER_NODE + UX] = 3.0;
        let force: Vec<f64> = (0..DOF_PER_NODE * 2).map(|index| index as f64).collect();
        let support = LinearSupport::anchor("anchor-1", 0);

        let application = apply_linear_supports(&stiffness, &force, &[support]).unwrap();
        let legacy = open_pipe_stress_frame_kernel::reduce_system(
            &stiffness,
            &force,
            &[UX, UY, UZ, RX, RY, RZ],
        )
        .unwrap();

        assert_eq!(application.prescribed_dofs, vec![UX, UY, UZ, RX, RY, RZ]);
        assert_eq!(
            application.prescribed_displacements,
            vec![0.0; DOF_PER_NODE]
        );
        assert_eq!(application.reduced_system, legacy);
    }

    #[test]
    fn support_findings_block_application_before_reduction() {
        let stiffness = dense_fixture(DOF_PER_NODE * 2);
        let force = vec![0.0; DOF_PER_NODE * 2];
        let supports = vec![
            LinearSupport::vertical_support("vertical-1", 0),
            LinearSupport::line_stop("stop-1", 0, FrameDof::Uz),
            LinearSupport::spring("spring-1", 0, FrameDof::Ux, None),
            LinearSupport::anchor("anchor-out-of-range", 2),
        ];

        let error = apply_linear_supports(&stiffness, &force, &supports).unwrap_err();

        let SupportApplicationError::BlockingSupportFindings { findings } = error else {
            panic!("expected blocking support findings");
        };
        let codes: Vec<FindingCode> = findings.iter().map(|finding| finding.code).collect();
        assert!(codes.contains(&FindingCode::RepeatedRestrainedDof));
        assert!(codes.contains(&FindingCode::MissingSupportStiffness));
        assert!(codes.contains(&FindingCode::NodeOutOfRange));
    }

    fn dense_fixture(size: usize) -> DenseMatrix {
        let mut stiffness = vec![vec![0.0; size]; size];
        for (index, row) in stiffness.iter_mut().enumerate() {
            row[index] = (index + 1) as f64;
        }
        stiffness
    }

    fn assert_close(actual: f64, expected: f64) {
        let difference = (actual - expected).abs();
        assert!(
            difference <= 1.0e-9,
            "expected {expected}, got {actual}; difference {difference}"
        );
    }
}

use crate::{open_pipe_stress_frame_kernel};

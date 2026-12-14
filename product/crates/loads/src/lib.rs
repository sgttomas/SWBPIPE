//! Code-neutral primitive load case mechanics.
//!
//! This crate prepares explicit primitive loads for solver-boundary consumers.
//! It does not encode design-code load combinations, protected standards
//! content, proprietary project data, rule-pack checks, or professional
//! approval.

pub mod load_diagnostics;

/// The per-case exact load ledger and its typed force (S11-K). Producers push
/// each contribution term by term; the solve seams accept only these types.
pub use open_pipe_stress_frame_kernel::load_ledger::{
    AssembledForce, ForceTerm, ForceTermKind, LedgerError, LedgerEvidence, LoadLedger, ReducedForce,
};
use open_pipe_stress_frame_kernel::{DOF_PER_NODE, UX, UY, UZ};
use open_pipe_stress_frame_kernel::open_pipe_stress_linear_supports::{FrameDof, NodeDof};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimitiveLoadCategory {
    Weight,
    Pressure,
    Thermal,
    ImposedDisplacement,
    Hydrotest,
    Wind,
    Seismic,
    Occasional,
}

impl PrimitiveLoadCategory {
    pub const ALL: [Self; 8] = [
        Self::Weight,
        Self::Pressure,
        Self::Thermal,
        Self::ImposedDisplacement,
        Self::Hydrotest,
        Self::Wind,
        Self::Seismic,
        Self::Occasional,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Weight => "weight",
            Self::Pressure => "pressure",
            Self::Thermal => "thermal",
            Self::ImposedDisplacement => "imposed_displacement",
            Self::Hydrotest => "hydrotest",
            Self::Wind => "wind",
            Self::Seismic => "seismic",
            Self::Occasional => "occasional",
        }
    }

    pub fn is_equivalent_static(self) -> bool {
        matches!(self, Self::Wind | Self::Seismic | Self::Occasional)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadTarget {
    Node(usize),
    Element(usize),
    Support { node_index: usize, dof: FrameDof },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadDimension {
    Force,
    Moment,
    ForcePerLength,
    Pressure,
    TemperatureChange,
    Acceleration,
    Displacement,
    Rotation,
}

impl LoadDimension {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Force => "force",
            Self::Moment => "moment",
            Self::ForcePerLength => "force_per_length",
            Self::Pressure => "pressure",
            Self::TemperatureChange => "temperature_change",
            Self::Acceleration => "acceleration",
            Self::Displacement => "displacement",
            Self::Rotation => "rotation",
        }
    }

    pub fn canonical_dimension(self) -> CanonicalDimension {
        CanonicalDimension::from_load_dimension(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanonicalDimension {
    Dimensionless,
    Length,
    Mass,
    Time,
    Temperature,
    TemperatureInterval,
    Angle,
    Rotation,
    Force,
    ForcePerLength,
    Moment,
    Pressure,
    Stress,
    Area,
    Volume,
    Density,
    LinearStiffness,
    RotationalStiffness,
    Displacement,
    Velocity,
    Acceleration,
    ThermalConductivity,
    SpecificHeat,
    ThermalExpansionCoefficient,
    SecondMomentArea,
    SectionModulus,
    MassPerLength,
    VolumePerLength,
    Slope,
    Tbd,
}

impl CanonicalDimension {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dimensionless => "dimensionless",
            Self::Length => "length",
            Self::Mass => "mass",
            Self::Time => "time",
            Self::Temperature => "temperature",
            Self::TemperatureInterval => "temperature_interval",
            Self::Angle => "angle",
            Self::Rotation => "rotation",
            Self::Force => "force",
            Self::ForcePerLength => "force_per_length",
            Self::Moment => "moment",
            Self::Pressure => "pressure",
            Self::Stress => "stress",
            Self::Area => "area",
            Self::Volume => "volume",
            Self::Density => "density",
            Self::LinearStiffness => "linear_stiffness",
            Self::RotationalStiffness => "rotational_stiffness",
            Self::Displacement => "displacement",
            Self::Velocity => "velocity",
            Self::Acceleration => "acceleration",
            Self::ThermalConductivity => "thermal_conductivity",
            Self::SpecificHeat => "specific_heat",
            Self::ThermalExpansionCoefficient => "thermal_expansion_coefficient",
            Self::SecondMomentArea => "second_moment_area",
            Self::SectionModulus => "section_modulus",
            Self::MassPerLength => "mass_per_length",
            Self::VolumePerLength => "volume_per_length",
            Self::Slope => "slope",
            Self::Tbd => "TBD",
        }
    }

    pub fn from_schema_value(value: &str) -> Result<Self, BoundaryMetadataError> {
        match value {
            "dimensionless" => Ok(Self::Dimensionless),
            "length" => Ok(Self::Length),
            "mass" => Ok(Self::Mass),
            "time" => Ok(Self::Time),
            "temperature" => Ok(Self::Temperature),
            "temperature_interval" => Ok(Self::TemperatureInterval),
            "angle" => Ok(Self::Angle),
            "rotation" => Ok(Self::Rotation),
            "force" => Ok(Self::Force),
            "force_per_length" => Ok(Self::ForcePerLength),
            "moment" => Ok(Self::Moment),
            "pressure" => Ok(Self::Pressure),
            "stress" => Ok(Self::Stress),
            "area" => Ok(Self::Area),
            "volume" => Ok(Self::Volume),
            "density" => Ok(Self::Density),
            "linear_stiffness" => Ok(Self::LinearStiffness),
            "rotational_stiffness" => Ok(Self::RotationalStiffness),
            "displacement" => Ok(Self::Displacement),
            "velocity" => Ok(Self::Velocity),
            "acceleration" => Ok(Self::Acceleration),
            "thermal_conductivity" => Ok(Self::ThermalConductivity),
            "specific_heat" => Ok(Self::SpecificHeat),
            "thermal_expansion_coefficient" => Ok(Self::ThermalExpansionCoefficient),
            "second_moment_area" => Ok(Self::SecondMomentArea),
            "section_modulus" => Ok(Self::SectionModulus),
            "mass_per_length" => Ok(Self::MassPerLength),
            "volume_per_length" => Ok(Self::VolumePerLength),
            "slope" => Ok(Self::Slope),
            "TBD" => Ok(Self::Tbd),
            "temperature_difference" => Err(BoundaryMetadataError::RetiredDimensionAlias {
                alias: value.to_string(),
                replacement: "temperature_interval",
            }),
            "area_moment" => Err(BoundaryMetadataError::RetiredDimensionAlias {
                alias: value.to_string(),
                replacement: "second_moment_area",
            }),
            "stiffness" => Err(BoundaryMetadataError::RetiredDimensionAlias {
                alias: value.to_string(),
                replacement: "linear_stiffness or rotational_stiffness",
            }),
            _ => Err(BoundaryMetadataError::UnknownCanonicalDimension {
                value: value.to_string(),
            }),
        }
    }

    pub fn from_load_dimension(dimension: LoadDimension) -> Self {
        match dimension {
            LoadDimension::Force => Self::Force,
            LoadDimension::Moment => Self::Moment,
            LoadDimension::ForcePerLength => Self::ForcePerLength,
            LoadDimension::Pressure => Self::Pressure,
            LoadDimension::TemperatureChange => Self::TemperatureInterval,
            LoadDimension::Acceleration => Self::Acceleration,
            LoadDimension::Displacement => Self::Displacement,
            LoadDimension::Rotation => Self::Rotation,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundaryMetadataError {
    MissingField {
        field: &'static str,
    },
    EmptyCollection {
        field: &'static str,
    },
    NonFiniteValue {
        field: &'static str,
    },
    DuplicateLoadId {
        load_id: String,
    },
    LoadCategoryMismatch {
        load_id: String,
        expected: PrimitiveLoadCategory,
        actual: PrimitiveLoadCategory,
    },
    UnknownCanonicalDimension {
        value: String,
    },
    RetiredDimensionAlias {
        alias: String,
        replacement: &'static str,
    },
    DimensionMismatch {
        expected: CanonicalDimension,
        actual: CanonicalDimension,
    },
    SchemaBindingMismatch {
        expected: CanonicalSchemaBinding,
        actual: CanonicalSchemaBinding,
    },
}

impl fmt::Display for BoundaryMetadataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingField { field } => write!(f, "{field} is required at the boundary"),
            Self::EmptyCollection { field } => {
                write!(f, "{field} must contain at least one entry")
            }
            Self::NonFiniteValue { field } => write!(f, "{field} must be finite"),
            Self::DuplicateLoadId { load_id } => {
                write!(f, "duplicate primitive load id {load_id}")
            }
            Self::LoadCategoryMismatch {
                load_id,
                expected,
                actual,
            } => write!(
                f,
                "primitive load {load_id} has category {actual:?}; expected {expected:?}"
            ),
            Self::UnknownCanonicalDimension { value } => {
                write!(f, "{value} is not an accepted canonical dimension")
            }
            Self::RetiredDimensionAlias { alias, replacement } => {
                write!(f, "{alias} is retired; use {replacement}")
            }
            Self::DimensionMismatch { expected, actual } => write!(
                f,
                "canonical dimension mismatch: expected {}, got {}",
                expected.as_str(),
                actual.as_str()
            ),
            Self::SchemaBindingMismatch { expected, actual } => write!(
                f,
                "schema binding mismatch: expected {}, got {}",
                expected.schema_ref(),
                actual.schema_ref()
            ),
        }
    }
}

impl Error for BoundaryMetadataError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantityUnitMetadata {
    pub unit: String,
    pub dimension: CanonicalDimension,
    pub unit_system_ref: String,
}

impl QuantityUnitMetadata {
    pub fn new(
        unit: impl Into<String>,
        dimension: CanonicalDimension,
        unit_system_ref: impl Into<String>,
    ) -> Result<Self, BoundaryMetadataError> {
        let metadata = Self {
            unit: unit.into(),
            dimension,
            unit_system_ref: unit_system_ref.into(),
        };
        metadata.validate()?;
        Ok(metadata)
    }

    pub fn from_schema_values(
        unit: impl Into<String>,
        dimension: &str,
        unit_system_ref: impl Into<String>,
    ) -> Result<Self, BoundaryMetadataError> {
        Self::new(
            unit,
            CanonicalDimension::from_schema_value(dimension)?,
            unit_system_ref,
        )
    }

    pub fn validate(&self) -> Result<(), BoundaryMetadataError> {
        validate_boundary_ref("unit", &self.unit)?;
        validate_boundary_ref("unit_system_ref", &self.unit_system_ref)?;
        if self.dimension == CanonicalDimension::Tbd {
            return Err(BoundaryMetadataError::MissingField { field: "dimension" });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanonicalSchemaBinding {
    ModelLoadCase,
    ModelLoadRecord,
    ModelResultValue,
    ResultsQuantityResult,
}

impl CanonicalSchemaBinding {
    pub fn schema_ref(self) -> &'static str {
        match self {
            Self::ModelLoadCase => "schemas/model.schema.yaml#/$defs/LoadCase",
            Self::ModelLoadRecord => "schemas/model.schema.yaml#/$defs/LoadRecord",
            Self::ModelResultValue => "schemas/results.v0.3.schema.yaml#/$defs/QuantityResult",
            Self::ResultsQuantityResult => "schemas/results.schema.yaml#/$defs/QuantityResult",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryCanonicalization {
    JsonJcs,
}

impl BoundaryCanonicalization {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::JsonJcs => "JCS",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundaryRecordRef {
    pub record_id: String,
    pub schema_binding: CanonicalSchemaBinding,
    pub target_ref: String,
    pub basis_ref: String,
    pub payload_ref: String,
    pub payload_hash_ref: String,
    pub canonicalization: BoundaryCanonicalization,
}

impl BoundaryRecordRef {
    pub fn new(
        record_id: impl Into<String>,
        schema_binding: CanonicalSchemaBinding,
        target_ref: impl Into<String>,
        basis_ref: impl Into<String>,
        payload_ref: impl Into<String>,
        payload_hash_ref: impl Into<String>,
    ) -> Result<Self, BoundaryMetadataError> {
        let record = Self {
            record_id: record_id.into(),
            schema_binding,
            target_ref: target_ref.into(),
            basis_ref: basis_ref.into(),
            payload_ref: payload_ref.into(),
            payload_hash_ref: payload_hash_ref.into(),
            canonicalization: BoundaryCanonicalization::JsonJcs,
        };
        record.validate()?;
        Ok(record)
    }

    pub fn validate(&self) -> Result<(), BoundaryMetadataError> {
        validate_boundary_ref("record_id", &self.record_id)?;
        validate_boundary_ref("target_ref", &self.target_ref)?;
        validate_boundary_ref("basis_ref", &self.basis_ref)?;
        validate_boundary_ref("payload_ref", &self.payload_ref)?;
        validate_boundary_ref("payload_hash_ref", &self.payload_hash_ref)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoundaryQuantityRecord {
    pub record: BoundaryRecordRef,
    pub value: f64,
    pub unit: QuantityUnitMetadata,
    pub provenance_ref: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimitiveLoadCaseKind {
    Weight,
    Pressure,
    Thermal,
    ImposedDisplacement,
    Hydrotest,
    Wind,
    Seismic,
    Occasional,
}

impl PrimitiveLoadCaseKind {
    pub fn schema_load_type(self) -> &'static str {
        match self {
            Self::Weight => "weight",
            Self::Pressure => "pressure",
            Self::Thermal => "temperature",
            Self::ImposedDisplacement => "imposed_displacement",
            Self::Hydrotest => "hydrotest",
            Self::Wind => "wind",
            Self::Seismic => "seismic",
            Self::Occasional => "user_occasional",
        }
    }

    pub fn primitive_category(self) -> PrimitiveLoadCategory {
        match self {
            Self::Weight => PrimitiveLoadCategory::Weight,
            Self::Pressure => PrimitiveLoadCategory::Pressure,
            Self::Thermal => PrimitiveLoadCategory::Thermal,
            Self::ImposedDisplacement => PrimitiveLoadCategory::ImposedDisplacement,
            Self::Hydrotest => PrimitiveLoadCategory::Hydrotest,
            Self::Wind => PrimitiveLoadCategory::Wind,
            Self::Seismic => PrimitiveLoadCategory::Seismic,
            Self::Occasional => PrimitiveLoadCategory::Occasional,
        }
    }

    pub fn from_primitive_category(category: PrimitiveLoadCategory) -> Self {
        match category {
            PrimitiveLoadCategory::Weight => Self::Weight,
            PrimitiveLoadCategory::Pressure => Self::Pressure,
            PrimitiveLoadCategory::Thermal => Self::Thermal,
            PrimitiveLoadCategory::ImposedDisplacement => Self::ImposedDisplacement,
            PrimitiveLoadCategory::Hydrotest => Self::Hydrotest,
            PrimitiveLoadCategory::Wind => Self::Wind,
            PrimitiveLoadCategory::Seismic => Self::Seismic,
            PrimitiveLoadCategory::Occasional => Self::Occasional,
        }
    }
}

impl PrimitiveLoadCategory {
    pub fn load_case_kind(self) -> PrimitiveLoadCaseKind {
        PrimitiveLoadCaseKind::from_primitive_category(self)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrimitiveLoadCaseRecord {
    pub record: BoundaryRecordRef,
    pub name: String,
    pub load_type: PrimitiveLoadCaseKind,
    pub loads: Vec<PrimitiveLoad>,
    pub provenance_ref: String,
}

impl PrimitiveLoadCaseRecord {
    pub fn new(
        record: BoundaryRecordRef,
        name: impl Into<String>,
        load_type: PrimitiveLoadCaseKind,
        loads: Vec<PrimitiveLoad>,
        provenance_ref: impl Into<String>,
    ) -> Result<Self, BoundaryMetadataError> {
        require_schema_binding(record.schema_binding, CanonicalSchemaBinding::ModelLoadCase)?;
        record.validate()?;
        let name = name.into();
        validate_boundary_ref("name", &name)?;
        if loads.is_empty() {
            return Err(BoundaryMetadataError::EmptyCollection { field: "loads" });
        }
        let provenance_ref = provenance_ref.into();
        validate_boundary_ref("provenance_ref", &provenance_ref)?;

        let expected_category = load_type.primitive_category();
        let mut sorted_loads = loads;
        sorted_loads.sort_by(|a, b| a.load_id.cmp(&b.load_id));
        let mut previous_id: Option<&str> = None;
        for load in &sorted_loads {
            validate_boundary_ref("load_id", &load.load_id)?;
            if previous_id == Some(load.load_id.as_str()) {
                return Err(BoundaryMetadataError::DuplicateLoadId {
                    load_id: load.load_id.clone(),
                });
            }
            if load.category != expected_category {
                return Err(BoundaryMetadataError::LoadCategoryMismatch {
                    load_id: load.load_id.clone(),
                    expected: expected_category,
                    actual: load.category,
                });
            }
            previous_id = Some(load.load_id.as_str());
        }

        Ok(Self {
            record,
            name,
            load_type,
            loads: sorted_loads,
            provenance_ref,
        })
    }

    pub fn schema_load_type(&self) -> &'static str {
        self.load_type.schema_load_type()
    }

    pub fn load_ids(&self) -> Vec<&str> {
        self.loads
            .iter()
            .map(|load| load.load_id.as_str())
            .collect()
    }

    pub fn canonical_field_pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            ("basis_ref", self.record.basis_ref.clone()),
            (
                "canonicalization",
                self.record.canonicalization.as_str().to_string(),
            ),
            ("load_ids", self.load_ids().join(",")),
            ("load_type", self.schema_load_type().to_string()),
            ("name", self.name.clone()),
            ("payload_hash_ref", self.record.payload_hash_ref.clone()),
            ("payload_ref", self.record.payload_ref.clone()),
            ("provenance_ref", self.provenance_ref.clone()),
            ("record_id", self.record.record_id.clone()),
            (
                "schema_ref",
                self.record.schema_binding.schema_ref().to_string(),
            ),
            ("target_ref", self.record.target_ref.clone()),
        ]
    }

    pub fn round_trip_key(&self) -> String {
        self.canonical_field_pairs()
            .into_iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl BoundaryQuantityRecord {
    pub fn new(
        record: BoundaryRecordRef,
        value: f64,
        unit: QuantityUnitMetadata,
        provenance_ref: impl Into<String>,
    ) -> Result<Self, BoundaryMetadataError> {
        if !value.is_finite() {
            return Err(BoundaryMetadataError::NonFiniteValue { field: "value" });
        }
        record.validate()?;
        unit.validate()?;
        let boundary_record = Self {
            record,
            value,
            unit,
            provenance_ref: provenance_ref.into(),
        };
        validate_boundary_ref("provenance_ref", &boundary_record.provenance_ref)?;
        Ok(boundary_record)
    }

    pub fn from_load_dimension(
        record: BoundaryRecordRef,
        value: f64,
        dimension: LoadDimension,
        unit: QuantityUnitMetadata,
        provenance_ref: impl Into<String>,
    ) -> Result<Self, BoundaryMetadataError> {
        Self::from_canonical_dimension(
            record,
            value,
            CanonicalDimension::from_load_dimension(dimension),
            unit,
            provenance_ref,
        )
    }

    pub fn from_canonical_dimension(
        record: BoundaryRecordRef,
        value: f64,
        expected_dimension: CanonicalDimension,
        unit: QuantityUnitMetadata,
        provenance_ref: impl Into<String>,
    ) -> Result<Self, BoundaryMetadataError> {
        if unit.dimension != expected_dimension {
            return Err(BoundaryMetadataError::DimensionMismatch {
                expected: expected_dimension,
                actual: unit.dimension,
            });
        }
        Self::new(record, value, unit, provenance_ref)
    }

    pub fn canonical_field_pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            ("basis_ref", self.record.basis_ref.clone()),
            (
                "canonicalization",
                self.record.canonicalization.as_str().to_string(),
            ),
            ("dimension", self.unit.dimension.as_str().to_string()),
            ("payload_hash_ref", self.record.payload_hash_ref.clone()),
            ("payload_ref", self.record.payload_ref.clone()),
            ("provenance_ref", self.provenance_ref.clone()),
            ("record_id", self.record.record_id.clone()),
            (
                "schema_ref",
                self.record.schema_binding.schema_ref().to_string(),
            ),
            ("target_ref", self.record.target_ref.clone()),
            ("unit", self.unit.unit.clone()),
            ("unit_system_ref", self.unit.unit_system_ref.clone()),
            ("value", self.value.to_string()),
        ]
    }

    pub fn round_trip_key(&self) -> String {
        self.canonical_field_pairs()
            .into_iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn validate_boundary_ref(field: &'static str, value: &str) -> Result<(), BoundaryMetadataError> {
    if boundary_ref_is_missing(value) {
        return Err(BoundaryMetadataError::MissingField { field });
    }
    Ok(())
}

fn boundary_ref_is_missing(value: &str) -> bool {
    value.trim().is_empty() || value.trim() == "TBD"
}

fn primitive_load_affected_object(load_id: &str) -> String {
    if boundary_ref_is_missing(load_id) {
        "primitive-load:<missing-load-id>".to_string()
    } else {
        format!("primitive-load:{}", load_id.trim())
    }
}

fn solver_contribution_affected_object(source_id: &str) -> String {
    if boundary_ref_is_missing(source_id) {
        "solver-load-contribution:<missing-source-id>".to_string()
    } else {
        format!("solver-load-contribution:{}", source_id.trim())
    }
}

fn require_schema_binding(
    actual: CanonicalSchemaBinding,
    expected: CanonicalSchemaBinding,
) -> Result<(), BoundaryMetadataError> {
    if actual != expected {
        return Err(BoundaryMetadataError::SchemaBindingMismatch { expected, actual });
    }
    Ok(())
}

fn diagnostic_class_for_load_finding(code: FindingCode) -> LoadDiagnosticClass {
    match code {
        FindingCode::MissingLoadId
        | FindingCode::MissingLoadTarget
        | FindingCode::MissingLoadMagnitude
        | FindingCode::MissingElementSpan
        | FindingCode::MissingElementProperties
        | FindingCode::MissingPhysicalProperty => LoadDiagnosticClass::LoadInputBlocking,
        FindingCode::NodeOutOfRange
        | FindingCode::ElementOutOfRange
        | FindingCode::InvalidElementSpan
        | FindingCode::InvalidElementConnectivity
        | FindingCode::InvalidElementProperties => LoadDiagnosticClass::LoadTopologyBlocking,
        FindingCode::InvalidLoadDimension
        | FindingCode::InvalidLoadDirection
        | FindingCode::InvalidPhysicalProperty
        | FindingCode::NonFiniteLoadMagnitude
        | FindingCode::NonFiniteAxialEffect => LoadDiagnosticClass::LoadNumericBlocking,
        FindingCode::UnsupportedTargetForCategory => LoadDiagnosticClass::LoadUnsupportedBoundary,
        FindingCode::MissingGenerationInput => LoadDiagnosticClass::LoadInputBlocking,
        FindingCode::InvalidGenerationInput => LoadDiagnosticClass::LoadNumericBlocking,
    }
}

fn diagnostic_class_for_load_case_assembly_finding(
    code: LoadCaseAssemblyFindingCode,
) -> LoadDiagnosticClass {
    match code {
        LoadCaseAssemblyFindingCode::MissingSourceId
        | LoadCaseAssemblyFindingCode::NodeOutOfRange
        | LoadCaseAssemblyFindingCode::DofOutOfRange
        | LoadCaseAssemblyFindingCode::NodeDofMismatch => LoadDiagnosticClass::LoadAssemblyBlocking,
        LoadCaseAssemblyFindingCode::NonFiniteContribution => {
            LoadDiagnosticClass::LoadNumericBlocking
        }
    }
}

fn remediation_for_load_finding(code: FindingCode) -> &'static str {
    match code {
        FindingCode::MissingLoadId => {
            "Provide a stable primitive load identifier before validation or diagnostics."
        }
        FindingCode::MissingLoadTarget => {
            "Provide an explicit node, element, or support target for the primitive load."
        }
        FindingCode::MissingLoadMagnitude => {
            "Provide an explicit unit-bearing primitive load magnitude."
        }
        FindingCode::NodeOutOfRange => {
            "Reference an existing node index before preparing primitive loads."
        }
        FindingCode::ElementOutOfRange => {
            "Reference an existing element index before preparing primitive loads."
        }
        FindingCode::InvalidLoadDimension => {
            "Use the dimension required by the primitive load category and target."
        }
        FindingCode::InvalidLoadDirection => {
            "Use a translational or rotational direction compatible with the load target."
        }
        FindingCode::MissingElementSpan => {
            "Supply element span and connectivity before lumped nodal conversion."
        }
        FindingCode::InvalidElementSpan => {
            "Supply one positive finite span record for the referenced element."
        }
        FindingCode::InvalidElementConnectivity => {
            "Supply valid distinct element endpoint node indices."
        }
        FindingCode::MissingElementProperties => {
            "Supply element properties required by the axial-effect helper."
        }
        FindingCode::InvalidElementProperties => {
            "Supply one valid property record for the referenced element."
        }
        FindingCode::MissingPhysicalProperty => {
            "Supply the explicit physical property required for this axial effect."
        }
        FindingCode::InvalidPhysicalProperty => {
            "Supply finite positive physical properties where required."
        }
        FindingCode::NonFiniteLoadMagnitude => {
            "Replace the load magnitude with a finite explicit value."
        }
        FindingCode::NonFiniteAxialEffect => {
            "Check supplied load and property values so the computed axial effect is finite."
        }
        FindingCode::UnsupportedTargetForCategory => {
            "Move this behavior to the owning downstream slice or use a supported target."
        }
        FindingCode::MissingGenerationInput => {
            "Provide the explicit user-entered generation inputs required by this equivalent-static load case; no value is defaulted."
        }
        FindingCode::InvalidGenerationInput => {
            "Provide finite user-entered generation inputs (positive where the mechanics requires positivity)."
        }
    }
}

fn remediation_for_load_case_assembly_finding(code: LoadCaseAssemblyFindingCode) -> &'static str {
    match code {
        LoadCaseAssemblyFindingCode::MissingSourceId => {
            "Provide a stable source identifier for each solver load contribution."
        }
        LoadCaseAssemblyFindingCode::NodeOutOfRange => {
            "Reference an existing node before solver load-vector assembly."
        }
        LoadCaseAssemblyFindingCode::DofOutOfRange => {
            "Reference a global degree of freedom inside the solver vector."
        }
        LoadCaseAssemblyFindingCode::NonFiniteContribution => {
            "Replace the solver load contribution with a finite value."
        }
        LoadCaseAssemblyFindingCode::NodeDofMismatch => {
            "Align the contribution node index with the node implied by the global degree of freedom."
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadQuantity {
    pub value: f64,
    pub dimension: LoadDimension,
}

impl LoadQuantity {
    pub fn new(value: f64, dimension: LoadDimension) -> Result<Self, PrimitiveLoadError> {
        validate_finite("load quantity", value)?;
        Ok(Self { value, dimension })
    }

    pub fn positive(value: f64, dimension: LoadDimension) -> Result<Self, PrimitiveLoadError> {
        validate_positive_finite("load quantity", value)?;
        Ok(Self { value, dimension })
    }

    pub fn canonical_dimension(self) -> CanonicalDimension {
        self.dimension.canonical_dimension()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadDirection {
    Dof(FrameDof),
    GlobalX,
    GlobalY,
    GlobalZ,
}

impl LoadDirection {
    pub fn dof_index(self) -> usize {
        match self {
            Self::Dof(dof) => dof.local_index(),
            Self::GlobalX => UX,
            Self::GlobalY => UY,
            Self::GlobalZ => UZ,
        }
    }

    pub fn is_rotational(self) -> bool {
        matches!(self, Self::Dof(FrameDof::Rx | FrameDof::Ry | FrameDof::Rz))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrimitiveLoad {
    pub load_id: String,
    pub category: PrimitiveLoadCategory,
    pub target: Option<LoadTarget>,
    pub direction: LoadDirection,
    pub magnitude: Option<LoadQuantity>,
    /// `None` = whole span (the existing behavior); `Some` = partial
    /// extent of the target element span. Only
    /// [`PrimitiveLoad::partial_uniform_element_load`] constructs an
    /// extent-bearing load.
    pub extent: Option<LoadExtent>,
}

impl PrimitiveLoad {
    pub fn nodal_force(
        load_id: impl Into<String>,
        category: PrimitiveLoadCategory,
        node_index: usize,
        direction: LoadDirection,
        magnitude: LoadQuantity,
    ) -> Self {
        Self {
            load_id: load_id.into(),
            category,
            target: Some(LoadTarget::Node(node_index)),
            direction,
            magnitude: Some(magnitude),
            extent: None,
        }
    }

    pub fn uniform_element_load(
        load_id: impl Into<String>,
        category: PrimitiveLoadCategory,
        element_index: usize,
        direction: LoadDirection,
        magnitude: LoadQuantity,
    ) -> Self {
        Self {
            load_id: load_id.into(),
            category,
            target: Some(LoadTarget::Element(element_index)),
            direction,
            magnitude: Some(magnitude),
            extent: None,
        }
    }

    /// Uniform element load acting on a validated partial extent of the
    /// element span only. The sole constructor of extent-bearing loads.
    pub fn partial_uniform_element_load(
        load_id: impl Into<String>,
        category: PrimitiveLoadCategory,
        element_index: usize,
        direction: LoadDirection,
        magnitude: LoadQuantity,
        extent: LoadExtent,
    ) -> Self {
        Self {
            load_id: load_id.into(),
            category,
            target: Some(LoadTarget::Element(element_index)),
            direction,
            magnitude: Some(magnitude),
            extent: Some(extent),
        }
    }

    pub fn imposed_displacement(
        load_id: impl Into<String>,
        node_index: usize,
        dof: FrameDof,
        magnitude: LoadQuantity,
    ) -> Self {
        Self {
            load_id: load_id.into(),
            category: PrimitiveLoadCategory::ImposedDisplacement,
            target: Some(LoadTarget::Support { node_index, dof }),
            direction: LoadDirection::Dof(dof),
            magnitude: Some(magnitude),
            extent: None,
        }
    }

    pub fn missing_target(
        load_id: impl Into<String>,
        category: PrimitiveLoadCategory,
        direction: LoadDirection,
        magnitude: Option<LoadQuantity>,
    ) -> Self {
        Self {
            load_id: load_id.into(),
            category,
            target: None,
            direction,
            magnitude,
            extent: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquivalentStaticMechanicsBasis {
    pub basis_ref: String,
    pub provenance_ref: String,
}

impl EquivalentStaticMechanicsBasis {
    pub fn new(
        basis_ref: impl Into<String>,
        provenance_ref: impl Into<String>,
    ) -> Result<Self, BoundaryMetadataError> {
        let basis = Self {
            basis_ref: basis_ref.into(),
            provenance_ref: provenance_ref.into(),
        };
        basis.validate()?;
        Ok(basis)
    }

    pub fn validate(&self) -> Result<(), BoundaryMetadataError> {
        validate_boundary_ref("basis_ref", &self.basis_ref)?;
        validate_boundary_ref("provenance_ref", &self.provenance_ref)?;
        Ok(())
    }

    pub fn canonical_field_pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            ("basis_ref", self.basis_ref.clone()),
            ("provenance_ref", self.provenance_ref.clone()),
        ]
    }

    pub fn round_trip_key(&self) -> String {
        self.canonical_field_pairs()
            .into_iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodalLoadContribution {
    pub load_id: String,
    pub node_index: usize,
    pub global_dof: usize,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElementUniformLoadContribution {
    pub load_id: String,
    pub element_index: usize,
    pub direction: LoadDirection,
    pub magnitude: LoadQuantity,
    /// `None` = whole span (the existing behavior); `Some` = partial
    /// extent of the element span, carried through from the source
    /// [`PrimitiveLoad`].
    pub extent: Option<LoadExtent>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementLoadSpan {
    pub element_index: usize,
    pub node_i: usize,
    pub node_j: usize,
    pub span: f64,
}

impl ElementLoadSpan {
    pub fn new(
        element_index: usize,
        node_i: usize,
        node_j: usize,
        span: f64,
    ) -> Result<Self, PrimitiveLoadError> {
        validate_positive_finite("element span", span)?;
        Ok(Self {
            element_index,
            node_i,
            node_j,
            span,
        })
    }
}

/// Validated fractional extent `[start_fraction, end_fraction]` of an
/// element span for partial-extent uniform loads. `None` on the consuming
/// records means the whole span (the existing behavior).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadExtent {
    pub start_fraction: f64,
    pub end_fraction: f64,
}

impl LoadExtent {
    pub fn new(start_fraction: f64, end_fraction: f64) -> Result<Self, PrimitiveLoadError> {
        if !start_fraction.is_finite() {
            return Err(PrimitiveLoadError::NonFiniteInput {
                name: "extent start_fraction",
                value: start_fraction,
            });
        }
        if !end_fraction.is_finite() {
            return Err(PrimitiveLoadError::NonFiniteInput {
                name: "extent end_fraction",
                value: end_fraction,
            });
        }
        let extent = Self {
            start_fraction,
            end_fraction,
        };
        if !extent.has_valid_fractions() {
            return Err(PrimitiveLoadError::InvalidExtentBounds {
                start_fraction,
                end_fraction,
            });
        }
        Ok(extent)
    }

    /// True when both fractions are finite and `0 <= start < end <= 1`.
    pub fn has_valid_fractions(self) -> bool {
        self.start_fraction.is_finite()
            && self.end_fraction.is_finite()
            && (0.0..=1.0).contains(&self.start_fraction)
            && (0.0..=1.0).contains(&self.end_fraction)
            && self.start_fraction < self.end_fraction
    }

    /// Covered fraction of the span, `end_fraction - start_fraction`.
    pub fn covered_fraction(self) -> f64 {
        self.end_fraction - self.start_fraction
    }

    /// Centroid fraction of the covered segment,
    /// `(start_fraction + end_fraction) / 2`.
    pub fn centroid_fraction(self) -> f64 {
        0.5 * (self.start_fraction + self.end_fraction)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementAxialEffectProperties {
    pub element_index: usize,
    pub elastic_modulus: Option<f64>,
    pub area: Option<f64>,
    pub thermal_expansion_coefficient: Option<f64>,
}

impl ElementAxialEffectProperties {
    pub fn new(
        element_index: usize,
        elastic_modulus: Option<f64>,
        area: Option<f64>,
        thermal_expansion_coefficient: Option<f64>,
    ) -> Self {
        Self {
            element_index,
            elastic_modulus,
            area,
            thermal_expansion_coefficient,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrimitiveAxialEffectContribution {
    pub load_id: String,
    pub element_index: usize,
    pub axial_force: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrimitiveAxialEffectApplication {
    pub axial_effects: Vec<PrimitiveAxialEffectContribution>,
    pub findings: Vec<LoadFinding>,
}

impl PrimitiveAxialEffectApplication {
    pub fn is_blocked(&self) -> bool {
        !self.findings.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImposedDisplacementContribution {
    pub load_id: String,
    pub node_dof: NodeDof,
    pub value: LoadQuantity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingCode {
    MissingLoadId,
    MissingLoadTarget,
    MissingLoadMagnitude,
    NodeOutOfRange,
    ElementOutOfRange,
    InvalidLoadDimension,
    InvalidLoadDirection,
    MissingElementSpan,
    InvalidElementSpan,
    InvalidElementConnectivity,
    MissingElementProperties,
    InvalidElementProperties,
    MissingPhysicalProperty,
    InvalidPhysicalProperty,
    NonFiniteLoadMagnitude,
    NonFiniteAxialEffect,
    UnsupportedTargetForCategory,
    MissingGenerationInput,
    InvalidGenerationInput,
}

impl FindingCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MissingLoadId => "MissingLoadId",
            Self::MissingLoadTarget => "MissingLoadTarget",
            Self::MissingLoadMagnitude => "MissingLoadMagnitude",
            Self::NodeOutOfRange => "NodeOutOfRange",
            Self::ElementOutOfRange => "ElementOutOfRange",
            Self::InvalidLoadDimension => "InvalidLoadDimension",
            Self::InvalidLoadDirection => "InvalidLoadDirection",
            Self::MissingElementSpan => "MissingElementSpan",
            Self::InvalidElementSpan => "InvalidElementSpan",
            Self::InvalidElementConnectivity => "InvalidElementConnectivity",
            Self::MissingElementProperties => "MissingElementProperties",
            Self::InvalidElementProperties => "InvalidElementProperties",
            Self::MissingPhysicalProperty => "MissingPhysicalProperty",
            Self::InvalidPhysicalProperty => "InvalidPhysicalProperty",
            Self::NonFiniteLoadMagnitude => "NonFiniteLoadMagnitude",
            Self::NonFiniteAxialEffect => "NonFiniteAxialEffect",
            Self::UnsupportedTargetForCategory => "UnsupportedTargetForCategory",
            Self::MissingGenerationInput => "MissingGenerationInput",
            Self::InvalidGenerationInput => "InvalidGenerationInput",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadFinding {
    pub code: FindingCode,
    pub load_id: String,
    pub message: String,
}

impl LoadFinding {
    fn new(code: FindingCode, load_id: &str, message: impl Into<String>) -> Self {
        Self {
            code,
            load_id: load_id.to_string(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadDiagnosticSeverity {
    Blocking,
}

impl LoadDiagnosticSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Blocking => "blocking",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadDiagnosticSource {
    PrimitiveLoadValidation,
    LoadCaseAssembly,
}

impl LoadDiagnosticSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PrimitiveLoadValidation => "primitive_load_validation",
            Self::LoadCaseAssembly => "load_case_assembly",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadDiagnosticClass {
    LoadInputBlocking,
    LoadTopologyBlocking,
    LoadNumericBlocking,
    LoadUnsupportedBoundary,
    LoadAssemblyBlocking,
}

impl LoadDiagnosticClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LoadInputBlocking => "LOAD_INPUT_BLOCKING",
            Self::LoadTopologyBlocking => "LOAD_TOPOLOGY_BLOCKING",
            Self::LoadNumericBlocking => "LOAD_NUMERIC_BLOCKING",
            Self::LoadUnsupportedBoundary => "LOAD_UNSUPPORTED_BOUNDARY",
            Self::LoadAssemblyBlocking => "LOAD_ASSEMBLY_BLOCKING",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadDiagnosticRecord {
    pub code: String,
    pub class: LoadDiagnosticClass,
    pub severity: LoadDiagnosticSeverity,
    pub source: LoadDiagnosticSource,
    pub affected_object: String,
    pub message: String,
    pub remediation: String,
    pub provenance_ref: String,
}

impl LoadDiagnosticRecord {
    pub fn new(
        code: impl Into<String>,
        class: LoadDiagnosticClass,
        source: LoadDiagnosticSource,
        affected_object: impl Into<String>,
        message: impl Into<String>,
        remediation: impl Into<String>,
        provenance_ref: impl Into<String>,
    ) -> Result<Self, BoundaryMetadataError> {
        let record = Self {
            code: code.into(),
            class,
            severity: LoadDiagnosticSeverity::Blocking,
            source,
            affected_object: affected_object.into(),
            message: message.into(),
            remediation: remediation.into(),
            provenance_ref: provenance_ref.into(),
        };
        record.validate()?;
        Ok(record)
    }

    pub fn validate(&self) -> Result<(), BoundaryMetadataError> {
        validate_boundary_ref("code", &self.code)?;
        validate_boundary_ref("affected_object", &self.affected_object)?;
        validate_boundary_ref("message", &self.message)?;
        validate_boundary_ref("remediation", &self.remediation)?;
        validate_boundary_ref("provenance_ref", &self.provenance_ref)?;
        Ok(())
    }

    pub fn canonical_field_pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            ("affected_object", self.affected_object.clone()),
            ("class", self.class.as_str().to_string()),
            ("code", self.code.clone()),
            ("message", self.message.clone()),
            ("provenance_ref", self.provenance_ref.clone()),
            ("remediation", self.remediation.clone()),
            ("severity", self.severity.as_str().to_string()),
            ("source", self.source.as_str().to_string()),
        ]
    }

    pub fn round_trip_key(&self) -> String {
        self.canonical_field_pairs()
            .into_iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl LoadFinding {
    pub fn diagnostic_record(
        &self,
        provenance_ref: impl Into<String>,
    ) -> Result<LoadDiagnosticRecord, BoundaryMetadataError> {
        LoadDiagnosticRecord::new(
            self.code.as_str(),
            diagnostic_class_for_load_finding(self.code),
            LoadDiagnosticSource::PrimitiveLoadValidation,
            primitive_load_affected_object(&self.load_id),
            self.message.clone(),
            remediation_for_load_finding(self.code),
            provenance_ref,
        )
    }
}

pub fn diagnostic_records_from_load_findings(
    findings: &[LoadFinding],
    provenance_ref: impl Into<String>,
) -> Result<Vec<LoadDiagnosticRecord>, BoundaryMetadataError> {
    let provenance_ref = provenance_ref.into();
    validate_boundary_ref("provenance_ref", &provenance_ref)?;
    findings
        .iter()
        .map(|finding| finding.diagnostic_record(provenance_ref.clone()))
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadApplication {
    pub nodal_loads: Vec<NodalLoadContribution>,
    pub element_uniform_loads: Vec<ElementUniformLoadContribution>,
    pub imposed_displacements: Vec<ImposedDisplacementContribution>,
    pub findings: Vec<LoadFinding>,
}

impl LoadApplication {
    pub fn is_blocked(&self) -> bool {
        !self.findings.is_empty()
    }

    /// The nodal loads folded in binary64, in contribution order. **Not for
    /// solve input** (S11 containment, section 4.3): a fold of three or more
    /// contributions on one DOF is not correctly rounded and can absorb a
    /// small load between cancelling ones. For review and diagnostics only.
    /// Solve input is built by `load_ledger::LoadLedger` (each DOF's correctly
    /// rounded net). Since S11-F no product caller remains: the product's
    /// case force, retained-source check and receipt replays all use the
    /// ledger, and `product_physics`'s site test forbids this call there.
    pub fn global_load_vector(&self, node_count: usize) -> Vec<f64> {
        let mut vector = vec![0.0; node_count * DOF_PER_NODE];
        for load in &self.nodal_loads {
            if load.global_dof < vector.len() {
                vector[load.global_dof] += load.value;
            }
        }
        vector
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolverNodalLoadContribution {
    pub source_id: String,
    pub node_index: usize,
    pub global_dof: usize,
    pub value: f64,
}

impl SolverNodalLoadContribution {
    pub fn new(
        source_id: impl Into<String>,
        node_index: usize,
        global_dof: usize,
        value: f64,
    ) -> Self {
        Self {
            source_id: source_id.into(),
            node_index,
            global_dof,
            value,
        }
    }

    pub fn from_primitive(load: &NodalLoadContribution) -> Self {
        Self {
            source_id: load.load_id.clone(),
            node_index: load.node_index,
            global_dof: load.global_dof,
            value: load.value,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadCaseAssemblyFindingCode {
    MissingSourceId,
    NodeOutOfRange,
    DofOutOfRange,
    NonFiniteContribution,
    NodeDofMismatch,
}

impl LoadCaseAssemblyFindingCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MissingSourceId => "MissingSourceId",
            Self::NodeOutOfRange => "NodeOutOfRange",
            Self::DofOutOfRange => "DofOutOfRange",
            Self::NonFiniteContribution => "NonFiniteContribution",
            Self::NodeDofMismatch => "NodeDofMismatch",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadCaseAssemblyFinding {
    pub code: LoadCaseAssemblyFindingCode,
    pub source_id: String,
    pub message: String,
}

impl LoadCaseAssemblyFinding {
    fn new(
        code: LoadCaseAssemblyFindingCode,
        source_id: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            source_id: source_id.into(),
            message: message.into(),
        }
    }

    pub fn diagnostic_record(
        &self,
        provenance_ref: impl Into<String>,
    ) -> Result<LoadDiagnosticRecord, BoundaryMetadataError> {
        LoadDiagnosticRecord::new(
            self.code.as_str(),
            diagnostic_class_for_load_case_assembly_finding(self.code),
            LoadDiagnosticSource::LoadCaseAssembly,
            solver_contribution_affected_object(&self.source_id),
            self.message.clone(),
            remediation_for_load_case_assembly_finding(self.code),
            provenance_ref,
        )
    }
}

pub fn diagnostic_records_from_load_case_assembly_findings(
    findings: &[LoadCaseAssemblyFinding],
    provenance_ref: impl Into<String>,
) -> Result<Vec<LoadDiagnosticRecord>, BoundaryMetadataError> {
    let provenance_ref = provenance_ref.into();
    validate_boundary_ref("provenance_ref", &provenance_ref)?;
    findings
        .iter()
        .map(|finding| finding.diagnostic_record(provenance_ref.clone()))
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadCaseAssembly {
    pub global_load_vector: Vec<f64>,
    pub sorted_contributions: Vec<SolverNodalLoadContribution>,
    pub findings: Vec<LoadCaseAssemblyFinding>,
}

impl LoadCaseAssembly {
    pub fn is_blocked(&self) -> bool {
        !self.findings.is_empty()
    }
}

pub fn assemble_solver_load_vector(
    node_count: usize,
    contributions: &[SolverNodalLoadContribution],
) -> LoadCaseAssembly {
    let mut sorted = contributions.to_vec();
    sorted.sort_by(|a, b| {
        a.node_index
            .cmp(&b.node_index)
            .then(a.global_dof.cmp(&b.global_dof))
            .then(a.source_id.cmp(&b.source_id))
    });

    let mut vector = vec![0.0; node_count * DOF_PER_NODE];
    let mut accepted = Vec::new();
    let mut findings = Vec::new();

    for contribution in sorted {
        if boundary_ref_is_missing(&contribution.source_id) {
            findings.push(LoadCaseAssemblyFinding::new(
                LoadCaseAssemblyFindingCode::MissingSourceId,
                contribution.source_id,
                "solver load contribution requires a stable source id",
            ));
            continue;
        }
        if contribution.node_index >= node_count {
            findings.push(LoadCaseAssemblyFinding::new(
                LoadCaseAssemblyFindingCode::NodeOutOfRange,
                contribution.source_id,
                format!(
                    "node index {} is outside node count {node_count}",
                    contribution.node_index
                ),
            ));
            continue;
        }
        if contribution.global_dof >= vector.len() {
            findings.push(LoadCaseAssemblyFinding::new(
                LoadCaseAssemblyFindingCode::DofOutOfRange,
                contribution.source_id,
                format!(
                    "global dof {} is outside vector length {}",
                    contribution.global_dof,
                    vector.len()
                ),
            ));
            continue;
        }
        let expected_node = contribution.global_dof / DOF_PER_NODE;
        if expected_node != contribution.node_index {
            findings.push(LoadCaseAssemblyFinding::new(
                LoadCaseAssemblyFindingCode::NodeDofMismatch,
                contribution.source_id,
                format!(
                    "global dof {} maps to node {expected_node}, not node {}",
                    contribution.global_dof, contribution.node_index
                ),
            ));
            continue;
        }
        if !contribution.value.is_finite() {
            findings.push(LoadCaseAssemblyFinding::new(
                LoadCaseAssemblyFindingCode::NonFiniteContribution,
                contribution.source_id,
                "solver load contribution must be finite",
            ));
            continue;
        }
        let assembled_value = vector[contribution.global_dof] + contribution.value;
        if !assembled_value.is_finite() {
            findings.push(LoadCaseAssemblyFinding::new(
                LoadCaseAssemblyFindingCode::NonFiniteContribution,
                contribution.source_id,
                "assembled solver load vector value must remain finite",
            ));
            continue;
        }
        vector[contribution.global_dof] = assembled_value;
        accepted.push(contribution);
    }

    LoadCaseAssembly {
        global_load_vector: if findings.is_empty() {
            vector
        } else {
            Vec::new()
        },
        sorted_contributions: if findings.is_empty() {
            accepted
        } else {
            Vec::new()
        },
        findings,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PrimitiveLoadError {
    NonFiniteInput {
        name: &'static str,
        value: f64,
    },
    NonPositiveInput {
        name: &'static str,
        value: f64,
    },
    InvalidExtentBounds {
        start_fraction: f64,
        end_fraction: f64,
    },
}

impl fmt::Display for PrimitiveLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { name, value } => {
                write!(f, "{name} must be finite, got {value}")
            }
            Self::NonPositiveInput { name, value } => {
                write!(f, "{name} must be positive, got {value}")
            }
            Self::InvalidExtentBounds {
                start_fraction,
                end_fraction,
            } => {
                write!(
                    f,
                    "load extent fractions must satisfy 0 <= start_fraction < end_fraction <= 1, got start_fraction={start_fraction}, end_fraction={end_fraction}"
                )
            }
        }
    }
}

impl Error for PrimitiveLoadError {}

pub fn prepare_loads(
    node_count: usize,
    element_count: usize,
    loads: &[PrimitiveLoad],
) -> LoadApplication {
    let mut nodal_loads = Vec::new();
    let mut element_uniform_loads = Vec::new();
    let mut imposed_displacements = Vec::new();
    let mut findings = Vec::new();

    for load in loads {
        if boundary_ref_is_missing(&load.load_id) {
            findings.push(LoadFinding::new(
                FindingCode::MissingLoadId,
                &load.load_id,
                "primitive load requires a stable load id",
            ));
            continue;
        }
        let Some(target) = load.target else {
            findings.push(LoadFinding::new(
                FindingCode::MissingLoadTarget,
                &load.load_id,
                "primitive load requires an explicit target",
            ));
            continue;
        };
        let Some(magnitude) = load.magnitude else {
            findings.push(LoadFinding::new(
                FindingCode::MissingLoadMagnitude,
                &load.load_id,
                "primitive load requires an explicit magnitude",
            ));
            continue;
        };
        if finite_load_magnitude(load, magnitude, &mut findings).is_none() {
            continue;
        }

        match target {
            LoadTarget::Node(node_index) => prepare_node_load(
                load,
                node_index,
                magnitude,
                node_count,
                &mut nodal_loads,
                &mut findings,
            ),
            LoadTarget::Element(element_index) => prepare_element_load(
                load,
                element_index,
                magnitude,
                element_count,
                &mut element_uniform_loads,
                &mut findings,
            ),
            LoadTarget::Support { node_index, dof } => prepare_support_load(
                load,
                node_index,
                dof,
                magnitude,
                node_count,
                &mut imposed_displacements,
                &mut findings,
            ),
        }
    }

    nodal_loads.sort_by(|a, b| {
        a.node_index
            .cmp(&b.node_index)
            .then(a.global_dof.cmp(&b.global_dof))
            .then(a.load_id.cmp(&b.load_id))
    });
    element_uniform_loads.sort_by(|a, b| {
        a.element_index
            .cmp(&b.element_index)
            .then(a.direction.dof_index().cmp(&b.direction.dof_index()))
            .then(a.load_id.cmp(&b.load_id))
    });
    imposed_displacements.sort_by(|a, b| {
        a.node_dof
            .global_index()
            .cmp(&b.node_dof.global_index())
            .then(a.load_id.cmp(&b.load_id))
    });

    LoadApplication {
        nodal_loads,
        element_uniform_loads,
        imposed_displacements,
        findings,
    }
}

pub fn prepare_equivalent_static_loads(
    node_count: usize,
    element_count: usize,
    basis: &EquivalentStaticMechanicsBasis,
    loads: &[PrimitiveLoad],
) -> Result<LoadApplication, BoundaryMetadataError> {
    basis.validate()?;

    let mut scoped_loads = Vec::new();
    let mut findings = Vec::new();

    for load in loads {
        if boundary_ref_is_missing(&load.load_id) {
            findings.push(LoadFinding::new(
                FindingCode::MissingLoadId,
                &load.load_id,
                "primitive load requires a stable load id",
            ));
            continue;
        }
        if !load.category.is_equivalent_static() {
            findings.push(LoadFinding::new(
                FindingCode::UnsupportedTargetForCategory,
                &load.load_id,
                format!(
                    "{} is not an equivalent static primitive mechanics category",
                    load.category.as_str()
                ),
            ));
            continue;
        }
        scoped_loads.push(load.clone());
    }

    let mut application = prepare_loads(node_count, element_count, &scoped_loads);
    findings.append(&mut application.findings);
    application.findings = findings;
    Ok(application)
}

/// User-entered per-global-axis seismic factor for static-equivalent
/// generation (DEC-068 item 2). The factor multiplies the model's own
/// computed mass distribution and the user-entered gravity acceleration;
/// no code coefficient, catalog value, or default is encoded here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EquivalentStaticAxisFactor {
    pub direction: LoadDirection,
    pub g_factor: f64,
}

/// User-entered seismic static-equivalent generation basis. All values are
/// user-entered: the gravity acceleration is an explicit input, not an
/// embedded physical-constant default.
#[derive(Debug, Clone, PartialEq)]
pub struct SeismicEquivalentStaticBasis {
    pub load_case_ref: String,
    pub gravity_acceleration: f64,
    pub axis_factors: Vec<EquivalentStaticAxisFactor>,
}

/// One element's computed mass per unit length (metal + contents +
/// insulation as supplied), in solver-boundary canonical units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementMassPerLength {
    pub element_index: usize,
    pub mass_per_length: f64,
}

/// User-entered wind static-equivalent generation basis: pressure and shape
/// parameters project onto the exposed diameter of user-marked spans only.
#[derive(Debug, Clone, PartialEq)]
pub struct WindEquivalentStaticBasis {
    pub load_case_ref: String,
    pub pressure: f64,
    pub shape_factor: f64,
    pub direction: LoadDirection,
}

/// One user-marked element span's exposed diameter (outside diameter plus
/// twice the insulation thickness when insulation is supplied).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementExposedDiameter {
    pub element_index: usize,
    pub exposed_diameter: f64,
    /// `None` = the whole span is exposed (the existing behavior);
    /// `Some` = only the marked fraction range of the span is exposed.
    pub exposed_extent: Option<LoadExtent>,
}

fn global_axis_label(direction: LoadDirection) -> Option<&'static str> {
    match direction {
        LoadDirection::GlobalX => Some("global-x"),
        LoadDirection::GlobalY => Some("global-y"),
        LoadDirection::GlobalZ => Some("global-z"),
        LoadDirection::Dof(_) => None,
    }
}

/// Generate seismic static-equivalent uniform element loads from the
/// user-entered per-axis factors, user-entered gravity acceleration, and
/// the model's own computed mass distribution:
/// `w_axis = mass_per_length * g_factor_axis * gravity_acceleration`.
///
/// Pure mechanics from explicit inputs. Missing inputs produce blocking
/// findings; nothing is defaulted or synthesized from code content.
pub fn generate_seismic_equivalent_static_loads(
    basis: &SeismicEquivalentStaticBasis,
    element_masses: &[ElementMassPerLength],
) -> (Vec<PrimitiveLoad>, Vec<LoadFinding>) {
    generate_seismic_equivalent_static_loads_beside_components(basis, element_masses, Vec::new())
}

/// DEL-05-01 static-equivalent seismic generation with component forces:
/// `component_loads` are the nodal force and moment primitives the caller
/// formed for the members a rigid-family component replaces (those members
/// are absent from `element_masses`). They follow the member loads, in the
/// caller's order, when the case generates; with at least one of them the
/// mass distribution may be empty. Every input check is unchanged, and a
/// case with a finding generates nothing.
pub fn generate_seismic_equivalent_static_loads_beside_components(
    basis: &SeismicEquivalentStaticBasis,
    element_masses: &[ElementMassPerLength],
    component_loads: Vec<PrimitiveLoad>,
) -> (Vec<PrimitiveLoad>, Vec<LoadFinding>) {
    let mut loads = Vec::new();
    let mut findings = Vec::new();
    let case_ref = basis.load_case_ref.as_str();

    if boundary_ref_is_missing(case_ref) {
        findings.push(LoadFinding::new(
            FindingCode::MissingGenerationInput,
            case_ref,
            "seismic equivalent-static generation requires a stable load case reference",
        ));
        return (loads, findings);
    }
    if basis.axis_factors.is_empty() {
        findings.push(LoadFinding::new(
            FindingCode::MissingGenerationInput,
            case_ref,
            "seismic equivalent-static generation requires at least one user-entered per-axis g-factor",
        ));
    }
    if !basis.gravity_acceleration.is_finite() || basis.gravity_acceleration <= 0.0 {
        findings.push(LoadFinding::new(
            FindingCode::InvalidGenerationInput,
            case_ref,
            "seismic equivalent-static generation requires a finite positive user-entered gravity acceleration",
        ));
    }
    if element_masses.is_empty() && component_loads.is_empty() {
        findings.push(LoadFinding::new(
            FindingCode::MissingGenerationInput,
            case_ref,
            "seismic equivalent-static generation requires the model's computed mass distribution (no element mass per length was supplied)",
        ));
    }
    for factor in &basis.axis_factors {
        if global_axis_label(factor.direction).is_none() {
            findings.push(LoadFinding::new(
                FindingCode::InvalidGenerationInput,
                case_ref,
                "seismic g-factors apply per global axis; a non-global direction was supplied",
            ));
        }
        if !factor.g_factor.is_finite() {
            findings.push(LoadFinding::new(
                FindingCode::InvalidGenerationInput,
                case_ref,
                "seismic g-factor must be a finite user-entered value",
            ));
        }
    }
    for mass in element_masses {
        if !mass.mass_per_length.is_finite() || mass.mass_per_length <= 0.0 {
            findings.push(LoadFinding::new(
                FindingCode::InvalidGenerationInput,
                case_ref,
                format!(
                    "element index {} requires a finite positive computed mass per length",
                    mass.element_index
                ),
            ));
        }
    }
    if !findings.is_empty() {
        return (Vec::new(), findings);
    }

    for factor in &basis.axis_factors {
        let axis = global_axis_label(factor.direction).expect("validated global axis");
        for mass in element_masses {
            let magnitude = mass.mass_per_length * factor.g_factor * basis.gravity_acceleration;
            let Ok(quantity) = LoadQuantity::new(magnitude, LoadDimension::ForcePerLength) else {
                findings.push(LoadFinding::new(
                    FindingCode::InvalidGenerationInput,
                    case_ref,
                    format!(
                        "generated seismic intensity for element index {} is not finite",
                        mass.element_index
                    ),
                ));
                continue;
            };
            loads.push(PrimitiveLoad::uniform_element_load(
                format!(
                    "{case_ref}:generated:seismic:{axis}:element-{}",
                    mass.element_index
                ),
                PrimitiveLoadCategory::Seismic,
                mass.element_index,
                factor.direction,
                quantity,
            ));
        }
    }
    if !findings.is_empty() {
        return (Vec::new(), findings);
    }
    loads.extend(component_loads);
    (loads, findings)
}

/// Generate wind static-equivalent uniform element loads on the user-marked
/// spans only: `w = pressure * shape_factor * exposed_diameter`.
///
/// Pure mechanics from explicit user inputs. Missing inputs produce
/// blocking findings; nothing is defaulted and no code wind profile,
/// exposure category, or coefficient catalog is encoded.
pub fn generate_wind_equivalent_static_loads(
    basis: &WindEquivalentStaticBasis,
    exposed_elements: &[ElementExposedDiameter],
) -> (Vec<PrimitiveLoad>, Vec<LoadFinding>) {
    let mut loads = Vec::new();
    let mut findings = Vec::new();
    let case_ref = basis.load_case_ref.as_str();

    if boundary_ref_is_missing(case_ref) {
        findings.push(LoadFinding::new(
            FindingCode::MissingGenerationInput,
            case_ref,
            "wind equivalent-static generation requires a stable load case reference",
        ));
        return (loads, findings);
    }
    if global_axis_label(basis.direction).is_none() {
        findings.push(LoadFinding::new(
            FindingCode::InvalidGenerationInput,
            case_ref,
            "wind equivalent-static generation applies along a global axis; a non-global direction was supplied",
        ));
    }
    if !basis.pressure.is_finite() {
        findings.push(LoadFinding::new(
            FindingCode::InvalidGenerationInput,
            case_ref,
            "wind equivalent-static generation requires a finite user-entered pressure",
        ));
    }
    if !basis.shape_factor.is_finite() {
        findings.push(LoadFinding::new(
            FindingCode::InvalidGenerationInput,
            case_ref,
            "wind equivalent-static generation requires a finite user-entered shape factor",
        ));
    }
    if exposed_elements.is_empty() {
        findings.push(LoadFinding::new(
            FindingCode::MissingGenerationInput,
            case_ref,
            "wind equivalent-static generation requires at least one user-marked exposed span",
        ));
    }
    for exposed in exposed_elements {
        if !exposed.exposed_diameter.is_finite() || exposed.exposed_diameter <= 0.0 {
            findings.push(LoadFinding::new(
                FindingCode::InvalidGenerationInput,
                case_ref,
                format!(
                    "element index {} requires a finite positive exposed diameter",
                    exposed.element_index
                ),
            ));
        }
        if let Some(extent) = exposed.exposed_extent {
            if !extent.has_valid_fractions() {
                findings.push(LoadFinding::new(
                    FindingCode::InvalidGenerationInput,
                    case_ref,
                    format!(
                        "element index {} requires a valid exposed extent with finite fractions 0 <= start_fraction < end_fraction <= 1",
                        exposed.element_index
                    ),
                ));
            }
        }
    }
    if !findings.is_empty() {
        return (Vec::new(), findings);
    }

    let axis = global_axis_label(basis.direction).expect("validated global axis");
    for exposed in exposed_elements {
        let magnitude = basis.pressure * basis.shape_factor * exposed.exposed_diameter;
        let Ok(quantity) = LoadQuantity::new(magnitude, LoadDimension::ForcePerLength) else {
            findings.push(LoadFinding::new(
                FindingCode::InvalidGenerationInput,
                case_ref,
                format!(
                    "generated wind intensity for element index {} is not finite",
                    exposed.element_index
                ),
            ));
            continue;
        };
        match exposed.exposed_extent {
            None => loads.push(PrimitiveLoad::uniform_element_load(
                format!(
                    "{case_ref}:generated:wind:{axis}:element-{}",
                    exposed.element_index
                ),
                PrimitiveLoadCategory::Wind,
                exposed.element_index,
                basis.direction,
                quantity,
            )),
            Some(extent) => loads.push(PrimitiveLoad::partial_uniform_element_load(
                format!(
                    "{case_ref}:generated:wind:{axis}:element-{}:extent-{}-{}",
                    exposed.element_index, extent.start_fraction, extent.end_fraction
                ),
                PrimitiveLoadCategory::Wind,
                exposed.element_index,
                basis.direction,
                quantity,
                extent,
            )),
        }
    }
    if !findings.is_empty() {
        return (Vec::new(), findings);
    }
    (loads, findings)
}

pub fn prepare_lumped_nodal_loads(
    node_count: usize,
    element_count: usize,
    element_spans: &[ElementLoadSpan],
    loads: &[PrimitiveLoad],
) -> LoadApplication {
    let mut nodal_loads = Vec::new();
    let mut findings = Vec::new();

    for load in loads {
        if boundary_ref_is_missing(&load.load_id) {
            findings.push(LoadFinding::new(
                FindingCode::MissingLoadId,
                &load.load_id,
                "primitive load requires a stable load id",
            ));
            continue;
        }
        let Some(target) = load.target else {
            findings.push(LoadFinding::new(
                FindingCode::MissingLoadTarget,
                &load.load_id,
                "primitive load requires an explicit target",
            ));
            continue;
        };
        let Some(magnitude) = load.magnitude else {
            findings.push(LoadFinding::new(
                FindingCode::MissingLoadMagnitude,
                &load.load_id,
                "primitive load requires an explicit magnitude",
            ));
            continue;
        };
        let Some(magnitude_value) = finite_load_magnitude(load, magnitude, &mut findings) else {
            continue;
        };

        let LoadTarget::Element(element_index) = target else {
            findings.push(LoadFinding::new(
                FindingCode::UnsupportedTargetForCategory,
                &load.load_id,
                "lumped equivalent nodal conversion requires an element load target",
            ));
            continue;
        };

        if element_index >= element_count {
            findings.push(LoadFinding::new(
                FindingCode::ElementOutOfRange,
                &load.load_id,
                format!("element index {element_index} is outside element count {element_count}"),
            ));
            continue;
        }

        if !category_allows_lumped_nodal_conversion(load.category) {
            findings.push(LoadFinding::new(
                FindingCode::UnsupportedTargetForCategory,
                &load.load_id,
                format!(
                    "{:?} is not supported by lumped equivalent nodal conversion",
                    load.category
                ),
            ));
            continue;
        }

        if magnitude.dimension != LoadDimension::ForcePerLength {
            findings.push(LoadFinding::new(
                FindingCode::InvalidLoadDimension,
                &load.load_id,
                "lumped equivalent nodal conversion requires ForcePerLength magnitude",
            ));
            continue;
        }

        if !valid_lumped_nodal_direction(load.direction) {
            findings.push(LoadFinding::new(
                FindingCode::InvalidLoadDirection,
                &load.load_id,
                "lumped equivalent nodal conversion requires a translational direction",
            ));
            continue;
        }

        let Some(span) = find_element_span(element_spans, element_index, load, &mut findings)
        else {
            continue;
        };

        if !valid_element_span(span, load, node_count, &mut findings) {
            continue;
        }

        // Statically-equivalent end shares. Whole-span (`None`): the
        // existing 50/50 half-total lumping. Partial extent (`Some`): the
        // lever rule on the exposed-segment resultant
        // `W = w * span * (b - a)` at centroid fraction `c = (a + b) / 2`,
        // `R_i = W * (1 - c)`, `R_j = W * c` — reducing exactly to the
        // 50/50 shares at `(0, 1)`.
        let (value_i, value_j) = match load.extent {
            None => {
                let half_total = magnitude_value * span.span * 0.5;
                (half_total, half_total)
            }
            Some(extent) => {
                let resultant = magnitude_value * span.span * extent.covered_fraction();
                let centroid = extent.centroid_fraction();
                (resultant * (1.0 - centroid), resultant * centroid)
            }
        };
        if !value_i.is_finite() || !value_j.is_finite() {
            findings.push(LoadFinding::new(
                FindingCode::NonFiniteLoadMagnitude,
                &load.load_id,
                "lumped equivalent nodal load value must remain finite",
            ));
            continue;
        }
        let dof_index = load.direction.dof_index();
        nodal_loads.push(NodalLoadContribution {
            load_id: load.load_id.clone(),
            node_index: span.node_i,
            global_dof: span.node_i * DOF_PER_NODE + dof_index,
            value: value_i,
        });
        nodal_loads.push(NodalLoadContribution {
            load_id: load.load_id.clone(),
            node_index: span.node_j,
            global_dof: span.node_j * DOF_PER_NODE + dof_index,
            value: value_j,
        });
    }

    sort_nodal_loads(&mut nodal_loads);

    LoadApplication {
        nodal_loads,
        element_uniform_loads: Vec::new(),
        imposed_displacements: Vec::new(),
        findings,
    }
}

pub fn prepare_straight_pipe_axial_effects(
    element_count: usize,
    loads: &[PrimitiveLoad],
    properties: &[ElementAxialEffectProperties],
) -> PrimitiveAxialEffectApplication {
    let mut axial_effects = Vec::new();
    let mut findings = Vec::new();

    for load in loads {
        if boundary_ref_is_missing(&load.load_id) {
            findings.push(LoadFinding::new(
                FindingCode::MissingLoadId,
                &load.load_id,
                "primitive load requires a stable load id",
            ));
            continue;
        }
        let Some(target) = load.target else {
            findings.push(LoadFinding::new(
                FindingCode::MissingLoadTarget,
                &load.load_id,
                "straight-pipe axial effect requires an explicit element target",
            ));
            continue;
        };
        let Some(magnitude) = load.magnitude else {
            findings.push(LoadFinding::new(
                FindingCode::MissingLoadMagnitude,
                &load.load_id,
                "straight-pipe axial effect requires an explicit magnitude",
            ));
            continue;
        };
        let LoadTarget::Element(element_index) = target else {
            findings.push(LoadFinding::new(
                FindingCode::UnsupportedTargetForCategory,
                &load.load_id,
                "straight-pipe axial effect preparation requires an element load target",
            ));
            continue;
        };
        if element_index >= element_count {
            findings.push(LoadFinding::new(
                FindingCode::ElementOutOfRange,
                &load.load_id,
                format!("element index {element_index} is outside element count {element_count}"),
            ));
            continue;
        }
        let Some(magnitude_value) = finite_load_magnitude(load, magnitude, &mut findings) else {
            continue;
        };

        match load.category {
            PrimitiveLoadCategory::Thermal => {
                if magnitude.dimension != LoadDimension::TemperatureChange {
                    findings.push(LoadFinding::new(
                        FindingCode::InvalidLoadDimension,
                        &load.load_id,
                        "thermal axial effect requires TemperatureChange magnitude",
                    ));
                    continue;
                }
                let Some(element_properties) =
                    find_axial_effect_properties(properties, element_index, load, &mut findings)
                else {
                    continue;
                };
                let Some(elastic_modulus) = positive_physical_property(
                    element_properties.elastic_modulus,
                    "elastic_modulus",
                    load,
                    &mut findings,
                ) else {
                    continue;
                };
                let Some(area) = positive_physical_property(
                    element_properties.area,
                    "area",
                    load,
                    &mut findings,
                ) else {
                    continue;
                };
                let Some(thermal_expansion_coefficient) = finite_physical_property(
                    element_properties.thermal_expansion_coefficient,
                    "thermal_expansion_coefficient",
                    load,
                    &mut findings,
                ) else {
                    continue;
                };
                let axial_force =
                    elastic_modulus * area * thermal_expansion_coefficient * magnitude_value;
                push_axial_effect_if_finite(
                    &mut axial_effects,
                    load,
                    element_index,
                    axial_force,
                    &mut findings,
                );
            }
            _ => findings.push(LoadFinding::new(
                FindingCode::UnsupportedTargetForCategory,
                &load.load_id,
                format!(
                    "{:?} does not define a straight-pipe axial effect in this helper",
                    load.category
                ),
            )),
        }
    }

    axial_effects.sort_by(|a, b| {
        a.element_index
            .cmp(&b.element_index)
            .then(a.load_id.cmp(&b.load_id))
    });

    PrimitiveAxialEffectApplication {
        axial_effects: if findings.is_empty() {
            axial_effects
        } else {
            Vec::new()
        },
        findings,
    }
}

fn prepare_node_load(
    load: &PrimitiveLoad,
    node_index: usize,
    magnitude: LoadQuantity,
    node_count: usize,
    nodal_loads: &mut Vec<NodalLoadContribution>,
    findings: &mut Vec<LoadFinding>,
) {
    if node_index >= node_count {
        findings.push(LoadFinding::new(
            FindingCode::NodeOutOfRange,
            &load.load_id,
            format!("node index {node_index} is outside node count {node_count}"),
        ));
        return;
    }

    if !category_allows_node_target(load.category) {
        findings.push(LoadFinding::new(
            FindingCode::UnsupportedTargetForCategory,
            &load.load_id,
            format!("{:?} is not a nodal primitive load target", load.category),
        ));
        return;
    }

    if !valid_nodal_dimension(load.direction, magnitude.dimension) {
        findings.push(LoadFinding::new(
            FindingCode::InvalidLoadDimension,
            &load.load_id,
            "nodal load dimension must match translational force or rotational moment",
        ));
        return;
    }

    nodal_loads.push(NodalLoadContribution {
        load_id: load.load_id.clone(),
        node_index,
        global_dof: node_index * DOF_PER_NODE + load.direction.dof_index(),
        value: magnitude.value,
    });
}

fn prepare_element_load(
    load: &PrimitiveLoad,
    element_index: usize,
    magnitude: LoadQuantity,
    element_count: usize,
    element_uniform_loads: &mut Vec<ElementUniformLoadContribution>,
    findings: &mut Vec<LoadFinding>,
) {
    if element_index >= element_count {
        findings.push(LoadFinding::new(
            FindingCode::ElementOutOfRange,
            &load.load_id,
            format!("element index {element_index} is outside element count {element_count}"),
        ));
        return;
    }

    if !category_allows_element_target(load.category) {
        findings.push(LoadFinding::new(
            FindingCode::UnsupportedTargetForCategory,
            &load.load_id,
            format!(
                "{:?} is not an element primitive load target",
                load.category
            ),
        ));
        return;
    }

    if load.category != PrimitiveLoadCategory::Thermal
        && magnitude.dimension != LoadDimension::Pressure
        && load.direction.is_rotational()
    {
        findings.push(LoadFinding::new(
            FindingCode::InvalidLoadDirection,
            &load.load_id,
            "element uniform primitive loads require a translational direction",
        ));
        return;
    }

    if !valid_element_dimension(load.category, magnitude.dimension) {
        findings.push(LoadFinding::new(
            FindingCode::InvalidLoadDimension,
            &load.load_id,
            "element primitive load dimension is not valid for the category",
        ));
        return;
    }

    element_uniform_loads.push(ElementUniformLoadContribution {
        load_id: load.load_id.clone(),
        element_index,
        direction: load.direction,
        magnitude,
        extent: load.extent,
    });
}

fn prepare_support_load(
    load: &PrimitiveLoad,
    node_index: usize,
    dof: FrameDof,
    magnitude: LoadQuantity,
    node_count: usize,
    imposed_displacements: &mut Vec<ImposedDisplacementContribution>,
    findings: &mut Vec<LoadFinding>,
) {
    if node_index >= node_count {
        findings.push(LoadFinding::new(
            FindingCode::NodeOutOfRange,
            &load.load_id,
            format!("node index {node_index} is outside node count {node_count}"),
        ));
        return;
    }

    if load.category != PrimitiveLoadCategory::ImposedDisplacement {
        findings.push(LoadFinding::new(
            FindingCode::UnsupportedTargetForCategory,
            &load.load_id,
            "support-target primitive loads are limited to imposed displacement",
        ));
        return;
    }

    if !valid_imposed_dimension(dof, magnitude.dimension) {
        findings.push(LoadFinding::new(
            FindingCode::InvalidLoadDimension,
            &load.load_id,
            "imposed displacement dimension must match translational or rotational DOF",
        ));
        return;
    }

    imposed_displacements.push(ImposedDisplacementContribution {
        load_id: load.load_id.clone(),
        node_dof: NodeDof::new(node_index, dof),
        value: magnitude,
    });
}

/// Weight is admitted at a node as well as along an element (DEL-03-05 W-15
/// slice b): a rigid component's weight is a nodal force at its node with the
/// moments of its centre-of-gravity offset. The earlier element-only rule
/// reflected only that weight had been a distributed body force; nodal
/// contributions keep the force/moment dimension check below.
fn category_allows_node_target(category: PrimitiveLoadCategory) -> bool {
    matches!(
        category,
        PrimitiveLoadCategory::Weight
            | PrimitiveLoadCategory::Wind
            | PrimitiveLoadCategory::Seismic
            | PrimitiveLoadCategory::Occasional
    )
}

fn category_allows_element_target(category: PrimitiveLoadCategory) -> bool {
    matches!(
        category,
        PrimitiveLoadCategory::Weight
            | PrimitiveLoadCategory::Pressure
            | PrimitiveLoadCategory::Thermal
            | PrimitiveLoadCategory::Hydrotest
            | PrimitiveLoadCategory::Wind
            | PrimitiveLoadCategory::Seismic
            | PrimitiveLoadCategory::Occasional
    )
}

fn category_allows_lumped_nodal_conversion(category: PrimitiveLoadCategory) -> bool {
    matches!(
        category,
        PrimitiveLoadCategory::Weight
            | PrimitiveLoadCategory::Hydrotest
            | PrimitiveLoadCategory::Wind
            | PrimitiveLoadCategory::Seismic
            | PrimitiveLoadCategory::Occasional
    )
}

fn valid_nodal_dimension(direction: LoadDirection, dimension: LoadDimension) -> bool {
    match (direction.is_rotational(), dimension) {
        (true, LoadDimension::Moment) => true,
        (false, LoadDimension::Force) => true,
        _ => false,
    }
}

fn valid_element_dimension(category: PrimitiveLoadCategory, dimension: LoadDimension) -> bool {
    match category {
        PrimitiveLoadCategory::Weight
        | PrimitiveLoadCategory::Wind
        | PrimitiveLoadCategory::Seismic
        | PrimitiveLoadCategory::Occasional => dimension == LoadDimension::ForcePerLength,
        PrimitiveLoadCategory::Pressure | PrimitiveLoadCategory::Hydrotest => {
            matches!(
                dimension,
                LoadDimension::Pressure | LoadDimension::ForcePerLength
            )
        }
        PrimitiveLoadCategory::Thermal => dimension == LoadDimension::TemperatureChange,
        PrimitiveLoadCategory::ImposedDisplacement => false,
    }
}

fn valid_imposed_dimension(dof: FrameDof, dimension: LoadDimension) -> bool {
    match (dof.is_translational(), dimension) {
        (true, LoadDimension::Displacement) => true,
        (false, LoadDimension::Rotation) => true,
        _ => false,
    }
}

fn valid_lumped_nodal_direction(direction: LoadDirection) -> bool {
    match direction {
        LoadDirection::Dof(dof) => dof.is_translational(),
        LoadDirection::GlobalX | LoadDirection::GlobalY | LoadDirection::GlobalZ => true,
    }
}

fn find_element_span<'a>(
    element_spans: &'a [ElementLoadSpan],
    element_index: usize,
    load: &PrimitiveLoad,
    findings: &mut Vec<LoadFinding>,
) -> Option<&'a ElementLoadSpan> {
    let mut matches = element_spans
        .iter()
        .filter(|span| span.element_index == element_index);
    let first = matches.next();
    if first.is_none() {
        findings.push(LoadFinding::new(
            FindingCode::MissingElementSpan,
            &load.load_id,
            format!("element {element_index} requires supplied span and connectivity"),
        ));
        return None;
    }
    if matches.next().is_some() {
        findings.push(LoadFinding::new(
            FindingCode::InvalidElementSpan,
            &load.load_id,
            format!("element {element_index} has duplicate span/connectivity records"),
        ));
        return None;
    }
    first
}

fn valid_element_span(
    span: &ElementLoadSpan,
    load: &PrimitiveLoad,
    node_count: usize,
    findings: &mut Vec<LoadFinding>,
) -> bool {
    if !span.span.is_finite() {
        findings.push(LoadFinding::new(
            FindingCode::InvalidElementSpan,
            &load.load_id,
            format!("element span must be finite, got {}", span.span),
        ));
        return false;
    }
    if span.span <= 0.0 {
        findings.push(LoadFinding::new(
            FindingCode::InvalidElementSpan,
            &load.load_id,
            format!("element span must be positive, got {}", span.span),
        ));
        return false;
    }
    if span.node_i >= node_count {
        findings.push(LoadFinding::new(
            FindingCode::NodeOutOfRange,
            &load.load_id,
            format!(
                "element node_i {} is outside node count {node_count}",
                span.node_i
            ),
        ));
        return false;
    }
    if span.node_j >= node_count {
        findings.push(LoadFinding::new(
            FindingCode::NodeOutOfRange,
            &load.load_id,
            format!(
                "element node_j {} is outside node count {node_count}",
                span.node_j
            ),
        ));
        return false;
    }
    if span.node_i == span.node_j {
        findings.push(LoadFinding::new(
            FindingCode::InvalidElementConnectivity,
            &load.load_id,
            format!("element connects node index {} to itself", span.node_i),
        ));
        return false;
    }
    true
}

fn finite_load_magnitude(
    load: &PrimitiveLoad,
    magnitude: LoadQuantity,
    findings: &mut Vec<LoadFinding>,
) -> Option<f64> {
    if !magnitude.value.is_finite() {
        findings.push(LoadFinding::new(
            FindingCode::NonFiniteLoadMagnitude,
            &load.load_id,
            format!("load magnitude must be finite, got {}", magnitude.value),
        ));
        return None;
    }
    Some(magnitude.value)
}

fn find_axial_effect_properties<'a>(
    properties: &'a [ElementAxialEffectProperties],
    element_index: usize,
    load: &PrimitiveLoad,
    findings: &mut Vec<LoadFinding>,
) -> Option<&'a ElementAxialEffectProperties> {
    let mut matches = properties
        .iter()
        .filter(|property| property.element_index == element_index);
    let first = matches.next();
    if first.is_none() {
        findings.push(LoadFinding::new(
            FindingCode::MissingElementProperties,
            &load.load_id,
            format!("element {element_index} requires supplied axial effect properties"),
        ));
        return None;
    }
    if matches.next().is_some() {
        findings.push(LoadFinding::new(
            FindingCode::InvalidElementProperties,
            &load.load_id,
            format!("element {element_index} has duplicate axial effect property records"),
        ));
        return None;
    }
    first
}

fn finite_physical_property(
    value: Option<f64>,
    field: &'static str,
    load: &PrimitiveLoad,
    findings: &mut Vec<LoadFinding>,
) -> Option<f64> {
    let Some(value) = value else {
        findings.push(LoadFinding::new(
            FindingCode::MissingPhysicalProperty,
            &load.load_id,
            format!("{field} is required for straight-pipe axial effect preparation"),
        ));
        return None;
    };
    if !value.is_finite() {
        findings.push(LoadFinding::new(
            FindingCode::InvalidPhysicalProperty,
            &load.load_id,
            format!("{field} must be finite, got {value}"),
        ));
        return None;
    }
    Some(value)
}

fn positive_physical_property(
    value: Option<f64>,
    field: &'static str,
    load: &PrimitiveLoad,
    findings: &mut Vec<LoadFinding>,
) -> Option<f64> {
    let value = finite_physical_property(value, field, load, findings)?;
    if value <= 0.0 {
        findings.push(LoadFinding::new(
            FindingCode::InvalidPhysicalProperty,
            &load.load_id,
            format!("{field} must be positive, got {value}"),
        ));
        return None;
    }
    Some(value)
}

fn push_axial_effect_if_finite(
    axial_effects: &mut Vec<PrimitiveAxialEffectContribution>,
    load: &PrimitiveLoad,
    element_index: usize,
    axial_force: f64,
    findings: &mut Vec<LoadFinding>,
) {
    if !axial_force.is_finite() {
        findings.push(LoadFinding::new(
            FindingCode::NonFiniteAxialEffect,
            &load.load_id,
            format!("computed axial force must be finite, got {axial_force}"),
        ));
        return;
    }
    axial_effects.push(PrimitiveAxialEffectContribution {
        load_id: load.load_id.clone(),
        element_index,
        axial_force,
    });
}

fn sort_nodal_loads(nodal_loads: &mut [NodalLoadContribution]) {
    nodal_loads.sort_by(|a, b| {
        a.node_index
            .cmp(&b.node_index)
            .then(a.global_dof.cmp(&b.global_dof))
            .then(a.load_id.cmp(&b.load_id))
    });
}

fn validate_finite(name: &'static str, value: f64) -> Result<(), PrimitiveLoadError> {
    if !value.is_finite() {
        return Err(PrimitiveLoadError::NonFiniteInput { name, value });
    }
    Ok(())
}

fn validate_positive_finite(name: &'static str, value: f64) -> Result<(), PrimitiveLoadError> {
    validate_finite(name, value)?;
    if value <= 0.0 {
        return Err(PrimitiveLoadError::NonPositiveInput { name, value });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use open_pipe_stress_frame_kernel::RZ;

    fn q(value: f64, dimension: LoadDimension) -> LoadQuantity {
        LoadQuantity::new(value, dimension).unwrap()
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1.0e-9,
            "expected {actual} to be within tolerance of {expected}"
        );
    }

    fn record_ref(schema_binding: CanonicalSchemaBinding) -> BoundaryRecordRef {
        BoundaryRecordRef::new(
            "load-record:weight-1",
            schema_binding,
            "element:0",
            "load-case:sustain",
            "payload:model",
            "hash:model",
        )
        .unwrap()
    }

    fn load_case_ref() -> BoundaryRecordRef {
        BoundaryRecordRef::new(
            "load-case:weight",
            CanonicalSchemaBinding::ModelLoadCase,
            "model:example",
            "load-basis:manual",
            "payload:model",
            "hash:model",
        )
        .unwrap()
    }

    fn weight_line_load(load_id: &str) -> PrimitiveLoad {
        PrimitiveLoad::uniform_element_load(
            load_id,
            PrimitiveLoadCategory::Weight,
            0,
            LoadDirection::GlobalZ,
            q(-10.0, LoadDimension::ForcePerLength),
        )
    }

    #[test]
    fn primitive_category_and_dimension_metadata_are_stable() {
        let category_names = PrimitiveLoadCategory::ALL
            .map(PrimitiveLoadCategory::as_str)
            .to_vec();
        assert_eq!(
            category_names,
            vec![
                "weight",
                "pressure",
                "thermal",
                "imposed_displacement",
                "hydrotest",
                "wind",
                "seismic",
                "occasional",
            ]
        );
        assert_eq!(
            PrimitiveLoadCategory::Wind.load_case_kind(),
            PrimitiveLoadCaseKind::Wind
        );
        assert_eq!(
            PrimitiveLoadCaseKind::from_primitive_category(PrimitiveLoadCategory::Occasional)
                .schema_load_type(),
            "user_occasional"
        );
        assert!(PrimitiveLoadCategory::Seismic.is_equivalent_static());
        assert!(!PrimitiveLoadCategory::Weight.is_equivalent_static());
        assert_eq!(LoadDimension::ForcePerLength.as_str(), "force_per_length");
        assert_eq!(
            q(1.0, LoadDimension::Pressure).canonical_dimension(),
            CanonicalDimension::Pressure
        );
    }

    #[test]
    fn canonical_dimension_parser_rejects_retired_aliases() {
        assert_eq!(
            CanonicalDimension::from_schema_value("temperature_interval").unwrap(),
            CanonicalDimension::TemperatureInterval
        );
        assert_eq!(
            CanonicalDimension::from_schema_value("force_per_length").unwrap(),
            CanonicalDimension::ForcePerLength
        );
        assert_eq!(
            CanonicalDimension::from_load_dimension(LoadDimension::ForcePerLength),
            CanonicalDimension::ForcePerLength
        );

        let err = CanonicalDimension::from_schema_value("temperature_difference").unwrap_err();
        assert!(matches!(
            err,
            BoundaryMetadataError::RetiredDimensionAlias {
                replacement: "temperature_interval",
                ..
            }
        ));

        let err = CanonicalDimension::from_schema_value("area_moment").unwrap_err();
        assert!(matches!(
            err,
            BoundaryMetadataError::RetiredDimensionAlias {
                replacement: "second_moment_area",
                ..
            }
        ));

        let err = CanonicalDimension::from_schema_value("stiffness").unwrap_err();
        assert!(matches!(
            err,
            BoundaryMetadataError::RetiredDimensionAlias {
                replacement: "linear_stiffness or rotational_stiffness",
                ..
            }
        ));
    }

    #[test]
    fn quantity_unit_metadata_rejects_unresolved_dimension() {
        let err =
            QuantityUnitMetadata::from_schema_values("unit:unresolved", "TBD", "unit-system:si")
                .unwrap_err();

        assert_eq!(
            err,
            BoundaryMetadataError::MissingField { field: "dimension" }
        );
    }

    #[test]
    fn boundary_quantity_record_carries_unit_schema_and_hash_metadata() {
        let unit =
            QuantityUnitMetadata::new("N", CanonicalDimension::Force, "unit-system:si").unwrap();

        let record = BoundaryQuantityRecord::from_load_dimension(
            record_ref(CanonicalSchemaBinding::ModelLoadRecord),
            42.0,
            LoadDimension::Force,
            unit,
            "provenance:manual",
        )
        .unwrap();

        assert_eq!(record.unit.unit, "N");
        assert_eq!(record.unit.dimension.as_str(), "force");
        assert_eq!(
            record.record.schema_binding.schema_ref(),
            "schemas/model.schema.yaml#/$defs/LoadRecord"
        );
        assert!(record
            .round_trip_key()
            .contains("payload_hash_ref=hash:model"));
    }

    #[test]
    fn boundary_quantity_record_rejects_missing_unit_and_dimension_mismatch() {
        let missing_unit =
            QuantityUnitMetadata::new("", CanonicalDimension::Force, "unit-system:si").unwrap_err();
        assert_eq!(
            missing_unit,
            BoundaryMetadataError::MissingField { field: "unit" }
        );

        let unit =
            QuantityUnitMetadata::new("N*m", CanonicalDimension::Moment, "unit-system:si").unwrap();
        let err = BoundaryQuantityRecord::from_load_dimension(
            record_ref(CanonicalSchemaBinding::ModelLoadRecord),
            42.0,
            LoadDimension::Force,
            unit,
            "provenance:manual",
        )
        .unwrap_err();
        assert_eq!(
            err,
            BoundaryMetadataError::DimensionMismatch {
                expected: CanonicalDimension::Force,
                actual: CanonicalDimension::Moment,
            }
        );
    }

    #[test]
    fn primitive_load_case_record_binds_model_load_case_and_sorts_load_ids() {
        let record = PrimitiveLoadCaseRecord::new(
            load_case_ref(),
            "Sustained weight",
            PrimitiveLoadCaseKind::Weight,
            vec![weight_line_load("z-load"), weight_line_load("a-load")],
            "provenance:manual",
        )
        .unwrap();

        assert_eq!(
            record.record.schema_binding.schema_ref(),
            "schemas/model.schema.yaml#/$defs/LoadCase"
        );
        assert_eq!(record.schema_load_type(), "weight");
        assert_eq!(record.load_ids(), vec!["a-load", "z-load"]);
        assert!(record.round_trip_key().contains("load_ids=a-load,z-load"));
        assert!(record.round_trip_key().contains("load_type=weight"));
        assert!(record
            .round_trip_key()
            .contains("schema_ref=schemas/model.schema.yaml#/$defs/LoadCase"));
    }

    #[test]
    fn primitive_load_case_kind_maps_to_schema_load_type_values() {
        assert_eq!(
            PrimitiveLoadCaseKind::Thermal.schema_load_type(),
            "temperature"
        );
        assert_eq!(
            PrimitiveLoadCaseKind::Occasional.schema_load_type(),
            "user_occasional"
        );
    }

    #[test]
    fn primitive_load_case_record_rejects_wrong_schema_and_missing_metadata() {
        let wrong_schema = PrimitiveLoadCaseRecord::new(
            record_ref(CanonicalSchemaBinding::ModelLoadRecord),
            "Sustained weight",
            PrimitiveLoadCaseKind::Weight,
            vec![weight_line_load("weight-1")],
            "provenance:manual",
        )
        .unwrap_err();
        assert_eq!(
            wrong_schema,
            BoundaryMetadataError::SchemaBindingMismatch {
                expected: CanonicalSchemaBinding::ModelLoadCase,
                actual: CanonicalSchemaBinding::ModelLoadRecord,
            }
        );

        let missing_name = PrimitiveLoadCaseRecord::new(
            load_case_ref(),
            " ",
            PrimitiveLoadCaseKind::Weight,
            vec![weight_line_load("weight-1")],
            "provenance:manual",
        )
        .unwrap_err();
        assert_eq!(
            missing_name,
            BoundaryMetadataError::MissingField { field: "name" }
        );

        let missing_provenance = PrimitiveLoadCaseRecord::new(
            load_case_ref(),
            "Sustained weight",
            PrimitiveLoadCaseKind::Weight,
            vec![weight_line_load("weight-1")],
            "TBD",
        )
        .unwrap_err();
        assert_eq!(
            missing_provenance,
            BoundaryMetadataError::MissingField {
                field: "provenance_ref"
            }
        );

        let missing_record_id = PrimitiveLoadCaseRecord::new(
            BoundaryRecordRef {
                record_id: "TBD".to_string(),
                schema_binding: CanonicalSchemaBinding::ModelLoadCase,
                target_ref: "model:example".to_string(),
                basis_ref: "load-basis:manual".to_string(),
                payload_ref: "payload:model".to_string(),
                payload_hash_ref: "hash:model".to_string(),
                canonicalization: BoundaryCanonicalization::JsonJcs,
            },
            "Sustained weight",
            PrimitiveLoadCaseKind::Weight,
            vec![weight_line_load("weight-1")],
            "provenance:manual",
        )
        .unwrap_err();
        assert_eq!(
            missing_record_id,
            BoundaryMetadataError::MissingField { field: "record_id" }
        );
    }

    #[test]
    fn primitive_load_case_record_rejects_empty_duplicate_and_mismatched_loads() {
        let empty_loads = PrimitiveLoadCaseRecord::new(
            load_case_ref(),
            "Sustained weight",
            PrimitiveLoadCaseKind::Weight,
            Vec::new(),
            "provenance:manual",
        )
        .unwrap_err();
        assert_eq!(
            empty_loads,
            BoundaryMetadataError::EmptyCollection { field: "loads" }
        );

        let blank_load_id = PrimitiveLoadCaseRecord::new(
            load_case_ref(),
            "Sustained weight",
            PrimitiveLoadCaseKind::Weight,
            vec![weight_line_load(" ")],
            "provenance:manual",
        )
        .unwrap_err();
        assert_eq!(
            blank_load_id,
            BoundaryMetadataError::MissingField { field: "load_id" }
        );

        let duplicate_load_id = PrimitiveLoadCaseRecord::new(
            load_case_ref(),
            "Sustained weight",
            PrimitiveLoadCaseKind::Weight,
            vec![weight_line_load("weight-1"), weight_line_load("weight-1")],
            "provenance:manual",
        )
        .unwrap_err();
        assert_eq!(
            duplicate_load_id,
            BoundaryMetadataError::DuplicateLoadId {
                load_id: "weight-1".to_string(),
            }
        );

        let pressure_load = PrimitiveLoad::uniform_element_load(
            "pressure-1",
            PrimitiveLoadCategory::Pressure,
            0,
            LoadDirection::GlobalX,
            q(1000.0, LoadDimension::Pressure),
        );
        let category_mismatch = PrimitiveLoadCaseRecord::new(
            load_case_ref(),
            "Sustained weight",
            PrimitiveLoadCaseKind::Weight,
            vec![pressure_load],
            "provenance:manual",
        )
        .unwrap_err();
        assert_eq!(
            category_mismatch,
            BoundaryMetadataError::LoadCategoryMismatch {
                load_id: "pressure-1".to_string(),
                expected: PrimitiveLoadCategory::Weight,
                actual: PrimitiveLoadCategory::Pressure,
            }
        );
    }

    #[test]
    fn weight_load_prepares_element_force_per_length() {
        let load = PrimitiveLoad::uniform_element_load(
            "weight-1",
            PrimitiveLoadCategory::Weight,
            0,
            LoadDirection::GlobalZ,
            q(-245.25, LoadDimension::ForcePerLength),
        );

        let prepared = prepare_loads(2, 1, &[load]);

        assert!(!prepared.is_blocked());
        assert_eq!(prepared.element_uniform_loads.len(), 1);
        assert_eq!(prepared.element_uniform_loads[0].magnitude.value, -245.25);
        assert_eq!(
            prepared.element_uniform_loads[0].magnitude.dimension,
            LoadDimension::ForcePerLength
        );
    }

    #[test]
    fn lumped_equivalent_nodal_loads_split_force_per_length_by_connectivity() {
        let span = ElementLoadSpan::new(0, 2, 0, 10.0).unwrap();
        let load = PrimitiveLoad::uniform_element_load(
            "weight-line",
            PrimitiveLoadCategory::Weight,
            0,
            LoadDirection::GlobalY,
            q(4.0, LoadDimension::ForcePerLength),
        );

        let prepared = prepare_lumped_nodal_loads(3, 1, &[span], &[load]);
        let vector = prepared.global_load_vector(3);

        assert!(!prepared.is_blocked());
        assert!(prepared.element_uniform_loads.is_empty());
        assert!(prepared.imposed_displacements.is_empty());
        assert_eq!(
            prepared.nodal_loads,
            vec![
                NodalLoadContribution {
                    load_id: "weight-line".to_string(),
                    node_index: 0,
                    global_dof: UY,
                    value: 20.0,
                },
                NodalLoadContribution {
                    load_id: "weight-line".to_string(),
                    node_index: 2,
                    global_dof: 2 * DOF_PER_NODE + UY,
                    value: 20.0,
                },
            ]
        );
        assert_eq!(vector[UY], 20.0);
        assert_eq!(vector[2 * DOF_PER_NODE + UY], 20.0);
    }

    #[test]
    fn lumped_equivalent_nodal_loads_accept_dof_translation_direction() {
        let span = ElementLoadSpan::new(0, 0, 1, 3.0).unwrap();
        let load = PrimitiveLoad::uniform_element_load(
            "wind-line",
            PrimitiveLoadCategory::Wind,
            0,
            LoadDirection::Dof(FrameDof::Uz),
            q(-2.0, LoadDimension::ForcePerLength),
        );

        let prepared = prepare_lumped_nodal_loads(2, 1, &[span], &[load]);

        assert!(!prepared.is_blocked());
        assert_eq!(prepared.nodal_loads.len(), 2);
        assert_eq!(prepared.nodal_loads[0].global_dof, UZ);
        assert_eq!(prepared.nodal_loads[0].value, -3.0);
        assert_eq!(prepared.nodal_loads[1].global_dof, DOF_PER_NODE + UZ);
        assert_eq!(prepared.nodal_loads[1].value, -3.0);
    }

    #[test]
    fn load_case_assembly_sorts_and_sums_repeated_dofs() {
        let contributions = vec![
            SolverNodalLoadContribution::new("late", 1, DOF_PER_NODE + UY, 3.0),
            SolverNodalLoadContribution::new("early", 0, UX, 2.0),
            SolverNodalLoadContribution::new("same-dof", 1, DOF_PER_NODE + UY, -8.0),
        ];

        let assembly = assemble_solver_load_vector(2, &contributions);

        assert!(!assembly.is_blocked());
        assert_eq!(assembly.sorted_contributions[0].source_id, "early");
        assert_eq!(assembly.sorted_contributions[1].source_id, "late");
        assert_eq!(assembly.sorted_contributions[2].source_id, "same-dof");
        assert_eq!(assembly.global_load_vector[UX], 2.0);
        assert_eq!(assembly.global_load_vector[DOF_PER_NODE + UY], -5.0);
    }

    #[test]
    fn load_case_assembly_requires_source_ids_and_finite_sums() {
        let missing_source =
            assemble_solver_load_vector(1, &[SolverNodalLoadContribution::new("TBD", 0, UX, 1.0)]);
        assert!(missing_source.is_blocked());
        assert_eq!(
            missing_source.findings[0].code,
            LoadCaseAssemblyFindingCode::MissingSourceId
        );
        let missing_source_records = diagnostic_records_from_load_case_assembly_findings(
            &missing_source.findings,
            "provenance:assembly",
        )
        .unwrap();
        assert_eq!(
            missing_source_records[0].affected_object,
            "solver-load-contribution:<missing-source-id>"
        );

        let overflow = assemble_solver_load_vector(
            1,
            &[
                SolverNodalLoadContribution::new("big-a", 0, UX, f64::MAX),
                SolverNodalLoadContribution::new("big-b", 0, UX, f64::MAX),
            ],
        );
        assert!(overflow.is_blocked());
        assert!(overflow.global_load_vector.is_empty());
        assert!(overflow.sorted_contributions.is_empty());
        assert_eq!(
            overflow.findings[0].code,
            LoadCaseAssemblyFindingCode::NonFiniteContribution
        );
    }

    #[test]
    fn load_case_assembly_reports_invalid_contributions_without_partial_vector() {
        let contributions = vec![
            SolverNodalLoadContribution::new("bad-node", 2, 2 * DOF_PER_NODE, 1.0),
            SolverNodalLoadContribution::new("bad-dof", 0, 12, 1.0),
            SolverNodalLoadContribution::new("bad-mismatch", 0, DOF_PER_NODE + UX, 1.0),
            SolverNodalLoadContribution::new("bad-value", 0, UX, f64::NAN),
        ];

        let assembly = assemble_solver_load_vector(2, &contributions);

        assert!(assembly.is_blocked());
        assert!(assembly.global_load_vector.is_empty());
        assert!(assembly.sorted_contributions.is_empty());
        assert_eq!(
            assembly
                .findings
                .iter()
                .map(|finding| finding.code)
                .collect::<Vec<_>>(),
            vec![
                LoadCaseAssemblyFindingCode::NonFiniteContribution,
                LoadCaseAssemblyFindingCode::NodeDofMismatch,
                LoadCaseAssemblyFindingCode::DofOutOfRange,
                LoadCaseAssemblyFindingCode::NodeOutOfRange,
            ]
        );
    }

    #[test]
    fn lumped_api_does_not_change_prepare_loads_element_behavior() {
        let load = PrimitiveLoad::uniform_element_load(
            "weight-legacy",
            PrimitiveLoadCategory::Weight,
            0,
            LoadDirection::GlobalZ,
            q(-5.0, LoadDimension::ForcePerLength),
        );

        let prepared = prepare_loads(2, 1, &[load]);

        assert!(!prepared.is_blocked());
        assert!(prepared.nodal_loads.is_empty());
        assert_eq!(prepared.element_uniform_loads.len(), 1);
        assert_eq!(prepared.element_uniform_loads[0].load_id, "weight-legacy");
    }

    #[test]
    fn lumped_conversion_rejects_pressure_thermal_rotational_and_dynamic_inputs() {
        let span = ElementLoadSpan::new(0, 0, 1, 8.0).unwrap();
        let loads = vec![
            PrimitiveLoad::uniform_element_load(
                "pressure-line",
                PrimitiveLoadCategory::Pressure,
                0,
                LoadDirection::GlobalX,
                q(1.0, LoadDimension::ForcePerLength),
            ),
            PrimitiveLoad::uniform_element_load(
                "thermal-line",
                PrimitiveLoadCategory::Thermal,
                0,
                LoadDirection::GlobalX,
                q(10.0, LoadDimension::TemperatureChange),
            ),
            PrimitiveLoad::uniform_element_load(
                "rotational-line",
                PrimitiveLoadCategory::Weight,
                0,
                LoadDirection::Dof(FrameDof::Rx),
                q(3.0, LoadDimension::ForcePerLength),
            ),
            PrimitiveLoad::uniform_element_load(
                "seismic-acceleration",
                PrimitiveLoadCategory::Seismic,
                0,
                LoadDirection::GlobalY,
                q(0.4, LoadDimension::Acceleration),
            ),
        ];

        let prepared = prepare_lumped_nodal_loads(2, 1, &[span], &loads);

        assert!(prepared.is_blocked());
        assert!(prepared.nodal_loads.is_empty());
        assert_eq!(
            prepared
                .findings
                .iter()
                .map(|finding| finding.code)
                .collect::<Vec<_>>(),
            vec![
                FindingCode::UnsupportedTargetForCategory,
                FindingCode::UnsupportedTargetForCategory,
                FindingCode::InvalidLoadDirection,
                FindingCode::InvalidLoadDimension,
            ]
        );
    }

    #[test]
    fn lumped_conversion_reports_missing_and_invalid_spans() {
        let missing_span_load = PrimitiveLoad::uniform_element_load(
            "missing-span",
            PrimitiveLoadCategory::Weight,
            0,
            LoadDirection::GlobalZ,
            q(-1.0, LoadDimension::ForcePerLength),
        );

        let missing = prepare_lumped_nodal_loads(2, 1, &[], &[missing_span_load]);

        assert!(missing.is_blocked());
        assert_eq!(missing.findings[0].code, FindingCode::MissingElementSpan);

        let bad_spans = vec![
            ElementLoadSpan {
                element_index: 0,
                node_i: 0,
                node_j: 1,
                span: f64::INFINITY,
            },
            ElementLoadSpan {
                element_index: 1,
                node_i: 0,
                node_j: 1,
                span: 0.0,
            },
        ];
        let loads = vec![
            PrimitiveLoad::uniform_element_load(
                "nonfinite-span",
                PrimitiveLoadCategory::Weight,
                0,
                LoadDirection::GlobalZ,
                q(-1.0, LoadDimension::ForcePerLength),
            ),
            PrimitiveLoad::uniform_element_load(
                "nonpositive-span",
                PrimitiveLoadCategory::Weight,
                1,
                LoadDirection::GlobalZ,
                q(-1.0, LoadDimension::ForcePerLength),
            ),
        ];

        let invalid = prepare_lumped_nodal_loads(2, 2, &bad_spans, &loads);

        assert!(invalid.is_blocked());
        assert_eq!(invalid.findings.len(), 2);
        assert_eq!(invalid.findings[0].code, FindingCode::InvalidElementSpan);
        assert_eq!(invalid.findings[1].code, FindingCode::InvalidElementSpan);

        assert_eq!(
            ElementLoadSpan::new(0, 0, 1, 0.0).unwrap_err(),
            PrimitiveLoadError::NonPositiveInput {
                name: "element span",
                value: 0.0
            }
        );
    }

    #[test]
    fn lumped_conversion_reports_invalid_indices_and_connectivity() {
        let spans = vec![
            ElementLoadSpan {
                element_index: 0,
                node_i: 2,
                node_j: 0,
                span: 1.0,
            },
            ElementLoadSpan {
                element_index: 1,
                node_i: 1,
                node_j: 1,
                span: 1.0,
            },
        ];
        let loads = vec![
            PrimitiveLoad::uniform_element_load(
                "bad-node",
                PrimitiveLoadCategory::Weight,
                0,
                LoadDirection::GlobalZ,
                q(-1.0, LoadDimension::ForcePerLength),
            ),
            PrimitiveLoad::uniform_element_load(
                "repeated-node",
                PrimitiveLoadCategory::Weight,
                1,
                LoadDirection::GlobalZ,
                q(-1.0, LoadDimension::ForcePerLength),
            ),
            PrimitiveLoad::uniform_element_load(
                "bad-element",
                PrimitiveLoadCategory::Weight,
                2,
                LoadDirection::GlobalZ,
                q(-1.0, LoadDimension::ForcePerLength),
            ),
        ];

        let prepared = prepare_lumped_nodal_loads(2, 2, &spans, &loads);

        assert!(prepared.is_blocked());
        assert!(prepared.nodal_loads.is_empty());
        assert_eq!(prepared.findings.len(), 3);
        assert_eq!(prepared.findings[0].code, FindingCode::NodeOutOfRange);
        assert_eq!(
            prepared.findings[1].code,
            FindingCode::InvalidElementConnectivity
        );
        assert_eq!(prepared.findings[2].code, FindingCode::ElementOutOfRange);
    }

    #[test]
    fn pressure_and_hydrotest_accept_pressure_or_equivalent_line_load() {
        let pressure = PrimitiveLoad::uniform_element_load(
            "pressure-1",
            PrimitiveLoadCategory::Pressure,
            0,
            LoadDirection::GlobalX,
            q(1000.0, LoadDimension::Pressure),
        );
        let hydrotest = PrimitiveLoad::uniform_element_load(
            "hydrotest-1",
            PrimitiveLoadCategory::Hydrotest,
            0,
            LoadDirection::GlobalZ,
            q(320.0, LoadDimension::ForcePerLength),
        );

        let prepared = prepare_loads(2, 1, &[pressure, hydrotest]);

        assert!(!prepared.is_blocked());
        assert_eq!(prepared.element_uniform_loads.len(), 2);
        assert_eq!(prepared.element_uniform_loads[0].load_id, "pressure-1");
        assert_eq!(
            prepared.element_uniform_loads[0].magnitude.dimension,
            LoadDimension::Pressure
        );
        assert_eq!(prepared.element_uniform_loads[1].load_id, "hydrotest-1");
    }

    #[test]
    fn scalar_pressure_accepts_legacy_rotational_direction() {
        let pressure = PrimitiveLoad::uniform_element_load(
            "pressure-legacy-direction",
            PrimitiveLoadCategory::Pressure,
            0,
            LoadDirection::Dof(FrameDof::Rz),
            q(1000.0, LoadDimension::Pressure),
        );

        let prepared = prepare_loads(2, 1, &[pressure]);

        assert!(!prepared.is_blocked());
        assert_eq!(prepared.element_uniform_loads.len(), 1);
        assert_eq!(
            prepared.element_uniform_loads[0].magnitude.dimension,
            LoadDimension::Pressure
        );
    }

    #[test]
    fn thermal_load_keeps_explicit_temperature_change_boundary() {
        let load = PrimitiveLoad::uniform_element_load(
            "thermal-1",
            PrimitiveLoadCategory::Thermal,
            0,
            LoadDirection::Dof(FrameDof::Rz),
            q(55.0, LoadDimension::TemperatureChange),
        );

        let prepared = prepare_loads(2, 1, &[load]);

        assert!(!prepared.is_blocked());
        assert_eq!(
            prepared.element_uniform_loads[0].direction,
            LoadDirection::Dof(FrameDof::Rz)
        );
        assert_eq!(prepared.element_uniform_loads[0].magnitude.value, 55.0);
        assert_eq!(
            prepared.element_uniform_loads[0].magnitude.dimension,
            LoadDimension::TemperatureChange
        );
    }

    #[test]
    fn straight_pipe_axial_effects_prepare_thermal_force_and_refuse_pressure() {
        // U3 (A1-S-1): the closed-end pressure thrust F = p A_internal was a second
        // copy of the retired legacy thrust; a pressure load now has no axial effect
        // here and is refused, which blocks every output.
        let properties = [ElementAxialEffectProperties::new(
            0,
            Some(200.0e9),
            Some(0.01),
            Some(12.0e-6),
        )];
        let loads = vec![
            PrimitiveLoad::uniform_element_load(
                "thermal-axial",
                PrimitiveLoadCategory::Thermal,
                0,
                LoadDirection::GlobalX,
                q(50.0, LoadDimension::TemperatureChange),
            ),
            PrimitiveLoad::uniform_element_load(
                "pressure-thrust",
                PrimitiveLoadCategory::Pressure,
                0,
                LoadDirection::GlobalX,
                q(1.0e6, LoadDimension::Pressure),
            ),
        ];

        let prepared = prepare_straight_pipe_axial_effects(1, &loads[..1], &properties);
        assert!(!prepared.is_blocked());
        assert_eq!(prepared.axial_effects.len(), 1);
        assert_eq!(prepared.axial_effects[0].load_id, "thermal-axial");
        assert_close(prepared.axial_effects[0].axial_force, 1_200_000.0);

        let refused = prepare_straight_pipe_axial_effects(1, &loads, &properties);
        assert!(refused.is_blocked());
        assert!(refused.axial_effects.is_empty());
        assert_eq!(refused.findings.len(), 1);
        assert_eq!(refused.findings[0].code, FindingCode::UnsupportedTargetForCategory);
        assert_eq!(refused.findings[0].load_id, "pressure-thrust");
    }

    #[test]
    fn straight_pipe_axial_effects_block_all_outputs_when_any_finding_exists() {
        let properties = [
            ElementAxialEffectProperties::new(0, Some(200.0e9), Some(0.01), None),
            ElementAxialEffectProperties::new(1, Some(200.0e9), Some(0.0), Some(12.0e-6)),
        ];
        let loads = vec![
            PrimitiveLoad::nodal_force(
                "pressure-node",
                PrimitiveLoadCategory::Pressure,
                0,
                LoadDirection::GlobalX,
                q(1.0, LoadDimension::Force),
            ),
            PrimitiveLoad::uniform_element_load(
                "thermal-wrong-dimension",
                PrimitiveLoadCategory::Thermal,
                0,
                LoadDirection::GlobalX,
                q(1.0, LoadDimension::Pressure),
            ),
            PrimitiveLoad::uniform_element_load(
                "pressure-out-of-range",
                PrimitiveLoadCategory::Pressure,
                3,
                LoadDirection::GlobalX,
                q(1.0, LoadDimension::Pressure),
            ),
            PrimitiveLoad::uniform_element_load(
                "thermal-missing-properties",
                PrimitiveLoadCategory::Thermal,
                2,
                LoadDirection::GlobalX,
                q(1.0, LoadDimension::TemperatureChange),
            ),
            PrimitiveLoad::uniform_element_load(
                "thermal-missing-alpha",
                PrimitiveLoadCategory::Thermal,
                0,
                LoadDirection::GlobalX,
                q(20.0, LoadDimension::TemperatureChange),
            ),
            PrimitiveLoad::uniform_element_load(
                "thermal-nonpositive-area",
                PrimitiveLoadCategory::Thermal,
                1,
                LoadDirection::GlobalX,
                q(20.0, LoadDimension::TemperatureChange),
            ),
            PrimitiveLoad {
                load_id: "pressure-nonfinite".to_string(),
                category: PrimitiveLoadCategory::Pressure,
                target: Some(LoadTarget::Element(0)),
                direction: LoadDirection::GlobalX,
                magnitude: Some(LoadQuantity {
                    value: f64::NAN,
                    dimension: LoadDimension::Pressure,
                }),
                extent: None,
            },
        ];

        let prepared = prepare_straight_pipe_axial_effects(3, &loads, &properties);

        assert!(prepared.is_blocked());
        assert!(prepared.axial_effects.is_empty());
        assert_eq!(
            prepared
                .findings
                .iter()
                .map(|finding| finding.code)
                .collect::<Vec<_>>(),
            vec![
                FindingCode::UnsupportedTargetForCategory,
                FindingCode::InvalidLoadDimension,
                FindingCode::ElementOutOfRange,
                FindingCode::MissingElementProperties,
                FindingCode::MissingPhysicalProperty,
                FindingCode::InvalidPhysicalProperty,
                FindingCode::NonFiniteLoadMagnitude,
            ]
        );
    }

    #[test]
    fn straight_pipe_axial_effects_reject_overflowing_computed_force() {
        let properties = [ElementAxialEffectProperties::new(
            0,
            Some(1.0e308),
            Some(10.0),
            Some(10.0),
        )];
        let load = PrimitiveLoad::uniform_element_load(
            "thermal-overflow",
            PrimitiveLoadCategory::Thermal,
            0,
            LoadDirection::GlobalX,
            q(10.0, LoadDimension::TemperatureChange),
        );

        let prepared = prepare_straight_pipe_axial_effects(1, &[load], &properties);

        assert!(prepared.is_blocked());
        assert!(prepared.axial_effects.is_empty());
        assert_eq!(prepared.findings[0].code, FindingCode::NonFiniteAxialEffect);
    }

    #[test]
    fn thermal_load_rejects_force_per_length_fallthrough() {
        let load = PrimitiveLoad::uniform_element_load(
            "thermal-line-load",
            PrimitiveLoadCategory::Thermal,
            0,
            LoadDirection::GlobalX,
            q(12.0, LoadDimension::ForcePerLength),
        );

        let prepared = prepare_loads(2, 1, &[load]);

        assert!(prepared.is_blocked());
        assert_eq!(prepared.findings[0].code, FindingCode::InvalidLoadDimension);
    }

    #[test]
    fn wind_seismic_and_occasional_can_prepare_nodal_loads() {
        let loads = vec![
            PrimitiveLoad::nodal_force(
                "wind-1",
                PrimitiveLoadCategory::Wind,
                0,
                LoadDirection::GlobalY,
                q(12.0, LoadDimension::Force),
            ),
            PrimitiveLoad::nodal_force(
                "seismic-1",
                PrimitiveLoadCategory::Seismic,
                0,
                LoadDirection::GlobalX,
                q(4.0, LoadDimension::Force),
            ),
            PrimitiveLoad::nodal_force(
                "occasional-1",
                PrimitiveLoadCategory::Occasional,
                1,
                LoadDirection::Dof(FrameDof::Rz),
                q(2.5, LoadDimension::Moment),
            ),
        ];

        let prepared = prepare_loads(2, 1, &loads);
        let vector = prepared.global_load_vector(2);

        assert!(!prepared.is_blocked());
        assert_eq!(vector[UX], 4.0);
        assert_eq!(vector[UY], 12.0);
        assert_eq!(vector[DOF_PER_NODE + RZ], 2.5);
    }

    #[test]
    fn wind_and_seismic_prepare_only_explicit_equivalent_mechanics_loads() {
        let loads = vec![
            PrimitiveLoad::uniform_element_load(
                "wind-equivalent-line-load",
                PrimitiveLoadCategory::Wind,
                1,
                LoadDirection::GlobalY,
                q(7.5, LoadDimension::ForcePerLength),
            ),
            PrimitiveLoad::uniform_element_load(
                "seismic-equivalent-line-load",
                PrimitiveLoadCategory::Seismic,
                0,
                LoadDirection::GlobalX,
                q(3.25, LoadDimension::ForcePerLength),
            ),
        ];

        let prepared = prepare_loads(2, 2, &loads);

        assert!(!prepared.is_blocked());
        assert_eq!(prepared.element_uniform_loads.len(), 2);
        assert_eq!(
            prepared.element_uniform_loads[0].load_id,
            "seismic-equivalent-line-load"
        );
        assert_eq!(
            prepared.element_uniform_loads[1].load_id,
            "wind-equivalent-line-load"
        );
        assert!(prepared.nodal_loads.is_empty());
        assert!(prepared.imposed_displacements.is_empty());
    }

    #[test]
    fn wind_and_seismic_reject_dynamic_placeholder_dimensions() {
        let loads = vec![
            PrimitiveLoad::uniform_element_load(
                "wind-acceleration",
                PrimitiveLoadCategory::Wind,
                0,
                LoadDirection::GlobalY,
                q(1.2, LoadDimension::Acceleration),
            ),
            PrimitiveLoad::uniform_element_load(
                "seismic-acceleration",
                PrimitiveLoadCategory::Seismic,
                0,
                LoadDirection::GlobalX,
                q(0.4, LoadDimension::Acceleration),
            ),
        ];

        let prepared = prepare_loads(2, 1, &loads);

        assert!(prepared.is_blocked());
        assert_eq!(prepared.findings.len(), 2);
        assert_eq!(prepared.findings[0].code, FindingCode::InvalidLoadDimension);
        assert_eq!(prepared.findings[1].code, FindingCode::InvalidLoadDimension);
        assert!(prepared.element_uniform_loads.is_empty());
    }

    #[test]
    fn seismic_generation_synthesizes_distributed_loads_from_mass_and_user_factors() {
        let basis = SeismicEquivalentStaticBasis {
            load_case_ref: "load_case:LC-SEISMIC".to_string(),
            gravity_acceleration: 9.80665,
            axis_factors: vec![
                EquivalentStaticAxisFactor {
                    direction: LoadDirection::GlobalX,
                    g_factor: 0.3,
                },
                EquivalentStaticAxisFactor {
                    direction: LoadDirection::GlobalZ,
                    g_factor: -0.2,
                },
            ],
        };
        let masses = [
            ElementMassPerLength {
                element_index: 0,
                mass_per_length: 120.0,
            },
            ElementMassPerLength {
                element_index: 1,
                mass_per_length: 80.0,
            },
        ];

        let (loads, findings) = generate_seismic_equivalent_static_loads(&basis, &masses);

        assert!(findings.is_empty());
        assert_eq!(loads.len(), 4);
        let first = &loads[0];
        assert_eq!(first.category, PrimitiveLoadCategory::Seismic);
        assert_eq!(first.direction, LoadDirection::GlobalX);
        assert_eq!(first.target, Some(LoadTarget::Element(0)));
        let magnitude = first.magnitude.unwrap();
        assert_eq!(magnitude.dimension, LoadDimension::ForcePerLength);
        assert!((magnitude.value - 120.0 * 0.3 * 9.80665).abs() < 1.0e-12);
        assert_eq!(
            first.load_id,
            "load_case:LC-SEISMIC:generated:seismic:global-x:element-0"
        );
        let reversed = loads
            .iter()
            .find(|load| {
                load.direction == LoadDirection::GlobalZ
                    && load.target == Some(LoadTarget::Element(1))
            })
            .unwrap();
        assert!((reversed.magnitude.unwrap().value - 80.0 * -0.2 * 9.80665).abs() < 1.0e-12);
        assert!(loads
            .iter()
            .all(|load| load.category.is_equivalent_static()));
    }

    #[test]
    fn seismic_generation_blocks_on_missing_or_invalid_inputs_without_defaults() {
        let empty_axes = SeismicEquivalentStaticBasis {
            load_case_ref: "load_case:LC-S".to_string(),
            gravity_acceleration: 9.80665,
            axis_factors: Vec::new(),
        };
        let masses = [ElementMassPerLength {
            element_index: 0,
            mass_per_length: 120.0,
        }];
        let (loads, findings) = generate_seismic_equivalent_static_loads(&empty_axes, &masses);
        assert!(loads.is_empty());
        assert!(findings
            .iter()
            .any(|finding| finding.code == FindingCode::MissingGenerationInput));

        let bad_gravity = SeismicEquivalentStaticBasis {
            load_case_ref: "load_case:LC-S".to_string(),
            gravity_acceleration: 0.0,
            axis_factors: vec![EquivalentStaticAxisFactor {
                direction: LoadDirection::GlobalY,
                g_factor: 0.3,
            }],
        };
        let (loads, findings) = generate_seismic_equivalent_static_loads(&bad_gravity, &masses);
        assert!(loads.is_empty());
        assert!(findings
            .iter()
            .any(|finding| finding.code == FindingCode::InvalidGenerationInput));

        let good = SeismicEquivalentStaticBasis {
            load_case_ref: "load_case:LC-S".to_string(),
            gravity_acceleration: 9.80665,
            axis_factors: vec![EquivalentStaticAxisFactor {
                direction: LoadDirection::GlobalY,
                g_factor: 0.3,
            }],
        };
        let (loads, findings) = generate_seismic_equivalent_static_loads(&good, &[]);
        assert!(loads.is_empty());
        assert!(findings
            .iter()
            .any(|finding| finding.code == FindingCode::MissingGenerationInput));

        let zero_mass = [ElementMassPerLength {
            element_index: 0,
            mass_per_length: 0.0,
        }];
        let (loads, findings) = generate_seismic_equivalent_static_loads(&good, &zero_mass);
        assert!(loads.is_empty());
        assert!(findings
            .iter()
            .any(|finding| finding.code == FindingCode::InvalidGenerationInput));

        let local_axis = SeismicEquivalentStaticBasis {
            load_case_ref: "load_case:LC-S".to_string(),
            gravity_acceleration: 9.80665,
            axis_factors: vec![EquivalentStaticAxisFactor {
                direction: LoadDirection::Dof(FrameDof::Ux),
                g_factor: 0.3,
            }],
        };
        let (loads, findings) = generate_seismic_equivalent_static_loads(&local_axis, &masses);
        assert!(loads.is_empty());
        assert!(findings
            .iter()
            .any(|finding| finding.code == FindingCode::InvalidGenerationInput));
    }

    #[test]
    fn wind_generation_projects_pressure_onto_exposed_diameter_of_marked_spans() {
        let basis = WindEquivalentStaticBasis {
            load_case_ref: "load_case:LC-WIND".to_string(),
            pressure: 480.0,
            shape_factor: 0.7,
            direction: LoadDirection::GlobalX,
        };
        let exposed = [
            ElementExposedDiameter {
                element_index: 2,
                exposed_diameter: 0.25,
                exposed_extent: None,
            },
            ElementExposedDiameter {
                element_index: 5,
                exposed_diameter: 0.35,
                exposed_extent: None,
            },
        ];

        let (loads, findings) = generate_wind_equivalent_static_loads(&basis, &exposed);

        assert!(findings.is_empty());
        assert_eq!(loads.len(), 2);
        assert_eq!(loads[0].category, PrimitiveLoadCategory::Wind);
        assert_eq!(loads[0].target, Some(LoadTarget::Element(2)));
        assert!((loads[0].magnitude.unwrap().value - 480.0 * 0.7 * 0.25).abs() < 1.0e-12);
        assert_eq!(
            loads[0].load_id,
            "load_case:LC-WIND:generated:wind:global-x:element-2"
        );
        assert!((loads[1].magnitude.unwrap().value - 480.0 * 0.7 * 0.35).abs() < 1.0e-12);
    }

    #[test]
    fn wind_generation_blocks_on_missing_marked_spans_or_invalid_inputs() {
        let basis = WindEquivalentStaticBasis {
            load_case_ref: "load_case:LC-WIND".to_string(),
            pressure: 480.0,
            shape_factor: 0.7,
            direction: LoadDirection::GlobalX,
        };
        let (loads, findings) = generate_wind_equivalent_static_loads(&basis, &[]);
        assert!(loads.is_empty());
        assert!(findings
            .iter()
            .any(|finding| finding.code == FindingCode::MissingGenerationInput));

        let bad_span = [ElementExposedDiameter {
            element_index: 0,
            exposed_diameter: 0.0,
            exposed_extent: None,
        }];
        let (loads, findings) = generate_wind_equivalent_static_loads(&basis, &bad_span);
        assert!(loads.is_empty());
        assert!(findings
            .iter()
            .any(|finding| finding.code == FindingCode::InvalidGenerationInput));

        let local_direction = WindEquivalentStaticBasis {
            direction: LoadDirection::Dof(FrameDof::Uy),
            ..basis.clone()
        };
        let good_span = [ElementExposedDiameter {
            element_index: 0,
            exposed_diameter: 0.25,
            exposed_extent: None,
        }];
        let (loads, findings) = generate_wind_equivalent_static_loads(&local_direction, &good_span);
        assert!(loads.is_empty());
        assert!(findings
            .iter()
            .any(|finding| finding.code == FindingCode::InvalidGenerationInput));
    }

    #[test]
    fn load_extent_constructor_validates_fractions() {
        let extent = LoadExtent::new(0.2, 0.7).unwrap();
        assert_eq!(extent.start_fraction, 0.2);
        assert_eq!(extent.end_fraction, 0.7);
        assert!((extent.covered_fraction() - 0.5).abs() < 1.0e-15);
        assert!((extent.centroid_fraction() - 0.45).abs() < 1.0e-15);

        let whole = LoadExtent::new(0.0, 1.0).unwrap();
        assert_eq!(whole.covered_fraction(), 1.0);
        assert_eq!(whole.centroid_fraction(), 0.5);

        assert!(matches!(
            LoadExtent::new(f64::NAN, 0.5),
            Err(PrimitiveLoadError::NonFiniteInput { .. })
        ));
        assert!(matches!(
            LoadExtent::new(0.0, f64::INFINITY),
            Err(PrimitiveLoadError::NonFiniteInput { .. })
        ));
        assert!(matches!(
            LoadExtent::new(-0.1, 0.5),
            Err(PrimitiveLoadError::InvalidExtentBounds { .. })
        ));
        assert!(matches!(
            LoadExtent::new(0.2, 1.1),
            Err(PrimitiveLoadError::InvalidExtentBounds { .. })
        ));
        assert!(matches!(
            LoadExtent::new(0.7, 0.7),
            Err(PrimitiveLoadError::InvalidExtentBounds { .. })
        ));
        assert!(matches!(
            LoadExtent::new(0.8, 0.2),
            Err(PrimitiveLoadError::InvalidExtentBounds { .. })
        ));
    }

    #[test]
    fn wind_generation_emits_deterministic_partial_extent_loads() {
        let basis = WindEquivalentStaticBasis {
            load_case_ref: "load_case:LC-WIND".to_string(),
            pressure: 480.0,
            shape_factor: 0.7,
            direction: LoadDirection::GlobalX,
        };
        let exposed = [
            ElementExposedDiameter {
                element_index: 2,
                exposed_diameter: 0.25,
                exposed_extent: Some(LoadExtent::new(0.2, 0.7).unwrap()),
            },
            ElementExposedDiameter {
                element_index: 2,
                exposed_diameter: 0.25,
                exposed_extent: Some(LoadExtent::new(0.8, 1.0).unwrap()),
            },
            ElementExposedDiameter {
                element_index: 5,
                exposed_diameter: 0.35,
                exposed_extent: None,
            },
        ];

        let (loads, findings) = generate_wind_equivalent_static_loads(&basis, &exposed);
        assert!(findings.is_empty());
        assert_eq!(loads.len(), 3);

        // Partial loads carry a deterministic, extent-distinct id suffix and
        // the same uniform intensity as whole-span marking.
        assert_eq!(
            loads[0].load_id,
            "load_case:LC-WIND:generated:wind:global-x:element-2:extent-0.2-0.7"
        );
        assert_eq!(loads[0].extent, Some(LoadExtent::new(0.2, 0.7).unwrap()));
        assert!((loads[0].magnitude.unwrap().value - 480.0 * 0.7 * 0.25).abs() < 1.0e-12);
        assert_eq!(
            loads[1].load_id,
            "load_case:LC-WIND:generated:wind:global-x:element-2:extent-0.8-1"
        );
        assert_eq!(loads[1].extent, Some(LoadExtent::new(0.8, 1.0).unwrap()));
        assert_ne!(loads[0].load_id, loads[1].load_id);

        // Whole-span entries stay byte-identical to the existing behavior.
        assert_eq!(
            loads[2].load_id,
            "load_case:LC-WIND:generated:wind:global-x:element-5"
        );
        assert_eq!(loads[2].extent, None);

        // Deterministic across reruns for identical inputs.
        let (rerun, rerun_findings) = generate_wind_equivalent_static_loads(&basis, &exposed);
        assert!(rerun_findings.is_empty());
        assert_eq!(loads, rerun);
    }

    #[test]
    fn wind_generation_blocks_on_invalid_partial_extents() {
        let basis = WindEquivalentStaticBasis {
            load_case_ref: "load_case:LC-WIND".to_string(),
            pressure: 480.0,
            shape_factor: 0.7,
            direction: LoadDirection::GlobalX,
        };
        for invalid in [
            LoadExtent {
                start_fraction: 0.7,
                end_fraction: 0.2,
            },
            LoadExtent {
                start_fraction: -0.1,
                end_fraction: 0.5,
            },
            LoadExtent {
                start_fraction: 0.2,
                end_fraction: 1.5,
            },
            LoadExtent {
                start_fraction: f64::NAN,
                end_fraction: 0.5,
            },
            LoadExtent {
                start_fraction: 0.5,
                end_fraction: 0.5,
            },
        ] {
            let exposed = [ElementExposedDiameter {
                element_index: 0,
                exposed_diameter: 0.25,
                exposed_extent: Some(invalid),
            }];
            let (loads, findings) = generate_wind_equivalent_static_loads(&basis, &exposed);
            assert!(loads.is_empty());
            assert!(findings
                .iter()
                .any(|finding| finding.code == FindingCode::InvalidGenerationInput));
        }
    }

    #[test]
    fn lumped_conversion_applies_lever_rule_shares_for_partial_extents() {
        let span = ElementLoadSpan::new(0, 0, 1, 3.0).unwrap();
        let partial = PrimitiveLoad::partial_uniform_element_load(
            "wind-partial",
            PrimitiveLoadCategory::Wind,
            0,
            LoadDirection::GlobalY,
            q(84.0, LoadDimension::ForcePerLength),
            LoadExtent::new(0.2, 0.7).unwrap(),
        );

        let prepared = prepare_lumped_nodal_loads(2, 1, &[span], &[partial]);
        assert!(!prepared.is_blocked());
        assert_eq!(prepared.nodal_loads.len(), 2);
        // Hand-calc closed forms (tp_pmm_p3_subspan_wind_exposure.md):
        // W = 84 * 0.5 * 3 = 126 N at centroid fraction 0.45.
        assert_eq!(prepared.nodal_loads[0].node_index, 0);
        assert!((prepared.nodal_loads[0].value - 69.3).abs() < 1.0e-12);
        assert_eq!(prepared.nodal_loads[1].node_index, 1);
        assert!((prepared.nodal_loads[1].value - 56.7).abs() < 1.0e-12);

        // The (0, 1) extent reduces exactly to the whole-span 50/50 shares.
        let full_extent = PrimitiveLoad::partial_uniform_element_load(
            "wind-full-extent",
            PrimitiveLoadCategory::Wind,
            0,
            LoadDirection::GlobalY,
            q(84.0, LoadDimension::ForcePerLength),
            LoadExtent::new(0.0, 1.0).unwrap(),
        );
        let whole_span = PrimitiveLoad::uniform_element_load(
            "wind-whole-span",
            PrimitiveLoadCategory::Wind,
            0,
            LoadDirection::GlobalY,
            q(84.0, LoadDimension::ForcePerLength),
        );
        let prepared_full = prepare_lumped_nodal_loads(2, 1, &[span], &[full_extent]);
        let prepared_whole = prepare_lumped_nodal_loads(2, 1, &[span], &[whole_span]);
        assert!(!prepared_full.is_blocked());
        assert!(!prepared_whole.is_blocked());
        assert_eq!(prepared_full.nodal_loads[0].value, 126.0);
        assert_eq!(prepared_full.nodal_loads[1].value, 126.0);
        assert_eq!(
            prepared_full.nodal_loads[0].value,
            prepared_whole.nodal_loads[0].value
        );
        assert_eq!(
            prepared_full.nodal_loads[1].value,
            prepared_whole.nodal_loads[1].value
        );
    }

    #[test]
    fn generated_equivalent_static_loads_pass_the_boundary_helper() {
        let basis = SeismicEquivalentStaticBasis {
            load_case_ref: "load_case:LC-S".to_string(),
            gravity_acceleration: 9.80665,
            axis_factors: vec![EquivalentStaticAxisFactor {
                direction: LoadDirection::GlobalY,
                g_factor: 0.3,
            }],
        };
        let masses = [ElementMassPerLength {
            element_index: 0,
            mass_per_length: 50.0,
        }];
        let (loads, findings) = generate_seismic_equivalent_static_loads(&basis, &masses);
        assert!(findings.is_empty());
        let boundary_basis = EquivalentStaticMechanicsBasis::new(
            "basis:seismic-equivalent-static",
            "provenance:user-input",
        )
        .unwrap();
        let prepared = prepare_equivalent_static_loads(2, 1, &boundary_basis, &loads).unwrap();
        assert!(prepared.findings.is_empty());
        assert_eq!(prepared.element_uniform_loads.len(), 1);
    }

    #[test]
    fn equivalent_static_helper_requires_basis_and_allowed_categories() {
        let missing_basis =
            EquivalentStaticMechanicsBasis::new("TBD", "provenance:manual").unwrap_err();
        assert_eq!(
            missing_basis,
            BoundaryMetadataError::MissingField { field: "basis_ref" }
        );

        let basis = EquivalentStaticMechanicsBasis::new(
            "equivalent-static-basis:user-input",
            "provenance:manual",
        )
        .unwrap();
        assert!(basis
            .round_trip_key()
            .contains("basis_ref=equivalent-static-basis:user-input"));

        let loads = vec![
            PrimitiveLoad::nodal_force(
                "wind-node",
                PrimitiveLoadCategory::Wind,
                0,
                LoadDirection::GlobalY,
                q(12.0, LoadDimension::Force),
            ),
            PrimitiveLoad::uniform_element_load(
                "seismic-line",
                PrimitiveLoadCategory::Seismic,
                0,
                LoadDirection::GlobalX,
                q(3.0, LoadDimension::ForcePerLength),
            ),
            PrimitiveLoad::uniform_element_load(
                "pressure-not-static",
                PrimitiveLoadCategory::Pressure,
                0,
                LoadDirection::GlobalX,
                q(1000.0, LoadDimension::Pressure),
            ),
            PrimitiveLoad::uniform_element_load(
                "wind-acceleration",
                PrimitiveLoadCategory::Wind,
                0,
                LoadDirection::GlobalY,
                q(0.4, LoadDimension::Acceleration),
            ),
        ];

        let prepared = prepare_equivalent_static_loads(2, 1, &basis, &loads).unwrap();

        assert!(prepared.is_blocked());
        assert_eq!(prepared.nodal_loads.len(), 1);
        assert_eq!(prepared.element_uniform_loads.len(), 1);
        assert_eq!(
            prepared
                .findings
                .iter()
                .map(|finding| finding.code)
                .collect::<Vec<_>>(),
            vec![
                FindingCode::UnsupportedTargetForCategory,
                FindingCode::InvalidLoadDimension,
            ]
        );
    }

    #[test]
    fn weight_prepares_nodal_force_and_moment_contributions() {
        // DEL-03-05 W-15 slice b: a component weight is a nodal force with the
        // moments of its centre-of-gravity offset; the dimension still matches
        // the direction.
        let loads = vec![
            PrimitiveLoad::nodal_force("weight-force", PrimitiveLoadCategory::Weight, 1, LoadDirection::GlobalY, q(-420.0, LoadDimension::Force)),
            PrimitiveLoad::nodal_force("weight-moment", PrimitiveLoadCategory::Weight, 1, LoadDirection::Dof(FrameDof::Rz), q(-50.4, LoadDimension::Moment)),
        ];
        let prepared = prepare_loads(2, 1, &loads);
        assert!(!prepared.is_blocked(), "{:?}", prepared.findings);
        assert_eq!(prepared.nodal_loads.len(), 2);
        assert_eq!(prepared.nodal_loads[0].global_dof, DOF_PER_NODE + UY);
        assert_eq!(prepared.nodal_loads[0].value, -420.0);
        assert_eq!(prepared.nodal_loads[1].global_dof, DOF_PER_NODE + FrameDof::Rz.local_index());
        assert_eq!(prepared.nodal_loads[1].value, -50.4);
        let mismatched = vec![
            PrimitiveLoad::nodal_force("weight-moment-as-force", PrimitiveLoadCategory::Weight, 0, LoadDirection::Dof(FrameDof::Rx), q(1.0, LoadDimension::Force)),
            PrimitiveLoad::nodal_force("weight-per-length", PrimitiveLoadCategory::Weight, 0, LoadDirection::GlobalY, q(1.0, LoadDimension::ForcePerLength)),
        ];
        let refused = prepare_loads(1, 1, &mismatched);
        assert!(refused.is_blocked());
        assert!(refused.findings.iter().all(|f| f.code == FindingCode::InvalidLoadDimension), "{:?}", refused.findings);
        assert!(refused.nodal_loads.is_empty());
    }

    #[test]
    fn pressure_and_thermal_do_not_prepare_nodal_user_loads() {
        let loads = vec![
            PrimitiveLoad::nodal_force(
                "pressure-node",
                PrimitiveLoadCategory::Pressure,
                0,
                LoadDirection::GlobalX,
                q(10.0, LoadDimension::Force),
            ),
            PrimitiveLoad::nodal_force(
                "thermal-node",
                PrimitiveLoadCategory::Thermal,
                0,
                LoadDirection::GlobalY,
                q(20.0, LoadDimension::Force),
            ),
        ];

        let prepared = prepare_loads(1, 1, &loads);

        assert!(prepared.is_blocked());
        assert_eq!(prepared.findings.len(), 2);
        assert_eq!(
            prepared.findings[0].code,
            FindingCode::UnsupportedTargetForCategory
        );
        assert_eq!(
            prepared.findings[1].code,
            FindingCode::UnsupportedTargetForCategory
        );
        assert!(prepared.nodal_loads.is_empty());
    }

    #[test]
    fn imposed_displacement_preserves_support_dof_boundary() {
        let load = PrimitiveLoad::imposed_displacement(
            "settlement-1",
            1,
            FrameDof::Uz,
            q(-0.006, LoadDimension::Displacement),
        );

        let prepared = prepare_loads(2, 1, &[load]);

        assert!(!prepared.is_blocked());
        assert_eq!(prepared.imposed_displacements[0].node_dof.global_index(), 8);
        assert_eq!(prepared.imposed_displacements[0].value.value, -0.006);
    }

    #[test]
    fn missing_target_and_magnitude_are_findings() {
        let loads = vec![
            PrimitiveLoad::missing_target(
                "missing-target",
                PrimitiveLoadCategory::Weight,
                LoadDirection::GlobalZ,
                Some(q(-1.0, LoadDimension::ForcePerLength)),
            ),
            PrimitiveLoad {
                load_id: "missing-magnitude".to_string(),
                category: PrimitiveLoadCategory::Wind,
                target: Some(LoadTarget::Node(0)),
                direction: LoadDirection::GlobalY,
                magnitude: None,
                extent: None,
            },
        ];

        let prepared = prepare_loads(1, 1, &loads);

        assert!(prepared.is_blocked());
        assert_eq!(prepared.findings[0].code, FindingCode::MissingLoadTarget);
        assert_eq!(prepared.findings[1].code, FindingCode::MissingLoadMagnitude);
    }

    #[test]
    fn missing_load_ids_and_nonfinite_public_quantities_are_findings() {
        let loads = vec![
            PrimitiveLoad::nodal_force(
                "TBD",
                PrimitiveLoadCategory::Wind,
                0,
                LoadDirection::GlobalY,
                q(1.0, LoadDimension::Force),
            ),
            PrimitiveLoad {
                load_id: "nonfinite-public-quantity".to_string(),
                category: PrimitiveLoadCategory::Wind,
                target: Some(LoadTarget::Node(0)),
                direction: LoadDirection::GlobalX,
                magnitude: Some(LoadQuantity {
                    value: f64::NAN,
                    dimension: LoadDimension::Force,
                }),
                extent: None,
            },
        ];

        let prepared = prepare_loads(1, 1, &loads);
        let records =
            diagnostic_records_from_load_findings(&prepared.findings, "provenance:load-input")
                .unwrap();

        assert!(prepared.nodal_loads.is_empty());
        assert_eq!(
            prepared
                .findings
                .iter()
                .map(|finding| finding.code)
                .collect::<Vec<_>>(),
            vec![
                FindingCode::MissingLoadId,
                FindingCode::NonFiniteLoadMagnitude
            ]
        );
        assert_eq!(
            records[0].affected_object,
            "primitive-load:<missing-load-id>"
        );
    }

    #[test]
    fn primitive_load_findings_convert_to_boundary_diagnostic_records() {
        let loads = vec![PrimitiveLoad::missing_target(
            "missing-target",
            PrimitiveLoadCategory::Weight,
            LoadDirection::GlobalZ,
            Some(q(-1.0, LoadDimension::ForcePerLength)),
        )];

        let prepared = prepare_loads(1, 1, &loads);
        let records =
            diagnostic_records_from_load_findings(&prepared.findings, "provenance:load-input")
                .unwrap();

        assert_eq!(records.len(), 1);
        assert_eq!(records[0].code, "MissingLoadTarget");
        assert_eq!(records[0].class, LoadDiagnosticClass::LoadInputBlocking);
        assert_eq!(records[0].severity.as_str(), "blocking");
        assert_eq!(
            records[0].source,
            LoadDiagnosticSource::PrimitiveLoadValidation
        );
        assert_eq!(records[0].affected_object, "primitive-load:missing-target");
        assert_eq!(records[0].provenance_ref, "provenance:load-input");
        assert!(records[0].message.contains("explicit target"));
        assert!(records[0].remediation.contains("explicit node"));
        assert!(records[0]
            .round_trip_key()
            .contains("source=primitive_load_validation"));
    }

    #[test]
    fn load_diagnostic_records_reject_missing_provenance() {
        let finding = LoadFinding {
            code: FindingCode::InvalidLoadDimension,
            load_id: "load-1".to_string(),
            message: "wrong dimension".to_string(),
        };

        let err = diagnostic_records_from_load_findings(&[finding], "TBD").unwrap_err();
        assert_eq!(
            err,
            BoundaryMetadataError::MissingField {
                field: "provenance_ref"
            }
        );
    }

    #[test]
    fn load_case_assembly_findings_convert_to_boundary_diagnostic_records() {
        let contributions = vec![
            SolverNodalLoadContribution::new("bad-node", 2, 0, 1.0),
            SolverNodalLoadContribution::new("bad-value", 0, 0, f64::NAN),
        ];

        let assembled = assemble_solver_load_vector(1, &contributions);
        let records = diagnostic_records_from_load_case_assembly_findings(
            &assembled.findings,
            "provenance:assembly",
        )
        .unwrap();

        assert!(assembled.is_blocked());
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].code, "NonFiniteContribution");
        assert_eq!(records[0].class, LoadDiagnosticClass::LoadNumericBlocking);
        assert_eq!(records[0].source, LoadDiagnosticSource::LoadCaseAssembly);
        assert_eq!(
            records[0].affected_object,
            "solver-load-contribution:bad-value"
        );
        assert_eq!(records[1].code, "NodeOutOfRange");
        assert_eq!(records[1].class, LoadDiagnosticClass::LoadAssemblyBlocking);
        assert_eq!(records[1].provenance_ref, "provenance:assembly");
        assert!(records[1]
            .round_trip_key()
            .contains("source=load_case_assembly"));
    }

    #[test]
    fn invalid_targets_and_dimensions_are_findings() {
        let loads = vec![
            // Hydrotest stays element-only (weight is nodal since W-15 slice b).
            PrimitiveLoad::nodal_force(
                "hydrotest-node",
                PrimitiveLoadCategory::Hydrotest,
                0,
                LoadDirection::GlobalZ,
                q(-1.0, LoadDimension::Force),
            ),
            PrimitiveLoad::uniform_element_load(
                "bad-element",
                PrimitiveLoadCategory::Wind,
                2,
                LoadDirection::GlobalY,
                q(1.0, LoadDimension::ForcePerLength),
            ),
            PrimitiveLoad::imposed_displacement(
                "bad-imposed",
                0,
                FrameDof::Rx,
                q(0.1, LoadDimension::Displacement),
            ),
        ];

        let prepared = prepare_loads(1, 1, &loads);

        assert!(prepared.is_blocked());
        assert_eq!(
            prepared.findings[0].code,
            FindingCode::UnsupportedTargetForCategory
        );
        assert_eq!(prepared.findings[1].code, FindingCode::ElementOutOfRange);
        assert_eq!(prepared.findings[2].code, FindingCode::InvalidLoadDimension);
    }

    #[test]
    fn nonfinite_and_nonpositive_quantities_are_rejected_at_construction() {
        match LoadQuantity::new(f64::NAN, LoadDimension::Force).unwrap_err() {
            PrimitiveLoadError::NonFiniteInput { name, value } => {
                assert_eq!(name, "load quantity");
                assert!(value.is_nan());
            }
            other => panic!("expected non-finite input error, got {other:?}"),
        }
        assert_eq!(
            LoadQuantity::positive(0.0, LoadDimension::Force).unwrap_err(),
            PrimitiveLoadError::NonPositiveInput {
                name: "load quantity",
                value: 0.0
            }
        );
    }

    #[test]
    fn deterministic_sorting_stabilizes_application_outputs() {
        let loads = vec![
            PrimitiveLoad::nodal_force(
                "node-2",
                PrimitiveLoadCategory::Wind,
                1,
                LoadDirection::GlobalY,
                q(2.0, LoadDimension::Force),
            ),
            PrimitiveLoad::nodal_force(
                "node-1",
                PrimitiveLoadCategory::Wind,
                0,
                LoadDirection::GlobalX,
                q(1.0, LoadDimension::Force),
            ),
        ];

        let prepared = prepare_loads(2, 1, &loads);

        assert_eq!(prepared.nodal_loads[0].load_id, "node-1");
        assert_eq!(prepared.nodal_loads[1].load_id, "node-2");
    }
}

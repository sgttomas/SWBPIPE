//! Structured editor-operation validation, diff preview, and apply seam.
//!
//! This crate is the DEL-16-02 / DEL-16-03 runtime seam for the desktop app:
//! it consumes the UI's structured `EditorOperationIntent` records, validates
//! them against a model document without mutating it, produces deterministic
//! diff-preview rows, and — only for `apply` — returns a *new* model document
//! with the single validated change applied plus an honest acceptance receipt.
//!
//! Boundary rules carried from the PKG-16 contracts:
//! - the input model document is never mutated in place;
//! - blocked operations are findings, not silent fallbacks (no invented
//!   values, no ungoverned unit conversion, no geometry defaults);
//! - receipts record a user-initiated local-session acceptance basis only and
//!   never a professional, certification, sealing, approval, authentication,
//!   or code-compliance claim.

use open_pipe_stress_units::{convert_for_dimension, unit_by_symbol, Dimension};
use serde::Serialize;
use serde_json::{Number, Value};
use sha2::{Digest, Sha256};

mod atomic_batch;
mod bend_authoring;
mod boundary_association;
mod condition_set_authoring;
mod display_units;
pub mod document_validator;
mod geometry_operations;
mod library_apply;
mod model_data_authoring;
mod model_settings_authoring;
mod project_units_authoring;
mod pipe_reconnect;
mod rich_authoring;
mod retained_semantics_binding;
pub use retained_semantics_binding::retained_precision_semantics_json;
mod load_state_authoring;
mod model_checks;
pub use model_checks::{
    model_checks, model_checks_owned, model_checks_text, MODEL_CHECKS_DOCUMENT_KIND, MODEL_CHECKS_INPUT_TOO_LARGE,
    MODEL_CHECKS_MAX_BROWSER_INPUT_BYTES, MODEL_CHECKS_MAX_RESPONSE_BYTES, MODEL_CHECKS_MAX_TEXT_BYTES,
};
mod pressure_authoring;
mod joint_pressure_authoring;
mod section_bindings;
#[cfg(test)]
mod b7b_transport_tests;
pub use atomic_batch::{apply_operation_batch, validate_operation_batch};
pub use display_units::convert_display_quantities;
pub use library_apply::derived_shear_modulus_pa;
pub use document_validator::{validate_model_document, DocumentDiagnostic};
pub mod model_document_version;
pub use model_document_version::{evaluate_model_document_version, ModelDocumentVersion};

pub const OPERATION_APPLIER_VERSION: &str = "0.1.0";
pub const OUTCOME_DOCUMENT_KIND: &str = "openpipestress.desktop.operation_outcome";
/// Canonicalization label carried in hash evidence. True RFC 8785 (JCS)
/// since completion-plan H5: ECMAScript number rendering, UTF-16 key sort,
/// `JSON.stringify` string escaping — see `core/serialization/canonical_json`.
pub const BACKEND_CANONICALIZATION: &str = "rfc8785_jcs";
const ENGINE_SOURCE: &str = "core/model_operations/operation_applier";

/// Restraint direction vocabulary used by the preview model documents.
const RESTRAINT_TOKENS: [&str; 6] = ["UX", "UY", "UZ", "RX", "RY", "RZ"];

/// Canonical dimension vocabulary: the accepted PKG-02 set shared by
/// `docs/SPEC.md` §4, `schemas/units.schema.yaml` `DimensionId`, and the
/// DEL-16-02 validation-preview engine.
const CANONICAL_DIMENSIONS: [&str; 30] = [
    "dimensionless",
    "length",
    "mass",
    "time",
    "temperature",
    "temperature_interval",
    "angle",
    "rotation",
    "force",
    "moment",
    "pressure",
    "stress",
    "area",
    "volume",
    "density",
    "linear_stiffness",
    "rotational_stiffness",
    "displacement",
    "velocity",
    "acceleration",
    "thermal_conductivity",
    "specific_heat",
    "thermal_expansion_coefficient",
    "second_moment_area",
    "section_modulus",
    "mass_per_length",
    "volume_per_length",
    "slope",
    "force_per_length",
    "TBD",
];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OutcomeDiagnostic {
    pub id: String,
    pub code: String,
    pub severity: String,
    pub message: String,
    pub remediation: String,
    pub affected_refs: Vec<String>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DiffPreviewRow {
    pub entity_ref: String,
    pub object_type: String,
    pub field_path: String,
    pub before: String,
    pub after: String,
    pub unit: String,
    pub dimension: String,
    pub change_kind: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ModelBasisEvidence {
    pub claimed_model_hash: String,
    pub claimed_hash_canonicalization: String,
    pub backend_model_hash: String,
    pub backend_canonicalization: String,
    pub binding_status: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ValidationStates {
    pub schema_validation: String,
    pub reference_validation: String,
    pub unit_validation: String,
    pub before_state_validation: String,
    pub diff_preview_status: String,
    pub application_status: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AcceptanceRecord {
    pub acceptance_basis: String,
    pub acceptance_is_professional_approval: bool,
    pub persistence_status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OperationOutcome {
    pub schema_version: String,
    pub document_kind: String,
    pub deliverable_refs: Vec<String>,
    pub mode: String,
    pub application_route: String,
    pub operation_id: String,
    pub change_id: String,
    pub operation_kind: String,
    pub change_kind: String,
    pub target_object_type: String,
    pub target_ref: String,
    pub validation: ValidationStates,
    pub diff_preview: Vec<DiffPreviewRow>,
    pub diagnostics: Vec<OutcomeDiagnostic>,
    pub model_basis: ModelBasisEvidence,
    pub input_model_unchanged: bool,
    pub applied_model: Option<Value>,
    pub applied_model_backend_hash: Option<String>,
    pub acceptance: AcceptanceRecord,
    pub audit_boundary: Value,
    pub professional_boundary: Value,
}

#[derive(Debug, Clone, PartialEq)]
struct EnteredQuantity {
    value: f64,
    unit: String,
}

#[derive(Debug, Clone, PartialEq)]
struct EnteredVectorQuantity {
    x: f64,
    y: f64,
    z: f64,
    unit: String,
}

fn parse_positive_quantity(value: &Value) -> Option<EnteredQuantity> {
    let record = value.as_object()?;
    let magnitude = record.get("value")?.as_f64()?;
    let unit = record.get("unit")?.as_str()?.trim();
    if !magnitude.is_finite() || magnitude <= 0.0 || unit.is_empty() {
        return None;
    }
    Some(EnteredQuantity {
        value: magnitude,
        unit: unit.to_string(),
    })
}

fn parse_finite_vector_quantity(value: &Value) -> Option<EnteredVectorQuantity> {
    let record = value.as_object()?;
    let x = record.get("x")?.as_f64()?;
    let y = record.get("y")?.as_f64()?;
    let z = record.get("z")?.as_f64()?;
    let unit = record.get("unit")?.as_str()?.trim();
    if !x.is_finite() || !y.is_finite() || !z.is_finite() || unit.is_empty() {
        return None;
    }
    Some(EnteredVectorQuantity {
        x,
        y,
        z,
        unit: unit.to_string(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum UnitSource {
    /// Quantity stored as `{ value, unit }`; the unit lives next to the value.
    SiblingUnitField,
    /// Bare numeric field whose unit basis is the project unit system entry
    /// with this key (e.g. node positions use `project.units.length`).
    ProjectUnits(&'static str),
}

/// Value-range constraint for optional user-entered quantity slots. Each
/// token mirrors the constraint the downstream consumer
/// (`core/product_physics` / `core/loads/primitive_loads`) already enforces
/// at solve time for the same slot; the applier introduces no threshold of
/// its own.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ValueConstraint {
    /// Any finite value (finiteness is enforced for every numeric edit).
    AnyFinite,
    /// Strictly positive, mirroring the crate convention that rejects
    /// non-physical zero/negative geometry, modifier, and stiffness values.
    Positive,
    /// Non-negative, mirroring the effective-wall consumer that rejects a
    /// negative mill-tolerance reduction while accepting an explicit zero.
    NonNegative,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum FieldKind {
    Text,
    /// Bare numeric scalar with no unit metadata, such as a dimensionless
    /// combination factor.
    Number {
        require_positive: bool,
    },
    /// Numeric quantity; `require_positive` rejects non-physical zero/negative
    /// geometry and modulus values. `dimension` is the field's own dimension
    /// (for a primitive-load magnitude, the one its governed category gives):
    /// the intent's dimension is checked against it and never taken in its
    /// place (DEL-16-02 REQ-010).
    Quantity {
        require_positive: bool,
        unit_source: UnitSource,
        dimension: &'static str,
    },
    /// Reference to an entity id inside another model collection.
    EntityRef {
        collection: &'static str,
    },
    /// Comma-separated restraint direction tokens stored as a string array.
    RestraintSet,
    /// Optional user-entered free-text slot (schema `Option<String>`);
    /// authorable when absent. Absence is displayed and staleness-checked as
    /// the explicit `TBD` sentinel the inspector emits.
    OptionalText,
    /// Optional user-entered id slot validated against the schema `Id`
    /// pattern `^[A-Za-z][A-Za-z0-9_.:-]*$`; authorable when absent.
    OptionalId,
    /// Optional reference to an entity id inside another model collection;
    /// authorable when absent. Referenced entities are never created
    /// implicitly.
    OptionalEntityRef {
        collection: &'static str,
    },
    /// Optional closed-vocabulary token slot; authorable when absent.
    OptionalEnum {
        tokens: &'static [&'static str],
    },
    /// Optional comma-separated list of entity references stored as a string
    /// array (schema `minItems: 1`); authorable when absent.
    OptionalEntityRefList {
        collection: &'static str,
    },
    /// Optional dimensioned `{ value, unit }` quantity slot pinned to one
    /// schema dimension. Editable in place, and authorable when absent
    /// through explicit unit entry (the B2 `{value, unit}` payload or the
    /// intent's explicit unit field) — no default and no hidden fallback
    /// unit is ever supplied.
    OptionalQuantity {
        constraint: ValueConstraint,
        dimension: &'static str,
    },
    /// W-15 slice b: an optional `{x, y, z, unit}` vector slot pinned to one
    /// schema dimension (the component centre of gravity: global X/Y/Z from
    /// the component node, the owner's R10 convention of 2026-10-24). The
    /// replacement is always the explicit vector payload with its unit; the
    /// current value is displayed and staleness-checked as `x, y, z unit`
    /// (absence is `TBD`). Every component must be finite; no default and no
    /// conversion is applied.
    OptionalVectorQuantity {
        dimension: &'static str,
    },
}

struct FieldRule {
    field_path: &'static str,
    kind: FieldKind,
}

/// Closed combination-basis set (TP-APP-R2-COMBEXPR-001). The tokens mirror
/// `core/loads/load_case_algebra::AlgebraExpression` vocabulary:
/// `mechanics` = linear combination over explicit terms;
/// `result_state_subtraction` = `minuend_id` − `subtrahend_id`;
/// `range_envelope` = `mode`-selected value across `operand_ids`.
/// Code/rule and owner-basis combinations remain private/deferred.
const COMBINATION_BASIS_CLOSED_SET: [&str; 5] =
    ["mechanics", "result_state_subtraction", "range_envelope", "absolute_sum", "srss"];

/// Closed range-envelope mode tokens, mirroring
/// `core/loads/load_case_algebra::RangeMode`.
const COMBINATION_RANGE_MODE_TOKENS: [&str; 4] = ["min", "max", "min_abs", "max_abs"];

/// Closed global-axis vocabulary for the wind equivalent-static direction
/// slot, mirroring `core/loads/primitive_loads` global-axis handling and the
/// `core/product_physics` preview-model contract (DEC-068 item 2).
const WIND_DIRECTION_TOKENS: [&str; 3] = ["global_x", "global_y", "global_z"];

/// W-15 slice b: the solver-consumption modes a rigid-family component may be
/// given through a field edit or at creation: the DEC-045 mode and the
/// honoured annotation mode. Other modes have their own authoring routes.
const RIGID_CONSUMPTION_TOKENS: [&str; 2] = ["mechanics_geometry_only", "not_solver_consumed"];

/// The rigid family (valve, flange, reducer, rigid, specialty), as the product
/// physics eligibility predicate reads it.
fn is_rigid_family_kind(kind: &str) -> bool {
    matches!(kind, "valve" | "flange" | "reducer" | "rigid" | "specialty")
}

/// Inspector-offered fields whose application is deliberately deferred to a
/// later completion-plan item. Returned as explicit blocked findings so the
/// scope limit stays visible instead of silently half-working.
const DEFERRED_FIELDS: [(&str, &str, &str); 2] = [
    ("Component", "kind", "component-kind editing is deferred to the component editor scope (completion plan Phase C/D)"),
    ("Combination", "terms", "combination term editing is deferred to the load case manager (completion plan A4)"),
];

fn field_rules(object_type: &str) -> &'static [FieldRule] {
    match object_type {
        "Section" => &[
            FieldRule {
                field_path: "name",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "section_type",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "provenance",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "properties.outside_diameter.value",
                kind: FieldKind::Quantity {
                    require_positive: true,
                    unit_source: UnitSource::SiblingUnitField,
                    dimension: "length",
                },
            },
            FieldRule {
                field_path: "properties.wall_thickness.value",
                kind: FieldKind::Quantity {
                    require_positive: true,
                    unit_source: UnitSource::SiblingUnitField,
                    dimension: "length",
                },
            },
        ],
        "Material" => &[
            FieldRule {
                field_path: "label",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "provenance",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "elastic_modulus.value",
                kind: FieldKind::Quantity {
                    require_positive: true,
                    unit_source: UnitSource::SiblingUnitField,
                    dimension: "stress",
                },
            },
            // Issue 380 (DEL-07-02 REQ-002 to REQ-004): G alone is an optional
            // stress quantity, so an absent G can be entered by the person with
            // an explicit unit; nothing supplies it. An existing G is edited in
            // place under the same rule. E and alpha keep the existing-quantity
            // route, and a material on the E/nu basis keeps its derived G.
            FieldRule {
                field_path: "shear_modulus.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "stress",
                },
            },
            FieldRule {
                field_path: "thermal_expansion_coefficient.value",
                kind: FieldKind::Quantity {
                    require_positive: false,
                    unit_source: UnitSource::SiblingUnitField,
                    dimension: "thermal_expansion_coefficient",
                },
            },
        ],
        "Node" => &[
            FieldRule {
                field_path: "label",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "provenance",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "position.x",
                kind: FieldKind::Quantity {
                    require_positive: false,
                    unit_source: UnitSource::ProjectUnits("length"),
                    dimension: "length",
                },
            },
            FieldRule {
                field_path: "position.y",
                kind: FieldKind::Quantity {
                    require_positive: false,
                    unit_source: UnitSource::ProjectUnits("length"),
                    dimension: "length",
                },
            },
            FieldRule {
                field_path: "position.z",
                kind: FieldKind::Quantity {
                    require_positive: false,
                    unit_source: UnitSource::ProjectUnits("length"),
                    dimension: "length",
                },
            },
        ],
        "Element" => &[
            FieldRule {
                field_path: "label",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "provenance",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "material",
                kind: FieldKind::EntityRef {
                    collection: "materials",
                },
            },
            FieldRule {
                field_path: "section.outside_diameter.value",
                kind: FieldKind::Quantity {
                    require_positive: true,
                    unit_source: UnitSource::SiblingUnitField,
                    dimension: "length",
                },
            },
            FieldRule {
                field_path: "section.wall_thickness.value",
                kind: FieldKind::Quantity {
                    require_positive: true,
                    unit_source: UnitSource::SiblingUnitField,
                    dimension: "length",
                },
            },
            FieldRule {
                field_path: "section.material_density.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "density",
                },
            },
            FieldRule {
                field_path: "section.contents_density.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::NonNegative,
                    dimension: "density",
                },
            },
            FieldRule {
                field_path: "section.insulation_thickness.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::NonNegative,
                    dimension: "length",
                },
            },
            FieldRule {
                field_path: "section.insulation_density.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::NonNegative,
                    dimension: "density",
                },
            },
            // DEC-068 item 3: user-entered absolute mill-tolerance thickness
            // reduction consumed by the effective-wall calculation. Zero is a
            // meaningful explicit entry; a negative reduction is rejected the
            // same way the effective-wall consumer rejects it.
            FieldRule {
                field_path: "section.mill_tolerance.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::NonNegative,
                    dimension: "length",
                },
            },
            FieldRule {
                field_path: "section.corrosion_allowance.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::NonNegative,
                    dimension: "length",
                },
            },
        ],
        "Support" => &[
            FieldRule {
                field_path: "label",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "provenance",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "node",
                kind: FieldKind::EntityRef {
                    collection: "nodes",
                },
            },
            FieldRule {
                field_path: "restraints",
                kind: FieldKind::RestraintSet,
            },
        ],
        "Component" => &[
            FieldRule {
                field_path: "label",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "provenance",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "node",
                kind: FieldKind::EntityRef {
                    collection: "nodes",
                },
            },
            // Component-geometry field families (TP-APP-R5-FIELDRULES-001).
            // Every slot is user-entered `Option<...>` data in the preview
            // model contract (`core/product_physics` component inputs); the
            // value constraints mirror the solve-side validation for the same
            // slot. W-15 slice b: `geometry.center_of_gravity` is an explicit
            // vector edit under the owner's R10 convention (2026-10-24).
            //
            // Bend / elbow family.
            FieldRule {
                field_path: "geometry.bend_pipe_ref",
                kind: FieldKind::OptionalEntityRef {
                    collection: "pipe_segments",
                },
            },
            FieldRule {
                field_path: "geometry.bend_radius.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "length",
                },
            },
            FieldRule {
                field_path: "geometry.bend_angle.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "angle",
                },
            },
            // Branch family.
            FieldRule {
                field_path: "geometry.branch_header_pipe_ref",
                kind: FieldKind::OptionalEntityRef {
                    collection: "pipe_segments",
                },
            },
            FieldRule {
                field_path: "geometry.branch_branch_pipe_ref",
                kind: FieldKind::OptionalEntityRef {
                    collection: "pipe_segments",
                },
            },
            FieldRule {
                field_path: "geometry.branch_run_size.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "length",
                },
            },
            FieldRule {
                field_path: "geometry.branch_header_size.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "length",
                },
            },
            FieldRule {
                field_path: "geometry.branch_connection_angle.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "angle",
                },
            },
            FieldRule {
                field_path: "geometry.branch_connection_type",
                kind: FieldKind::OptionalText,
            },
            // Rigid / semi-rigid family.
            FieldRule {
                field_path: "geometry.rigid_pipe_ref",
                kind: FieldKind::OptionalEntityRef {
                    collection: "pipe_segments",
                },
            },
            FieldRule {
                field_path: "geometry.rigid_body_length.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "length",
                },
            },
            FieldRule {
                field_path: "geometry.end_a_size.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "length",
                },
            },
            FieldRule {
                field_path: "geometry.end_b_size.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "length",
                },
            },
            // W-15 slice b: a weight is a finite positive force, as at
            // creation and in the self-weight generator.
            FieldRule {
                field_path: "geometry.weight.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "force",
                },
            },
            FieldRule {
                field_path: "geometry.center_of_gravity",
                kind: FieldKind::OptionalVectorQuantity { dimension: "length" },
            },
            // W-15 slice c (DEL-03-05 Design `eccentric-reducer-offset.md` §4):
            // a reducer's eccentric offset, an explicit length vector like the
            // centre of gravity; refused on other kinds in `resolve_field`. The
            // solve checks it against the node geometry, which governs.
            FieldRule {
                field_path: "geometry.eccentric_offset",
                kind: FieldKind::OptionalVectorQuantity { dimension: "length" },
            },
            // W-15 slice b: the DEC-045 consumption mode of a rigid-family
            // component (other kinds are refused in `resolve_field`) and the
            // modifiers' source reference, which the stiffness scale needs.
            FieldRule {
                field_path: "mechanics_interface.solver_consumption",
                kind: FieldKind::OptionalEnum {
                    tokens: &RIGID_CONSUMPTION_TOKENS,
                },
            },
            FieldRule {
                field_path: "modifiers.source_reference",
                kind: FieldKind::OptionalText,
            },
            FieldRule {
                field_path: "geometry.stiffness_behavior_reference",
                kind: FieldKind::OptionalText,
            },
            // Expansion-joint family (DEC-045 / TP-R4-D4-EJSTIFF-001 entry
            // seam: explicit pipe mapping, user-entered effective pressure
            // area and movement limit, provenance references).
            FieldRule {
                field_path: "geometry.expansion_joint_pipe_ref",
                kind: FieldKind::OptionalEntityRef {
                    collection: "pipe_segments",
                },
            },
            FieldRule {
                field_path: "geometry.effective_area.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "area",
                },
            },
            FieldRule {
                field_path: "geometry.movement_limit.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "length",
                },
            },
            FieldRule {
                field_path: "geometry.hardware_reference",
                kind: FieldKind::OptionalText,
            },
            FieldRule {
                field_path: "geometry.manufacturer_reference",
                kind: FieldKind::OptionalText,
            },
            FieldRule {
                field_path: "geometry.pressure_thrust_reference",
                kind: FieldKind::OptionalText,
            },
            // User-entered modifier values (no code table, no catalog value,
            // no default; positivity mirrors the product-physics validation
            // for each slot).
            FieldRule {
                field_path: "modifiers.sif_user_value.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "dimensionless",
                },
            },
            FieldRule {
                field_path: "modifiers.branch_header_sif_user_value.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "dimensionless",
                },
            },
            FieldRule {
                field_path: "modifiers.branch_branch_sif_user_value.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "dimensionless",
                },
            },
            FieldRule {
                field_path: "modifiers.flexibility_factor_user_value.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "dimensionless",
                },
            },
            FieldRule {
                field_path: "modifiers.stiffness_scaling_user_value.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "dimensionless",
                },
            },
            FieldRule {
                field_path: "modifiers.linear_stiffness_user_value.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "linear_stiffness",
                },
            },
            FieldRule {
                field_path: "modifiers.rotational_stiffness_user_value.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "rotational_stiffness",
                },
            },
            FieldRule {
                field_path: "modifiers.axial_stiffness_user_value.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "linear_stiffness",
                },
            },
            FieldRule {
                field_path: "modifiers.lateral_stiffness_user_value.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "linear_stiffness",
                },
            },
            FieldRule {
                field_path: "modifiers.angular_stiffness_user_value.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "rotational_stiffness",
                },
            },
            FieldRule {
                field_path: "modifiers.torsional_stiffness_user_value.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "rotational_stiffness",
                },
            },
        ],
        "Load" => &[
            FieldRule {
                field_path: "label",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "status",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "kind",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "provenance",
                kind: FieldKind::Text,
            },
            // DEC-068 exact-id selection remains available under DEC-077.
            // The applier enforces the schema Id shape; solve-side matching
            // remains a blocking product-physics contract.
            FieldRule {
                field_path: "modulus_basis_ref",
                kind: FieldKind::OptionalId,
            },
            // DEC-077 explicit solve temperature for bounded linear E/alpha
            // interpolation. Units are validated here; bracketing,
            // provenance, and no-extrapolation are solve-side contracts.
            FieldRule {
                field_path: "modulus_basis_temperature.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::AnyFinite,
                    dimension: "temperature",
                },
            },
            // DEC-068 item 2: user-entered static-equivalent generation
            // inputs. Constraints mirror `core/loads/primitive_loads`
            // generation validation (gravity finite positive; g-factors,
            // pressure, and shape factor finite; direction a global axis;
            // exposed spans a non-empty pipe-reference list). No code
            // coefficient, catalog value, or default is supplied here.
            FieldRule {
                field_path: "equivalent_static.seismic.gravity_acceleration.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::Positive,
                    dimension: "acceleration",
                },
            },
            FieldRule {
                field_path: "equivalent_static.seismic.g_factor_x.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::AnyFinite,
                    dimension: "dimensionless",
                },
            },
            FieldRule {
                field_path: "equivalent_static.seismic.g_factor_y.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::AnyFinite,
                    dimension: "dimensionless",
                },
            },
            FieldRule {
                field_path: "equivalent_static.seismic.g_factor_z.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::AnyFinite,
                    dimension: "dimensionless",
                },
            },
            FieldRule {
                field_path: "equivalent_static.wind.pressure.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::AnyFinite,
                    dimension: "pressure",
                },
            },
            FieldRule {
                field_path: "equivalent_static.wind.shape_factor.value",
                kind: FieldKind::OptionalQuantity {
                    constraint: ValueConstraint::AnyFinite,
                    dimension: "dimensionless",
                },
            },
            FieldRule {
                field_path: "equivalent_static.wind.direction",
                kind: FieldKind::OptionalEnum {
                    tokens: &WIND_DIRECTION_TOKENS,
                },
            },
            FieldRule {
                field_path: "equivalent_static.wind.exposed_pipe_refs",
                kind: FieldKind::OptionalEntityRefList {
                    collection: "pipe_segments",
                },
            },
        ],
        "Combination" => &[
            FieldRule {
                field_path: "label",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "basis",
                kind: FieldKind::Text,
            },
            FieldRule {
                field_path: "provenance",
                kind: FieldKind::Text,
            },
        ],
        _ => &[],
    }
}

/// A current model document declaring the closed v3 pressure contract.
pub(crate) fn is_exact_pressure_document(model: &Value) -> bool {
    model.get("schema_version").and_then(Value::as_str)
        == Some(open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION)
        && is_pressure_v3_contract(model)
}
/// The current pressure contract, `3.0.0/exact_pressure_v3`.
pub(crate) fn is_pressure_v3_contract(model: &Value) -> bool {
    model.get("pressure_contract").and_then(Value::as_object).is_some_and(|contract|
        contract.len() == 3
            && contract.get("version").and_then(Value::as_str) == Some("3.0.0")
            && contract.get("mode").and_then(Value::as_str) == Some("exact_pressure_v3")
            && matches!(contract.get("shear_model").and_then(Value::as_str),
                Some("euler_bernoulli" | "timoshenko_annulus_energy_v1")))
}

fn collection_for(object_type: &str) -> Option<&'static str> {
    match object_type {
        "Section" => Some("sections"),
        "Material" => Some("materials"),
        "Node" => Some("nodes"),
        "Element" => Some("pipe_segments"),
        "Support" => Some("supports"),
        "Component" => Some("components"),
        "Load" => Some("load_cases"),
        "Combination" => Some("combinations"),
        // W-13 §6: the model-data record families (lines, assumptions,
        // constraints, equipment interfaces, rule-pack references). Their
        // records are found by each family's id key
        // (`model_data_authoring::target`); `Project` is a singleton target
        // for project tags and notes and has no collection.
        // Model document 0.9.0 S3a: the condition sets.
        condition_set_authoring::OBJECT_TYPE => Some(condition_set_authoring::COLLECTION),
        other => model_data_authoring::collection_for(other),
    }
}

/// Validate a structured editor-operation intent against a model document.
/// Never mutates or returns a model.
pub fn validate_operation(
    model: &Value,
    intent: &Value,
    claimed_model_hash: Option<&Value>,
) -> OperationOutcome {
    run(model, intent, claimed_model_hash, Mode::ValidateOnly)
}

/// Validate and, when no blocking finding exists, apply the single change to
/// a cloned model document. The input model is never mutated in place.
pub fn apply_operation(
    model: &Value,
    intent: &Value,
    claimed_model_hash: Option<&Value>,
) -> OperationOutcome {
    run(model, intent, claimed_model_hash, Mode::Apply)
}

/// The Rust retained-precision reader (`result_export::retained_precision`)
/// over JSON text: the desktop's only retained reader, through `wasm_api`
/// (b7-plan Unit R, R1). `invocation_json` `None`, or the text `null`, reads
/// the statement unbound, as `openpipestress-runner read` reads a null
/// invocation.
/// Returns the reader's outcome (`retained_precision::outcome_json`) as JSON
/// text, or the parse error of an input that is not JSON.
pub fn retained_precision_outcome_json(
    source_json: &str,
    invocation_json: Option<&str>,
) -> Result<String, String> {
    use open_pipe_stress_product_physics::result_export::retained_precision as rp;
    let source = parse_reader_input("source", source_json)?;
    let invocation = invocation_json
        .map(|text| parse_reader_input("invocation", text))
        .transpose()?
        .filter(|invocation| !invocation.is_null());
    Ok(rp::outcome_json(&rp::validate(&source, invocation.as_ref())).to_string())
}

/// The reader's metadata-only transport checks
/// (`retained_precision::validate_transport_metadata`) over JSON text, with
/// the outcome as [`retained_precision_outcome_json`] returns it.
pub fn retained_precision_transport_outcome_json(source_json: &str) -> Result<String, String> {
    use open_pipe_stress_product_physics::result_export::retained_precision as rp;
    let source = parse_reader_input("source", source_json)?;
    Ok(rp::outcome_json(&rp::validate_transport_metadata(&source)).to_string())
}

/// DEL-07-05's numerical health indicator over JSON text: the reader's
/// historical health projection (`report_standing::historical_health`).
/// `reader_findings_json` is the Rust reader's findings for the same result, as
/// that function describes; an absent or `null` value reads as absent. Errors
/// only on input that is not JSON.
pub fn numerical_health_json(source_json: &str, reader_findings_json: Option<&str>) -> Result<String, String> {
    let source = parse_reader_input("source", source_json)?;
    let findings = optional_reader_input("reader_findings", reader_findings_json)?;
    open_pipe_stress_report_standing::historical_health::numerical_health_json(&source, findings.as_ref())
}

/// b7-plan R2: the base-route readers' verdicts (`result_export::reader_verdict`)
/// over JSON text, through `wasm_api` for the desktop. An absent or `null`
/// model or invocation reads as absent.
fn optional_reader_input(label: &str, text: Option<&str>) -> Result<Option<Value>, String> {
    Ok(text
        .map(|text| parse_reader_input(label, text))
        .transpose()?
        .filter(|value| !value.is_null()))
}
/// The dispatch entry: route, table binding, header refusal and standing.
pub fn reader_dispatch_json(
    source_json: &str,
    model_json: Option<&str>,
    invocation_json: Option<&str>,
) -> Result<String, String> {
    use open_pipe_stress_product_physics::result_export::reader_verdict as rv;
    let source = parse_reader_input("source", source_json)?;
    let model = optional_reader_input("model", model_json)?;
    let invocation = optional_reader_input("invocation", invocation_json)?;
    Ok(rv::dispatch(&source, model.as_ref(), invocation.as_ref()).to_string())
}
/// DEL-08-01 REQ-024 and DEL-05-02 Standing, for the report builder: the
/// reader's standing, its readability verdict beside it, and, for a readable
/// solved result, the standing record a report states
/// (`open_pipe_stress_report_standing::report_standing`), as
/// `{standing, readability, numerical_standing, standing_refusal}`.
/// `numerical_standing` is null for a result the reader cannot read or whose
/// mechanics are not solved, and where a tag lies outside the historical
/// vocabularies, whose refusal `standing_refusal` then names. The native host re-derives the record and requires it equal.
pub fn reader_report_standing_json(
    source_json: &str,
    model_json: &str,
    invocation_json: Option<&str>,
) -> Result<String, String> {
    reader_report_standing(source_json, model_json, invocation_json).map(|reading| reading.to_string())
}
/// [`reader_report_standing_json`]'s reading before it is serialised, for a
/// caller that composes from the standing record while its inputs' leases are
/// held (the native host's frame statements, DEL-08-01 REQ-024).
pub fn reader_report_standing(
    source_json: &str,
    model_json: &str,
    invocation_json: Option<&str>,
) -> Result<Value, String> {
    use open_pipe_stress_product_physics::result_export::reader_verdict as rv;
    use open_pipe_stress_report_standing::{reader_readability, report_standing};
    let source = parse_reader_input("source", source_json)?;
    let model = parse_reader_input("model", model_json)?;
    let invocation = optional_reader_input("invocation", invocation_json)?;
    let standing = rv::standing(&source, Some(&model), invocation.as_ref());
    let readability = reader_readability::readability(&source, &standing);
    let (record, refusal) = if readability["readable"] == true && readability["solved"] == true {
        match report_standing::historical_standing_record(&source, &model, &standing) {
            Ok(record) => (record, Value::Null),
            Err(refusal) => (Value::Null, Value::String(refusal)),
        }
    } else {
        (Value::Null, Value::Null)
    };
    Ok(serde_json::json!({"standing": standing, "readability": readability, "numerical_standing": record, "standing_refusal": refusal}))
}
/// One named reader's raw validation (`reader_verdict::READERS`).
pub fn reader_validate_json(
    reader: &str,
    source_json: &str,
    model_json: Option<&str>,
    invocation_json: Option<&str>,
) -> Result<String, String> {
    use open_pipe_stress_product_physics::result_export::reader_verdict as rv;
    let source = parse_reader_input("source", source_json)?;
    let model = optional_reader_input("model", model_json)?;
    let invocation = optional_reader_input("invocation", invocation_json)?;
    Ok(rv::validate(reader, &source, model.as_ref(), invocation.as_ref()).to_string())
}
/// One named reader's transport checks.
pub fn reader_transport_json(reader: &str, source_json: &str) -> Result<String, String> {
    use open_pipe_stress_product_physics::result_export::reader_verdict as rv;
    let source = parse_reader_input("source", source_json)?;
    Ok(rv::transport(reader, &source).to_string())
}
/// One row's semantics under its source's table (the legacy table without one).
pub fn reader_row_semantics_json(row_json: &str, source_json: Option<&str>) -> Result<String, String> {
    use open_pipe_stress_product_physics::result_export::reader_verdict as rv;
    let row = parse_reader_input("row", row_json)?;
    let source = optional_reader_input("source", source_json)?;
    Ok(rv::row_semantics(&row, source.as_ref()).to_string())
}
/// [`reader_row_semantics_json`] of each row of a JSON array, in order, with the
/// source parsed and read once: the array of the outcomes a call per row returns.
pub fn reader_row_semantics_each_json(rows_json: &str, source_json: Option<&str>) -> Result<String, String> {
    use open_pipe_stress_product_physics::result_export::reader_verdict as rv;
    let Value::Array(rows) = parse_reader_input("rows", rows_json)? else {
        return Err("WASM-ENGINE-INPUT-JSON-INVALID: rows is not a JSON array".into());
    };
    let source = optional_reader_input("source", source_json)?;
    Ok(rv::row_semantics_each(&rows, source.as_ref()).to_string())
}

/// RT-A4 §10.4: [`reader_row_semantics_each_json`] of a recorded statement under its record's
/// binding (`reader_verdict::row_semantics_each_recorded`): a registry variant's rows read
/// under that variant's table, for the recorded-run display and compare paths only.
pub fn reader_recorded_row_semantics_each_json(binding_json: &str, rows_json: &str, source_json: &str) -> Result<String, String> {
    use open_pipe_stress_product_physics::result_export::reader_verdict as rv;
    let binding = parse_reader_input("binding", binding_json)?;
    let Value::Array(rows) = parse_reader_input("rows", rows_json)? else {
        return Err("WASM-ENGINE-INPUT-JSON-INVALID: rows is not a JSON array".into());
    };
    let source = parse_reader_input("source", source_json)?;
    Ok(rv::row_semantics_each_recorded(&rows, &source, &binding).to_string())
}

/// RT-A4 §10.4 (DEL-05-02 `absolute-sum-srss-combinations.md`, "Recorded results from
/// before RT-A4"): the recorded-run read entries (`reader_verdict::*_recorded`) over JSON
/// text, under the record's binding `{id, sha256}`: `dispatch`, `preview-physics`,
/// `preview-physics-transport`, `retained-precision` and `retained-precision-transport`.
/// Each returns its current entry's outcome shape. The desktop calls this only from its
/// recorded-run read and compare paths (`resultReader.ts` `recordedRead`).
pub fn reader_recorded_json(
    entry: &str,
    binding_json: &str,
    source_json: &str,
    model_json: Option<&str>,
    invocation_json: Option<&str>,
) -> Result<String, String> {
    use open_pipe_stress_product_physics::result_export::reader_verdict as rv;
    let binding = parse_reader_input("binding", binding_json)?;
    let source = parse_reader_input("source", source_json)?;
    let model = optional_reader_input("model", model_json)?;
    let invocation = optional_reader_input("invocation", invocation_json)?;
    let outcome = match entry {
        "dispatch" => rv::dispatch_recorded(&source, &binding, model.as_ref(), invocation.as_ref()),
        "preview-physics" => rv::validate_recorded(entry, &source, &binding, model.as_ref(), None),
        "preview-physics-transport" => rv::transport_recorded("preview-physics", &source, &binding),
        "retained-precision" => rv::retained_recorded(&source, &binding, invocation.as_ref()),
        "retained-precision-transport" => rv::retained_transport_recorded(&source, &binding),
        other => return Err(format!("WASM-ENGINE-INPUT-JSON-INVALID: no recorded reader {other}")),
    };
    Ok(outcome.to_string())
}

fn parse_reader_input(label: &str, text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|error| {
        format!("WASM-ENGINE-INPUT-JSON-INVALID: {label} is not valid JSON: {error}")
    })
}

/// JSON-string boundary for the wasm32 browser-engine build (`--features
/// wasm`; DEC-020 / ADR-0001). The exports accept and return JSON strings so
/// the JavaScript shim stays a thin transport. Malformed input JSON returns a
/// structured error envelope (`document_kind`
/// `openpipestress.desktop.wasm_engine_input_error`) instead of trapping —
/// the shim surfaces it as an explicit diagnostic, never a silent fallback.
/// Native builds and tests do not compile this module.
///
/// RT-A4 §10.4: every export runs inside `recorded_tables::entry_scope`. The wasm32 target
/// aborts on panic, so a recorded read that traps skips its guard and leaves its table
/// selection set in this instance; each export clears it before it reads anything.
/// (`wasm_exports_run_as_outermost_entries` checks that none is missed.)
#[cfg(feature = "wasm")]
mod wasm_api {
    use super::{apply_operation, validate_operation};
    use open_pipe_stress_product_physics::result_export::recorded_tables::entry_scope;
    use serde_json::{json, Value};
    use wasm_bindgen::prelude::wasm_bindgen;
    use wasm_bindgen::JsError;

    const INPUT_ERROR_DOCUMENT_KIND: &str = "openpipestress.desktop.wasm_engine_input_error";

    fn batch_json(model_json: &str, batch_json: &str, claimed_json: &str, apply: bool) -> String {
        let model = match parse_input("model", model_json) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let batch = match parse_input("batch", batch_json) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let claimed = match parse_input("claimed_model_hash", claimed_json) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let mut outcome = if apply {
            super::apply_operation_batch(&model, &batch, Some(&claimed))
        } else {
            super::validate_operation_batch(&model, &batch, Some(&claimed))
        };
        outcome["application_route"] = json!("local_wasm_engine");
        outcome.to_string()
    }
    #[wasm_bindgen]
    pub fn validate_operation_batch_json(
        model_json: &str,
        batch_json_input: &str,
        claimed_model_hash_json: &str,
    ) -> String {
        entry_scope(|| {
            batch_json(model_json, batch_json_input, claimed_model_hash_json, false)
        })
    }
    #[wasm_bindgen]
    pub fn apply_operation_batch_json(
        model_json: &str,
        batch_json_input: &str,
        claimed_model_hash_json: &str,
    ) -> String {
        entry_scope(|| {
            batch_json(model_json, batch_json_input, claimed_model_hash_json, true)
        })
    }

    /// W-13 §5.3: the one model-document validator, for the webview open
    /// path. Returns the validation report (`document_validator::validation_report`)
    /// as JSON text, or the input-error envelope when the text is not JSON.
    #[wasm_bindgen]
    pub fn validate_model_document_json(model_json: &str) -> String {
        entry_scope(|| {
            match parse_input("model", model_json) {
                Ok(model) => super::document_validator::validation_report(&model).to_string(),
                Err(error) => error,
            }
        })
    }

    /// B11 on-demand model checks (DEL-04-06 Design `on-demand-model-checks.md`):
    /// the solve's own checks before stiffness formation, without solving.
    /// Returns `model_checks_text`'s bounded report as JSON text: a model text
    /// above the browser bound is refused unparsed, and a text that is not JSON
    /// returns the input-error envelope.
    #[wasm_bindgen]
    pub fn model_checks_json(model_json: &str) -> String {
        entry_scope(|| {
            match super::model_checks_text(model_json) {
                Ok(report) => report.to_string(),
                Err(error) => input_error("model", error.to_string()),
            }
        })
    }

    /// Model document 0.9.0, S2 (DEL-02-01 Design `model-document-0.9.0.md` §4.2,
    /// §10): the read-only preview of a document's operating-condition
    /// resolution, `operating_conditions::preview_operating_conditions` (the
    /// solve's own parse, document checks, refusals and resolution plan), as
    /// JSON text; the input-error envelope when the text is not JSON. Nothing is
    /// written to the model.
    #[wasm_bindgen]
    pub fn preview_operating_conditions_json(model_json: &str) -> String {
        entry_scope(|| {
            match parse_input("model", model_json) {
                Ok(model) => open_pipe_stress_product_physics::operating_conditions::preview_operating_conditions(&model).to_string(),
                Err(error) => error,
            }
        })
    }

    /// Display-only numeric conversion through the one accepted unit catalog.
    #[wasm_bindgen]
    pub fn convert_display_quantities_json(input_json: &str) -> String {
        entry_scope(|| {
            match parse_input("display_quantities", input_json) {
                Ok(input) => super::convert_display_quantities(&input).to_string(),
                Err(error) => error,
            }
        })
    }

    fn input_error(input_label: &str, detail: String) -> String {
        json!({
            "document_kind": INPUT_ERROR_DOCUMENT_KIND,
            "error": {
                "code": "WASM-ENGINE-INPUT-JSON-INVALID",
                "severity": "blocking",
                "input": input_label,
                "message": format!("{input_label} is not valid JSON: {detail}"),
            }
        })
        .to_string()
    }

    fn parse_input(input_label: &str, payload: &str) -> Result<Value, String> {
        serde_json::from_str(payload).map_err(|error| input_error(input_label, error.to_string()))
    }

    fn run_json(
        model_json: &str,
        intent_json: &str,
        claimed_model_hash_json: &str,
        apply: bool,
    ) -> String {
        let model = match parse_input("model", model_json) {
            Ok(value) => value,
            Err(envelope) => return envelope,
        };
        let intent = match parse_input("intent", intent_json) {
            Ok(value) => value,
            Err(envelope) => return envelope,
        };
        let claimed = match parse_input("claimed_model_hash", claimed_model_hash_json) {
            Ok(value) => value,
            Err(envelope) => return envelope,
        };
        let claimed_ref = if claimed.is_null() {
            None
        } else {
            Some(&claimed)
        };
        let mut outcome = if apply {
            apply_operation(&model, &intent, claimed_ref)
        } else {
            validate_operation(&model, &intent, claimed_ref)
        };
        // Honest receipt: this outcome was produced through the in-process
        // wasm engine, not the Tauri backend command route.
        outcome.application_route = "local_wasm_engine".to_string();
        serde_json::to_string(&outcome)
            .unwrap_or_else(|error| input_error("outcome_serialization", error.to_string()))
    }

    /// Validate a structured editor-operation intent. Returns the
    /// `OperationOutcome` document as a JSON string.
    #[wasm_bindgen]
    pub fn validate_operation_json(
        model_json: &str,
        intent_json: &str,
        claimed_model_hash_json: &str,
    ) -> String {
        entry_scope(|| {
            run_json(model_json, intent_json, claimed_model_hash_json, false)
        })
    }

    /// Validate and, when no blocking finding exists, apply the single change
    /// to a cloned model document. Returns the `OperationOutcome` document as
    /// a JSON string.
    #[wasm_bindgen]
    pub fn apply_operation_json(
        model_json: &str,
        intent_json: &str,
        claimed_model_hash_json: &str,
    ) -> String {
        entry_scope(|| {
            run_json(model_json, intent_json, claimed_model_hash_json, true)
        })
    }

    fn parse_value(value_json: &str) -> Result<Value, JsError> {
        serde_json::from_str(value_json).map_err(|error| {
            JsError::new(&format!(
                "WASM-ENGINE-INPUT-JSON-INVALID: value is not valid JSON: {error}"
            ))
        })
    }

    /// W-17 §2.3a: the shear modulus a library insert derives from E and ν,
    /// as `{"value": <G in Pa>, "unit": "Pa"}`, or `{"error": …}`.
    #[wasm_bindgen]
    pub fn derived_shear_modulus_json(elastic_modulus: f64, unit: &str, poisson_ratio: f64) -> String {
        entry_scope(|| {
            match super::derived_shear_modulus_pa(elastic_modulus, unit, poisson_ratio) {
                Ok(value) => json!({"value": value, "unit": "Pa"}).to_string(),
                Err(error) => json!({"error": error}).to_string(),
            }
        })
    }

    /// Canonicalize a JSON document with the engine's canonical form —
    /// RFC 8785 (JCS) since completion-plan H5 — the same function the
    /// engine uses for model hashes. H1 / F-5a hash seam: the desktop
    /// frontend has no canonicalization of its own.
    #[wasm_bindgen]
    pub fn canonical_json_string(value_json: &str) -> Result<String, JsError> {
        entry_scope(|| {
            Ok(super::canonical_json(&parse_value(value_json)?))
        })
    }

    /// The engine's own number display (`display_number`), the text every delete
    /// before value and diff row uses. The desktop calls it instead of mirroring it:
    /// JavaScript and Rust break ties between equally short digit strings differently.
    #[wasm_bindgen]
    pub fn display_number_text(value: f64) -> String {
        entry_scope(|| {
            super::display_number_text(value)
        })
    }

    /// Lowercase-hex SHA-256 of the canonical form of a JSON document.
    /// H1 / F-5a hash seam companion to [`canonical_json_string`].
    #[wasm_bindgen]
    pub fn canonical_sha256_hex(value_json: &str) -> Result<String, JsError> {
        entry_scope(|| {
            Ok(super::sha256_hex(&super::canonical_json(&parse_value(
                value_json,
            )?)))
        })
    }

    /// Checked I-JSON/JCS profile used only by versioned 0.2 result records.
    #[wasm_bindgen]
    pub fn canonical_json_checked_v1(value_json: &str) -> Result<String, JsError> {
        entry_scope(|| {
            open_pipe_stress_canonical_json::canonical_json_checked_v1_text(value_json)
                .map_err(|error| JsError::new(&error))
        })
    }

    /// SHA-256 companion for the checked 0.2 result-record profile.
    #[wasm_bindgen]
    pub fn canonical_sha256_hex_checked_v1(value_json: &str) -> Result<String, JsError> {
        entry_scope(|| {
            let canonical = open_pipe_stress_canonical_json::canonical_json_checked_v1_text(value_json)
                .map_err(|error| JsError::new(&error))?;
            Ok(super::sha256_hex(&canonical))
        })
    }

    /// The retained-precision reader on these source bytes, bound to the
    /// invocation's bytes when one is given (R1: the desktop's only retained
    /// reader). Returns the outcome JSON; throws only on input that is not JSON.
    #[wasm_bindgen]
    pub fn validate_retained_precision_json(
        source_json: &str,
        invocation_json: Option<String>,
    ) -> Result<String, JsError> {
        entry_scope(|| {
            super::retained_precision_outcome_json(source_json, invocation_json.as_deref())
                .map_err(|error| JsError::new(&error))
        })
    }

    /// The reader's metadata-only transport checks on these source bytes.
    #[wasm_bindgen]
    pub fn validate_retained_precision_transport_json(source_json: &str) -> Result<String, JsError> {
        entry_scope(|| {
            super::retained_precision_transport_outcome_json(source_json)
                .map_err(|error| JsError::new(&error))
        })
    }

    /// R2: standing and classification over the registration's accepted verdict.
    #[wasm_bindgen]
    pub fn retained_precision_semantics_json(
        source_json: &str, validation_json: &str, requested_json: &str,
    ) -> Result<String, JsError> {
        entry_scope(|| {
            super::retained_precision_semantics_json(source_json, validation_json, requested_json)
                .map_err(|error| JsError::new(&error))
        })
    }

    /// R2: the base readers' dispatch verdict (route, binding, refusal, standing).
    #[wasm_bindgen]
    pub fn reader_dispatch_json(
        source_json: &str,
        model_json: Option<String>,
        invocation_json: Option<String>,
    ) -> Result<String, JsError> {
        entry_scope(|| {
            super::reader_dispatch_json(source_json, model_json.as_deref(), invocation_json.as_deref())
                .map_err(|error| JsError::new(&error))
        })
    }

    /// R2: one named base reader's raw validation.
    #[wasm_bindgen]
    pub fn reader_validate_json(
        reader: &str,
        source_json: &str,
        model_json: Option<String>,
        invocation_json: Option<String>,
    ) -> Result<String, JsError> {
        entry_scope(|| {
            super::reader_validate_json(reader, source_json, model_json.as_deref(), invocation_json.as_deref())
                .map_err(|error| JsError::new(&error))
        })
    }

    /// R2: one named base reader's transport checks.
    #[wasm_bindgen]
    pub fn reader_transport_json(reader: &str, source_json: &str) -> Result<String, JsError> {
        entry_scope(|| {
            super::reader_transport_json(reader, source_json).map_err(|error| JsError::new(&error))
        })
    }

    /// RT-A4 §10.4: a recorded-run read entry under the record's binding.
    #[wasm_bindgen]
    pub fn reader_recorded_json(
        entry: &str,
        binding_json: &str,
        source_json: &str,
        model_json: Option<String>,
        invocation_json: Option<String>,
    ) -> Result<String, JsError> {
        entry_scope(|| {
            super::reader_recorded_json(entry, binding_json, source_json, model_json.as_deref(), invocation_json.as_deref())
                .map_err(|error| JsError::new(&error))
        })
    }

    /// RT-A4 §10.4: each row's semantics of a recorded statement under the record's binding.
    #[wasm_bindgen]
    pub fn reader_recorded_row_semantics_each_json(binding_json: &str, rows_json: &str, source_json: &str) -> Result<String, JsError> {
        entry_scope(|| {
            super::reader_recorded_row_semantics_each_json(binding_json, rows_json, source_json)
                .map_err(|error| JsError::new(&error))
        })
    }

    /// R2: one result row's semantics under its source's table.
    #[wasm_bindgen]
    pub fn reader_row_semantics_json(row_json: &str, source_json: Option<String>) -> Result<String, JsError> {
        entry_scope(|| {
            super::reader_row_semantics_json(row_json, source_json.as_deref())
                .map_err(|error| JsError::new(&error))
        })
    }

    /// The row semantics of each row of a JSON array, the source read once.
    #[wasm_bindgen]
    pub fn reader_row_semantics_each_json(rows_json: &str, source_json: Option<String>) -> Result<String, JsError> {
        entry_scope(|| {
            super::reader_row_semantics_each_json(rows_json, source_json.as_deref())
                .map_err(|error| JsError::new(&error))
        })
    }

    /// DEL-08-01 REQ-024: the reader's standing, readability and report
    /// standing record for the report builder.
    #[wasm_bindgen]
    pub fn reader_report_standing_json(source_json: &str, model_json: &str, invocation_json: Option<String>) -> Result<String, JsError> {
        entry_scope(|| {
            super::reader_report_standing_json(source_json, model_json, invocation_json.as_deref())
                .map_err(|error| JsError::new(&error))
        })
    }

    /// DEL-07-05 numerical health: the per-case presentation projection of the
    /// ordinary solve's diagnostics, with `verdict_only` over the reader's
    /// findings when given. Presentation only; never admission or standing.
    #[wasm_bindgen]
    pub fn numerical_health_json(source_json: &str, reader_findings_json: Option<String>) -> Result<String, JsError> {
        entry_scope(|| {
            super::numerical_health_json(source_json, reader_findings_json.as_deref())
                .map_err(|error| JsError::new(&error))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    ValidateOnly,
    Apply,
}

struct Checker {
    diagnostics: Vec<OutcomeDiagnostic>,
    schema_blocked: bool,
    reference_state: &'static str,
    unit_state: &'static str,
    before_state: &'static str,
}

impl Checker {
    fn new() -> Self {
        Self {
            diagnostics: Vec::new(),
            schema_blocked: false,
            reference_state: "not_run",
            unit_state: "not_run",
            before_state: "not_run",
        }
    }

    fn blocking(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|item| item.severity == "blocking")
    }

    fn push(
        &mut self,
        code: &str,
        severity: &str,
        message: String,
        remediation: &str,
        affected: Vec<String>,
    ) {
        let id = format!(
            "diagnostic:operation-applier:{}:{:03}",
            code.to_ascii_lowercase(),
            self.diagnostics.len() + 1
        );
        self.diagnostics.push(OutcomeDiagnostic {
            id,
            code: code.to_string(),
            severity: severity.to_string(),
            message,
            remediation: remediation.to_string(),
            affected_refs: affected,
            source: ENGINE_SOURCE.to_string(),
        });
    }
}

fn run(
    model: &Value,
    intent: &Value,
    claimed_model_hash: Option<&Value>,
    mode: Mode,
) -> OperationOutcome {
    run_with_context(model, intent, claimed_model_hash, mode, None)
}

pub(crate) fn apply_operation_in_batch(
    model: &Value,
    intent: &Value,
    claimed_model_hash: Option<&Value>,
    context: &boundary_association::ValidatedBoundaryBatch,
) -> OperationOutcome {
    run_with_context(
        model,
        intent,
        claimed_model_hash,
        Mode::Apply,
        Some(context),
    )
}

fn run_with_context(
    model: &Value,
    intent: &Value,
    claimed_model_hash: Option<&Value>,
    mode: Mode,
    boundary_context: Option<&boundary_association::ValidatedBoundaryBatch>,
) -> OperationOutcome {
    let mut checker = Checker::new();

    let operation_id =
        string_at(intent, &["operation_id"]).unwrap_or_else(|| "operation:unknown".to_string());
    let change_id =
        string_at(intent, &["change", "change_id"]).unwrap_or_else(|| "change:unknown".to_string());
    let operation_kind = string_at(intent, &["operation_kind"]).unwrap_or_default();
    let change_kind = string_at(intent, &["change", "change_kind"]).unwrap_or_default();
    let object_type = string_at(intent, &["target", "object_type"]).unwrap_or_default();
    let target_ref = string_at(intent, &["target", "ref"]).unwrap_or_default();
    let field_path = string_at(intent, &["change", "field_path"]).unwrap_or_default();
    let before = string_at(intent, &["change", "before"]).unwrap_or_default();
    let after = string_at(intent, &["change", "after"]).unwrap_or_default();
    let unit = string_at(intent, &["change", "unit"]).unwrap_or_default();
    let dimension = string_at(intent, &["change", "dimension"]).unwrap_or_default();

    check_intent_structure(intent, &operation_id, &mut checker);
    check_audit_boundary(intent, &operation_id, &mut checker);
    check_kinds(&operation_kind, &change_kind, &operation_id, &mut checker);
    // Model document 0.8.0 (DEL-02-01 Design `model-document-0.8.0.md` §3.1): the applier
    // operates only on a current document. Any other version is refused by name with the
    // desktop's state and code (`model_document_version`): an older one as
    // MODEL_SCHEMA_VERSION_RETIRED with the re-author text, a newer one as
    // MODEL_SCHEMA_VERSION_NEWER_THAN_SUPPORTED, and a missing, non-string or non-semver
    // one as MODEL_SCHEMA_VERSION_UNSUPPORTED, before any change is checked or written;
    // nothing is migrated. Every operation, single or in a batch, passes here.
    let version = model_document_version::evaluate_model_document_version(model);
    if let Some(code) = version.refusal_code() {
        checker.schema_blocked = true;
        checker.push(
            code,
            "blocking",
            version.refusal_message().to_string(),
            "Re-author the model as the current model document version; nothing is migrated.",
            vec![target_ref.clone()],
        );
    }

    let mut model_basis = model_basis_evidence(model, claimed_model_hash);
    check_claimed_model_hash(
        claimed_model_hash,
        &mut model_basis,
        &operation_id,
        &mut checker,
    );

    if boundary_association::requires_model_hash(model, intent)
        && claimed_model_hash.is_none_or(Value::is_null)
    {
        checker.schema_blocked = true;
        checker.push(
            "OP-BOUNDARY-MODEL-HASH-REQUIRED",
            "blocking",
            "Associated support operations require current complete model-hash evidence.".into(),
            "Refresh the full model hash including boundary association before editing.",
            vec![target_ref.clone()],
        );
    }

    // O5 (T4-I11 D-G): the bend flexibility factor k is user data; an agent
    // never writes it, through any operation that can.
    let writes_flexibility = change_kind == "insert_bend_at_corner"
        || (object_type == "Component"
            && matches!(field_path.as_str(), "bend_realization" | "modifiers.flexibility_factor_user_value.value"))
        || (change_kind == library_apply::CHANGE_KIND && library_apply::writes_flexibility(intent));
    if writes_flexibility && string_at(intent, &["author_type"]).as_deref() != Some("user") {
        checker.schema_blocked = true;
        checker.push(
            "OP-BEND-FLEXIBILITY-USER-ENTRY-REQUIRED",
            "blocking",
            "The bend flexibility factor k is entered by the user; an agent-authored operation cannot write it.".into(),
            "Enter k yourself in the bend realization or Insert bend at corner form.",
            vec![target_ref.clone()],
        );
    }
    // RT-E1 M2-D1 (owner ruling: users enter their own k and SIF): every other
    // user-entered component modifier (SIFs, stiffness scaling and stiffness,
    // and the modifier source) is the user's too, on every route that can
    // write one: a component field edit, a component record created with
    // modifiers, or a library record copying modifier members.
    let writes_modifier = !writes_flexibility
        && ((object_type == "Component" && field_path.starts_with("modifiers."))
            || (change_kind == "insert_component_symbol"
                && serde_json::from_str::<Value>(&after).is_ok_and(|v| v.get("modifiers").is_some()))
            || (change_kind == library_apply::CHANGE_KIND && library_apply::writes_modifiers(intent)));
    if writes_modifier && string_at(intent, &["author_type"]).as_deref() != Some("user") {
        checker.schema_blocked = true;
        checker.push(
            "OP-COMPONENT-MODIFIER-USER-ENTRY-REQUIRED",
            "blocking",
            "Component modifiers (SIFs, stiffness scaling and stiffness, and their source) are entered by the user; an agent-authored operation cannot write them.".into(),
            "Enter the modifier yourself in the component inspector.",
            vec![target_ref.clone()],
        );
    }

    let mut geometry_edit = None;
    if matches!(
        change_kind.as_str(),
        "split_pipe_run" | "transform_pipe_run" | "insert_bend_at_corner"
    ) {
        if claimed_model_hash.is_none_or(Value::is_null) {
            checker.schema_blocked = true;
            checker.push(
                "OP-GEOMETRY-MODEL-HASH-REQUIRED",
                "blocking",
                "Compound geometry operations require complete current model-hash evidence.".into(),
                "Refresh the full model basis before proposing geometry changes.",
                vec![target_ref.clone()],
            );
        }
        if !checker.schema_blocked {
            let resolved = if change_kind == "insert_bend_at_corner" {
                bend_authoring::insert_at_corner(model, intent).map(Some)
            } else {
                geometry_operations::resolve_geometry(model, intent)
            };
            match resolved {
                Ok(Some(edit)) => { checker.reference_state="passed"; checker.unit_state="passed"; checker.before_state="passed"; geometry_edit=Some(edit); },
                Ok(None) => checker.push("OP-GEOMETRY-UNRESOLVED", "blocking", "Geometry operation was not resolved.".into(), "Use the declared bounded geometry payload.", vec![target_ref.clone()]),
                Err(error) => checker.push(error.code,"blocking",error.message,"Correct the explicit geometry payload and resolve affected attachments before retrying.",error.affected_refs),
            }
        }
    }
    // W-10 (DEL-16-06 Design `pipe-reconnect.md` §1): reconnect one pipe end.
    // Its typed warnings are pushed in validate and apply mode alike, so the
    // preview reports exactly what apply will; warnings never block.
    if change_kind == pipe_reconnect::CHANGE_KIND {
        if claimed_model_hash.is_none_or(Value::is_null) {
            checker.schema_blocked = true;
            checker.push(
                "OP-GEOMETRY-MODEL-HASH-REQUIRED",
                "blocking",
                "Compound geometry operations require complete current model-hash evidence.".into(),
                "Refresh the full model basis before proposing geometry changes.",
                vec![target_ref.clone()],
            );
        }
        if !checker.schema_blocked {
            match pipe_reconnect::resolve(model, intent) {
                Ok(edit) => {
                    checker.reference_state = "passed";
                    checker.unit_state = "passed";
                    checker.before_state = "passed";
                    for warning in edit.warnings {
                        checker.push(warning.code, "warning", warning.message, &warning.remediation, warning.affected_refs);
                    }
                    geometry_edit = Some(geometry_operations::GeometryEdit { model: edit.model, diff_preview: edit.diff_preview });
                }
                Err(blocks) => {
                    for block in blocks {
                        if block.code == "OP-STALE-BEFORE-VALUE" {
                            checker.before_state = "blocked_stale";
                        }
                        checker.push(block.code, "blocking", block.message, &block.remediation, block.affected_refs);
                    }
                }
            }
        }
    }

    // W-13 §6: model-data record operations (lines, assumptions,
    // constraints, equipment interfaces, rule-pack references). They resolve
    // to a candidate document and diff rows like the geometry operations.
    if model_data_authoring::is_record_change_kind(&change_kind) && !checker.schema_blocked {
        match model_data_authoring::resolve_record(model, intent) {
            Ok(edit) => {
                checker.reference_state = "passed";
                checker.unit_state = "passed";
                checker.before_state = "passed";
                geometry_edit = Some(edit);
            }
            Err(error) => {
                if error.code == "OP-STALE-BEFORE-VALUE" {
                    checker.before_state = "blocked_stale";
                }
                checker.push(
                    error.code,
                    "blocking",
                    error.message,
                    "Refresh the record from the current model and correct the explicit payload.",
                    error.affected_refs,
                );
            }
        }
    }

    // Model settings (DEL-02-01 Design §3.8): set or clear
    // `model_settings.node_proximity_tolerance` on the Project singleton.
    if model_settings_authoring::is_change_kind(&change_kind) && !checker.schema_blocked {
        match model_settings_authoring::resolve(model, intent) {
            Ok(edit) => {
                checker.reference_state = "passed";
                checker.unit_state = "passed";
                checker.before_state = "passed";
                geometry_edit = Some(edit);
            }
            Err(error) => {
                if error.code == "OP-STALE-BEFORE-VALUE" {
                    checker.before_state = "blocked_stale";
                }
                checker.push(
                    error.code,
                    "blocking",
                    error.message,
                    "Enter a finite length greater than zero in a length unit of the units catalog, or reset the setting to its default.",
                    error.affected_refs,
                );
            }
        }
    }

    // Model document 0.9.0 S3a (DEL-02-01 Work `model-document-0.9.0.md` §11):
    // condition sets, pipe assignment and case condition use. The solve's
    // judgement of the candidate is classified (staged findings warn, all else
    // blocks) in validate and apply mode alike.
    if condition_set_authoring::is_change_kind(&change_kind) && !checker.schema_blocked {
        match condition_set_authoring::resolve(model, intent) {
            Ok(edit) => {
                checker.reference_state = "passed";
                checker.unit_state = "passed";
                checker.before_state = "passed";
                condition_set_authoring::report_judgement(&mut checker, model, &change_kind, &target_ref, &edit.model);
                geometry_edit = Some(edit);
            }
            Err(errors) => {
                for error in errors {
                    if error.code == "OP-STALE-BEFORE-VALUE" {
                        checker.before_state = "blocked_stale";
                    }
                    checker.push(
                        error.code,
                        "blocking",
                        error.message,
                        "Refresh the record from the current model and correct the explicit payload; nothing is defaulted.",
                        error.affected_refs,
                    );
                }
            }
        }
    }

    // Project units (DEL-02-02 Design project-unit-selection.md §2.7): one
    // key of `project.units` on the Project singleton.
    if project_units_authoring::is_change_kind(&change_kind) && !checker.schema_blocked {
        match project_units_authoring::resolve(model, intent) {
            Ok(edit) => {
                checker.reference_state = "passed";
                checker.unit_state = "passed";
                checker.before_state = "passed";
                geometry_edit = Some(edit);
            }
            Err(error) => {
                if error.code == "OP-STALE-BEFORE-VALUE" {
                    checker.before_state = "blocked_stale";
                }
                checker.push(
                    error.code,
                    "blocking",
                    error.message,
                    "Choose an accepted catalog unit of the key's dimension from the current project units; the length unit is fixed once nodes exist.",
                    error.affected_refs,
                );
            }
        }
    }

    // W-17 (DEL-03-01 Design apply-library-records.md §2.2): a library
    // record applied to an existing material, section or component. The
    // change names every member it writes; a section carries its bound pipes.
    if change_kind == library_apply::CHANGE_KIND && !checker.schema_blocked {
        if claimed_model_hash.is_none_or(Value::is_null) {
            checker.schema_blocked = true;
            checker.push(
                "OP-LIBRARY-APPLY-MODEL-HASH-REQUIRED",
                "blocking",
                "Applying a library record requires the current complete model hash.".into(),
                "Refresh the model basis before review and application.",
                vec![target_ref.clone()],
            );
        } else {
            match library_apply::resolve(model, intent) {
                Ok(edit) => {
                    checker.reference_state = "passed";
                    checker.unit_state = "passed";
                    checker.before_state = "passed";
                    geometry_edit = Some(edit);
                }
                Err(error) => {
                    if error.code == "OP-STALE-BEFORE-VALUE" {
                        checker.before_state = "blocked_stale";
                    }
                    checker.push(
                        error.code,
                        "blocking",
                        error.message,
                        "Prepare the library apply again from the current model and the stored library record.",
                        error.affected_refs,
                    );
                }
            }
        }
    }

    // Field-level resolution proceeds only for supported structured payloads;
    // underspecified viewport gestures are held rather than invented.
    let rich_kind = match (object_type.as_str(), field_path.as_str()) {
        ("Support", "configuration") => Some("update_support"),
        // The explicit removal of a support's stored direction (rich_authoring).
        ("Support", rich_authoring::SUPPORT_DIRECTION) => Some("update_support"),
        ("Model", "pressure_profile") | ("Material", "constitutive_properties" | "temperature_points") => Some("set_field"),
        ("Load", "pressure_regions") => Some("update_load"),
        ("Component", "bend_realization") => Some("set_field"),
        ("Component", "objective_connector.pressure_model" | "objective_connector.hardware") => Some("set_field"),
        ("Model", "reference_configurations") | ("Material", "expansion_laws") => Some("set_field"),
        ("Load", "analysis_state") => Some("update_load"),
        ("Load", "equivalent_static.wind.exposure" | "generated_self_weight") => Some("update_load"),
        // W-13 §6: tags, notes and provenance_record on each family's existing
        // change kind; clearing removes the member.
        (object, field) if model_data_authoring::is_annotation(object, field) => {
            Some(model_data_authoring::annotation_change_kind(object))
        }
        _ => None,
    };
    if object_type == "Load" && field_path == "generated_self_weight"
        && claimed_model_hash.is_none_or(Value::is_null)
    {
        checker.schema_blocked = true;
        checker.push(
            "OP-SELF-WEIGHT-MODEL-HASH-REQUIRED", "blocking",
            "Generated self-weight replacements require current complete model-hash evidence.".into(),
            "Refresh the complete model hash before applying the reviewed replacement.",
            vec![target_ref.clone()],
        );
    }
    if bend_authoring::owns(&object_type, &field_path) && claimed_model_hash.is_none_or(Value::is_null) {
        checker.schema_blocked = true;
        checker.push("OP-BEND-MODEL-HASH-REQUIRED", "blocking", "Bend realization checks the span and its neighbours, so it requires the current complete model hash.".into(), "Refresh the model basis before review and application.", vec![target_ref.clone()]);
    }
    if (pressure_authoring::owns(&object_type, &field_path) || joint_pressure_authoring::owns(&object_type,&field_path)) && claimed_model_hash.is_none_or(Value::is_null) {
        checker.schema_blocked = true;
        checker.push("OP-PRESSURE-MODEL-HASH-REQUIRED", "blocking", "Explicit pressure/material replacements require the current complete model hash.".into(), "Refresh the model basis before review and application.", vec![target_ref.clone()]);
    }
    if load_state_authoring::owns(&object_type, &field_path)
        && claimed_model_hash.is_none_or(Value::is_null)
    {
        checker.schema_blocked = true;
        checker.push(
            "OP-LOAD-STATE-MODEL-HASH-REQUIRED",
            "blocking",
            "Load/reference-state replacements require the current complete model hash.".into(),
            "Refresh the model basis before review and application.",
            vec![target_ref.clone()],
        );
    }
    let mut rich_model: Option<Value> = None;
    // Rows for what a rich edit writes beyond its own field: pressure activation's
    // removal of the pressure-free shear selection it carries into the contract.
    let mut carried_diffs: Vec<DiffPreviewRow> = Vec::new();
    if let Some(expected_kind) = rich_kind {
        if change_kind != expected_kind {
            checker.schema_blocked = true;
            checker.push(
                "OP-RICH-KIND-INVALID",
                "blocking",
                format!("{field_path} requires {expected_kind}."),
                "Use the declared rich-authoring operation kind.",
                vec![target_ref.clone()],
            );
        } else if !checker.schema_blocked {
            let resolver = if pressure_authoring::owns(&object_type, &field_path) {
                pressure_authoring::resolve
            } else if joint_pressure_authoring::owns(&object_type,&field_path) {
                joint_pressure_authoring::resolve
            } else if bend_authoring::owns(&object_type, &field_path) {
                bend_authoring::resolve
            } else if load_state_authoring::owns(&object_type, &field_path) {
                load_state_authoring::resolve
            } else if model_data_authoring::is_annotation(&object_type, &field_path) {
                model_data_authoring::resolve_annotation
            } else {
                rich_authoring::resolve
            };
            match resolver(
                model,
                &object_type,
                &target_ref,
                &field_path,
                &before,
                &after,
                &unit,
                &dimension,
            ) {
                Ok(Some(edit)) => {
                    check_before(
                        &edit.current_display,
                        &before,
                        &target_ref,
                        &field_path,
                        &mut checker,
                    );
                    let mut candidate = model.clone();
                    let target = if object_type == "Model" { Some(&mut candidate) } else {
                        model_data_authoring::target_mut(&mut candidate, &object_type, &target_ref)
                    };
                    let mut written = true;
                    if let Some(target) = target {
                        for (segments, value) in &edit.writes {
                            if let Some(value) = value {
                                written &= write_value_creating_path(target, segments, value);
                            } else if let Some((last, parents)) = segments.split_last() {
                                // Removal: an absent parent has nothing to remove;
                                // a non-object on the way is malformed.
                                let mut parent = Some(&mut *target);
                                for segment in parents {
                                    parent = match parent {
                                        Some(Value::Object(map)) => map.get_mut(segment),
                                        Some(_) => { written = false; None }
                                        None => None,
                                    };
                                }
                                match parent {
                                    Some(Value::Object(map)) => { map.remove(last); }
                                    Some(_) => written = false,
                                    None => {}
                                }
                            } else {
                                written = false;
                            }
                        }
                    } else {
                        written = false;
                    }
                    if written {
                        checker.reference_state = "passed";
                        checker.unit_state = "passed";
                        checker.before_state = "passed";
                        if object_type == "Model" && field_path == "pressure_profile" && !edit.writes.is_empty() {
                            if let Some(stated) = pressure_authoring::stated_free_shear_model(model) {
                                carried_diffs.push(DiffPreviewRow {
                                    entity_ref: target_ref.clone(),
                                    object_type: "Project".into(),
                                    field_path: "model_settings.shear_model".into(),
                                    before: canonical_json(stated),
                                    after: "not_present".into(),
                                    unit: "none".into(),
                                    dimension: "dimensionless".into(),
                                    change_kind: model_settings_authoring::CLEAR.into(),
                                });
                            }
                        }
                        for warning in edit.warnings {
                            checker.push(
                                "OP-RICH-NOT-SOLVE-READY",
                                "warning",
                                warning,
                                "Complete explicit engineering inputs before solving.",
                                vec![target_ref.clone()],
                            );
                        }
                        rich_model = Some(candidate);
                    } else {
                        checker.push("OP-RICH-PATH-INVALID", "blocking", "Configuration path cannot be written without replacing malformed data.".into(), "Repair the existing configuration structure.", vec![target_ref.clone()]);
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    if error.code == "OP-BEFORE-VALUE-MISMATCH" {
                        checker.before_state = "blocked";
                    }
                    let remedy = if object_type == "Support" && field_path == rich_authoring::SUPPORT_DIRECTION {
                        rich_authoring::support_direction_remedy(&error)
                    } else {
                        "Refresh and correct the explicit configuration payload."
                    };
                    checker.push(error.code, "blocking", error.message, remedy, vec![target_ref.clone()]);
                }
            }
        }
    }
    let mut resolved: Option<ResolvedField> = None;
    if rich_kind.is_none() && !checker.schema_blocked && is_modify_change_kind(&change_kind) {
        resolved = resolve_field(
            model,
            &object_type,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &mut checker,
        );
    }
    let mut section_model = None;
    let mut section_diffs = Vec::new();
    if let Some(field) = &resolved {
        if object_type == "Section" || object_type == "Element" {
            let mut candidate = model.clone();
            if apply_resolved_field(
                &mut candidate,
                &object_type,
                &target_ref,
                field,
                &mut checker,
            ) {
                let result = if object_type == "Section" {
                    check_section_geometry(
                        find_entity(&candidate, "sections", &target_ref).unwrap(),
                        &target_ref,
                        &mut checker,
                    );
                    section_bindings::propagate(model, &mut candidate, &target_ref)
                } else {
                    section_bindings::validate_local(model, &candidate, &target_ref, &field_path)
                        .map(|_| vec![])
                };
                match result {
                    Ok(diffs) => {
                        if object_type == "Element" && field_path.starts_with("section.insulation_") {
                            let local = &find_entity(&candidate, "pipe_segments", &target_ref).unwrap()["section"];
                            if local.get("insulation_thickness").is_some_and(|v| !v.is_null()) != local.get("insulation_density").is_some_and(|v| !v.is_null()) {
                                checker.push("OP-MASS-NOT-SOLVE-READY", "warning", "Insulation mass requires both explicit thickness and density; no missing quantity is defaulted.".into(), "Supply the paired insulation quantity before solving.", vec![target_ref.clone()]);
                            }
                        }
                        section_diffs = diffs; section_model = Some(candidate);
                    }
                    Err(error) => checker.push("OP-SECTION-BINDING-INVALID", "blocking", error, "Refresh the section binding, edit shared geometry, or explicitly detach before local OD/wall edits.", vec![target_ref.clone()]),
                }
            }
        }
    }
    if object_type == "Support" && matches!(field_path.as_str(), "node" | "restraints") {
        if let Some(field) = &resolved {
            let mut candidate = model.clone();
            if apply_resolved_field(
                &mut candidate,
                &object_type,
                &target_ref,
                field,
                &mut checker,
            ) {
                for dependent in candidate
                    .get("supports")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    if dependent
                        .pointer("/nonlinear/normal_reaction_source/support_ref")
                        .and_then(Value::as_str)
                        == Some(target_ref.as_str())
                    {
                        if let Err(error) =
                            rich_authoring::validate_support_configuration(&candidate, dependent)
                        {
                            checker.push("OP-SUPPORT-DEPENDENT-INVALID","blocking",error.message,"Keep the referenced normal-source support and its DOF valid or retarget the dependent friction support first.",vec![target_ref.clone(),dependent["id"].as_str().unwrap_or("unknown").into()]);
                        }
                    }
                }
            }
        }
    }

    if !checker.schema_blocked
        && matches!(change_kind.as_str(), "assign_section" | "detach_section")
    {
        if object_type != "Element"
            || field_path != "section_ref"
            || unit != "none"
            || dimension != "dimensionless"
        {
            checker.schema_blocked = true;
            checker.push(
                "OP-SECTION-BINDING-SHAPE-INVALID",
                "blocking",
                "Section assignment requires Element, section_ref, none/dimensionless.".into(),
                "Use the declared assignment intent.",
                vec![target_ref.clone()],
            );
        } else {
            if let Some(pipe) = find_entity(model, "pipe_segments", &target_ref) {
                check_before(
                    &canonical_json(pipe),
                    &before,
                    &target_ref,
                    &field_path,
                    &mut checker,
                );
            }
            match section_bindings::assign(
                model,
                &target_ref,
                change_kind == "detach_section",
                &after,
            ) {
                Ok(candidate) => {
                    let old = find_entity(model, "pipe_segments", &target_ref).unwrap();
                    let next = find_entity(&candidate, "pipe_segments", &target_ref).unwrap();
                    if old["section"] != next["section"] {
                        section_diffs.push(DiffPreviewRow {
                            entity_ref: target_ref.clone(),
                            object_type: "Element".into(),
                            field_path: "section".into(),
                            before: canonical_json(&old["section"]),
                            after: canonical_json(&next["section"]),
                            unit: "none".into(),
                            dimension: "dimensionless".into(),
                            change_kind: "set_field".into(),
                        });
                    }
                    section_model = Some(candidate);
                    checker.reference_state = "passed";
                    checker.unit_state = "passed";
                }
                Err(error) => checker.push(
                    "OP-SECTION-BINDING-INVALID",
                    "blocking",
                    error,
                    "Correct the explicit section reference and current materialized geometry.",
                    vec![target_ref.clone()],
                ),
            }
        }
    }
    let deleted_entity = if !checker.schema_blocked
        && matches!(
            change_kind.as_str(),
            "delete_material" | "delete_section" | "delete_component"
        ) {
        resolve_delete_entity(
            model,
            &change_kind,
            &object_type,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &mut checker,
        )
    } else {
        None
    };
    let mut created_node: Option<Value> = None;
    if !checker.schema_blocked && change_kind == "create_node" {
        created_node = resolve_create_node(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut deleted_node: Option<String> = None;
    if !checker.schema_blocked && change_kind == "delete_node" {
        deleted_node = resolve_delete_node(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut created_pipe: Option<Value> = None;
    if !checker.schema_blocked && change_kind == "connect_pipe_run" {
        created_pipe = resolve_connect_pipe_run(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut created_component: Option<Value> = None;
    if !checker.schema_blocked && change_kind == "insert_component_symbol" {
        created_component = resolve_create_component(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut deleted_pipe: Option<String> = None;
    if !checker.schema_blocked && change_kind == "delete_pipe_run" {
        deleted_pipe = resolve_delete_pipe_run(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut created_section: Option<Value> = None;
    if !checker.schema_blocked && change_kind == "create_section" {
        created_section = resolve_create_section(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut created_material: Option<Value> = None;
    if !checker.schema_blocked && change_kind == "create_material" {
        created_material = resolve_create_material(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut created_support: Option<Value> = None;
    if !checker.schema_blocked && change_kind == "create_support" {
        created_support = resolve_create_support(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
            boundary_context,
        );
    }
    let mut created_load_case: Option<Value> = None;
    if !checker.schema_blocked && change_kind == "create_load_case" {
        created_load_case = resolve_create_load_case(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut deleted_load_case: Option<String> = None;
    if !checker.schema_blocked && change_kind == "delete_load_case" {
        deleted_load_case = resolve_delete_load_case(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut created_primitive_load: Option<(String, Value)> = None;
    if !checker.schema_blocked && change_kind == "create_primitive_load" {
        created_primitive_load = resolve_create_primitive_load(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut deleted_primitive_load: Option<(String, usize)> = None;
    if !checker.schema_blocked && change_kind == "delete_primitive_load" {
        deleted_primitive_load = resolve_delete_primitive_load(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut created_combination: Option<(Value, Option<usize>)> = None;
    if !checker.schema_blocked && change_kind == "create_combination" {
        created_combination = resolve_create_combination(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut deleted_combination: Option<String> = None;
    if !checker.schema_blocked && change_kind == "delete_combination" {
        deleted_combination = resolve_delete_combination(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut created_combination_term: Option<(String, Value, Option<usize>)> = None;
    if !checker.schema_blocked && change_kind == "create_combination_term" {
        created_combination_term = resolve_create_combination_term(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut deleted_combination_term: Option<(String, usize)> = None;
    if !checker.schema_blocked && change_kind == "delete_combination_term" {
        deleted_combination_term = resolve_delete_combination_term(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }
    let mut deleted_support: Option<String> = None;
    if !checker.schema_blocked && change_kind == "delete_support" {
        deleted_support = resolve_delete_support(
            model,
            &target_ref,
            &field_path,
            &before,
            &after,
            &unit,
            &dimension,
            &object_type,
            &mut checker,
        );
    }

    let blocking = checker.blocking();
    let mut diff_preview = if let (Some(edit), false) = (&geometry_edit, blocking) {
        edit.diff_preview.clone()
    } else if let (Some(field), false) = (&resolved, blocking) {
        vec![DiffPreviewRow {
            entity_ref: target_ref.clone(),
            object_type: object_type.clone(),
            field_path: field_path.clone(),
            before: field.current_display.clone(),
            after: after.clone(),
            unit: unit.clone(),
            dimension: dimension.clone(),
            change_kind: change_kind.clone(),
        }]
    } else if (section_model.is_some()
        || rich_model.is_some()
        || created_node.is_some()
        || deleted_entity.is_some()
        || deleted_node.is_some()
        || created_pipe.is_some()
        || created_component.is_some()
        || deleted_pipe.is_some()
        || created_section.is_some()
        || created_material.is_some()
        || created_support.is_some()
        || created_load_case.is_some()
        || deleted_load_case.is_some()
        || created_primitive_load.is_some()
        || deleted_primitive_load.is_some()
        || created_combination.is_some()
        || deleted_combination.is_some()
        || created_combination_term.is_some()
        || deleted_combination_term.is_some()
        || deleted_support.is_some())
        && !blocking
    {
        vec![DiffPreviewRow {
            entity_ref: target_ref.clone(),
            object_type: object_type.clone(),
            field_path: field_path.clone(),
            before: before.clone(),
            after: after.clone(),
            unit: unit.clone(),
            dimension: dimension.clone(),
            change_kind: change_kind.clone(),
        }]
    } else {
        Vec::new()
    };

    if !blocking {
        diff_preview.extend(section_diffs);
        diff_preview.extend(carried_diffs);
        // W-13 §3.2: deleting a pipe also removes it from its line.
        if let Some(pipe_id) = &deleted_pipe {
            diff_preview.extend(model_data_authoring::remove_pipe_from_lines(&mut model.clone(), pipe_id));
        }
    }

    // The candidate result is built in both modes so the one document
    // validator judges a validate-only preview exactly as it judges the
    // apply (W-13 §5.3); a validate-only outcome never returns it.
    let mut applied_model = None;
    let mut applied_model_backend_hash = None;
    if !blocking {
        if let Some(candidate) = geometry_edit
            .map(|edit| edit.model)
            .or(section_model)
            .or(rich_model)
        {
            applied_model_backend_hash = Some(format!(
                "sha256:{}",
                sha256_hex(&canonical_json(&candidate))
            ));
            applied_model = Some(candidate);
        } else if let Some(field) = &resolved {
            let mut next_model = model.clone();
            if apply_resolved_field(
                &mut next_model,
                &object_type,
                &target_ref,
                field,
                &mut checker,
            ) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some(collection) = deleted_entity {
            let mut next_model = model.clone();
            let records = next_model
                .get_mut(collection)
                .and_then(Value::as_array_mut)
                .unwrap();
            records.retain(|record| {
                record.get("id").and_then(Value::as_str) != Some(target_ref.as_str())
            });
            applied_model_backend_hash = Some(format!(
                "sha256:{}",
                sha256_hex(&canonical_json(&next_model))
            ));
            applied_model = Some(next_model);
        } else if let Some(node) = &created_node {
            let mut next_model = model.clone();
            if apply_created_node(&mut next_model, node) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some(node_id) = &deleted_node {
            let mut next_model = model.clone();
            if apply_deleted_node(&mut next_model, node_id) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some(pipe) = &created_pipe {
            let mut next_model = model.clone();
            if apply_created_pipe(&mut next_model, pipe) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some(pipe_id) = &deleted_pipe {
            let mut next_model = model.clone();
            if apply_deleted_pipe(&mut next_model, pipe_id) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some(component) = &created_component {
            let mut next_model = model.clone();
            if apply_created_component(&mut next_model, component) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some(section) = &created_section {
            let mut next_model = model.clone();
            if apply_created_section(&mut next_model, section) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some(material) = &created_material {
            let mut next_model = model.clone();
            if apply_created_material(&mut next_model, material) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some(support) = &created_support {
            let mut next_model = model.clone();
            if apply_created_support(&mut next_model, support) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some(load_case) = &created_load_case {
            let mut next_model = model.clone();
            if apply_created_load_case(&mut next_model, load_case) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some(load_case_id) = &deleted_load_case {
            let mut next_model = model.clone();
            if apply_deleted_load_case(&mut next_model, load_case_id) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some((load_case_id, primitive_load)) = &created_primitive_load {
            let mut next_model = model.clone();
            if apply_created_primitive_load(&mut next_model, load_case_id, primitive_load) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some((load_case_id, primitive_index)) = &deleted_primitive_load {
            let mut next_model = model.clone();
            if apply_deleted_primitive_load(&mut next_model, load_case_id, *primitive_index) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some((combination, index)) = &created_combination {
            let mut next_model = model.clone();
            if apply_created_combination(&mut next_model, combination, *index) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some(combination_id) = &deleted_combination {
            let mut next_model = model.clone();
            if apply_deleted_combination(&mut next_model, combination_id) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some((combination_id, term, index)) = &created_combination_term {
            let mut next_model = model.clone();
            if apply_created_combination_term(&mut next_model, combination_id, term, *index) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some((combination_id, term_index)) = &deleted_combination_term {
            let mut next_model = model.clone();
            if apply_deleted_combination_term(&mut next_model, combination_id, *term_index) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        } else if let Some(support_id) = &deleted_support {
            let mut next_model = model.clone();
            if apply_deleted_support(&mut next_model, support_id) {
                applied_model_backend_hash = Some(format!(
                    "sha256:{}",
                    sha256_hex(&canonical_json(&next_model))
                ));
                applied_model = Some(next_model);
            }
        }
    }

    // W-13 §5.3: the one document validator checks every applied result. A
    // result whose model-data slots are malformed is refused (the operation
    // is blocked and no document is returned); warnings ride along.
    if let Some(candidate) = &applied_model {
        let findings = document_validator::validate_model_document(candidate);
        if document_validator::has_blocking(&findings) {
            checker.schema_blocked = true;
            applied_model = None;
            applied_model_backend_hash = None;
        }
        for finding in findings {
            checker.push(
                finding.code,
                finding.severity,
                format!("{} (at {})", finding.message, finding.path),
                if finding.is_blocking() {
                    "The operation's result would leave a malformed model-data slot; correct the slot or the operation and retry."
                } else {
                    "Review the named record; this warning does not block editing."
                },
                finding.affected_refs,
            );
        }
    }
    if mode == Mode::ValidateOnly {
        applied_model = None;
        applied_model_backend_hash = None;
    }

    let blocking_after_apply = checker.blocking();
    let applied = applied_model.is_some();

    let validation = ValidationStates {
        schema_validation: if checker.schema_blocked {
            "blocked"
        } else {
            "passed"
        }
        .to_string(),
        reference_validation: checker.reference_state.to_string(),
        unit_validation: checker.unit_state.to_string(),
        before_state_validation: checker.before_state.to_string(),
        diff_preview_status: if blocking_after_apply {
            "blocked_by_validation"
        } else {
            "generated"
        }
        .to_string(),
        application_status: match (mode, applied, blocking_after_apply) {
            (Mode::ValidateOnly, _, _) => "not_applied",
            (Mode::Apply, true, _) => "applied_to_session_model",
            (Mode::Apply, false, _) => "blocked",
        }
        .to_string(),
    };

    let acceptance = if applied {
        AcceptanceRecord {
            acceptance_basis: "user_initiated_apply_in_local_session".to_string(),
            acceptance_is_professional_approval: false,
            persistence_status: "session_state_only_not_yet_saved".to_string(),
        }
    } else {
        AcceptanceRecord {
            acceptance_basis: "none_validation_only".to_string(),
            acceptance_is_professional_approval: false,
            persistence_status: "not_applicable_no_application".to_string(),
        }
    };

    let mut diagnostics = checker.diagnostics;
    diagnostics.sort_by(|left, right| {
        (left.code.as_str(), left.message.as_str())
            .cmp(&(right.code.as_str(), right.message.as_str()))
    });

    OperationOutcome {
        schema_version: OPERATION_APPLIER_VERSION.to_string(),
        document_kind: OUTCOME_DOCUMENT_KIND.to_string(),
        deliverable_refs: vec!["DEL-16-02".to_string(), "DEL-16-03".to_string()],
        mode: match mode {
            Mode::ValidateOnly => "validate_only".to_string(),
            Mode::Apply => "apply".to_string(),
        },
        application_route: "tauri_backend_apply".to_string(),
        operation_id,
        change_id,
        operation_kind,
        change_kind,
        target_object_type: object_type,
        target_ref,
        validation,
        diff_preview,
        diagnostics,
        model_basis,
        input_model_unchanged: true,
        applied_model,
        applied_model_backend_hash,
        acceptance,
        audit_boundary: serde_json::json!({
            "mutation_route": "structured_operations_only",
            "direct_model_mutation_allowed": false,
            "requires_user_acceptance": true,
            "input_model_mutated_in_place": false,
            "applied_model_is_new_document": applied,
        }),
        professional_boundary: serde_json::json!({
            "human_review_required": true,
            "software_makes_compliance_claim": false,
            "software_makes_certification_claim": false,
            "software_makes_sealing_claim": false,
            "software_makes_approval_claim": false,
            "software_makes_authentication_claim": false,
        }),
    }
}

/// How a validated write resolves its target path on apply.
#[derive(Debug, Clone, Copy, PartialEq)]
enum WriteMode {
    /// The full path must already exist in the entity (required fields).
    RequireExisting,
    /// Missing intermediate objects along the path are created (optional
    /// schema slots being authored); an existing non-object intermediate is
    /// a blocking finding, never silently overwritten.
    CreatePath,
}

struct ResolvedField {
    kind: FieldKind,
    /// Display form of the current model value using the same conventions the
    /// inspector uses to populate `change.before`.
    current_display: String,
    /// Parsed replacement value, ready to write on apply.
    applied_value: Value,
    /// Path segments inside the entity object (array indices allowed).
    segments: Vec<String>,
    /// Additional sibling writes that belong to the same validated edit.
    additional_writes: Vec<(Vec<String>, Value)>,
    /// Whether apply may create missing intermediate objects on the path.
    write_mode: WriteMode,
}

struct QuantityEdit {
    value: f64,
    unit: String,
}

fn check_intent_structure(intent: &Value, operation_id: &str, checker: &mut Checker) {
    // `set_project_unit` names its own refusals for its target and change
    // members (DEL-02-02 Design §2.7): a missing or non-string member is
    // `OP-PROJECT-UNIT-SHAPE-INVALID`, an absent `after` a refused removal.
    let own_shape = string_at(intent, &["change", "change_kind"]).as_deref() == Some(project_units_authoring::SET);
    let required: [&[&str]; 10] = [
        &["operation_id"],
        &["operation_kind"],
        &["operation_status"],
        &["target", "object_type"],
        &["target", "ref"],
        &["change", "change_id"],
        &["change", "change_kind"],
        &["change", "field_path"],
        &["audit_boundary"],
        &["professional_boundary"],
    ];
    for path in required {
        if own_shape && matches!(path, ["target", _] | ["change", "field_path"]) {
            continue;
        }
        if value_at(intent, path).is_none() {
            checker.schema_blocked = true;
            checker.push(
                "OP-INTENT-FIELD-MISSING",
                "blocking",
                format!(
                    "Operation intent is missing required field `{}`.",
                    path.join(".")
                ),
                "Provide a complete structured editor-operation intent record.",
                vec![operation_id.to_string()],
            );
        }
    }
    // `before` and `after` must be present as strings (they may be empty;
    // emptiness is judged per field kind later).
    if own_shape {
        return;
    }
    for leaf in ["before", "after", "unit", "dimension"] {
        if string_at(intent, &["change", leaf]).is_none() {
            checker.schema_blocked = true;
            checker.push(
                "OP-INTENT-FIELD-MISSING",
                "blocking",
                format!("Operation intent is missing required field `change.{leaf}`."),
                "Provide a complete structured editor-operation intent record.",
                vec![operation_id.to_string()],
            );
        }
    }
}

fn check_audit_boundary(intent: &Value, operation_id: &str, checker: &mut Checker) {
    let route = string_at(intent, &["audit_boundary", "mutation_route"]).unwrap_or_default();
    let direct = value_at(intent, &["audit_boundary", "direct_model_mutation_allowed"])
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if route != "structured_operations_only" || direct {
        checker.schema_blocked = true;
        checker.push(
            "OP-DIRECT-MUTATION-BLOCKED",
            "blocking",
            "Operation intent requests a mutation route outside structured operations; direct model mutation is not allowed.".to_string(),
            "Route all model changes through structured operations with direct_model_mutation_allowed=false.",
            vec![operation_id.to_string()],
        );
    }
}

fn is_modify_change_kind(change_kind: &str) -> bool {
    matches!(change_kind, "set_field" | "update_load" | "update_support")
}

fn check_kinds(operation_kind: &str, change_kind: &str, operation_id: &str, checker: &mut Checker) {
    let supported_change = matches!(
        change_kind,
        "split_pipe_run"
            | "transform_pipe_run"
            | "reconnect_pipe_run"
            | "insert_bend_at_corner"
            | "set_field"
            | "update_load"
            | "update_support"
            | "create_node"
            | "delete_node"
            | "connect_pipe_run"
            | "assign_section"
            | "detach_section"
            | "delete_material"
            | "delete_section"
            | "delete_component"
            | "delete_pipe_run"
            | "create_section"
            | "create_material"
            | "create_support"
            | "create_load_case"
            | "delete_load_case"
            | "create_primitive_load"
            | "delete_primitive_load"
            | "create_combination"
            | "delete_combination"
            | "create_combination_term"
            | "delete_support"
            | "delete_combination_term"
            | "insert_component_symbol"
            | "apply_library_record"
    ) || model_data_authoring::operation_kind_for(change_kind).is_some()
        || model_settings_authoring::is_change_kind(change_kind)
        || project_units_authoring::is_change_kind(change_kind)
        || condition_set_authoring::is_change_kind(change_kind);
    if !supported_change {
        checker.schema_blocked = true;
        checker.push(
            "OP-KIND-UNSUPPORTED",
            "blocking",
            format!(
                "Change kind `{change_kind}` is outside the structured editor-operation taxonomy."
            ),
            "Use a supported change kind from the structured operation contract.",
            vec![operation_id.to_string()],
        );
        return;
    }

    let expected_operation_kind = match change_kind {
        "set_field" | "update_load" | "update_support" | "assign_section" | "detach_section"
        | "split_pipe_run" | "transform_pipe_run" | "reconnect_pipe_run" | "insert_bend_at_corner"
        | "apply_library_record" | "set_model_setting" | "clear_model_setting"
        | "set_project_unit" => "modify",
        "create_node"
        | "create_section"
        | "create_material"
        | "create_support"
        | "create_load_case"
        | "create_primitive_load"
        | "create_combination"
        | "create_combination_term" => "create",
        "delete_material" | "delete_section" | "delete_component" => "delete",
        "delete_node" => "delete",
        "delete_load_case" => "delete",
        "delete_primitive_load" => "delete",
        "delete_combination" => "delete",
        "delete_support" => "delete",
        "delete_combination_term" => "delete",
        "delete_pipe_run" => "delete",
        "connect_pipe_run" => "connect",
        "insert_component_symbol" => "insert",
        other => model_data_authoring::operation_kind_for(other)
            .or_else(|| condition_set_authoring::operation_kind_for(other))
            .expect("supported_change guarantees a known change kind"),
    };
    if operation_kind != expected_operation_kind {
        checker.schema_blocked = true;
        checker.push(
            "OP-CHANGE-KIND-MISMATCH",
            "blocking",
            format!(
                "Operation kind `{operation_kind}` does not match change kind `{change_kind}` (expected `{expected_operation_kind}`)."
            ),
            "Emit operation and change kinds from the same structured-operation taxonomy row.",
            vec![operation_id.to_string()],
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_create_component(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<Value> {
    if object_type != "Component" || field_path != "components" {
        checker.schema_blocked = true;
        checker.push(
            "OP-CREATE-COMPONENT-SHAPE-INVALID",
            "blocking",
            "Component-creation intents must target object_type `Component` with field_path `components`.".to_string(),
            "Refresh the component intent from an explicit component-creation form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    check_before("not_present", before, target_ref, field_path, checker);
    checker.unit_state = "passed";
    if unit != "none" || dimension != "dimensionless" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-CREATE-COMPONENT-ENVELOPE-UNIT-INVALID",
            "blocking",
            "Component creation is an aggregate record and must use unit `none` with dimension `dimensionless`; every geometry quantity carries its own explicit unit.".to_string(),
            "Queue the component record with dimensionless envelope metadata and explicit units inside each geometry quantity.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if find_entity(model, "components", target_ref).is_some() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-CREATE-ID-CONFLICT",
            "blocking",
            format!("Component `{target_ref}` already exists in the current model."),
            "Choose a new component id before queuing the creation intent.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let Ok(record) = serde_json::from_str::<Value>(after) else {
        checker.push(
            "OP-CREATE-COMPONENT-PAYLOAD-INVALID",
            "blocking",
            "Component-creation payload must be a JSON object with explicit identity, connectivity, geometry, and provenance.".to_string(),
            "Refresh the component intent from an explicit component-creation form.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(record) = record.as_object() else {
        checker.push(
            "OP-CREATE-COMPONENT-PAYLOAD-INVALID",
            "blocking",
            "Component-creation payload must be a JSON object.".to_string(),
            "Refresh the component intent from an explicit component-creation form.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let id = record
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let label = record
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let kind = record
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let node = record
        .get("node")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let provenance = record
        .get("provenance")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if id != target_ref || label.is_empty() || node.is_empty() || provenance.is_empty() {
        checker.push(
            "OP-CREATE-COMPONENT-PAYLOAD-INVALID",
            "blocking",
            "Component payload must include matching id and non-empty label, node, and provenance.".to_string(),
            "Provide explicit identity, connectivity, and provenance in the component-creation form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if !matches!(
        kind,
        "bend" | "tee" | "reducer" | "valve" | "flange" | "expansion_joint"
    ) {
        checker.push(
            "OP-CREATE-COMPONENT-KIND-UNSUPPORTED",
            "blocking",
            format!("Component kind `{kind}` is not implemented by the bounded component-creation resolver."),
            "Create a bend, tee, reducer, valve, flange, or expansion joint, or use a future kind-specific resolver with its own explicit geometry/connectivity contract.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if find_entity(model, "nodes", node).is_none() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-COMPONENT-NODE-NOT-FOUND",
            "blocking",
            format!("Component `{target_ref}` references node `{node}`, which is absent from the current model."),
            "Select an existing node before creating the component.",
            vec![target_ref.to_string(), node.to_string()],
        );
        return None;
    }
    if kind == "expansion_joint" {
        return resolve_expansion_joint_creation(
            model, target_ref, record, id, label, node, provenance, checker,
        );
    }
    let Some(geometry) = record.get("geometry").and_then(Value::as_object) else {
        checker.push(
            "OP-CREATE-COMPONENT-GEOMETRY-INVALID",
            "blocking",
            format!("{} creation requires an explicit geometry object.", component_kind_label(kind)),
            "Provide every explicit geometry and connectivity field required by the selected component family.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let canonical_geometry = match kind {
        "bend" => resolve_bend_creation_geometry(model, target_ref, node, geometry, checker),
        "tee" => resolve_tee_creation_geometry(model, target_ref, node, geometry, checker),
        "reducer" | "valve" | "flange" => {
            resolve_rigid_creation_geometry(model, target_ref, kind, node, geometry, checker)
        }
        _ => unreachable!("component kind allowlist checked above"),
    }?;
    let (modifiers, interface) = if is_rigid_family_kind(kind) {
        resolve_rigid_creation_interfaces(record, target_ref, kind, checker)?
    } else {
        (None, None)
    };
    checker.reference_state = "passed";
    let mut created = serde_json::json!({
        "id": id,
        "label": label,
        "kind": kind,
        "node": node,
        "geometry": canonical_geometry,
        "provenance": provenance,
    });
    if let Some(modifiers) = modifiers {
        created["modifiers"] = modifiers;
    }
    if let Some(interface) = interface {
        created["mechanics_interface"] = interface;
    }
    Some(created)
}

/// W-15 slice b: the optional stiffness scale and consumption mode of a new
/// rigid-family component. `modifiers` is exactly a finite positive
/// dimensionless `stiffness_scaling_user_value` with its nonblank
/// `source_reference`; `mechanics_interface` is exactly a `solver_consumption`
/// of [`RIGID_CONSUMPTION_TOKENS`]. Either may be absent; nothing is defaulted.
fn resolve_rigid_creation_interfaces(
    record: &serde_json::Map<String, Value>,
    target_ref: &str,
    kind: &str,
    checker: &mut Checker,
) -> Option<(Option<Value>, Option<Value>)> {
    let label = component_kind_label(kind);
    let modifiers = match record.get("modifiers") {
        None => None,
        Some(value) => {
            let object = value.as_object();
            let scale = object
                .and_then(|m| m.get("stiffness_scaling_user_value"))
                .and_then(parse_positive_quantity)
                .filter(|q| q.unit == "none" || q.unit == "1");
            let source = object
                .and_then(|m| m.get("source_reference"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let (Some(scale), Some(source), Some(2)) = (scale, source, object.map(|m| m.len())) else {
                checker.push(
                    "OP-CREATE-RIGID-COMPONENT-MODIFIERS-INVALID",
                    "blocking",
                    format!("{label} modifiers must be exactly a finite positive dimensionless stiffness_scaling_user_value (unit none or 1) and its non-empty source_reference."),
                    "Enter the stiffness scale with its source reference, or leave both out; no scale is defaulted.",
                    vec![target_ref.to_string()],
                );
                return None;
            };
            Some(serde_json::json!({
                "stiffness_scaling_user_value": { "value": scale.value, "unit": scale.unit },
                "source_reference": source,
            }))
        }
    };
    let interface = match record.get("mechanics_interface") {
        None => None,
        Some(value) => {
            let object = value.as_object();
            let mode = object
                .and_then(|m| m.get("solver_consumption"))
                .and_then(Value::as_str)
                .filter(|mode| RIGID_CONSUMPTION_TOKENS.contains(mode));
            let (Some(mode), Some(1)) = (mode, object.map(|m| m.len())) else {
                checker.push(
                    "OP-CREATE-RIGID-COMPONENT-CONSUMPTION-INVALID",
                    "blocking",
                    format!("{label} mechanics_interface must be exactly a solver_consumption of {}.", RIGID_CONSUMPTION_TOKENS.join(" or ")),
                    "Choose mechanics_geometry_only (DEC-045 stiffness scaling and component weight) or not_solver_consumed, or leave it out.",
                    vec![target_ref.to_string()],
                );
                return None;
            };
            Some(serde_json::json!({ "solver_consumption": mode }))
        }
    };
    Some((modifiers, interface))
}

/// T4-U3 (D-4, slot table N-9): expansion-joint creation follows the
/// document's contract. On a `3.0.0/exact_pressure_v3` document a joint is
/// created as an explicit objective connector (`objective_connector`
/// 1.0.0, `replaces_span` of a pipe joining its two end nodes, at one of
/// them); on 0.1.0/0.2.0 documents only the annotation mode is offered
/// (`not_solver_consumed`, analysed as pipe). Legacy four-rate creation is
/// retired everywhere and nothing is converted; existing joints stay
/// readable, editable and saveable. The solver checks the connector in full.
#[allow(clippy::too_many_arguments)]
fn resolve_expansion_joint_creation(
    model: &Value,
    target_ref: &str,
    record: &serde_json::Map<String, Value>,
    id: &str,
    label: &str,
    node: &str,
    provenance: &str,
    checker: &mut Checker,
) -> Option<Value> {
    let schema = model.get("schema_version").and_then(Value::as_str).unwrap_or("");
    let contract = model.get("pressure_contract");
    let v3 = is_exact_pressure_document(model);
    let legacy = record.get("modifiers").is_some()
        || record
            .get("geometry")
            .and_then(|g| g.get("expansion_joint_pipe_ref"))
            .is_some();
    if legacy {
        checker.push(
            "OP-CREATE-EXPANSION-JOINT-LEGACY-RETIRED",
            "blocking",
            "Legacy four-rate expansion-joint creation (a pipe reference with scalar stiffness rates) is retired: such a joint is neither solved nor converted.".to_string(),
            &format!("On a 3.0.0/exact_pressure_v3 document author an objective connector (frame, attachments, 6x6 work matrix, replaces_span, hardware and pressure model); on a pressure-free {} document (no pressure contract) create the annotation mode (not_solver_consumed).", open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION),
            vec![target_ref.to_string()],
        );
        return None;
    }
    let consumption = record
        .get("mechanics_interface")
        .and_then(|m| m.get("solver_consumption"))
        .and_then(Value::as_str);
    if v3 {
        let connector = record.get("objective_connector").filter(|c| c.is_object());
        // U5a does not activate a document version. T3 owns the v3 selector
        // above; this new-kind validation becomes reachable when B7b adds0.5.
        if let Some(connector) = connector {
            // T4-U5b (DEL-04-07 Design u4b-u5b-implementation.md §5.2): connector
            // creation validates its hardware as the solver classifies it, as it
            // validates a constant-effective-area pressure model.
            let pressure = connector.pointer("/pressure_model/kind").and_then(Value::as_str) == Some("constant_effective_area_reference_v1");
            // Authored hardware other than plain untied (absent hardware stays
            // the solver's JOINT_HARDWARE_NOT_DEFINED, as before).
            let hardware = connector.get("hardware").is_some_and(|h| h != &serde_json::json!({"kind": "untied"}));
            if pressure || hardware {
                if schema != open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION {
                    let (code, what) = if pressure { ("JOINT_PRESSURE_INTERFACE_UNRESOLVED", "constant_effective_area_reference_v1 is") } else { ("JOINT_TIE_ROD_INPUT_INVALID", "connector hardware other than untied is") };
                    checker.push(code,"blocking",format!("{what} defined only on model {}", open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION),"Use the current model format before authoring a joint pressure model or tie rods.",vec![target_ref.into()]);
                    return None;
                }
                let mut candidate=model.clone();
                candidate["components"].as_array_mut()?.push(Value::Object(record.clone()));
                match open_pipe_stress_product_physics::validate_joint_pressure_authoring(&candidate) {
                    Ok(findings) if findings.is_empty()=>{},
                    findings=>{
                        let message=match findings {Ok(findings)=>findings.iter().map(|finding|format!("{}: {}",finding.code,finding.message)).collect::<Vec<_>>().join("; "),Err(message)=>message};
                        checker.push("OP-CREATE-EXPANSION-JOINT-CONNECTOR-INVALID","blocking",message,"Review the explicitly authored joint pressure fields, tie-rod hardware and participation.",vec![target_ref.into()]);
                        return None;
                    }
                }
            }
        }
        let end = |key: &str| {
            connector
                .and_then(|c| c.get(key))
                .and_then(|e| e.get("node_ref"))
                .and_then(Value::as_str)
                .unwrap_or("")
        };
        let (node_i, node_j) = (end("end_i"), end("end_j"));
        let topology = connector.and_then(|c| c.get("topology"));
        let span = topology.and_then(|t| t.get("span_ref")).and_then(Value::as_str).unwrap_or("");
        let pipe = find_entity(model, "pipe_segments", span);
        let joins = pipe.is_some_and(|p| {
            let (from, to) = (
                p.get("from").and_then(Value::as_str).unwrap_or(""),
                p.get("to").and_then(Value::as_str).unwrap_or(""),
            );
            (from == node_i && to == node_j) || (from == node_j && to == node_i)
        });
        // A realized curved span is an arc, not a straight span a connector replaces.
        let realized_span = model
            .get("components")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|c| {
                matches!(c.get("kind").and_then(Value::as_str), Some("bend" | "elbow"))
                    && c.pointer("/mechanics_interface/solver_consumption").and_then(Value::as_str)
                        == Some(bend_authoring::CURVED)
                    && c.pointer("/geometry/bend_pipe_ref").and_then(Value::as_str) == Some(span)
            });
        if realized_span {
            checker.push(
                "OP-CREATE-EXPANSION-JOINT-CONNECTOR-INVALID",
                "blocking",
                format!("Pipe `{span}` is a realized bend's arc span; an objective connector replaces a straight span only."),
                "Select a straight span for the connector.",
                vec![target_ref.to_string(), span.to_string()],
            );
            return None;
        }
        let valid = connector.and_then(|c| c.get("version")).and_then(Value::as_str) == Some("1.0.0")
            && topology.and_then(|t| t.get("type")).and_then(Value::as_str) == Some("replaces_span")
            && !node_i.is_empty()
            && node_i != node_j
            && (node == node_i || node == node_j)
            && joins
            && matches!(consumption, None | Some("objective_connector"));
        if !valid {
            checker.push(
                "OP-CREATE-EXPANSION-JOINT-CONNECTOR-INVALID",
                "blocking",
                "On a 3.0.0/exact_pressure_v3 document an expansion joint is created as an objective connector: objective_connector version 1.0.0 whose replaces_span pipe joins its two end nodes, placed at one of them, with solver_consumption absent or objective_connector.".to_string(),
                "Author the connector's end nodes, the replaced span and the remaining connector fields explicitly; nothing is inferred from a pipe or legacy rates.",
                vec![target_ref.to_string()],
            );
            return None;
        }
        checker.reference_state = "passed";
        return Some(serde_json::json!({
            "id": id,
            "label": label,
            "kind": "expansion_joint",
            "node": node,
            "objective_connector": connector.cloned().expect("checked above"),
            "provenance": provenance,
        }));
    }
    // A pressure-free document: the current version without a pressure contract.
    // The contract's absence selects the annotation mode, not the version string.
    if schema == open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION && contract.is_none() {
        if consumption != Some("not_solver_consumed") || record.get("objective_connector").is_some() {
            checker.push(
                "OP-CREATE-EXPANSION-JOINT-ANNOTATION-ONLY",
                "blocking",
                format!("On a pressure-free {} document (no pressure contract) an expansion joint is created only as an annotation (solver_consumption=not_solver_consumed): the model is analysed as pipe and the joint is disclosed, not solved.", open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION),
                "Create the annotation, or move the model to a 3.0.0/exact_pressure_v3 document and author an objective connector.",
                vec![target_ref.to_string()],
            );
            return None;
        }
        checker.reference_state = "passed";
        return Some(serde_json::json!({
            "id": id,
            "label": label,
            "kind": "expansion_joint",
            "node": node,
            "mechanics_interface": { "solver_consumption": "not_solver_consumed" },
            "provenance": provenance,
        }));
    }
    checker.push(
        "OP-CREATE-EXPANSION-JOINT-CONTRACT-UNSUPPORTED",
        "blocking",
        format!("Expansion joints are created as objective connectors on 3.0.0/exact_pressure_v3 documents or as annotations on pressure-free {} documents (no pressure contract); this document's contract admits neither.", open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION),
        "Use a 3.0.0/exact_pressure_v3 document for a solved joint.",
        vec![target_ref.to_string()],
    );
    None
}

fn component_kind_label(kind: &str) -> &str {
    match kind {
        "bend" => "Bend",
        "tee" => "Tee",
        "reducer" => "Reducer",
        "valve" => "Valve",
        "flange" => "Flange",
        "expansion_joint" => "Expansion joint",
        _ => "Component",
    }
}

fn referenced_pipe_is_incident(
    model: &Value,
    target_ref: &str,
    kind: &str,
    node: &str,
    pipe_ref: &str,
    checker: &mut Checker,
) -> bool {
    let label = component_kind_label(kind);
    let Some(pipe) = find_entity(model, "pipe_segments", pipe_ref) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-COMPONENT-PIPE-NOT-FOUND",
            "blocking",
            format!("{label} `{target_ref}` references pipe `{pipe_ref}`, which is absent from the current model."),
            "Select an existing realized pipe span before creating the component.",
            vec![target_ref.to_string(), pipe_ref.to_string()],
        );
        return false;
    };
    let pipe_from = pipe.get("from").and_then(Value::as_str);
    let pipe_to = pipe.get("to").and_then(Value::as_str);
    if pipe_from != Some(node) && pipe_to != Some(node) {
        checker.reference_state = "blocked";
        checker.push(
            "OP-COMPONENT-CONNECTIVITY-INVALID",
            "blocking",
            format!("{label} node `{node}` is not an endpoint of realized pipe span `{pipe_ref}`."),
            "Select a component node that is an endpoint of every referenced pipe span.",
            vec![
                target_ref.to_string(),
                node.to_string(),
                pipe_ref.to_string(),
            ],
        );
        return false;
    }
    true
}

fn entered_quantity_has_dimension(
    quantity: &EnteredQuantity,
    dimension: Dimension,
    target_ref: &str,
    field_label: &str,
    checker: &mut Checker,
) -> bool {
    if quantity_value_in_unit(quantity, quantity.unit.as_str(), dimension).is_some() {
        return true;
    }
    checker.unit_state = "blocked";
    let remediation = format!(
        "Select an accepted {} unit for {field_label}.",
        dimension.as_str()
    );
    checker.push(
        "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
        "blocking",
        format!(
            "{field_label} must use an accepted DEC-018 {} unit.",
            dimension.as_str()
        ),
        &remediation,
        vec![target_ref.to_string()],
    );
    false
}

fn resolve_bend_creation_geometry(
    model: &Value,
    target_ref: &str,
    node: &str,
    geometry: &serde_json::Map<String, Value>,
    checker: &mut Checker,
) -> Option<Value> {
    let pipe_ref = geometry
        .get("bend_pipe_ref")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let source = geometry
        .get("bend_geometry_source_reference")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let radius = geometry
        .get("bend_radius")
        .and_then(parse_positive_quantity);
    let angle = geometry.get("bend_angle").and_then(parse_positive_quantity);
    if pipe_ref.is_empty()
        || source.is_empty()
        || radius.is_none()
        || angle.is_none()
    {
        checker.push(
            "OP-CREATE-BEND-GEOMETRY-INVALID",
            "blocking",
            "Bend geometry requires non-empty bend_pipe_ref and bend_geometry_source_reference, and finite positive bend_radius and bend_angle quantities.".to_string(),
            "Complete every explicit bend geometry field; geometry is never inferred from the viewport symbol.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if !referenced_pipe_is_incident(model, target_ref, "bend", node, pipe_ref, checker) {
        return None;
    }
    let radius = radius.unwrap();
    let angle = angle.unwrap();
    if !entered_quantity_has_dimension(
        &radius,
        Dimension::Length,
        target_ref,
        "Bend radius",
        checker,
    ) {
        return None;
    }
    if !entered_quantity_has_dimension(&angle, Dimension::Angle, target_ref, "Bend angle", checker)
    {
        return None;
    }
    Some(serde_json::json!({
        "bend_pipe_ref": pipe_ref,
        "bend_radius": { "value": radius.value, "unit": radius.unit },
        "bend_angle": { "value": angle.value, "unit": angle.unit },
        "bend_geometry_source_reference": source,
    }))
}

fn resolve_tee_creation_geometry(
    model: &Value,
    target_ref: &str,
    node: &str,
    geometry: &serde_json::Map<String, Value>,
    checker: &mut Checker,
) -> Option<Value> {
    let header_pipe_ref = geometry
        .get("branch_header_pipe_ref")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let branch_pipe_ref = geometry
        .get("branch_branch_pipe_ref")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let connection_type = geometry
        .get("branch_connection_type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let reinforcement_reference = geometry
        .get("branch_reinforcement_reference")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let source = geometry
        .get("branch_geometry_source_reference")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let run_size = geometry
        .get("branch_run_size")
        .and_then(parse_positive_quantity);
    let header_size = geometry
        .get("branch_header_size")
        .and_then(parse_positive_quantity);
    let angle = geometry
        .get("branch_connection_angle")
        .and_then(parse_positive_quantity);
    if header_pipe_ref.is_empty()
        || branch_pipe_ref.is_empty()
        || connection_type.is_empty()
        || reinforcement_reference.is_empty()
        || source.is_empty()
        || run_size.is_none()
        || header_size.is_none()
        || angle.is_none()
    {
        checker.push(
            "OP-CREATE-TEE-GEOMETRY-INVALID",
            "blocking",
            "Tee geometry requires non-empty header/branch pipe refs, connection type, reinforcement reference, source reference, and finite positive run size, header size, and connection angle quantities.".to_string(),
            "Complete every explicit tee geometry field; geometry and connectivity are never inferred from the viewport symbol.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if header_pipe_ref == branch_pipe_ref {
        checker.reference_state = "blocked";
        checker.push(
            "OP-COMPONENT-CONNECTIVITY-INVALID",
            "blocking",
            format!(
                "Tee `{target_ref}` must reference distinct header and branch pipe spans; both fields currently name `{header_pipe_ref}`."
            ),
            "Select different incident pipe spans for the tee header and branch roles.",
            vec![target_ref.to_string(), header_pipe_ref.to_string()],
        );
        return None;
    }
    if !referenced_pipe_is_incident(model, target_ref, "tee", node, header_pipe_ref, checker)
        || !referenced_pipe_is_incident(model, target_ref, "tee", node, branch_pipe_ref, checker)
    {
        return None;
    }
    let run_size = run_size.unwrap();
    let header_size = header_size.unwrap();
    let angle = angle.unwrap();
    if !entered_quantity_has_dimension(
        &run_size,
        Dimension::Length,
        target_ref,
        "Tee run size",
        checker,
    ) || !entered_quantity_has_dimension(
        &header_size,
        Dimension::Length,
        target_ref,
        "Tee header size",
        checker,
    ) || !entered_quantity_has_dimension(
        &angle,
        Dimension::Angle,
        target_ref,
        "Tee connection angle",
        checker,
    ) {
        return None;
    }
    Some(serde_json::json!({
        "branch_header_pipe_ref": header_pipe_ref,
        "branch_branch_pipe_ref": branch_pipe_ref,
        "branch_run_size": { "value": run_size.value, "unit": run_size.unit },
        "branch_header_size": { "value": header_size.value, "unit": header_size.unit },
        "branch_connection_angle": { "value": angle.value, "unit": angle.unit },
        "branch_connection_type": connection_type,
        "branch_reinforcement_reference": reinforcement_reference,
        "branch_geometry_source_reference": source,
    }))
}


fn resolve_rigid_creation_geometry(
    model: &Value,
    target_ref: &str,
    kind: &str,
    node: &str,
    geometry: &serde_json::Map<String, Value>,
    checker: &mut Checker,
) -> Option<Value> {
    let pipe_ref = geometry
        .get("rigid_pipe_ref")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let end_a_reference = geometry
        .get("connection_end_a_reference")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let end_b_reference = geometry
        .get("connection_end_b_reference")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let stiffness_reference = geometry
        .get("stiffness_behavior_reference")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let source = geometry
        .get("rigid_component_source_reference")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let body_length = geometry
        .get("rigid_body_length")
        .and_then(parse_positive_quantity);
    let end_a_size = geometry.get("end_a_size").and_then(parse_positive_quantity);
    let end_b_size = geometry.get("end_b_size").and_then(parse_positive_quantity);
    let weight = geometry.get("weight").and_then(parse_positive_quantity);
    let center_of_gravity = geometry
        .get("center_of_gravity")
        .and_then(parse_finite_vector_quantity);
    if pipe_ref.is_empty()
        || end_a_reference.is_empty()
        || end_b_reference.is_empty()
        || stiffness_reference.is_empty()
        || source.is_empty()
        || body_length.is_none()
        || end_a_size.is_none()
        || end_b_size.is_none()
        || weight.is_none()
        || center_of_gravity.is_none()
    {
        checker.push(
            "OP-CREATE-RIGID-COMPONENT-GEOMETRY-INVALID",
            "blocking",
            format!("{} geometry requires a non-empty pipe ref, end references, stiffness-behavior reference, source reference, finite positive body length/end sizes/weight, and a finite center-of-gravity vector with an explicit unit.", component_kind_label(kind)),
            "Complete every explicit rigid-component geometry field; geometry and connectivity are never inferred from the viewport symbol.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if !referenced_pipe_is_incident(model, target_ref, kind, node, pipe_ref, checker) {
        return None;
    }
    let body_length = body_length.unwrap();
    let end_a_size = end_a_size.unwrap();
    let end_b_size = end_b_size.unwrap();
    let weight = weight.unwrap();
    let center_of_gravity = center_of_gravity.unwrap();
    let label = component_kind_label(kind);
    if !entered_quantity_has_dimension(
        &body_length,
        Dimension::Length,
        target_ref,
        &format!("{label} body length"),
        checker,
    ) || !entered_quantity_has_dimension(
        &end_a_size,
        Dimension::Length,
        target_ref,
        &format!("{label} end A size"),
        checker,
    ) || !entered_quantity_has_dimension(
        &end_b_size,
        Dimension::Length,
        target_ref,
        &format!("{label} end B size"),
        checker,
    ) || !entered_quantity_has_dimension(
        &weight,
        Dimension::Force,
        target_ref,
        &format!("{label} weight"),
        checker,
    ) {
        return None;
    }
    let center_unit_probe = EnteredQuantity {
        value: 1.0,
        unit: center_of_gravity.unit.clone(),
    };
    if !entered_quantity_has_dimension(
        &center_unit_probe,
        Dimension::Length,
        target_ref,
        &format!("{label} center of gravity"),
        checker,
    ) {
        return None;
    }
    // W-15 slice c (Design `eccentric-reducer-offset.md` §4): a reducer may be
    // created with an optional explicit offset vector; it is never defaulted,
    // and no other kind accepts one.
    let eccentric_offset = match geometry.get("eccentric_offset") {
        None => None,
        Some(value) => {
            let parsed = (kind == "reducer").then(|| parse_finite_vector_quantity(value)).flatten();
            let Some(offset) = parsed else {
                checker.push(
                    "OP-CREATE-RIGID-COMPONENT-GEOMETRY-INVALID",
                    "blocking",
                    format!("{label} eccentric_offset must be an explicit finite {{x, y, z, unit}} length vector on a reducer only."),
                    "Enter the reducer's offset as a vector with a length unit, or leave it out; no offset is defaulted.",
                    vec![target_ref.to_string()],
                );
                return None;
            };
            let probe = EnteredQuantity { value: 1.0, unit: offset.unit.clone() };
            if !entered_quantity_has_dimension(&probe, Dimension::Length, target_ref, &format!("{label} eccentric offset"), checker) {
                return None;
            }
            Some(offset)
        }
    };
    let mut created = serde_json::json!({
        "rigid_pipe_ref": pipe_ref,
        "rigid_body_length": { "value": body_length.value, "unit": body_length.unit },
        "end_a_size": { "value": end_a_size.value, "unit": end_a_size.unit },
        "end_b_size": { "value": end_b_size.value, "unit": end_b_size.unit },
        "weight": { "value": weight.value, "unit": weight.unit },
        "center_of_gravity": {
            "x": center_of_gravity.x,
            "y": center_of_gravity.y,
            "z": center_of_gravity.z,
            "unit": center_of_gravity.unit,
        },
        "connection_end_a_reference": end_a_reference,
        "connection_end_b_reference": end_b_reference,
        "stiffness_behavior_reference": stiffness_reference,
        "rigid_component_source_reference": source,
    });
    if let Some(offset) = eccentric_offset {
        created["eccentric_offset"] = serde_json::json!({ "x": offset.x, "y": offset.y, "z": offset.z, "unit": offset.unit });
    }
    Some(created)
}

#[allow(clippy::too_many_arguments)]
fn resolve_create_node(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<Value> {
    if object_type != "Node" || field_path != "nodes" {
        checker.schema_blocked = true;
        checker.push(
            "OP-CREATE-NODE-SHAPE-INVALID",
            "blocking",
            "Create-node intents must target object_type `Node` with field_path `nodes`."
                .to_string(),
            "Refresh the viewport create-node intent from the explicit node geometry form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    check_before("not_present", before, target_ref, field_path, checker);

    let stored_unit = value_at(model, &["project", "units", "length"]).and_then(Value::as_str);
    checker.unit_state = "passed";
    let Some(stored_unit) = stored_unit else {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-METADATA-MISSING",
            "blocking",
            "Project length unit metadata is missing; explicit node coordinates cannot be accepted.".to_string(),
            "Repair the model document's project.units.length metadata before creating nodes.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    if !unit_symbol_matches_dimension(stored_unit, Dimension::Length) {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Project length unit metadata `{stored_unit}` is not an accepted DEC-018 length unit."),
            "Repair the model document's project.units.length metadata before creating nodes.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if !unit_symbol_matches_dimension(unit, Dimension::Length) {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` is not an accepted DEC-018 length unit; project length metadata is `{stored_unit}`."),
            "Select an accepted length unit from the DEC-018 catalog; no hidden fallback unit is supplied.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != "length" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Create-node dimension `{dimension}` must be `length`."),
            "Emit create-node coordinates with explicit length dimension metadata.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if find_entity(model, "nodes", target_ref).is_some() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-ALREADY-EXISTS",
            "blocking",
            format!("Node `{target_ref}` already exists in the current model."),
            "Choose a new stable node id; create operations never overwrite existing entities.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    checker.reference_state = "passed";

    let Ok(payload) = serde_json::from_str::<Value>(after) else {
        checker.push(
            "OP-CREATE-NODE-PAYLOAD-INVALID",
            "blocking",
            "Create-node payload is not valid JSON.".to_string(),
            "Emit the explicit node geometry payload as JSON in change.after.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(record) = payload.as_object() else {
        checker.push(
            "OP-CREATE-NODE-PAYLOAD-INVALID",
            "blocking",
            "Create-node payload must be a JSON object.".to_string(),
            "Emit id, label, position, and provenance fields for the new node.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let id = record
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let label = record
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let provenance = record
        .get("provenance")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let position = record.get("position");
    let Some(position) = position.and_then(Value::as_object) else {
        checker.push(
            "OP-CREATE-NODE-PAYLOAD-INVALID",
            "blocking",
            "Create-node payload must include matching id, non-empty label, non-empty provenance, and position.".to_string(),
            "Refresh the viewport create-node intent from explicit user-entered node fields.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let x = position
        .get("x")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite());
    let y = position
        .get("y")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite());
    let z = position
        .get("z")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite());
    if id != target_ref
        || label.is_empty()
        || provenance.is_empty()
        || x.is_none()
        || y.is_none()
        || z.is_none()
    {
        checker.push(
            "OP-CREATE-NODE-PAYLOAD-INVALID",
            "blocking",
            "Create-node payload must include matching id, non-empty label, non-empty provenance, and finite numeric x/y/z coordinates.".to_string(),
            "Refresh the viewport create-node intent from explicit user-entered node fields.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let Some(x) = length_value_in_unit(
        x.unwrap(),
        unit,
        stored_unit,
        target_ref,
        "Node X coordinate",
        checker,
    ) else {
        return None;
    };
    let Some(y) = length_value_in_unit(
        y.unwrap(),
        unit,
        stored_unit,
        target_ref,
        "Node Y coordinate",
        checker,
    ) else {
        return None;
    };
    let Some(z) = length_value_in_unit(
        z.unwrap(),
        unit,
        stored_unit,
        target_ref,
        "Node Z coordinate",
        checker,
    ) else {
        return None;
    };

    Some(serde_json::json!({
        "id": id,
        "label": label,
        "position": { "x": x, "y": y, "z": z },
        "provenance": provenance,
    }))
}

#[allow(clippy::too_many_arguments)]
fn resolve_delete_node(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<String> {
    if object_type != "Node" || field_path != "nodes" {
        checker.schema_blocked = true;
        checker.push(
            "OP-DELETE-NODE-SHAPE-INVALID",
            "blocking",
            "Delete-node intents must target object_type `Node` with field_path `nodes`."
                .to_string(),
            "Refresh the node delete intent from the selected node row.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if after != "not_present" {
        checker.before_state = "blocked_stale";
        checker.push(
            "OP-DELETE-AFTER-VALUE-INVALID",
            "blocking",
            "Delete-node intents must use after-value `not_present`.".to_string(),
            "Re-queue the delete intent from the selected node row.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    checker.unit_state = "passed";
    if unit != "none" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` does not match stored unit `none` for node deletion."),
            "Delete node records with unit `none`; no unit conversion is performed.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != "dimensionless" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Delete-node dimension `{dimension}` must be `dimensionless`."),
            "Emit node deletion with dimensionless metadata.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let Some(node) = find_entity(model, "nodes", target_ref) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-NOT-FOUND",
            "blocking",
            format!("Node `{target_ref}` was not found in the current model."),
            "Select an existing node before deleting it.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let current_display = node_delete_display(node);
    if current_display.is_empty() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-NODE-PAYLOAD-INVALID",
            "blocking",
            format!("Node `{target_ref}` does not expose a valid deletion summary."),
            "Repair the model document before deleting node records.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let references = node_references(model, target_ref);
    if !references.is_empty() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-NODE-DELETE-REFERENCED",
            "blocking",
            format!(
                "Node `{target_ref}` is still referenced by model entities: {}.",
                references.join(", ")
            ),
            "Delete or retarget dependent pipes, supports, components, primitive loads, and pressure-region terminals before deleting the node.",
            std::iter::once(target_ref.to_string())
                .chain(references)
                .collect(),
        );
        return None;
    }
    checker.reference_state = "passed";
    check_before(&current_display, before, target_ref, field_path, checker);
    Some(target_ref.to_string())
}

#[allow(clippy::too_many_arguments)]
fn resolve_connect_pipe_run(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<Value> {
    if object_type != "Element" || field_path != "pipe_segments" {
        checker.schema_blocked = true;
        checker.push(
            "OP-CONNECT-PIPE-SHAPE-INVALID",
            "blocking",
            "Connect-pipe intents must target object_type `Element` with field_path `pipe_segments`.".to_string(),
            "Refresh the viewport connect-pipe intent from the explicit pipe connectivity form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    check_before("not_present", before, target_ref, field_path, checker);

    let stored_unit = value_at(model, &["project", "units", "length"]).and_then(Value::as_str);
    checker.unit_state = "passed";
    let Some(stored_unit) = stored_unit else {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-METADATA-MISSING",
            "blocking",
            "Project length unit metadata is missing; explicit pipe geometry cannot be accepted.".to_string(),
            "Repair the model document's project.units.length metadata before creating pipe segments.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    if !unit_symbol_matches_dimension(stored_unit, Dimension::Length) {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Project length unit metadata `{stored_unit}` is not an accepted DEC-018 length unit."),
            "Repair the model document's project.units.length metadata before creating pipe segments.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if !unit_symbol_matches_dimension(unit, Dimension::Length) {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` is not an accepted DEC-018 length unit; project length metadata is `{stored_unit}`."),
            "Select an accepted length unit from the DEC-018 catalog; no hidden fallback unit is supplied.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != "length" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Connect-pipe dimension `{dimension}` must be `length`."),
            "Emit pipe section geometry with explicit length dimension metadata.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if find_entity(model, "pipe_segments", target_ref).is_some() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-ALREADY-EXISTS",
            "blocking",
            format!("Pipe segment `{target_ref}` already exists in the current model."),
            "Choose a new stable pipe id; connect operations never overwrite existing entities.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let Ok(payload) = serde_json::from_str::<Value>(after) else {
        checker.push(
            "OP-CONNECT-PIPE-PAYLOAD-INVALID",
            "blocking",
            "Connect-pipe payload is not valid JSON.".to_string(),
            "Emit the explicit pipe connectivity payload as JSON in change.after.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(record) = payload.as_object() else {
        checker.push(
            "OP-CONNECT-PIPE-PAYLOAD-INVALID",
            "blocking",
            "Connect-pipe payload must be a JSON object.".to_string(),
            "Emit id, label, from, to, section, material, y_reference, and provenance fields for the new pipe segment.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    // Model document 0.9.0 (§4.1): connect_pipe_run's payload is unchanged; a pipe's
    // condition set is assigned by its own operation, never dropped here.
    if record.contains_key("condition_set_ref") {
        checker.push(
            "OP-CONNECT-PIPE-PAYLOAD-INVALID",
            "blocking",
            "Connect-pipe payload carries condition_set_ref; a pipe's condition set is assigned by its own operation, not by connect_pipe_run.".into(),
            "Connect the pipe without condition_set_ref.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    if record.contains_key("section_ref") {
        checker.push(
            "OP-CONNECT-PIPE-PAYLOAD-INVALID",
            "blocking",
            "Connect-pipe creates explicit local section inputs; use assign_section after creation to bind a shared section.".into(),
            "Create the pipe with local section inputs, then apply the explicit shared-section assignment.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let id = record
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let label = record
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let from = record
        .get("from")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let to = record
        .get("to")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let material = record
        .get("material")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let provenance = record
        .get("provenance")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let outside_diameter = dimensioned_quantity(
        record,
        &["section", "outside_diameter"],
        Dimension::Length,
        true,
    );
    let wall_thickness = dimensioned_quantity(
        record,
        &["section", "wall_thickness"],
        Dimension::Length,
        true,
    );
    let y_reference = vector_value(record, "y_reference");

    if id != target_ref
        || label.is_empty()
        || from.is_empty()
        || to.is_empty()
        || from == to
        || material.is_empty()
        || provenance.is_empty()
        || outside_diameter.is_none()
        || wall_thickness.is_none()
        || y_reference.is_none()
    {
        checker.push(
            "OP-CONNECT-PIPE-PAYLOAD-INVALID",
            "blocking",
            "Connect-pipe payload must include matching id, non-empty label/from/to/material/provenance, distinct endpoint nodes, positive OD/wall quantities in accepted DEC-018 length units, and a non-zero y_reference vector.".to_string(),
            "Refresh the viewport connect-pipe intent from explicit user-entered pipe fields.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let outside_diameter = outside_diameter.unwrap();
    let wall_thickness = wall_thickness.unwrap();
    let Some(outside_diameter_for_check) =
        quantity_value_in_unit(&outside_diameter, stored_unit, Dimension::Length)
    else {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            "Pipe outside-diameter unit could not be converted through the accepted DEC-018 length catalog.".to_string(),
            "Select an accepted length unit from the DEC-018 catalog.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(wall_thickness_for_check) =
        quantity_value_in_unit(&wall_thickness, stored_unit, Dimension::Length)
    else {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            "Pipe wall-thickness unit could not be converted through the accepted DEC-018 length catalog.".to_string(),
            "Select an accepted length unit from the DEC-018 catalog.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    if wall_thickness_for_check >= outside_diameter_for_check / 2.0 {
        checker.push(
            "OP-CONNECT-PIPE-PAYLOAD-INVALID",
            "blocking",
            "Connect-pipe wall thickness must be less than the outside-diameter radius."
                .to_string(),
            "Enter physically possible pipe section dimensions before connecting a pipe segment.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let incomplete_insulation = match rich_authoring::validate_pipe_section_inputs(&record["section"]) {
        Ok(incomplete) => incomplete,
        Err(error) => {
            checker.push(
                "OP-CONNECT-PIPE-PAYLOAD-INVALID",
                "blocking",
                error.message,
                "Supply supported explicit section quantities with accepted units and valid values.",
                vec![target_ref.to_string()],
            );
            return None;
        }
    };
    if find_entity(model, "nodes", from).is_none() || find_entity(model, "nodes", to).is_none() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-PIPE-ENDPOINT-NOT-FOUND",
            "blocking",
            format!("Pipe `{target_ref}` references endpoint nodes `{from}` and `{to}`, but at least one is absent from the current model."),
            "Create or select existing endpoint nodes before connecting a pipe segment.",
            vec![target_ref.to_string(), from.to_string(), to.to_string()],
        );
        return None;
    }
    if find_entity(model, "materials", material).is_none() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-PIPE-MATERIAL-NOT-FOUND",
            "blocking",
            format!("Pipe `{target_ref}` references material `{material}`, which is absent from the current model."),
            "Select an existing material before connecting a pipe segment.",
            vec![target_ref.to_string(), material.to_string()],
        );
        return None;
    }
    checker.reference_state = "passed";

    if incomplete_insulation {
        checker.push(
            "OP-MASS-NOT-SOLVE-READY",
            "warning",
            "Insulation mass requires both explicit thickness and density; no missing quantity is defaulted.".into(),
            "Supply the paired insulation quantity before solving.",
            vec![target_ref.to_string()],
        );
    }

    let (yrx, yry, yrz) = y_reference.unwrap();
    // O4 (DEL-07-02 `run-sheet-entry.md` §8): the kernel orientation predicate
    // reconnect applies as R6/R7, so a pipe the solve's frame constructor
    // would refuse is refused here, by name, when it is authored.
    if !connect_orientation(model, target_ref, from, to, stored_unit, [yrx, yry, yrz], checker) {
        return None;
    }
    Some(serde_json::json!({
        "id": id,
        "label": label,
        "from": from,
        "to": to,
        "section": record["section"].clone(),
        "material": material,
        "y_reference": { "x": yrx, "y": yry, "z": yrz },
        "provenance": provenance,
    }))
}

/// `connect_pipe_run`'s orientation check (O4): the shared kernel predicate
/// (`pipe_reconnect::kernel_orientation`) on the new pipe's chord `from` →
/// `to` and its `y_reference`. Codes are connect's siblings of reconnect's R6
/// and R7 (`OP-CONNECT-PIPE-*`, the connect vocabulary); the rule is one.
fn connect_orientation(
    model: &Value,
    target_ref: &str,
    from: &str,
    to: &str,
    unit: &str,
    y: [f64; 3],
    checker: &mut Checker,
) -> bool {
    let refs = vec![target_ref.to_string(), from.to_string(), to.to_string()];
    let position = |node: &str| {
        find_entity(model, "nodes", node)
            .ok_or(())
            .and_then(|record| geometry_operations::vector(&record["position"]).map_err(|_| ()))
    };
    let (Ok(from_at), Ok(to_at)) = (position(from), position(to)) else {
        checker.push(
            "OP-CONNECT-PIPE-GEOMETRY-DEGENERATE",
            "blocking",
            format!("Cannot connect {target_ref}: endpoint {from} or {to} has no explicit finite position {{x, y, z}}, so the pipe has no direction."),
            "Repair the endpoint node's position before connecting a pipe segment.",
            refs,
        );
        return false;
    };
    match pipe_reconnect::kernel_orientation(from_at, to_at, unit, Some(y)) {
        Ok(()) => true,
        Err(pipe_reconnect::OrientationFault::Chord(detail)) => {
            checker.push(
                "OP-CONNECT-PIPE-GEOMETRY-DEGENERATE",
                "blocking",
                format!("Cannot connect {target_ref}: the chord {from} -> {to} {detail}."),
                "Connect endpoint nodes at distinct finite positions.",
                refs,
            );
            false
        }
        Err(pipe_reconnect::OrientationFault::Orientation(error)) => {
            checker.push(
                "OP-CONNECT-PIPE-ORIENTATION-DEGENERATE",
                "blocking",
                format!(
                    "Cannot connect {target_ref}: the frame kernel refuses its y_reference ({}, {}, {}) for the chord {from} -> {to} ({error:?}); the local axes would not be an orthonormal right-handed basis within 1e-12.",
                    y[0], y[1], y[2]
                ),
                "Enter a y_reference that is not parallel to the pipe direction.",
                refs,
            );
            false
        }
    }
}

fn check_section_geometry(section: &Value, target_ref: &str, checker: &mut Checker) {
    let diameter = section
        .as_object()
        .and_then(|record| {
            dimensioned_quantity(
                record,
                &["properties", "outside_diameter"],
                Dimension::Length,
                true,
            )
        })
        .and_then(|q| quantity_value_in_unit(&q, "m", Dimension::Length));
    let wall = section
        .as_object()
        .and_then(|record| {
            dimensioned_quantity(
                record,
                &["properties", "wall_thickness"],
                Dimension::Length,
                true,
            )
        })
        .and_then(|q| quantity_value_in_unit(&q, "m", Dimension::Length));
    if section.get("section_type").and_then(Value::as_str) != Some("pipe")
        || !matches!((diameter, wall), (Some(d), Some(w)) if d.is_finite() && w.is_finite() && w > 0.0 && w < d / 2.0)
    {
        checker.push("OP-SECTION-GEOMETRY-INVALID", "blocking", format!("Section `{target_ref}` requires type pipe and accepted length quantities with 0 < wall < outside diameter / 2."), "Correct the section type and geometry before applying the edit.", vec![target_ref.to_string()]);
    }
}

/// Visit semantic reference slots throughout the document, including canonical
/// Reference records and dependency arrays. Human labels and prose are not refs.
fn entity_reference_paths(
    value: &Value,
    ids: &[String],
    path: &str,
    reference_slot: bool,
    found: &mut Vec<String>,
) {
    match value {
        Value::String(id) if reference_slot && ids.contains(id) => found.push(path.to_string()),
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                entity_reference_paths(
                    item,
                    ids,
                    &format!("{path}[{index}]"),
                    reference_slot,
                    found,
                );
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                // W-13 §6: tags, notes and provenance records are annotations,
                // never references.
                if model_data_authoring::ANNOTATION_MEMBERS.contains(&key.as_str()) {
                    continue;
                }
                let is_ref = (key == "id" && (reference_slot || map.contains_key("object_type")))
                    || key == "ref"
                    || key.ends_with("_ref")
                    || key.ends_with("_refs")
                    || matches!(
                        key.as_str(),
                        "material" | "section" | "component" | "required_input_refs"
                    );
                entity_reference_paths(item, ids, &format!("{path}.{key}"), is_ref, found);
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_delete_entity(
    model: &Value,
    change_kind: &str,
    object_type: &str,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    checker: &mut Checker,
) -> Option<&'static str> {
    let (expected_type, collection) = match change_kind {
        "delete_material" => ("Material", "materials"),
        "delete_section" => ("Section", "sections"),
        "delete_component" => ("Component", "components"),
        _ => unreachable!(),
    };
    if object_type != expected_type || field_path != collection || after != "deleted" {
        checker.schema_blocked = true;
        checker.push("OP-DELETE-ENTITY-SHAPE-INVALID", "blocking", format!("{change_kind} requires {expected_type}, field_path {collection}, and after deleted."), "Refresh the structured delete intent.", vec![target_ref.to_string()]);
        return None;
    }
    if unit != "none" || dimension != "dimensionless" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-DELETE-ENTITY-UNIT-INVALID",
            "blocking",
            "Entity deletion requires none/dimensionless metadata.".to_string(),
            "Refresh the structured delete intent.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    checker.unit_state = "passed";
    let records = model.get(collection).and_then(Value::as_array);
    let matches = records
        .map(|rows| {
            rows.iter()
                .filter(|row| row.get("id").and_then(Value::as_str) == Some(target_ref))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if matches.len() != 1 {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-NOT-FOUND",
            "blocking",
            format!("Deletion requires exactly one `{target_ref}` in {collection}."),
            "Refresh or repair the model record IDs.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let record = matches[0];
    check_before(
        &canonical_json(record),
        before,
        target_ref,
        field_path,
        checker,
    );
    let mut ids = vec![target_ref.to_string()];
    if collection == "materials" {
        if let Some(points) = record.get("temperature_points").and_then(Value::as_array) {
            ids.extend(
                points
                    .iter()
                    .filter_map(|p| p.get("id").and_then(Value::as_str).map(str::to_string)),
            );
        }
    }
    let mut remainder = model.clone();
    remainder
        .get_mut(collection)
        .and_then(Value::as_array_mut)
        .unwrap()
        .retain(|row| row.get("id").and_then(Value::as_str) != Some(target_ref));
    // W-13 §3.3, §6: naming an entity in a line, assumption, constraint,
    // equipment interface or rule-pack reference never blocks its deletion;
    // a missing subject is the document validator's warning.
    if let Some(root) = remainder.as_object_mut() {
        for slot in model_data_authoring::MODEL_DATA_COLLECTIONS {
            root.remove(slot);
        }
    }
    let mut references = Vec::new();
    entity_reference_paths(&remainder, &ids, "$", false, &mut references);
    if !references.is_empty() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-ENTITY-DELETE-REFERENCED",
            "blocking",
            format!(
                "`{target_ref}` or its owned records remain referenced at {}.",
                references.join(", ")
            ),
            "Remove or retarget dependents first; deletion never cascades.",
            references,
        );
        return None;
    }
    checker.reference_state = "passed";
    Some(collection)
}

#[allow(clippy::too_many_arguments)]
fn resolve_delete_pipe_run(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<String> {
    if object_type != "Element" || field_path != "pipe_segments" {
        checker.schema_blocked = true;
        checker.push(
            "OP-DELETE-PIPE-SHAPE-INVALID",
            "blocking",
            "Delete-pipe intents must target object_type `Element` with field_path `pipe_segments`."
                .to_string(),
            "Refresh the pipe delete intent from the selected pipe segment row.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if after != "not_present" {
        checker.before_state = "blocked_stale";
        checker.push(
            "OP-DELETE-AFTER-VALUE-INVALID",
            "blocking",
            "Delete-pipe intents must use after-value `not_present`.".to_string(),
            "Re-queue the delete intent from the selected pipe segment row.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    checker.unit_state = "passed";
    if unit != "none" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` does not match stored unit `none` for pipe deletion."),
            "Delete pipe records with unit `none`; no unit conversion is performed.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != "dimensionless" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Delete-pipe dimension `{dimension}` must be `dimensionless`."),
            "Emit pipe deletion with dimensionless metadata.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let Some(pipe) = find_entity(model, "pipe_segments", target_ref) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-NOT-FOUND",
            "blocking",
            format!("Pipe segment `{target_ref}` was not found in the current model."),
            "Select an existing pipe segment before deleting it.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let current_display = pipe_delete_display(pipe);
    if current_display.is_empty() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-PIPE-PAYLOAD-INVALID",
            "blocking",
            format!("Pipe segment `{target_ref}` does not expose a valid deletion summary."),
            "Repair the model document before deleting pipe records.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let mut references = pipe_primitive_load_references(model, target_ref);
    references.extend(load_state_authoring::pipe_references(model, target_ref));
    // W-10 §7: every other record naming the pipe (components, wind exposure
    // and any other slot) refuses too; deletion never cascades. Hits at the
    // slots the two checks above report are not repeated.
    let dependents = pipe_reconnect::delete_dependents(model, target_ref);
    if !dependents.is_empty() {
        checker.reference_state = "blocked";
        let named: Vec<String> = references
            .iter()
            .cloned()
            .chain(dependents.iter().map(|(owner, slot)| format!("{owner} ({slot})")))
            .collect();
        let mut affected = vec![target_ref.to_string()];
        affected.extend(references);
        let mut owners: Vec<String> = dependents.into_iter().map(|(owner, _)| owner).collect();
        owners.sort();
        owners.dedup();
        for owner in owners {
            if !affected.contains(&owner) {
                affected.push(owner);
            }
        }
        checker.push(
            "OP-PIPE-DELETE-REFERENCED",
            "blocking",
            format!("Pipe segment {target_ref} is still named by: {}.", named.join(", ")),
            "Remove or retarget each dependent first; deletion never cascades.",
            affected,
        );
        return None;
    }
    if !references.is_empty() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-PIPE-DELETE-REFERENCED",
            "blocking",
            format!(
                "Pipe segment `{target_ref}` is still referenced by loads, pressure regions, or nonlinear supports: {}.",
                references.join(", ")
            ),
            "Explicitly remove or retarget dependent primitive loads and pressure regions before deleting the pipe segment.",
            std::iter::once(target_ref.to_string())
                .chain(references)
                .collect(),
        );
        return None;
    }
    checker.reference_state = "passed";
    check_before(&current_display, before, target_ref, field_path, checker);
    Some(target_ref.to_string())
}

#[allow(clippy::too_many_arguments)]
fn resolve_create_section(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<Value> {
    if object_type != "Section" || field_path != "sections" {
        checker.schema_blocked = true;
        checker.push(
            "OP-CREATE-SECTION-SHAPE-INVALID",
            "blocking",
            "Create-section intents must target object_type `Section` with field_path `sections`."
                .to_string(),
            "Refresh the section creation intent from the explicit section authoring form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    check_before("not_present", before, target_ref, field_path, checker);

    let stored_unit = value_at(model, &["project", "units", "length"]).and_then(Value::as_str);
    checker.unit_state = "passed";
    let Some(stored_unit) = stored_unit else {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-METADATA-MISSING",
            "blocking",
            "Project length unit metadata is missing; explicit section geometry cannot be accepted.".to_string(),
            "Repair the model document's project.units.length metadata before creating sections.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    if !unit_symbol_matches_dimension(stored_unit, Dimension::Length) {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Project length unit metadata `{stored_unit}` is not an accepted DEC-018 length unit."),
            "Repair the model document's project.units.length metadata before creating sections.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if !unit_symbol_matches_dimension(unit, Dimension::Length) {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` is not an accepted DEC-018 length unit; project length metadata is `{stored_unit}`."),
            "Select an accepted length unit from the DEC-018 catalog; no hidden fallback unit is supplied.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != "length" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Create-section dimension `{dimension}` must be `length`."),
            "Emit section creation intents with length dimension metadata for OD and wall quantities.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if model.get("sections").is_some() && !model.get("sections").is_some_and(Value::is_array) {
        checker.reference_state = "blocked";
        checker.push(
            "OP-SECTION-COLLECTION-MISSING",
            "blocking",
            "Model document does not expose a sections array.".to_string(),
            "Repair the model document before creating sections.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if find_entity(model, "sections", target_ref).is_some() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-ALREADY-EXISTS",
            "blocking",
            format!("Section `{target_ref}` already exists in the current model."),
            "Choose a new stable section id; create operations never overwrite existing entities.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    checker.reference_state = "passed";

    let Ok(payload) = serde_json::from_str::<Value>(after) else {
        checker.push(
            "OP-CREATE-SECTION-PAYLOAD-INVALID",
            "blocking",
            "Create-section payload is not valid JSON.".to_string(),
            "Emit the explicit section payload as JSON in change.after.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(record) = payload.as_object() else {
        checker.push(
            "OP-CREATE-SECTION-PAYLOAD-INVALID",
            "blocking",
            "Create-section payload must be a JSON object.".to_string(),
            "Emit id, name, section_type, properties.outside_diameter, properties.wall_thickness, and provenance fields.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let id = record
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let name = record
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let section_type = record
        .get("section_type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let provenance = record
        .get("provenance")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let outside_diameter = dimensioned_quantity(
        record,
        &["properties", "outside_diameter"],
        Dimension::Length,
        true,
    );
    let wall_thickness = dimensioned_quantity(
        record,
        &["properties", "wall_thickness"],
        Dimension::Length,
        true,
    );
    if id != target_ref
        || name.is_empty()
        || section_type != "pipe"
        || provenance.is_empty()
        || outside_diameter.is_none()
        || wall_thickness.is_none()
    {
        checker.push(
            "OP-CREATE-SECTION-PAYLOAD-INVALID",
            "blocking",
            "Create-section payload must include matching id, non-empty name/provenance, section_type `pipe`, and positive OD/wall quantities in accepted DEC-018 length units.".to_string(),
            "Refresh the section creation intent from explicit user-entered section fields.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let outside_diameter = outside_diameter.unwrap();
    let wall_thickness = wall_thickness.unwrap();
    let Some(outside_diameter_for_check) =
        quantity_value_in_unit(&outside_diameter, stored_unit, Dimension::Length)
    else {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            "Outside-diameter unit could not be converted through the accepted DEC-018 length catalog.".to_string(),
            "Select an accepted length unit from the DEC-018 catalog.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(wall_thickness_for_check) =
        quantity_value_in_unit(&wall_thickness, stored_unit, Dimension::Length)
    else {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            "Wall-thickness unit could not be converted through the accepted DEC-018 length catalog.".to_string(),
            "Select an accepted length unit from the DEC-018 catalog.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    if wall_thickness_for_check >= outside_diameter_for_check / 2.0 {
        checker.push(
            "OP-CREATE-SECTION-PAYLOAD-INVALID",
            "blocking",
            "Create-section wall thickness must be less than the outside-diameter radius."
                .to_string(),
            "Enter physically possible pipe section dimensions before creating the section.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let mut section = serde_json::json!({
        "id": id,
        "name": name,
        "section_type": "pipe",
        "properties": {
            "outside_diameter": { "value": outside_diameter.value, "unit": outside_diameter.unit },
            "wall_thickness": { "value": wall_thickness.value, "unit": wall_thickness.unit }
        },
        "provenance": provenance,
    });
    // W-13 §3.5 / W-17 §2.5: structured provenance travels with the created
    // record; the document validator judges its members.
    if let Some(record) = record.get("provenance_record") {
        section["provenance_record"] = record.clone();
    }
    Some(section)
}

#[allow(clippy::too_many_arguments)]
fn resolve_create_material(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<Value> {
    if object_type != "Material" || field_path != "materials" {
        checker.schema_blocked = true;
        checker.push(
            "OP-CREATE-MATERIAL-SHAPE-INVALID",
            "blocking",
            "Create-material intents must target object_type `Material` with field_path `materials`.".to_string(),
            "Refresh the material creation intent from the explicit material authoring form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    check_before("not_present", before, target_ref, field_path, checker);

    let stored_stress_unit =
        value_at(model, &["project", "units", "pressure"]).and_then(Value::as_str);
    checker.unit_state = "passed";
    let Some(stored_stress_unit) = stored_stress_unit else {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-METADATA-MISSING",
            "blocking",
            "Project pressure/stress unit metadata is missing; explicit material moduli cannot be accepted.".to_string(),
            "Repair the model document's project.units.pressure metadata before creating materials.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    if !unit_symbol_matches_dimension(stored_stress_unit, Dimension::Stress) {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Project pressure/stress unit metadata `{stored_stress_unit}` is not an accepted DEC-018 stress unit."),
            "Repair the model document's project.units.pressure metadata before creating materials.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if !unit_symbol_matches_dimension(unit, Dimension::Stress) {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` is not an accepted DEC-018 stress unit; project stress metadata is `{stored_stress_unit}`."),
            "Select an accepted stress unit from the DEC-018 catalog; no hidden fallback unit is supplied.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != "stress" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Create-material dimension `{dimension}` must be `stress`."),
            "Emit material creation intents with stress dimension metadata for modulus quantities.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if model.get("materials").is_some() && !model.get("materials").is_some_and(Value::is_array) {
        checker.reference_state = "blocked";
        checker.push(
            "OP-MATERIAL-COLLECTION-MISSING",
            "blocking",
            "Model document does not expose a materials array.".to_string(),
            "Repair the model document before creating materials.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if find_entity(model, "materials", target_ref).is_some() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-ALREADY-EXISTS",
            "blocking",
            format!("Material `{target_ref}` already exists in the current model."),
            "Choose a new stable material id; create operations never overwrite existing entities.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    checker.reference_state = "passed";

    let Ok(payload) = serde_json::from_str::<Value>(after) else {
        checker.push(
            "OP-CREATE-MATERIAL-PAYLOAD-INVALID",
            "blocking",
            "Create-material payload is not valid JSON.".to_string(),
            "Emit the explicit material payload as JSON in change.after.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(record) = payload.as_object() else {
        checker.push(
            "OP-CREATE-MATERIAL-PAYLOAD-INVALID",
            "blocking",
            "Create-material payload must be a JSON object.".to_string(),
            "Emit id, label, elastic_modulus, shear_modulus, optional thermal_expansion_coefficient, and provenance fields.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let id = record
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let label = record
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let provenance = record
        .get("provenance")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let elastic_modulus =
        dimensioned_quantity(record, &["elastic_modulus"], Dimension::Stress, true);
    let shear_modulus = dimensioned_quantity(record, &["shear_modulus"], Dimension::Stress, true);
    let exact_material = record.contains_key("constitutive_basis") || record.contains_key("poisson_ratio");
    if exact_material {
        // The structured provenance record is the document validator's to
        // judge; the constitutive check sees the material members only.
        let mut constitutive = payload.clone();
        if let Some(map) = constitutive.as_object_mut() {
            map.remove("provenance_record");
        }
        if let Err(error) = pressure_authoring::validate_create_material(&constitutive) {
            checker.push(error.code, "blocking", error.message, "Supply explicit E/nu constitutive inputs.", vec![target_ref.to_string()]);
            return None;
        }
    }
    if id != target_ref
        || label.is_empty()
        || provenance.is_empty()
        || elastic_modulus.is_none()
        || (!exact_material && shear_modulus.is_none())
    {
        checker.push(
            "OP-CREATE-MATERIAL-PAYLOAD-INVALID",
            "blocking",
            "Create-material payload must include matching id, non-empty label/provenance, and positive elastic/shear modulus quantities in accepted DEC-018 stress units.".to_string(),
            "Refresh the material creation intent from explicit user-entered material fields.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let elastic_modulus = elastic_modulus.unwrap();
    let mut material = serde_json::json!({
        "id": id,
        "label": label,
        "elastic_modulus": { "value": elastic_modulus.value, "unit": elastic_modulus.unit },
        "provenance": provenance,
    });
    if let Some(g) = shear_modulus { material["shear_modulus"] = serde_json::json!({"value":g.value,"unit":g.unit}); }
    if exact_material {
        material["constitutive_basis"] = payload["constitutive_basis"].clone();
        material["poisson_ratio"] = payload["poisson_ratio"].clone();
    }
    if record.get("thermal_expansion_coefficient").is_some() {
        let Some(stored_temperature_unit) =
            value_at(model, &["project", "units", "temperature"]).and_then(Value::as_str)
        else {
            checker.unit_state = "blocked";
            checker.push(
                "OP-UNIT-METADATA-MISSING",
                "blocking",
                "Project temperature unit metadata is missing; thermal expansion cannot be accepted.".to_string(),
                "Repair the model document's project.units.temperature metadata before creating thermal expansion quantities.",
                vec![target_ref.to_string()],
            );
            return None;
        };
        if !unit_symbol_matches_dimension(stored_temperature_unit, Dimension::Temperature) {
            checker.unit_state = "blocked";
            checker.push(
                "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
                "blocking",
                format!("Project temperature unit metadata `{stored_temperature_unit}` is not an accepted DEC-018 temperature unit."),
                "Repair the model document's project.units.temperature metadata before creating thermal expansion quantities.",
                vec![target_ref.to_string()],
            );
            return None;
        }
        let expected_thermal_unit = format!("1/{stored_temperature_unit}");
        let Some(thermal) = dimensioned_quantity_any_sign(
            record,
            &["thermal_expansion_coefficient"],
            Dimension::ThermalExpansionCoefficient,
        ) else {
            checker.push(
                "OP-CREATE-MATERIAL-PAYLOAD-INVALID",
                "blocking",
                format!("Thermal expansion must be a finite quantity in an accepted DEC-018 thermal-expansion unit; project reciprocal temperature metadata is `{expected_thermal_unit}`."),
                "Select an accepted thermal-expansion coefficient unit, or omit the coefficient.",
                vec![target_ref.to_string()],
            );
            return None;
        };
        material["thermal_expansion_coefficient"] = serde_json::json!({
            "value": thermal.value,
            "unit": thermal.unit,
        });
    }
    // W-13 §3.5 / W-17 §2.5: structured provenance travels with the created
    // record; the document validator judges its members.
    if let Some(record) = record.get("provenance_record") {
        material["provenance_record"] = record.clone();
    }

    Some(material)
}

#[allow(clippy::too_many_arguments)]
fn resolve_create_support(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
    boundary_context: Option<&boundary_association::ValidatedBoundaryBatch>,
) -> Option<Value> {
    if object_type != "Support" || field_path != "supports" {
        checker.schema_blocked = true;
        checker.push(
            "OP-CREATE-SUPPORT-SHAPE-INVALID",
            "blocking",
            "Create-support intents must target object_type `Support` with field_path `supports`."
                .to_string(),
            "Refresh the support creation intent from the explicit support authoring form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    check_before("not_present", before, target_ref, field_path, checker);

    checker.unit_state = "passed";
    let support_create_is_dimensionless = unit == "none" && dimension == "dimensionless";
    let support_create_has_stiffness_unit = dimension == "linear_stiffness"
        && unit_symbol_matches_dimension(unit, Dimension::LinearStiffness);
    if !support_create_is_dimensionless && !support_create_has_stiffness_unit {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` and dimension `{dimension}` do not match dimensionless support creation or accepted DEC-018 linear stiffness entry."),
            "Create bare support records with unit `none`, or include a positive linear_stiffness quantity with an accepted DEC-018 stiffness unit.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if !model.get("supports").is_some_and(Value::is_array) {
        checker.reference_state = "blocked";
        checker.push(
            "OP-SUPPORT-COLLECTION-MISSING",
            "blocking",
            "Model document does not expose a supports array.".to_string(),
            "Repair the model document before creating supports.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if find_entity(model, "supports", target_ref).is_some() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-ALREADY-EXISTS",
            "blocking",
            format!("Support `{target_ref}` already exists in the current model."),
            "Choose a new stable support id; create operations never overwrite existing entities.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let Ok(payload) = serde_json::from_str::<Value>(after) else {
        checker.push(
            "OP-CREATE-SUPPORT-PAYLOAD-INVALID",
            "blocking",
            "Create-support payload is not valid JSON.".to_string(),
            "Emit the explicit support payload as JSON in change.after.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(record) = payload.as_object() else {
        checker.push(
            "OP-CREATE-SUPPORT-PAYLOAD-INVALID",
            "blocking",
            "Create-support payload must be a JSON object.".to_string(),
            "Emit id, label, node, restraints, and provenance fields for the new support.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let id = record
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let label = record
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let node = record
        .get("node")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let provenance = record
        .get("provenance")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let Some(raw_restraints) = record.get("restraints").and_then(Value::as_array) else {
        checker.push(
            "OP-CREATE-SUPPORT-PAYLOAD-INVALID",
            "blocking",
            "Create-support payload must include a restraints string array.".to_string(),
            "Refresh the support creation intent from explicit user-entered restraint tokens.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    if record.get("properties").is_some() && !record.get("properties").is_some_and(Value::is_object)
    {
        checker.push(
            "OP-CREATE-SUPPORT-PAYLOAD-INVALID",
            "blocking",
            "Create-support properties payload must be an object when supplied.".to_string(),
            "Refresh the support creation intent from explicit user-entered support fields.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let unknown_properties = record
        .get("properties")
        .and_then(Value::as_object)
        .is_some_and(|properties| {
            properties.keys().any(|key| key != "linear_stiffness")
                || properties
                    .get("linear_stiffness")
                    .and_then(Value::as_object)
                    .is_some_and(|quantity| {
                        quantity.keys().any(|key| key != "value" && key != "unit")
                    })
        });
    if raw_restraints.iter().any(|value| !value.is_string()) || unknown_properties {
        checker.push("OP-CREATE-SUPPORT-PAYLOAD-INVALID", "blocking", "Support restraints must all be strings; properties accepts only linear_stiffness with value/unit.".into(), "Remove unsupported input members instead of relying on dropped data.", vec![target_ref.to_string()]);
        return None;
    }
    let stiffness_present = value_in_object(record, &["properties", "linear_stiffness"]).is_some();
    let linear_stiffness = if stiffness_present {
        match dimensioned_quantity(
            record,
            &["properties", "linear_stiffness"],
            Dimension::LinearStiffness,
            true,
        ) {
            Some(quantity) => Some(quantity),
            None => {
                checker.unit_state = "blocked";
                checker.push(
                    "OP-CREATE-SUPPORT-PAYLOAD-INVALID",
                    "blocking",
                    "Create-support linear_stiffness must be a positive quantity with an accepted DEC-018 stiffness unit.".to_string(),
                    "Select an accepted linear stiffness unit and enter a positive stiffness value.",
                    vec![target_ref.to_string()],
                );
                return None;
            }
        }
    } else {
        None
    };
    if linear_stiffness.is_some() && !support_create_has_stiffness_unit {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-MISMATCH",
            "blocking",
            "Create-support payload includes linear_stiffness but the intent metadata is not dimension `linear_stiffness` with its entered unit.".to_string(),
            "Refresh the support creation intent from the support stiffness controls.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if linear_stiffness.is_none() && !support_create_is_dimensionless {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-MISMATCH",
            "blocking",
            "Create-support intent declares stiffness metadata but the payload has no linear_stiffness quantity.".to_string(),
            "Either enter support stiffness or create the support as dimensionless restraint data.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    // A variable spring hanger acts through its explicit stiffness DOF and a nonlinear
    // support through its own DOF, not a rigid row, so an actually empty restraint list is
    // their authored form (RS-VS1, SH-140, RS-LO1).
    let empty_admitted = raw_restraints.is_empty() && support_admits_empty_restraints(&payload);
    let restraints = normalize_restraint_tokens(
        raw_restraints
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        empty_admitted,
        target_ref,
        checker,
    )?;
    if id != target_ref || label.is_empty() || node.is_empty() || provenance.is_empty() {
        checker.push(
            "OP-CREATE-SUPPORT-PAYLOAD-INVALID",
            "blocking",
            "Create-support payload must include matching id and non-empty label/node/provenance fields.".to_string(),
            "Refresh the support creation intent from explicit user-entered support fields.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if find_entity(model, "nodes", node).is_none() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-SUPPORT-NODE-NOT-FOUND",
            "blocking",
            format!("Support `{target_ref}` references node `{node}`, which is absent from the current model."),
            "Create or select an existing node before creating a support.",
            vec![target_ref.to_string(), node.to_string()],
        );
        return None;
    }
    checker.reference_state = "passed";

    let mut support = serde_json::json!({
        "id": id,
        "label": label,
        "node": node,
        "restraints": restraints,
        "provenance": provenance,
    });
    if let Some(quantity) = linear_stiffness {
        support["properties"] = serde_json::json!({
            "linear_stiffness": { "value": quantity.value, "unit": quantity.unit }
        });
    }
    if let Err(error) = boundary_association::validate_create(model, &payload, boundary_context) {
        checker.push(error.code, "blocking", error.message, "Correct the explicit boundary association/member or use one validated new-group batch.", vec![target_ref.to_string()]);
        return None;
    }

    // Rich fields use exactly the same validator as explicit configuration replacement.
    for key in [
        "family",
        "stiffness",
        "hanger",
        "nonlinear",
        "boundary_association",
        "provenance_record",
        "direction",
    ] {
        if let Some(value) = record.get(key) {
            support[key] = value.clone();
        }
    }
    if let Some(key) = record.keys().find(|key| {
        ![
            "id",
            "label",
            "node",
            "restraints",
            "provenance",
            "properties",
            "family",
            "stiffness",
            "hanger",
            "nonlinear",
            "boundary_association",
            "provenance_record",
            "direction",
        ]
        .contains(&key.as_str())
    }) {
        checker.push(
            "OP-CREATE-SUPPORT-PAYLOAD-INVALID",
            "blocking",
            format!("Unsupported support field {key}."),
            "Use supported explicit support fields.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if let Err(error) = rich_authoring::validate_support_configuration(model, &support) {
        checker.push(
            error.code,
            "blocking",
            error.message,
            "Correct explicit support quantities and references.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    // R-6/R-7 S-K1 (DEL-04-03 Work `skew-restraints.md` §9, §11.1 AP-1, §11.2): `direction`
    // is written exactly as entered (never normalized). On the record as it will be
    // written, the document validator's own record rules (§2.2 item 1) decide first;
    // only for a record they admit does the shared PP gate refuse a skewed vector by name
    // on a document with a pressure contract (item 2) or outside §4.2's range (item 4).
    let written = if record.contains_key("boundary_association") { &payload } else { &support };
    if written.get("direction").is_some() {
        if let Some((code, message)) =
            pp_members::skew_record_refusal_json(written, condition_set_authoring::has_pressure_contract(model))
        {
            checker.push(
                code,
                "blocking",
                message,
                "Author the support with an admissible direction, or without one on the exact route.",
                vec![target_ref.to_string()],
            );
            return None;
        }
    }
    // Associated canonical members retain exact accepted source strings and order;
    // the private token checks the original payload, not a lossy projection.
    if record.contains_key("boundary_association") {
        return Some(payload);
    }
    Some(support)
}

#[allow(clippy::too_many_arguments)]
fn resolve_create_load_case(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<Value> {
    if object_type != "Load" || field_path != "load_cases" {
        checker.schema_blocked = true;
        checker.push(
            "OP-CREATE-LOAD-CASE-SHAPE-INVALID",
            "blocking",
            "Create-load-case intents must target object_type `Load` with field_path `load_cases`."
                .to_string(),
            "Refresh the load-case creation intent from the explicit Load Cases manager form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    check_before("not_present", before, target_ref, field_path, checker);

    checker.unit_state = "passed";
    if unit != "none" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` does not match stored unit `none` for load-case creation."),
            "Create load-case records with unit `none`; primitive-load quantities are authored separately.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != "dimensionless" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Create-load-case dimension `{dimension}` must be `dimensionless`."),
            "Emit load-case metadata with dimensionless metadata; primitive-load quantities are authored separately.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if find_entity(model, "load_cases", target_ref).is_some() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-ALREADY-EXISTS",
            "blocking",
            format!("Load case `{target_ref}` already exists in the current model."),
            "Choose a new stable load-case id; create operations never overwrite existing entities.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    checker.reference_state = "passed";

    let Ok(payload) = serde_json::from_str::<Value>(after) else {
        checker.push(
            "OP-CREATE-LOAD-CASE-PAYLOAD-INVALID",
            "blocking",
            "Create-load-case payload is not valid JSON.".to_string(),
            "Emit the explicit load-case metadata payload as JSON in change.after.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(record) = payload.as_object() else {
        checker.push(
            "OP-CREATE-LOAD-CASE-PAYLOAD-INVALID",
            "blocking",
            "Create-load-case payload must be a JSON object.".to_string(),
            "Emit id, label, kind, status, provenance, and empty primitive_loads fields for the new load case.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    // Model document 0.9.0 S3a (§11): a pressure-free use is admitted by the
    // condition-set operations' route admission and judged with them below.
    // DEL-05-01 REQ-014: a hydrostatic test_condition is authored on the exact
    // route only, and there admits the case's contents selection.
    if record.contains_key("test_condition") && !condition_set_authoring::has_pressure_contract(model) {
        refuse_interim_member(checker, target_ref, pp_hydrostatic::LOAD_CASE_TEST_CONDITION_PRESSURE_FREE,
            condition_set_authoring::pressure_free_test_message(target_ref));
        return None;
    }
    if let Some(using) = record.get("condition_use") {
        let refusals = condition_set_authoring::admit_case_use(model, target_ref, using, record.contains_key("test_condition"));
        if !refusals.is_empty() {
            for refusal in refusals {
                refuse_interim_member(checker, target_ref, refusal.code, refusal.message);
            }
            return None;
        }
    }

    let id = record
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let label = record
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let kind = record
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let status = record
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let provenance = record
        .get("provenance")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let primitive_loads_empty = match record.get("primitive_loads") {
        None => true,
        Some(value) => value.as_array().is_some_and(Vec::is_empty),
    };

    if id != target_ref
        || label.is_empty()
        || kind.is_empty()
        || status.is_empty()
        || provenance.is_empty()
        || !primitive_loads_empty
    {
        checker.push(
            "OP-CREATE-LOAD-CASE-PAYLOAD-INVALID",
            "blocking",
            "Create-load-case payload must include matching id, non-empty label/kind/status/provenance, and no primitive load records.".to_string(),
            "Create the load-case shell first; author primitive loads through explicit primitive-load operations.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let mut created = serde_json::json!({
        "id": id,
        "label": label,
        "kind": kind,
        "status": status,
        "provenance": provenance,
        "primitive_loads": []
    });
    if let Some(using) = record.get("condition_use") {
        created["condition_use"] = using.clone();
    }
    if let Some(test) = record.get("test_condition") {
        created["test_condition"] = test.clone();
    }
    if created.get("condition_use").is_some() || created.get("test_condition").is_some() {
        let mut candidate = model.clone();
        if apply_created_load_case(&mut candidate, &created) {
            condition_set_authoring::report_judgement(checker, model, condition_set_authoring::CREATE_LOAD_CASE, target_ref, &candidate);
        }
    }
    Some(created)
}

#[allow(clippy::too_many_arguments)]
fn resolve_delete_load_case(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<String> {
    if object_type != "Load" || field_path != "load_cases" {
        checker.schema_blocked = true;
        checker.push(
            "OP-DELETE-LOAD-CASE-SHAPE-INVALID",
            "blocking",
            "Delete-load-case intents must target object_type `Load` with field_path `load_cases`."
                .to_string(),
            "Refresh the load-case delete intent from the selected load-case row.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if after != "not_present" {
        checker.before_state = "blocked_stale";
        checker.push(
            "OP-DELETE-AFTER-VALUE-INVALID",
            "blocking",
            "Delete-load-case intents must use after-value `not_present`.".to_string(),
            "Re-queue the delete intent from the selected load-case row.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    checker.unit_state = "passed";
    if unit != "none" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` does not match stored unit `none` for load-case deletion."),
            "Delete load-case records with unit `none`; primitive-load quantities are nested records.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != "dimensionless" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Delete-load-case dimension `{dimension}` must be `dimensionless`."),
            "Emit load-case deletion with dimensionless metadata.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let Some(load_case) = find_entity(model, "load_cases", target_ref) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-NOT-FOUND",
            "blocking",
            format!("Load case `{target_ref}` was not found in the current model."),
            "Select an existing load case before deleting it.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(current_display) = load_case_delete_display(load_case) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-LOAD-CASE-PAYLOAD-INVALID",
            "blocking",
            format!("Load case `{target_ref}` is not a valid deletable load-case record."),
            "Repair the model document before deleting load cases.",
            vec![target_ref.to_string()],
        );
        return None;
    };

    let references = load_case_combination_references(model, target_ref);
    if !references.is_empty() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-LOAD-CASE-DELETE-REFERENCED",
            "blocking",
            format!(
                "Load case `{target_ref}` is still referenced by combinations: {}.",
                references.join(", ")
            ),
            "Delete or retarget dependent combination terms before deleting the load case.",
            std::iter::once(target_ref.to_string())
                .chain(references)
                .collect(),
        );
        return None;
    }
    // DEL-04-07: a case the pressure-elongation setting names
    // stays until the user removes it from the setting.
    if load_case_named_by_pressure_elongation(model, target_ref) {
        let setting = open_pipe_stress_product_physics::model_settings::PRESSURE_ELONGATION_CASES_PATH;
        checker.reference_state = "blocked";
        checker.push(
            "OP-LOAD-CASE-DELETE-REFERENCED",
            "blocking",
            format!("Load case `{target_ref}` is still named by {setting}."),
            "Remove the load case from the pressure-elongation setting's operating load cases, or switch pressure elongation off, before deleting the load case.",
            vec![target_ref.to_string(), setting.to_string()],
        );
        return None;
    }

    checker.reference_state = "passed";
    check_before(&current_display, before, target_ref, field_path, checker);
    Some(target_ref.to_string())
}

#[allow(clippy::too_many_arguments)]
fn resolve_create_primitive_load(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<(String, Value)> {
    if object_type != "Load" || field_path != "primitive_loads" {
        checker.schema_blocked = true;
        checker.push(
            "OP-CREATE-PRIMITIVE-LOAD-SHAPE-INVALID",
            "blocking",
            "Create-primitive-load intents must target object_type `Load` with field_path `primitive_loads`."
                .to_string(),
            "Refresh the primitive-load creation intent from the explicit Load Cases manager form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    check_before("not_present", before, target_ref, field_path, checker);

    if find_entity(model, "load_cases", target_ref).is_none() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-NOT-FOUND",
            "blocking",
            format!("Load case `{target_ref}` was not found in the current model."),
            "Create or select an existing load case before authoring primitive loads.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let Ok(payload) = serde_json::from_str::<Value>(after) else {
        checker.push(
            "OP-CREATE-PRIMITIVE-LOAD-PAYLOAD-INVALID",
            "blocking",
            "Create-primitive-load payload is not valid JSON.".to_string(),
            "Emit the explicit primitive-load payload as JSON in change.after.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(record) = payload.as_object() else {
        checker.push(
            "OP-CREATE-PRIMITIVE-LOAD-PAYLOAD-INVALID",
            "blocking",
            "Create-primitive-load payload must be a JSON object.".to_string(),
            "Emit id, category, node target, direction, magnitude, dimension, and provenance fields.",
            vec![target_ref.to_string()],
        );
        return None;
    };

    let id = record
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let category = record
        .get("category")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let direction = record
        .get("direction")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let provenance = record
        .get("provenance")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let payload_dimension = record
        .get("dimension")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let target_type = record
        .get("target")
        .and_then(Value::as_object)
        .and_then(|target| target.get("type"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let target_node = record
        .get("target")
        .and_then(Value::as_object)
        .and_then(|target| target.get("node"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let target_pipe = record
        .get("target")
        .and_then(Value::as_object)
        .and_then(|target| target.get("pipe"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let target_support = record
        .get("target")
        .and_then(Value::as_object)
        .and_then(|target| target.get("support"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let target_dof = record
        .get("target")
        .and_then(Value::as_object)
        .and_then(|target| target.get("dof"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let magnitude_value = record
        .get("magnitude")
        .and_then(Value::as_object)
        .and_then(|magnitude| magnitude.get("value"))
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite());
    let magnitude_unit = record
        .get("magnitude")
        .and_then(Value::as_object)
        .and_then(|magnitude| magnitude.get("unit"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();

    // U3 (D-2 A1): legacy pressure primitives are retired product-wide, zero
    // values included; the product refuses them (PRESSURE_MODEL_REAUTHOR_REQUIRED).
    // Pressure is authored only as exact pressure regions.
    if category == "pressure" {
        checker.push(
            "OP-PRESSURE-PRIMITIVE-RETIRED",
            "blocking",
            "Pressure primitive loads are retired, zero values included; the product refuses them (PRESSURE_MODEL_REAUTHOR_REQUIRED).".to_string(),
            &format!("Author pressure as exact pressure regions: on model {} select the 3.0.0/exact_pressure_v3 profile (shear_model timoshenko_annulus_energy_v1, the default, or euler_bernoulli) with an explicit section.corrosion_allowance on every pipe, then enter the load case's pressure_regions (an explicit [] for an unpressurized case).", open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION),
            vec![target_ref.to_string()],
        );
        return None;
    }
    if !matches!(
        category,
        "concentrated_force"
            | "distributed_force"
            | "concentrated_moment"
            | "thermal"
            | "imposed_displacement"
            | "weight"
    ) || (category == "weight" && target_type != "node")
    {
        checker.push(
            "OP-CREATE-PRIMITIVE-LOAD-PAYLOAD-INVALID",
            "blocking",
            "Create-primitive-load payload category must be `concentrated_force`, `distributed_force`, `concentrated_moment`, `thermal`, `imposed_displacement`, or a node-targeted `weight` force or moment.".to_string(),
            "Refresh the primitive-load creation intent from explicit user-entered primitive-load fields.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    // W-15 slice b: a node-targeted `weight` (a component's weight at its node)
    // is checked as a concentrated force, or as a concentrated moment about a
    // rotation axis, and stored under its authored category.
    let authored_category = category;
    let category = match (category, direction) {
        ("weight", "rotation_x" | "rotation_y" | "rotation_z") => "concentrated_moment",
        ("weight", _) => "concentrated_force",
        (category, _) => category,
    };

    let imposed_is_rotational =
        category == "imposed_displacement" && matches!(direction, "RX" | "RY" | "RZ");
    let expected_dimension = authored_primitive_magnitude_dimension(category, direction);
    let expected_dimension_enum = match Dimension::from_schema_value(expected_dimension) {
        Ok(dimension) => dimension,
        Err(error) => {
            checker.unit_state = "blocked";
            checker.push(
                "OP-UNIT-DIMENSION-UNKNOWN",
                "blocking",
                format!("Create-primitive-load dimension `{expected_dimension}` is not accepted by the DEC-018 catalog: {error}."),
                "Refresh the primitive-load creation intent from the governed dimension vocabulary.",
                vec![target_ref.to_string()],
            );
            return None;
        }
    };
    let stored_force_unit = value_at(model, &["project", "units", "force"]).and_then(Value::as_str);
    let stored_length_unit =
        value_at(model, &["project", "units", "length"]).and_then(Value::as_str);
    let stored_temperature_unit =
        value_at(model, &["project", "units", "temperature"]).and_then(Value::as_str);
    let stored_angle_unit = value_at(model, &["project", "units", "angle"]).and_then(Value::as_str);
    let requires_force_unit = matches!(
        category,
        "concentrated_force" | "distributed_force" | "concentrated_moment"
    );
    let requires_length_unit = matches!(category, "distributed_force" | "concentrated_moment")
        || (category == "imposed_displacement" && !imposed_is_rotational);
    let requires_angle_unit = category == "imposed_displacement" && imposed_is_rotational;
    checker.unit_state = "passed";
    if requires_force_unit && stored_force_unit.is_none() {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-METADATA-MISSING",
            "blocking",
            "Project force unit metadata is missing; primitive force loads cannot be accepted."
                .to_string(),
            "Repair the model document's project.units.force metadata before creating force loads.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if requires_length_unit && stored_length_unit.is_none() {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-METADATA-MISSING",
            "blocking",
            "Project length unit metadata is missing; distributed force, concentrated moment, or translational imposed displacement primitive loads cannot be accepted.".to_string(),
            "Repair the model document's project.units.length metadata before creating distributed loads, concentrated moments, or translational imposed displacements.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if category == "thermal" && stored_temperature_unit.is_none() {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-METADATA-MISSING",
            "blocking",
            "Project temperature unit metadata is missing; thermal primitive loads cannot be accepted.".to_string(),
            "Repair the model document's project.units.temperature metadata before creating thermal primitives.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if requires_angle_unit && stored_angle_unit.is_none() {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-METADATA-MISSING",
            "blocking",
            "Project angle unit metadata is missing; rotational imposed displacement primitives cannot be accepted.".to_string(),
            "Repair the model document's project.units.angle metadata before creating rotational imposed displacements.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let expected_unit = if category == "distributed_force" {
        format!(
            "{}/{}",
            stored_force_unit.unwrap_or(""),
            stored_length_unit.unwrap_or("")
        )
    } else if category == "concentrated_moment" {
        format!(
            "{}*{}",
            stored_force_unit.unwrap_or(""),
            stored_length_unit.unwrap_or("")
        )
    } else if category == "thermal" {
        stored_temperature_unit.unwrap_or("").to_string()
    } else if category == "imposed_displacement" && imposed_is_rotational {
        stored_angle_unit.unwrap_or("").to_string()
    } else if category == "imposed_displacement" {
        stored_length_unit.unwrap_or("").to_string()
    } else {
        stored_force_unit.unwrap_or("").to_string()
    };
    if !unit_symbol_matches_dimension(unit, expected_dimension_enum) {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` is not an accepted DEC-018 unit for primitive-load dimension `{expected_dimension}`; project unit basis is `{expected_unit}`."),
            "Select an accepted unit from the DEC-018 catalog; no hidden fallback unit is supplied.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != expected_dimension {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Create-primitive-load dimension `{dimension}` must be `{expected_dimension}` for category `{category}`."),
            "Emit primitive-load creation intents with dimension metadata that matches the selected primitive-load category.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let direction_valid = if category == "concentrated_moment" {
        matches!(direction, "rotation_x" | "rotation_y" | "rotation_z")
    } else if category == "imposed_displacement" {
        matches!(direction, "UX" | "UY" | "UZ" | "RX" | "RY" | "RZ")
    } else {
        matches!(direction, "global_x" | "global_y" | "global_z")
    };

    if id.is_empty()
        || !direction_valid
        || (category == "concentrated_force" && (target_type != "node" || target_node.is_empty()))
        || (category == "concentrated_moment" && (target_type != "node" || target_node.is_empty()))
        || (matches!(category, "distributed_force" | "thermal")
            && (target_type != "element" || target_pipe.is_empty()))
        || (category == "imposed_displacement"
            && (target_type != "support"
                || target_support.is_empty()
                || target_dof != direction
                || !matches!(direction, "UX" | "UY" | "UZ" | "RX" | "RY" | "RZ")))
        || magnitude_value.is_none()
        || magnitude_unit != unit
        || payload_dimension != expected_dimension
        || provenance.is_empty()
    {
        checker.push(
            "OP-CREATE-PRIMITIVE-LOAD-PAYLOAD-INVALID",
            "blocking",
            "Create-primitive-load payload must include non-empty id/provenance, a supported category with matching node, pipe, or support target, compatible direction, finite magnitude whose unit matches the intent unit, and matching dimension.".to_string(),
            "Refresh the primitive-load creation intent from explicit user-entered primitive-load fields.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if find_primitive_load(model, id).is_some() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-ALREADY-EXISTS",
            "blocking",
            format!("Primitive load `{id}` already exists in the current model."),
            "Choose a new stable primitive-load id; create operations never overwrite existing primitive loads.",
            vec![target_ref.to_string(), id.to_string()],
        );
        return None;
    }
    if category == "concentrated_force" && find_entity(model, "nodes", target_node).is_none() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-PRIMITIVE-LOAD-TARGET-NOT-FOUND",
            "blocking",
            format!("Primitive load `{id}` references node `{target_node}`, which is absent from the current model."),
            "Select an existing node target before authoring a concentrated force.",
            vec![target_ref.to_string(), target_node.to_string()],
        );
        return None;
    }
    if category == "concentrated_moment" && find_entity(model, "nodes", target_node).is_none() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-PRIMITIVE-LOAD-TARGET-NOT-FOUND",
            "blocking",
            format!("Primitive load `{id}` references node `{target_node}`, which is absent from the current model."),
            "Select an existing node target before authoring a concentrated moment.",
            vec![target_ref.to_string(), target_node.to_string()],
        );
        return None;
    }
    if matches!(category, "distributed_force" | "thermal")
        && find_entity(model, "pipe_segments", target_pipe).is_none()
    {
        checker.reference_state = "blocked";
        checker.push(
            "OP-PRIMITIVE-LOAD-TARGET-NOT-FOUND",
            "blocking",
            format!("Primitive load `{id}` references pipe `{target_pipe}`, which is absent from the current model."),
            "Select an existing pipe target before authoring an element-targeted primitive load.",
            vec![target_ref.to_string(), target_pipe.to_string()],
        );
        return None;
    }
    if category == "imposed_displacement"
        && find_entity(model, "supports", target_support).is_none()
    {
        checker.reference_state = "blocked";
        checker.push(
            "OP-PRIMITIVE-LOAD-TARGET-NOT-FOUND",
            "blocking",
            format!("Primitive load `{id}` references support `{target_support}`, which is absent from the current model."),
            "Select an existing support target before authoring an imposed displacement.",
            vec![target_ref.to_string(), target_support.to_string()],
        );
        return None;
    }
    checker.reference_state = "passed";

    let target = if category == "imposed_displacement" {
        serde_json::json!({ "type": "support", "support": target_support, "dof": target_dof })
    } else if matches!(category, "distributed_force" | "thermal") {
        serde_json::json!({ "type": "element", "pipe": target_pipe })
    } else {
        serde_json::json!({ "type": "node", "node": target_node })
    };

    Some((
        target_ref.to_string(),
        serde_json::json!({
            "id": id,
            "category": authored_category,
            "target": target,
            "direction": direction,
            "magnitude": { "value": magnitude_value.unwrap(), "unit": magnitude_unit },
            "dimension": expected_dimension,
            "provenance": provenance,
        }),
    ))
}

#[allow(clippy::too_many_arguments)]
use open_pipe_stress_product_physics::document_members as pp_members;
use open_pipe_stress_product_physics::operating_conditions as pp_conditions;
use open_pipe_stress_product_physics::hydrostatic as pp_hydrostatic;

/// Model document 0.9.0: authoring a member whose slice has not landed is refused by its
/// interim code (DEL-02-01 Design `model-document-0.9.0.md` §2.2, §2.4), never dropped.
fn refuse_interim_member(checker: &mut Checker, target_ref: &str, code: &'static str, message: String) {
    checker.push(code, "blocking", message, "Author the record without this member; documents carrying it still open, validate and edit.", vec![target_ref.to_string()]);
}

/// §2.2 as RT-A5 leaves it: a declared difference basis is authored on the pressure-free
/// route (its gates are G-1 and G-2 at the solve), and refused by name on a document with a
/// pressure contract (`…_DIFFERENCE_BASIS_EXACT_UNSUPPORTED`); a `minuend_final` subtrahend
/// support state is authored on the pressure-free route (operating-case §7); `own` behaves
/// as absence. The unsigned bases and combination operands are authored
/// since the RT-A4 wiring (absolute-sum-srss §2); the document validator judges the
/// result (an unknown or misplaced member, unknown operands, cycles and a difference
/// basis naming a combination).
fn refuse_unauthored_combination_members(model: &Value, record: &serde_json::Map<String, Value>, target_ref: &str, checker: &mut Checker) -> bool {
    let exact = model.get("pressure_contract").is_some_and(|contract| !contract.is_null());
    let refusal = if record.contains_key("difference_basis") && exact {
        Some((pp_members::LOAD_COMBINATION_DIFFERENCE_BASIS_EXACT_UNSUPPORTED, "A combination's difference_basis is refused on a document with a pressure contract; the exact route's operating comparison is not built."))
    } else {
        None
    };
    let Some((code, message)) = refusal else { return false };
    refuse_interim_member(checker, target_ref, code, message.into());
    true
}

/// The declared-comparison members of a create payload, written as authored (never
/// dropped), so the document validator names any unknown or misplaced value.
fn carry_declared_members(record: &serde_json::Map<String, Value>, created: Option<Value>) -> Option<Value> {
    let mut created = created?;
    for key in ["difference_basis", "subtrahend_support_state"] {
        if let (Some(value), Some(object)) = (record.get(key), created.as_object_mut()) {
            object.insert(key.to_string(), value.clone());
        }
    }
    Some(created)
}

fn resolve_create_combination(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<(Value, Option<usize>)> {
    // `combinations` creates a normalized record at the end; `combinations[i]` is the
    // restore form (the inverse of a delete): the payload is stored exactly as given,
    // at index i, after the same admission.
    let restore_index = combination_index_from_field_path(field_path);
    if object_type != "Combination" || (field_path != "combinations" && restore_index.is_none()) {
        checker.schema_blocked = true;
        checker.push(
            "OP-CREATE-COMBINATION-SHAPE-INVALID",
            "blocking",
            "Create-combination intents must target object_type `Combination` with field_path `combinations` (or `combinations[i]`, the restore form).".to_string(),
            "Refresh the combination creation intent from the explicit Load Cases manager form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    check_before("not_present", before, target_ref, field_path, checker);

    checker.unit_state = "passed";
    if unit != "none" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!(
                "Intent unit `{unit}` does not match stored unit `none` for combination creation."
            ),
            "Create combination records with unit `none`; term factors are dimensionless scalars.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != "dimensionless" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Create-combination dimension `{dimension}` must be `dimensionless`."),
            "Emit combination creation with dimensionless metadata.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if model.get("combinations").is_some()
        && !model.get("combinations").is_some_and(Value::is_array)
    {
        checker.reference_state = "blocked";
        checker.push(
            "OP-COMBINATION-COLLECTION-MISSING",
            "blocking",
            "Model document does not expose a combinations array.".to_string(),
            "Repair the model document before creating combinations.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if find_entity(model, "combinations", target_ref).is_some() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-ALREADY-EXISTS",
            "blocking",
            format!("Combination `{target_ref}` already exists in the current model."),
            "Choose a new stable combination id; create operations never overwrite existing entities.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let payload: Value = match serde_json::from_str(after) {
        Ok(payload) => payload,
        Err(_) => {
            checker.push(
                "OP-CREATE-COMBINATION-PAYLOAD-INVALID",
                "blocking",
                "Create-combination payload is not valid JSON.".to_string(),
                "Emit the explicit combination payload as JSON in change.after.",
                vec![target_ref.to_string()],
            );
            return None;
        }
    };
    let Some(record) = payload.as_object() else {
        checker.push(
            "OP-CREATE-COMBINATION-PAYLOAD-INVALID",
            "blocking",
            "Create-combination payload must be a JSON object.".to_string(),
            "Emit id, label, basis, terms, and provenance fields for the new combination.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    if refuse_unauthored_combination_members(model, record, target_ref, checker) {
        return None;
    }
    let id = record
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let label = record
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let basis = record
        .get("basis")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let provenance = record
        .get("provenance")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if id != target_ref || label.is_empty() || provenance.is_empty() {
        checker.push(
            "OP-CREATE-COMBINATION-PAYLOAD-INVALID",
            "blocking",
            "Create-combination payload must include matching id and non-empty label/provenance."
                .to_string(),
            "Refresh the combination creation intent from explicit user-entered combination fields.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if !COMBINATION_BASIS_CLOSED_SET.contains(&basis) {
        checker.push(
            "OP-COMBINATION-BASIS-UNSUPPORTED",
            "blocking",
            format!(
                "Combination basis `{basis}` is outside the explicit closed set `mechanics`, `result_state_subtraction`, `range_envelope`, `absolute_sum`, `srss`; code/rule and owner-basis combinations remain private/deferred."
            ),
            "Choose one of the closed-set bases in the Load Cases manager form.",
            vec![target_ref.to_string(), basis.to_string()],
        );
        return None;
    }

    let created = match basis {
        "result_state_subtraction" => resolve_create_subtraction_combination(
            model, record, target_ref, checker,
        )
        .map(|(minuend_id, subtrahend_id)| {
            serde_json::json!({
                "id": id,
                "label": label,
                "basis": basis,
                "minuend_id": minuend_id,
                "subtrahend_id": subtrahend_id,
                "terms": [],
                "provenance": provenance,
            })
        }),
        "range_envelope" => resolve_create_range_combination(model, record, target_ref, checker)
            .map(|(operand_ids, mode)| {
                serde_json::json!({
                    "id": id,
                    "label": label,
                    "basis": basis,
                    "operand_ids": operand_ids,
                    "mode": mode,
                    "terms": [],
                    "provenance": provenance,
                })
            }),
        _ => {
            resolve_create_mechanics_combination(model, record, basis, target_ref, checker).map(|terms| {
                serde_json::json!({
                    "id": id,
                    "label": label,
                    "basis": basis,
                    "terms": terms,
                    "provenance": provenance,
                })
            })
        }
    };
    let created = carry_declared_members(record, created)?;
    let Some(index) = restore_index else {
        return Some((created, None));
    };
    let count = model.get("combinations").and_then(Value::as_array).map_or(0, Vec::len);
    if index > count {
        checker.push(
            "OP-CREATE-COMBINATION-INDEX-INVALID",
            "blocking",
            format!("combinations has {count} records; a restored combination is placed at 0 to {count}."),
            "Restore the combination at the index its delete reported.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if record.get("id").and_then(Value::as_str) != Some(target_ref) {
        checker.push(
            "OP-CREATE-COMBINATION-PAYLOAD-INVALID",
            "blocking",
            format!("A restored combination's `id` must equal target.ref `{target_ref}` exactly."),
            "Restore the combination record exactly as it was stored.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    Some((payload, Some(index)))
}

fn combination_index_from_field_path(field_path: &str) -> Option<usize> {
    let digits = field_path.strip_prefix("combinations[")?.strip_suffix(']')?;
    if digits.is_empty() || !digits.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// Per-basis payload shape: blocks create payloads that carry fields
/// belonging to a different basis, so applied records always match exactly
/// one closed-set expression shape.
fn check_combination_payload_shape(
    record: &serde_json::Map<String, Value>,
    basis: &str,
    forbidden_fields: &[&str],
    target_ref: &str,
    checker: &mut Checker,
) -> Option<()> {
    let mut stray_fields = forbidden_fields
        .iter()
        .filter(|field| record.get(**field).is_some())
        .copied()
        .collect::<Vec<_>>();
    if record
        .get("terms")
        .is_some_and(|terms| !terms.as_array().is_some_and(Vec::is_empty))
        && !matches!(basis, "mechanics" | "absolute_sum" | "srss")
    {
        stray_fields.push("terms");
    }
    if stray_fields.is_empty() {
        return Some(());
    }
    checker.push(
        "OP-CREATE-COMBINATION-PAYLOAD-INVALID",
        "blocking",
        format!(
            "Create-combination payload for basis `{basis}` carries fields belonging to a different basis: {}.",
            stray_fields.join(", ")
        ),
        "Emit exactly the fields of the selected basis: mechanics, absolute_sum and srss = terms; result_state_subtraction = minuend_id + subtrahend_id; range_envelope = operand_ids + mode.",
        vec![target_ref.to_string()],
    );
    None
}

/// A subtraction's or envelope's operand names a load case, or a combination when no
/// load case has the id (absolute-sum-srss §2).
fn check_combination_operand_load_case(
    model: &Value,
    operand_ref: &str,
    target_ref: &str,
    checker: &mut Checker,
) -> Option<()> {
    if find_entity(model, "load_cases", operand_ref).is_none() && find_entity(model, "combinations", operand_ref).is_none() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-COMBINATION-OPERAND-LOAD-NOT-FOUND",
            "blocking",
            format!("Combination operand references load case `{operand_ref}`, which is absent from the current model (and names no combination)."),
            "Select existing load cases or combinations before creating a combination.",
            vec![target_ref.to_string(), operand_ref.to_string()],
        );
        return None;
    }
    Some(())
}

fn resolve_create_mechanics_combination(
    model: &Value,
    record: &serde_json::Map<String, Value>,
    basis: &str,
    target_ref: &str,
    checker: &mut Checker,
) -> Option<Vec<Value>> {
    check_combination_payload_shape(
        record,
        basis,
        &["minuend_id", "subtrahend_id", "operand_ids", "mode"],
        target_ref,
        checker,
    )?;
    let Some(term_payloads) = record.get("terms").and_then(Value::as_array) else {
        checker.push(
            "OP-CREATE-COMBINATION-PAYLOAD-INVALID",
            "blocking",
            "Create-combination payload must include at least one explicit term.".to_string(),
            "Refresh the combination creation intent from explicit user-entered combination fields.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    if term_payloads.is_empty() {
        checker.push(
            "OP-CREATE-COMBINATION-PAYLOAD-INVALID",
            "blocking",
            "Create-combination payload must include matching id, non-empty label/provenance, basis `mechanics`, `absolute_sum` or `srss`, and at least one explicit term.".to_string(),
            "Refresh the combination creation intent from explicit user-entered combination fields.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let mut terms = Vec::new();
    let mut seen_operands = std::collections::HashSet::new();
    for raw_term in term_payloads {
        let Some(term) = raw_term.as_object() else {
            checker.push(
                "OP-CREATE-COMBINATION-PAYLOAD-INVALID",
                "blocking",
                "Create-combination terms must be JSON objects.".to_string(),
                "Emit each term as { load_case, factor } or { combination, factor }.",
                vec![target_ref.to_string()],
            );
            return None;
        };
        let (term_value, _) = resolve_combination_term_payload(model, term, target_ref, &mut seen_operands, "its initial terms", checker)?;
        terms.push(term_value);
    }

    checker.reference_state = "passed";
    Some(terms)
}

/// One term payload of a terms-basis combination: exactly one of `load_case` and
/// `combination` (absolute-sum-srss §2), a finite factor, an existing operand of that
/// kind, and no operand repeated (a load case and a combination may share an id).
fn resolve_combination_term_payload(
    model: &Value,
    term: &serde_json::Map<String, Value>,
    target_ref: &str,
    seen_operands: &mut std::collections::HashSet<(bool, String)>,
    place: &str,
    checker: &mut Checker,
) -> Option<(Value, String)> {
    let text = |key: &str| term.get(key).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let (load_case, combination) = (text("load_case"), text("combination"));
    let factor = term.get("factor").and_then(Value::as_f64);
    let factor_is_finite = factor.map(f64::is_finite).unwrap_or(false);
    let names_combination = term.contains_key("combination");
    if names_combination == term.contains_key("load_case") || (load_case.is_empty() && combination.is_empty()) || !factor_is_finite {
        checker.push(
            "OP-CREATE-COMBINATION-PAYLOAD-INVALID",
            "blocking",
            "Create-combination terms must include exactly one of a load_case or a combination reference and a finite numeric factor.".to_string(),
            "Refresh the combination creation intent from explicit user-entered term fields.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let operand = if names_combination { combination } else { load_case };
    let kind = if names_combination { "combination" } else { "load case" };
    if !seen_operands.insert((names_combination, operand.clone())) {
        checker.push(
            "OP-COMBINATION-TERM-DUPLICATE",
            "blocking",
            format!("Combination `{target_ref}` repeats {kind} `{operand}` in {place}."),
            "Use one explicit factor per operand; duplicate operands are blocked.",
            vec![target_ref.to_string(), operand.clone()],
        );
        return None;
    }
    let collection = if names_combination { "combinations" } else { "load_cases" };
    if find_entity(model, collection, &operand).is_none() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-COMBINATION-TERM-LOAD-NOT-FOUND",
            "blocking",
            format!("Combination term references {kind} `{operand}`, which is absent from the current model."),
            "Select an existing load case or combination before creating a combination term.",
            vec![target_ref.to_string(), operand.clone()],
        );
        return None;
    }
    let key = if names_combination { "combination" } else { "load_case" };
    Some((serde_json::json!({ key: operand, "factor": factor.unwrap() }), operand))
}

fn resolve_create_subtraction_combination(
    model: &Value,
    record: &serde_json::Map<String, Value>,
    target_ref: &str,
    checker: &mut Checker,
) -> Option<(String, String)> {
    check_combination_payload_shape(
        record,
        "result_state_subtraction",
        &["operand_ids", "mode"],
        target_ref,
        checker,
    )?;
    let minuend_id = record
        .get("minuend_id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let subtrahend_id = record
        .get("subtrahend_id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if minuend_id.is_empty() || subtrahend_id.is_empty() {
        checker.push(
            "OP-CREATE-COMBINATION-PAYLOAD-INVALID",
            "blocking",
            "result_state_subtraction payloads must include explicit non-empty minuend_id and subtrahend_id load-case references.".to_string(),
            "Select a minuend and a subtrahend load case in the Load Cases manager form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if minuend_id == subtrahend_id {
        checker.push(
            "OP-COMBINATION-OPERAND-DUPLICATE",
            "blocking",
            format!("Combination `{target_ref}` subtracts load case `{minuend_id}` from itself; subtraction requires two distinct load cases."),
            "Select two distinct load cases; self-subtraction is blocked.",
            vec![target_ref.to_string(), minuend_id.to_string()],
        );
        return None;
    }
    check_combination_operand_load_case(model, minuend_id, target_ref, checker)?;
    check_combination_operand_load_case(model, subtrahend_id, target_ref, checker)?;
    checker.reference_state = "passed";
    Some((minuend_id.to_string(), subtrahend_id.to_string()))
}

fn resolve_create_range_combination(
    model: &Value,
    record: &serde_json::Map<String, Value>,
    target_ref: &str,
    checker: &mut Checker,
) -> Option<(Vec<String>, String)> {
    check_combination_payload_shape(
        record,
        "range_envelope",
        &["minuend_id", "subtrahend_id"],
        target_ref,
        checker,
    )?;
    let mode = record
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if !COMBINATION_RANGE_MODE_TOKENS.contains(&mode) {
        checker.push(
            "OP-COMBINATION-RANGE-MODE-UNKNOWN",
            "blocking",
            format!(
                "Range-envelope mode `{mode}` is outside the explicit closed set `min`, `max`, `min_abs`, `max_abs`."
            ),
            "Choose one of the closed-set range modes in the Load Cases manager form.",
            vec![target_ref.to_string(), mode.to_string()],
        );
        return None;
    }
    let operand_payloads = record
        .get("operand_ids")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut operand_ids = Vec::new();
    for operand in &operand_payloads {
        let operand_ref = operand.as_str().unwrap_or("").trim();
        if operand_ref.is_empty() {
            operand_ids.clear();
            break;
        }
        operand_ids.push(operand_ref.to_string());
    }
    if operand_ids.is_empty() {
        checker.push(
            "OP-CREATE-COMBINATION-PAYLOAD-INVALID",
            "blocking",
            "range_envelope payloads must include operand_ids as a non-empty array of explicit load-case references.".to_string(),
            "Select at least one operand load case in the Load Cases manager form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let mut seen_operands = std::collections::HashSet::new();
    for operand_ref in &operand_ids {
        if !seen_operands.insert(operand_ref.clone()) {
            checker.push(
                "OP-COMBINATION-OPERAND-DUPLICATE",
                "blocking",
                format!("Combination `{target_ref}` repeats load case `{operand_ref}` in its range-envelope operands."),
                "List each operand load case once; duplicate operands are blocked.",
                vec![target_ref.to_string(), operand_ref.to_string()],
            );
            return None;
        }
        check_combination_operand_load_case(model, operand_ref, target_ref, checker)?;
    }
    checker.reference_state = "passed";
    Some((operand_ids, mode.to_string()))
}

#[allow(clippy::too_many_arguments)]
fn resolve_create_combination_term(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<(String, Value, Option<usize>)> {
    // `terms` appends a normalized term; `terms.i` is the restore form (the inverse of
    // a term delete): the payload is stored exactly as given, at index i.
    let restore_index = combination_term_index_from_field_path(field_path);
    if object_type != "Combination" || (field_path != "terms" && restore_index.is_none()) {
        checker.schema_blocked = true;
        checker.push(
            "OP-CREATE-COMBINATION-TERM-SHAPE-INVALID",
            "blocking",
            "Create-combination-term intents must target object_type `Combination` with field_path `terms`.".to_string(),
            "Refresh the combination-term creation intent from the explicit Load Cases manager form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    check_before("not_present", before, target_ref, field_path, checker);

    checker.unit_state = "passed";
    if unit != "none" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` does not match stored unit `none` for combination term creation."),
            "Create combination terms with unit `none`; term factors are dimensionless scalars.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != "dimensionless" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Create-combination-term dimension `{dimension}` must be `dimensionless`."),
            "Emit combination-term factors with dimensionless metadata.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let Some(combination) = find_entity(model, "combinations", target_ref) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-NOT-FOUND",
            "blocking",
            format!("Combination `{target_ref}` was not found in the current model."),
            "Select an existing combination before creating a term.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let combination_basis = combination
        .get("basis")
        .and_then(Value::as_str)
        .unwrap_or("");
    if !matches!(combination_basis, "mechanics" | "absolute_sum" | "srss") {
        checker.push(
            "OP-COMBINATION-TERM-BASIS-UNSUPPORTED",
            "blocking",
            format!(
                "Combination `{target_ref}` has basis `{combination_basis}`; explicit terms belong to mechanics, absolute_sum and srss combinations only."
            ),
            "Subtraction and range-envelope combinations carry their own operand references; create a mechanics combination for factored terms.",
            vec![target_ref.to_string(), combination_basis.to_string()],
        );
        return None;
    }

    let payload: Value = match serde_json::from_str(after) {
        Ok(payload) => payload,
        Err(_) => {
            checker.push(
                "OP-CREATE-COMBINATION-TERM-PAYLOAD-INVALID",
                "blocking",
                "Create-combination-term payload is not valid JSON.".to_string(),
                "Emit the explicit combination-term payload as JSON in change.after.",
                vec![target_ref.to_string()],
            );
            return None;
        }
    };
    let Some(record) = payload.as_object() else {
        checker.push(
            "OP-CREATE-COMBINATION-TERM-PAYLOAD-INVALID",
            "blocking",
            "Create-combination-term payload must be a JSON object.".to_string(),
            "Emit load_case and factor fields for the new term.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    // absolute-sum-srss §2: a term may name a combination (exactly one of load_case and
    // combination); the document validator refuses a cycle in the result.
    if record.contains_key("combination") {
        let operand = record.get("combination").and_then(Value::as_str).unwrap_or("").trim();
        let factor = record.get("factor").and_then(Value::as_f64).filter(|f| f.is_finite());
        let (Some(factor), false, false) = (factor, operand.is_empty(), record.contains_key("load_case")) else {
            checker.push(
                "OP-CREATE-COMBINATION-TERM-PAYLOAD-INVALID",
                "blocking",
                "Create-combination-term payload must include exactly one of a load_case or a combination reference and a finite numeric factor.".to_string(),
                "Refresh the combination-term creation intent from explicit user-entered term fields.",
                vec![target_ref.to_string()],
            );
            return None;
        };
        if find_entity(model, "combinations", operand).is_none() {
            checker.reference_state = "blocked";
            checker.push(
                "OP-COMBINATION-TERM-LOAD-NOT-FOUND",
                "blocking",
                format!("Combination term references combination `{operand}`, which is absent from the current model."),
                "Select an existing combination before creating a combination term.",
                vec![target_ref.to_string(), operand.to_string()],
            );
            return None;
        }
        if !combination.get("terms").is_some_and(Value::is_array) {
            checker.reference_state = "blocked";
            checker.push(
                "OP-COMBINATION-TERMS-MISSING",
                "blocking",
                format!("Combination `{target_ref}` does not expose a terms array."),
                "Repair the model document before creating combination terms.",
                vec![target_ref.to_string()],
            );
            return None;
        }
        checker.reference_state = "passed";
        let normalized = serde_json::json!({ "combination": operand, "factor": factor });
        return restored_term(combination, target_ref, &payload, normalized, restore_index, checker);
    }
    let load_case = record
        .get("load_case")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let factor = record.get("factor").and_then(Value::as_f64);
    let factor_is_finite = factor.map(f64::is_finite).unwrap_or(false);
    if load_case.is_empty() || !factor_is_finite {
        checker.push(
            "OP-CREATE-COMBINATION-TERM-PAYLOAD-INVALID",
            "blocking",
            "Create-combination-term payload must include a load_case reference and finite numeric factor.".to_string(),
            "Refresh the combination-term creation intent from explicit user-entered term fields.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if find_entity(model, "load_cases", load_case).is_none() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-COMBINATION-TERM-LOAD-NOT-FOUND",
            "blocking",
            format!("Combination term references load case `{load_case}`, which is absent from the current model."),
            "Select an existing load case before creating a combination term.",
            vec![target_ref.to_string(), load_case.to_string()],
        );
        return None;
    }
    if !combination.get("terms").is_some_and(Value::is_array) {
        checker.reference_state = "blocked";
        checker.push(
            "OP-COMBINATION-TERMS-MISSING",
            "blocking",
            format!("Combination `{target_ref}` does not expose a terms array."),
            "Repair the model document before creating combination terms.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    checker.reference_state = "passed";
    let normalized = serde_json::json!({ "load_case": load_case, "factor": factor.unwrap() });
    restored_term(combination, target_ref, &payload, normalized, restore_index, checker)
}

/// The appended normalized term, or (the restore form) the payload exactly as
/// given at its index, which must lie within the current terms.
fn restored_term(
    combination: &Value,
    target_ref: &str,
    payload: &Value,
    normalized: Value,
    restore_index: Option<usize>,
    checker: &mut Checker,
) -> Option<(String, Value, Option<usize>)> {
    let Some(index) = restore_index else {
        return Some((target_ref.to_string(), normalized, None));
    };
    let count = combination.get("terms").and_then(Value::as_array).map_or(0, Vec::len);
    if index > count {
        checker.push(
            "OP-CREATE-COMBINATION-TERM-INDEX-INVALID",
            "blocking",
            format!("Combination `{target_ref}` has {count} terms; a restored term is placed at 0 to {count}."),
            "Restore the term at the index its delete reported.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    Some((target_ref.to_string(), payload.clone(), Some(index)))
}

#[allow(clippy::too_many_arguments)]
fn resolve_delete_primitive_load(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<(String, usize)> {
    if object_type != "Load" {
        checker.schema_blocked = true;
        checker.push(
            "OP-DELETE-PRIMITIVE-LOAD-SHAPE-INVALID",
            "blocking",
            "Delete-primitive-load intents must target object_type `Load`.".to_string(),
            "Refresh the primitive-load delete intent from the explicit Load Cases manager row.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let Some(primitive_index) = primitive_load_index_from_field_path(field_path) else {
        checker.schema_blocked = true;
        checker.push(
            "OP-DELETE-PRIMITIVE-LOAD-SHAPE-INVALID",
            "blocking",
            "Delete-primitive-load intents must target an indexed field_path like `primitive_loads.2`.".to_string(),
            "Refresh the primitive-load delete intent from the selected primitive load row.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    if after != "not_present" {
        checker.before_state = "blocked_stale";
        checker.push(
            "OP-DELETE-AFTER-VALUE-INVALID",
            "blocking",
            "Delete-primitive-load intents must use after-value `not_present`.".to_string(),
            "Re-queue the delete intent from the selected primitive load row.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let Some(load_case) = find_entity(model, "load_cases", target_ref) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-NOT-FOUND",
            "blocking",
            format!("Load case `{target_ref}` was not found in the current model."),
            "Select an existing load case before deleting a primitive load.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(primitive_loads) = load_case.get("primitive_loads").and_then(Value::as_array) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-PRIMITIVE-LOADS-MISSING",
            "blocking",
            format!("Load case `{target_ref}` does not expose a primitive_loads array."),
            "Repair the model document before deleting primitive loads.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(primitive_load) = primitive_loads.get(primitive_index) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-PRIMITIVE-LOAD-NOT-FOUND",
            "blocking",
            format!("Load case `{target_ref}` does not have a primitive load at index {primitive_index}."),
            "Re-queue the delete intent from the current primitive-load list.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some((current_display, current_unit, current_dimension)) =
        primitive_load_delete_display(primitive_load)
    else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-PRIMITIVE-LOAD-PAYLOAD-INVALID",
            "blocking",
            format!("Load case `{target_ref}` primitive load {primitive_index} is not a valid primitive-load record."),
            "Repair the model document before deleting primitive loads.",
            vec![target_ref.to_string()],
        );
        return None;
    };

    checker.unit_state = "passed";
    if unit != current_unit {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` does not match stored unit `{current_unit}` for primitive-load deletion."),
            "Re-queue primitive-load deletion from the current row; no unit conversion is performed.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != current_dimension {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Delete-primitive-load dimension `{dimension}` does not match stored dimension `{current_dimension}`."),
            "Emit primitive-load deletion with the selected load's current dimension metadata.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let primitive_id = primitive_load
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let references = load_state_authoring::source_references(load_case, primitive_id);
    if !references.is_empty() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-LOAD-STATE-INBOUND-REFERENCE",
            "blocking",
            format!(
                "Primitive load `{primitive_id}` is still named by the case's load sources: {}.",
                references.join(", ")
            ),
            "Remove the load_sources entry from the case's analysis_state before deleting the primitive load.",
            std::iter::once(target_ref.to_string())
                .chain(references)
                .collect(),
        );
        return None;
    }

    checker.reference_state = "passed";
    check_before(&current_display, before, target_ref, field_path, checker);
    Some((target_ref.to_string(), primitive_index))
}

#[allow(clippy::too_many_arguments)]
fn resolve_delete_combination(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<String> {
    if object_type != "Combination" || field_path != "combinations" {
        checker.schema_blocked = true;
        checker.push(
            "OP-DELETE-COMBINATION-SHAPE-INVALID",
            "blocking",
            "Delete-combination intents must target object_type `Combination` with field_path `combinations`."
                .to_string(),
            "Refresh the combination delete intent from the selected combination row.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if after != "not_present" {
        checker.before_state = "blocked_stale";
        checker.push(
            "OP-DELETE-AFTER-VALUE-INVALID",
            "blocking",
            "Delete-combination intents must use after-value `not_present`.".to_string(),
            "Re-queue the delete intent from the selected combination row.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    checker.unit_state = "passed";
    if unit != "none" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!(
                "Intent unit `{unit}` does not match stored unit `none` for combination deletion."
            ),
            "Delete combination records with unit `none`; term factors are dimensionless scalars.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != "dimensionless" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Delete-combination dimension `{dimension}` must be `dimensionless`."),
            "Emit combination deletion with dimensionless metadata.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let Some(combination) = find_entity(model, "combinations", target_ref) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-NOT-FOUND",
            "blocking",
            format!("Combination `{target_ref}` was not found in the current model."),
            "Select an existing combination before deleting it.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    // A record whose `terms` is an array of flat `{load_case, factor}` terms (empty
    // included, whatever the basis) keeps its historical display; every other record
    // (no `terms`, a combination operand) is named by its canonical JSON, so its
    // before-value binds it whole.
    let current_display =
        combination_delete_display(combination).unwrap_or_else(|| canonical_json(combination));

    let references = combination_operand_references(model, target_ref);
    if !references.is_empty() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-COMBINATION-DELETE-REFERENCED",
            "blocking",
            format!(
                "Combination `{target_ref}` is still referenced by combinations: {}.",
                references.join(", ")
            ),
            "Delete or retarget the combinations that name it before deleting this combination.",
            std::iter::once(target_ref.to_string())
                .chain(references)
                .collect(),
        );
        return None;
    }

    checker.reference_state = "passed";
    check_before(&current_display, before, target_ref, field_path, checker);
    Some(target_ref.to_string())
}

#[allow(clippy::too_many_arguments)]
fn resolve_delete_combination_term(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<(String, usize)> {
    if object_type != "Combination" {
        checker.schema_blocked = true;
        checker.push(
            "OP-DELETE-COMBINATION-TERM-SHAPE-INVALID",
            "blocking",
            "Delete-combination-term intents must target object_type `Combination`.".to_string(),
            "Refresh the combination-term delete intent from the explicit Load Cases manager form.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let Some(term_index) = combination_term_index_from_field_path(field_path) else {
        checker.schema_blocked = true;
        checker.push(
            "OP-DELETE-COMBINATION-TERM-SHAPE-INVALID",
            "blocking",
            "Delete-combination-term intents must target an indexed field_path like `terms.2`."
                .to_string(),
            "Refresh the combination-term delete intent from the selected combination term row.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    if after != "not_present" {
        checker.before_state = "blocked_stale";
        checker.push(
            "OP-DELETE-AFTER-VALUE-INVALID",
            "blocking",
            "Delete-combination-term intents must use after-value `not_present`.".to_string(),
            "Re-queue the delete intent from the selected combination term row.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    checker.unit_state = "passed";
    if unit != "none" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` does not match stored unit `none` for combination term deletion."),
            "Delete combination terms with unit `none`; term factors are dimensionless scalars.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != "dimensionless" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Delete-combination-term dimension `{dimension}` must be `dimensionless`."),
            "Emit combination-term deletion with dimensionless metadata.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let Some(combination) = find_entity(model, "combinations", target_ref) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-NOT-FOUND",
            "blocking",
            format!("Combination `{target_ref}` was not found in the current model."),
            "Select an existing combination before deleting a term.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(terms) = combination.get("terms").and_then(Value::as_array) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-COMBINATION-TERMS-MISSING",
            "blocking",
            format!("Combination `{target_ref}` does not expose a terms array."),
            "Repair the model document before deleting combination terms.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(term) = terms.get(term_index) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-COMBINATION-TERM-NOT-FOUND",
            "blocking",
            format!("Combination `{target_ref}` does not have a term at index {term_index}."),
            "Re-queue the delete intent from the current combination term list.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    // A `{load_case, factor}` term keeps its historical display; any other stored
    // term (one naming a combination) is named by its canonical JSON.
    let load_case = term
        .get("load_case")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let factor = term.get("factor").and_then(Value::as_f64).filter(|factor| factor.is_finite());
    let current_display = match factor {
        Some(factor) if !load_case.is_empty() => combination_term_display(load_case, factor),
        _ => canonical_json(term),
    };
    checker.reference_state = "passed";
    check_before(&current_display, before, target_ref, field_path, checker);
    Some((target_ref.to_string(), term_index))
}

#[allow(clippy::too_many_arguments)]
fn resolve_delete_support(
    model: &Value,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    object_type: &str,
    checker: &mut Checker,
) -> Option<String> {
    if object_type != "Support" || field_path != "supports" {
        checker.schema_blocked = true;
        checker.push(
            "OP-DELETE-SUPPORT-SHAPE-INVALID",
            "blocking",
            "Delete-support intents must target object_type `Support` with field_path `supports`."
                .to_string(),
            "Refresh the support delete intent from the selected support row.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if after != "not_present" {
        checker.before_state = "blocked_stale";
        checker.push(
            "OP-DELETE-AFTER-VALUE-INVALID",
            "blocking",
            "Delete-support intents must use after-value `not_present`.".to_string(),
            "Re-queue the delete intent from the selected support row.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    checker.unit_state = "passed";
    if unit != "none" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!("Intent unit `{unit}` does not match stored unit `none` for support deletion."),
            "Delete support records with unit `none`; no unit conversion is performed.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if dimension != "dimensionless" {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-UNKNOWN",
            "blocking",
            format!("Delete-support dimension `{dimension}` must be `dimensionless`."),
            "Emit support deletion with dimensionless metadata.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let Some(support) = find_entity(model, "supports", target_ref) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-NOT-FOUND",
            "blocking",
            format!("Support `{target_ref}` was not found in the current model."),
            "Select an existing support before deleting it.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let current_label = support
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if current_label.is_empty() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-SUPPORT-PAYLOAD-INVALID",
            "blocking",
            format!("Support `{target_ref}` does not expose a valid label."),
            "Repair the model document before deleting support records.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let mut references = support_primitive_load_references(model, target_ref);
    references.extend(
        model
            .get("supports")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|support| {
                support
                    .pointer("/nonlinear/normal_reaction_source/support_ref")
                    .and_then(Value::as_str)
                    == Some(target_ref)
            })
            .map(|support| {
                support
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown nonlinear support")
                    .to_string()
            }),
    );
    references.extend(load_state_authoring::support_references(model, target_ref));
    if !references.is_empty() {
        checker.reference_state = "blocked";
        checker.push(
            "OP-SUPPORT-DELETE-REFERENCED",
            "blocking",
            format!(
                "Support `{target_ref}` is still referenced by primitive loads: {}.",
                references.join(", ")
            ),
            "Delete or retarget dependent loads or nonlinear normal-reaction sources before deleting the support.",
            std::iter::once(target_ref.to_string())
                .chain(references)
                .collect(),
        );
        return None;
    }
    checker.reference_state = "passed";
    check_before(current_label, before, target_ref, field_path, checker);
    Some(target_ref.to_string())
}

#[allow(clippy::too_many_arguments)]
fn resolve_field(
    model: &Value,
    object_type: &str,
    target_ref: &str,
    field_path: &str,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    checker: &mut Checker,
) -> Option<ResolvedField> {
    let Some(collection) = collection_for(object_type) else {
        checker.schema_blocked = true;
        checker.push(
            "OP-OBJECT-TYPE-UNSUPPORTED",
            "blocking",
            format!("Target object type `{object_type}` is not an editable model collection."),
            "Target one of the structured model collections.",
            vec![target_ref.to_string()],
        );
        return None;
    };

    let Some(entity) = find_entity(model, collection, target_ref) else {
        checker.reference_state = "blocked";
        checker.push(
            "OP-TARGET-NOT-FOUND",
            "blocking",
            format!("Target `{target_ref}` was not found in model collection `{collection}`."),
            "Refresh the editor intent against the current model document.",
            vec![target_ref.to_string()],
        );
        return None;
    };

    if let Some((_, _, reason)) =
        DEFERRED_FIELDS
            .iter()
            .find(|(deferred_type, deferred_path, _)| {
                *deferred_type == object_type && *deferred_path == field_path
            })
    {
        checker.push(
            "OP-FIELD-EDIT-DEFERRED",
            "blocking",
            format!("Editing `{object_type}.{field_path}` is not applied in this tranche: {reason}."),
            "Wait for the named completion-plan item; the intent remains reviewable and is not silently applied.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    // Dynamic paths are existing child fields, not whole-record creation or
    // editing. Material temperature points are addressed by their stable
    // user-assigned id rather than by an array index so reordering the point
    // list cannot retarget an already queued operation.
    let material_temperature_point_id = (object_type == "Material")
        .then(|| material_temperature_point_shear_modulus_id(field_path))
        .flatten();
    let mut dynamic_segments: Option<Vec<String>> = None;
    let rule_kind = if let Some(point_id) = material_temperature_point_id {
        let point_index = entity
            .get("temperature_points")
            .and_then(Value::as_array)
            .and_then(|points| {
                points
                    .iter()
                    .position(|point| point.get("id").and_then(Value::as_str) == Some(point_id))
            });
        let Some(point_index) = point_index else {
            checker.reference_state = "blocked";
            checker.push(
                "OP-MATERIAL-TEMPERATURE-POINT-NOT-FOUND",
                "blocking",
                format!(
                    "Material temperature point `{point_id}` was not found on material `{target_ref}`."
                ),
                "Refresh the operation from an existing user-authored material temperature point; points are not created implicitly.",
                vec![target_ref.to_string(), point_id.to_string()],
            );
            return None;
        };
        checker.reference_state = "passed";
        dynamic_segments = Some(vec![
            "temperature_points".to_string(),
            point_index.to_string(),
            "shear_modulus".to_string(),
            "value".to_string(),
        ]);
        Some(FieldKind::Quantity {
            require_positive: true,
            unit_source: UnitSource::SiblingUnitField,
            dimension: "stress",
        })
    } else if object_type == "Load" && is_primitive_magnitude_path(field_path) {
        // The magnitude's dimension is the one its primitive's governed
        // category gives, read from the stored primitive, never the one the
        // intent states. The primitive's own `dimension` member is read only
        // where the category admits two and one of them is retired. A primitive
        // that is absent falls through to the missing-quantity refusal below;
        // one whose category gives no single dimension is refused here.
        let primitive = field_path
            .split('.')
            .nth(1)
            .and_then(|index| index.parse::<usize>().ok())
            .and_then(|index| {
                entity
                    .get("primitive_loads")
                    .and_then(Value::as_array)
                    .and_then(|loads| loads.get(index))
            });
        let governed = match primitive {
            Some(primitive) => {
                let text = |value: Option<&Value>| {
                    value.and_then(Value::as_str).unwrap_or("").trim().to_string()
                };
                let category = text(primitive.get("category"));
                let direction = text(primitive.get("direction"));
                let target_type =
                    text(primitive.get("target").and_then(|target| target.get("type")));
                let target_dof =
                    text(primitive.get("target").and_then(|target| target.get("dof")));
                let stored_dimension = text(primitive.get("dimension"));
                let Some(governed) = stored_primitive_magnitude_dimension(
                    &category,
                    &target_type,
                    &target_dof,
                    &direction,
                    &stored_dimension,
                ) else {
                    checker.unit_state = "blocked";
                    checker.push(
                        "OP-UNIT-DIMENSION-UNKNOWN",
                        "blocking",
                        format!(
                            "Primitive-load magnitude `{field_path}` on `{target_ref}` has no single governed dimension for its stored category and target."
                        ),
                        "Edit the magnitude of a primitive load whose category and target give one dimension; a retired or unrecognised primitive is re-authored, not edited in place.",
                        vec![target_ref.to_string()],
                    );
                    return None;
                };
                governed
            }
            // No dimension is needed to refuse a magnitude that is not there.
            None => "TBD",
        };
        Some(FieldKind::Quantity {
            require_positive: false,
            unit_source: UnitSource::SiblingUnitField,
            dimension: governed,
        })
    } else if object_type == "Combination" && is_combination_term_factor_path(field_path) {
        Some(FieldKind::Number {
            require_positive: false,
        })
    } else {
        field_rules(object_type)
            .iter()
            .find(|rule| rule.field_path == field_path)
            .map(|rule| rule.kind)
    };
    let Some(kind) = rule_kind else {
        checker.push(
            "OP-FIELD-PATH-UNSUPPORTED",
            "blocking",
            format!("Field path `{field_path}` on `{object_type}` is not an editable field in the apply-operation seam."),
            "Edit one of the supported structured fields for this object type.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    if object_type == "Component"
        && field_path == "geometry.eccentric_offset"
        && entity.get("kind").and_then(Value::as_str) != Some("reducer")
    {
        checker.push(
            "OP-FIELD-PATH-UNSUPPORTED",
            "blocking",
            format!("Field path `{field_path}` is a reducer slot; `{target_ref}` is not a reducer."),
            "Enter an eccentric offset on a reducer only.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    if object_type == "Component"
        && field_path == "mechanics_interface.solver_consumption"
        && !is_rigid_family_kind(entity.get("kind").and_then(Value::as_str).unwrap_or(""))
    {
        checker.push(
            "OP-FIELD-PATH-UNSUPPORTED",
            "blocking",
            format!("Field path `{field_path}` is editable here only on a valve, flange, reducer, rigid or specialty component; `{target_ref}` uses its own authoring route for its consumption mode."),
            "Use the component's own authoring route (bend realization, objective connector) for its consumption mode.",
            vec![target_ref.to_string()],
        );
        return None;
    }

    let segments: Vec<String> =
        dynamic_segments.unwrap_or_else(|| field_path.split('.').map(str::to_string).collect());

    match kind {
        FieldKind::Text => {
            let current = value_at_segments(entity, &segments)
                .and_then(Value::as_str)
                .map(str::to_string);
            let Some(current) = current else {
                checker.push(
                    "OP-FIELD-NOT-PRESENT",
                    "blocking",
                    format!("Field `{field_path}` is not present as text on `{target_ref}`."),
                    "Refresh the editor intent against the current model document.",
                    vec![target_ref.to_string()],
                );
                return None;
            };
            check_before(&current, before, target_ref, field_path, checker);
            let trimmed = after.trim();
            if trimmed.is_empty() {
                checker.push(
                    "OP-VALUE-EMPTY",
                    "blocking",
                    format!("Replacement value for `{field_path}` is empty."),
                    "Provide a non-empty replacement value (or `TBD` to mark an explicit unknown).",
                    vec![target_ref.to_string()],
                );
                return None;
            }
            if object_type == "Combination" && field_path == "basis" {
                if !COMBINATION_BASIS_CLOSED_SET.contains(&trimmed) {
                    checker.push(
                        "OP-COMBINATION-BASIS-UNSUPPORTED",
                        "blocking",
                        format!(
                            "Combination basis `{trimmed}` is outside the explicit closed set `mechanics`, `result_state_subtraction`, `range_envelope`, `absolute_sum`, `srss`; code/rule and owner-basis combinations remain private/deferred."
                        ),
                        "Choose one of the closed-set bases in the Load Cases manager.",
                        vec![target_ref.to_string(), trimmed.to_string()],
                    );
                    return None;
                }
                if let Some(message) = combination_basis_shape_mismatch(entity, trimmed) {
                    checker.push(
                        "OP-COMBINATION-BASIS-SHAPE-MISMATCH",
                        "blocking",
                        format!("Combination `{target_ref}` cannot change basis to `{trimmed}`: {message}"),
                        "Basis edits require the stored payload fields of the target basis; delete and recreate the combination to change its expression shape.",
                        vec![target_ref.to_string(), trimmed.to_string()],
                    );
                    return None;
                }
            }
            Some(ResolvedField {
                kind,
                current_display: current,
                applied_value: Value::String(trimmed.to_string()),
                segments,
                additional_writes: Vec::new(),
                write_mode: WriteMode::RequireExisting,
            })
        }
        FieldKind::Number { require_positive } => {
            let value_node = value_at_segments(entity, &segments);
            let Some(current_number) = value_node.and_then(Value::as_f64) else {
                checker.push(
                    "OP-NUMBER-FIELD-MISSING",
                    "blocking",
                    format!("Numeric field `{field_path}` is not present on `{target_ref}`."),
                    "Refresh the editor intent against the current model document.",
                    vec![target_ref.to_string()],
                );
                return None;
            };
            checker.unit_state = "passed";
            if unit != "none" {
                checker.unit_state = "blocked";
                checker.push(
                    "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
                    "blocking",
                    format!(
                        "Intent unit `{unit}` does not match stored unit `none` for dimensionless numeric field `{field_path}`."
                    ),
                    "Enter the scalar value with unit `none`; no silent conversion is performed.",
                    vec![target_ref.to_string()],
                );
                return None;
            }
            if !CANONICAL_DIMENSIONS.contains(&dimension) {
                checker.unit_state = "blocked";
                checker.push(
                    "OP-UNIT-DIMENSION-UNKNOWN",
                    "blocking",
                    format!("Dimension `{dimension}` is outside the canonical dimension vocabulary."),
                    "Use a canonical dimension token; vocabulary changes await the D-01 unit-catalog ruling.",
                    vec![target_ref.to_string()],
                );
                return None;
            }
            if dimension != "dimensionless" {
                checker.unit_state = "blocked";
                checker.push(
                    "OP-UNIT-DIMENSION-MISMATCH",
                    "blocking",
                    format!(
                        "Dimensionless numeric field `{field_path}` cannot be edited with dimension `{dimension}`."
                    ),
                    "Use dimension `dimensionless` for scalar combination factors.",
                    vec![target_ref.to_string()],
                );
                return None;
            }

            check_before_numeric(current_number, before, target_ref, field_path, checker);

            let Some(parsed) = parse_finite_number(after) else {
                checker.push(
                    "OP-VALUE-NOT-NUMERIC",
                    "blocking",
                    format!(
                        "Replacement value `{after}` for `{field_path}` is not a finite number."
                    ),
                    "Provide a finite numeric value.",
                    vec![target_ref.to_string()],
                );
                return None;
            };
            if require_positive && parsed <= 0.0 {
                checker.push(
                    "OP-VALUE-NOT-POSITIVE",
                    "blocking",
                    format!(
                        "Replacement value `{after}` for `{field_path}` must be greater than zero."
                    ),
                    "Provide a positive scalar value.",
                    vec![target_ref.to_string()],
                );
                return None;
            }
            let Some(number) = Number::from_f64(parsed) else {
                checker.push(
                    "OP-VALUE-NOT-NUMERIC",
                    "blocking",
                    format!("Replacement value `{after}` for `{field_path}` cannot be encoded as a JSON number."),
                    "Provide a finite numeric value.",
                    vec![target_ref.to_string()],
                );
                return None;
            };
            Some(ResolvedField {
                kind,
                current_display: display_number(current_number),
                applied_value: Value::Number(number),
                segments,
                additional_writes: Vec::new(),
                write_mode: WriteMode::RequireExisting,
            })
        }
        FieldKind::Quantity {
            require_positive,
            unit_source,
            dimension: field_dimension,
        } => {
            let value_node = value_at_segments(entity, &segments);
            let Some(current_number) = value_node.and_then(Value::as_f64) else {
                checker.unit_state = "blocked";
                checker.push(
                    "OP-QUANTITY-OBJECT-MISSING",
                    "blocking",
                    format!(
                        "Quantity field `{field_path}` is not present on `{target_ref}`; authoring a new quantity requires explicit unit entry (completion plan Phase B, decision D-01)."
                    ),
                    "Author new quantity fields once unit entry exists; existing quantities remain editable.",
                    vec![target_ref.to_string()],
                );
                return None;
            };

            // The dimension is the field's own. The intent states one only so
            // that a disagreement is refused by name; it never selects the
            // dimension a unit is judged against (DEL-16-02 REQ-010).
            if Dimension::from_schema_value(dimension).is_err() {
                checker.unit_state = "blocked";
                checker.push(
                    "OP-UNIT-DIMENSION-UNKNOWN",
                    "blocking",
                    format!(
                        "Dimension `{dimension}` is outside the DEC-018 catalog vocabulary; `{field_path}` carries dimension `{field_dimension}`."
                    ),
                    "Use a governed dimension token for quantity edits.",
                    vec![target_ref.to_string()],
                );
                return None;
            }
            if dimension != field_dimension {
                checker.unit_state = "blocked";
                checker.push(
                    "OP-UNIT-DIMENSION-MISMATCH",
                    "blocking",
                    format!(
                        "Quantity field `{field_path}` requires dimension `{field_dimension}`, not `{dimension}`."
                    ),
                    "Emit the quantity edit with the field's own dimension.",
                    vec![target_ref.to_string()],
                );
                return None;
            }
            let dimension_enum = match Dimension::from_schema_value(field_dimension) {
                Ok(dimension_enum) => dimension_enum,
                Err(error) => {
                    checker.unit_state = "blocked";
                    checker.push(
                        "OP-UNIT-DIMENSION-UNKNOWN",
                        "blocking",
                        format!(
                            "Dimension `{field_dimension}` is outside the DEC-018 catalog vocabulary: {error}."
                        ),
                        "Use a governed dimension token for quantity edits.",
                        vec![target_ref.to_string()],
                    );
                    return None;
                }
            };

            // Unit metadata: project-unit quantities keep their project unit
            // basis. Sibling-unit quantities update value and sibling unit
            // together through the explicit value/unit payload.
            let stored_unit = match unit_source {
                UnitSource::SiblingUnitField => {
                    let mut unit_segments = segments.clone();
                    unit_segments.pop();
                    unit_segments.push("unit".to_string());
                    value_at_segments(entity, &unit_segments)
                        .and_then(Value::as_str)
                        .map(str::to_string)
                }
                UnitSource::ProjectUnits(unit_key) => model
                    .get("project")
                    .and_then(|project| project.get("units"))
                    .and_then(|units| units.get(unit_key))
                    .and_then(Value::as_str)
                    .map(str::to_string),
            };
            let quantity_edit = if matches!(unit_source, UnitSource::SiblingUnitField)
                || after.trim_start().starts_with('{')
            {
                parse_quantity_edit(after, target_ref, field_path, checker)?
            } else {
                None
            };
            let requested_unit = quantity_edit
                .as_ref()
                .map(|edit| edit.unit.as_str())
                .unwrap_or(unit);
            if requested_unit != unit {
                checker.unit_state = "blocked";
                checker.push(
                    "OP-QUANTITY-PAYLOAD-INVALID",
                    "blocking",
                    format!(
                        "Quantity payload unit `{requested_unit}` must match intent unit `{unit}`."
                    ),
                    "Refresh the quantity edit intent from the selected value and unit fields.",
                    vec![target_ref.to_string()],
                );
                return None;
            }
            checker.unit_state = "passed";
            let Some(stored_unit) = stored_unit else {
                checker.unit_state = "blocked";
                checker.push(
                    "OP-UNIT-METADATA-MISSING",
                    "blocking",
                    format!("Stored quantity `{field_path}` on `{target_ref}` has no unit metadata."),
                    "Repair the model document's unit metadata before editing this quantity.",
                    vec![target_ref.to_string()],
                );
                return None;
            };
            match unit_source {
                UnitSource::SiblingUnitField => {
                    if !unit_symbol_matches_dimension(unit, dimension_enum) {
                        refuse_unit_outside_field_dimension(
                            unit,
                            field_dimension,
                            Some(&stored_unit),
                            target_ref,
                            field_path,
                            checker,
                        );
                        return None;
                    }
                    if !stored_pair_edit_names_its_unit(
                        quantity_edit.is_some(),
                        unit,
                        &stored_unit,
                        target_ref,
                        field_path,
                        checker,
                    ) {
                        return None;
                    }
                }
                UnitSource::ProjectUnits(_) => {
                    // A project-unit field stores a bare number in the project
                    // unit; an entered unit of the same dimension is converted
                    // to it below.
                    if unit != stored_unit && !unit_symbol_matches_dimension(unit, dimension_enum) {
                        checker.unit_state = "blocked";
                        checker.push(
                            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
                            "blocking",
                            format!(
                                "Intent unit `{unit}` does not match stored unit `{stored_unit}` for `{field_path}` and is not accepted for dimension `{field_dimension}`."
                            ),
                            "Select an accepted DEC-018 unit; no hidden fallback unit is supplied.",
                            vec![target_ref.to_string()],
                        );
                        return None;
                    }
                    if !unit_symbol_matches_dimension(&stored_unit, dimension_enum) {
                        checker.unit_state = "blocked";
                        checker.push(
                            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
                            "blocking",
                            format!(
                                "Stored project unit `{stored_unit}` is not accepted for dimension `{field_dimension}`."
                            ),
                            "Repair the model document's project unit metadata before editing this quantity.",
                            vec![target_ref.to_string()],
                        );
                        return None;
                    }
                }
            }

            check_before_numeric(current_number, before, target_ref, field_path, checker);

            let entered_value = if let Some(edit) = quantity_edit.as_ref() {
                edit.value
            } else {
                let Some(parsed) = parse_finite_number(after) else {
                    checker.push(
                        "OP-VALUE-NOT-NUMERIC",
                        "blocking",
                        format!(
                            "Replacement value `{after}` for `{field_path}` is not a finite number."
                        ),
                        "Provide a finite numeric value in the stored unit.",
                        vec![target_ref.to_string()],
                    );
                    return None;
                };
                parsed
            };
            let parsed = if matches!(unit_source, UnitSource::ProjectUnits(_))
                && requested_unit != stored_unit
            {
                let entered_quantity = EnteredQuantity {
                    value: entered_value,
                    unit: requested_unit.to_string(),
                };
                let Some(converted) =
                    quantity_value_in_unit(&entered_quantity, &stored_unit, dimension_enum)
                else {
                    checker.unit_state = "blocked";
                    checker.push(
                        "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
                        "blocking",
                        format!(
                            "Intent unit `{requested_unit}` could not be converted to stored project unit `{stored_unit}` for `{field_path}`."
                        ),
                        "Select an accepted DEC-018 unit for the project-unit field.",
                        vec![target_ref.to_string()],
                    );
                    return None;
                };
                converted
            } else {
                entered_value
            };
            if require_positive && parsed <= 0.0 {
                checker.push(
                    "OP-VALUE-NOT-POSITIVE",
                    "blocking",
                    format!("Replacement value `{after}` for `{field_path}` must be greater than zero to remain physically meaningful."),
                    "Provide a positive value for geometric and stiffness quantities.",
                    vec![target_ref.to_string()],
                );
                return None;
            }
            let Some(number) = Number::from_f64(parsed) else {
                checker.push(
                    "OP-VALUE-NOT-NUMERIC",
                    "blocking",
                    format!("Replacement value `{after}` for `{field_path}` cannot be encoded as a JSON number."),
                    "Provide a finite numeric value in the stored unit.",
                    vec![target_ref.to_string()],
                );
                return None;
            };
            let additional_writes =
                if let (UnitSource::SiblingUnitField, Some(edit)) = (unit_source, quantity_edit) {
                    let mut unit_segments = segments.clone();
                    unit_segments.pop();
                    unit_segments.push("unit".to_string());
                    vec![(unit_segments, Value::String(edit.unit))]
                } else {
                    Vec::new()
                };
            Some(ResolvedField {
                kind,
                current_display: display_number(current_number),
                applied_value: Value::Number(number),
                segments,
                additional_writes,
                write_mode: WriteMode::RequireExisting,
            })
        }
        FieldKind::EntityRef {
            collection: ref_collection,
        } => {
            let current = value_at_segments(entity, &segments)
                .and_then(Value::as_str)
                .map(str::to_string);
            let Some(current) = current else {
                checker.push(
                    "OP-FIELD-NOT-PRESENT",
                    "blocking",
                    format!("Reference field `{field_path}` is not present on `{target_ref}`."),
                    "Refresh the editor intent against the current model document.",
                    vec![target_ref.to_string()],
                );
                return None;
            };
            check_before(&current, before, target_ref, field_path, checker);
            let replacement = after.trim();
            if find_entity(model, ref_collection, replacement).is_none() {
                checker.reference_state = "blocked";
                checker.push(
                    "OP-REFERENCE-NOT-FOUND",
                    "blocking",
                    format!("Replacement reference `{replacement}` does not exist in model collection `{ref_collection}`."),
                    "Reference an existing entity id; referenced entities are not created implicitly.",
                    vec![target_ref.to_string()],
                );
                return None;
            }
            if checker.reference_state == "not_run" {
                checker.reference_state = "passed";
            }
            Some(ResolvedField {
                kind,
                current_display: current,
                applied_value: Value::String(replacement.to_string()),
                segments,
                additional_writes: Vec::new(),
                write_mode: WriteMode::RequireExisting,
            })
        }
        FieldKind::RestraintSet => {
            let current_tokens: Vec<String> = value_at_segments(entity, &segments)
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let current_display = current_tokens.join(", ");
            check_before(&current_display, before, target_ref, field_path, checker);

            // The empty set only for the support's own variable spring hanger or nonlinear
            // context, and only for an actually empty replacement.
            let empty_admitted = after.is_empty() && support_admits_empty_restraints(entity);
            let tokens = normalize_restraint_tokens(
                after.split(',').map(str::to_string).collect(),
                empty_admitted,
                target_ref,
                checker,
            )?;
            Some(ResolvedField {
                kind,
                current_display,
                applied_value: Value::Array(tokens.into_iter().map(Value::String).collect()),
                segments,
                additional_writes: Vec::new(),
                write_mode: WriteMode::RequireExisting,
            })
        }
        FieldKind::OptionalText => {
            let replacement = resolve_optional_text_common(
                entity, &segments, before, after, target_ref, field_path, checker,
            )?;
            Some(ResolvedField {
                kind,
                current_display: optional_text_current_display(entity, &segments),
                applied_value: Value::String(replacement),
                segments,
                additional_writes: Vec::new(),
                write_mode: WriteMode::CreatePath,
            })
        }
        FieldKind::OptionalId => {
            let replacement = resolve_optional_text_common(
                entity, &segments, before, after, target_ref, field_path, checker,
            )?;
            if !is_valid_schema_id(&replacement) {
                checker.push(
                    "OP-ID-PATTERN-INVALID",
                    "blocking",
                    format!(
                        "Replacement value `{replacement}` for `{field_path}` does not match the schema Id pattern `^[A-Za-z][A-Za-z0-9_.:-]*$`."
                    ),
                    "Enter a user-assigned id starting with a letter and using only letters, digits, `_`, `.`, `:`, or `-`.",
                    vec![target_ref.to_string(), replacement.clone()],
                );
                return None;
            }
            Some(ResolvedField {
                kind,
                current_display: optional_text_current_display(entity, &segments),
                applied_value: Value::String(replacement),
                segments,
                additional_writes: Vec::new(),
                write_mode: WriteMode::CreatePath,
            })
        }
        FieldKind::OptionalEnum { tokens } => {
            let replacement = resolve_optional_text_common(
                entity, &segments, before, after, target_ref, field_path, checker,
            )?;
            if !tokens.contains(&replacement.as_str()) {
                checker.push(
                    "OP-ENUM-TOKEN-INVALID",
                    "blocking",
                    format!(
                        "Replacement value `{replacement}` for `{field_path}` is outside the explicit closed vocabulary {}.",
                        tokens.join("/")
                    ),
                    "Choose one of the closed-vocabulary tokens; no other value is applied.",
                    vec![target_ref.to_string(), replacement.clone()],
                );
                return None;
            }
            Some(ResolvedField {
                kind,
                current_display: optional_text_current_display(entity, &segments),
                applied_value: Value::String(replacement),
                segments,
                additional_writes: Vec::new(),
                write_mode: WriteMode::CreatePath,
            })
        }
        FieldKind::OptionalEntityRef {
            collection: ref_collection,
        } => {
            let replacement = resolve_optional_text_common(
                entity, &segments, before, after, target_ref, field_path, checker,
            )?;
            if find_entity(model, ref_collection, &replacement).is_none() {
                checker.reference_state = "blocked";
                checker.push(
                    "OP-REFERENCE-NOT-FOUND",
                    "blocking",
                    format!("Replacement reference `{replacement}` does not exist in model collection `{ref_collection}`."),
                    "Reference an existing entity id; referenced entities are not created implicitly.",
                    vec![target_ref.to_string()],
                );
                return None;
            }
            if checker.reference_state == "not_run" {
                checker.reference_state = "passed";
            }
            Some(ResolvedField {
                kind,
                current_display: optional_text_current_display(entity, &segments),
                applied_value: Value::String(replacement),
                segments,
                additional_writes: Vec::new(),
                write_mode: WriteMode::CreatePath,
            })
        }
        FieldKind::OptionalEntityRefList {
            collection: ref_collection,
        } => {
            let current_tokens: Option<Vec<String>> = value_at_segments(entity, &segments)
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                });
            let current_display = current_tokens
                .map(|tokens| tokens.join(", "))
                .unwrap_or_else(|| "TBD".to_string());
            check_before(&current_display, before, target_ref, field_path, checker);
            let mut tokens: Vec<String> = Vec::new();
            for raw in after.split(',') {
                let token = raw.trim().to_string();
                if token.is_empty() {
                    continue;
                }
                if !tokens.contains(&token) {
                    tokens.push(token);
                }
            }
            if tokens.is_empty() {
                checker.push(
                    "OP-VALUE-EMPTY",
                    "blocking",
                    format!(
                        "Replacement reference list for `{field_path}` is empty; the schema requires at least one entry."
                    ),
                    "Provide at least one comma-separated entity reference.",
                    vec![target_ref.to_string()],
                );
                return None;
            }
            for token in &tokens {
                if find_entity(model, ref_collection, token).is_none() {
                    checker.reference_state = "blocked";
                    checker.push(
                        "OP-REFERENCE-NOT-FOUND",
                        "blocking",
                        format!("Replacement reference `{token}` does not exist in model collection `{ref_collection}`."),
                        "Reference existing entity ids; referenced entities are not created implicitly.",
                        vec![target_ref.to_string(), token.clone()],
                    );
                    return None;
                }
            }
            if checker.reference_state == "not_run" {
                checker.reference_state = "passed";
            }
            Some(ResolvedField {
                kind,
                current_display,
                applied_value: Value::Array(tokens.into_iter().map(Value::String).collect()),
                segments,
                additional_writes: Vec::new(),
                write_mode: WriteMode::CreatePath,
            })
        }
        FieldKind::OptionalQuantity {
            constraint,
            dimension: rule_dimension,
        } => resolve_optional_quantity(
            entity,
            segments,
            before,
            after,
            unit,
            dimension,
            rule_dimension,
            constraint,
            kind,
            target_ref,
            field_path,
            checker,
        ),
        FieldKind::OptionalVectorQuantity { dimension: rule_dimension } => resolve_optional_vector(
            entity,
            segments,
            before,
            after,
            unit,
            dimension,
            rule_dimension,
            kind,
            target_ref,
            field_path,
            checker,
        ),
    }
}

/// The display (and staleness) form of a stored `{x, y, z, unit}` vector:
/// `x, y, z unit`, or `TBD` when absent or not a vector.
fn vector_display(value: Option<&Value>) -> String {
    let parts = value.and_then(|v| {
        Some((v.get("x")?.as_f64()?, v.get("y")?.as_f64()?, v.get("z")?.as_f64()?, v.get("unit")?.as_str()?))
    });
    match parts {
        Some((x, y, z, unit)) => format!("{}, {}, {} {unit}", display_number(x), display_number(y), display_number(z)),
        None => "TBD".to_string(),
    }
}

/// W-15 slice b: resolution of an optional vector slot. The replacement is
/// the explicit `{x, y, z, unit}` payload (exactly those keys, finite
/// components, the intent's unit, a unit of the field's dimension). The
/// before value is compared numerically, component by component, with its
/// unit exactly, so ECMAScript and Rust number formatting cannot disagree.
#[allow(clippy::too_many_arguments)]
fn resolve_optional_vector(
    entity: &Value,
    segments: Vec<String>,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    rule_dimension: &'static str,
    kind: FieldKind,
    target_ref: &str,
    field_path: &str,
    checker: &mut Checker,
) -> Option<ResolvedField> {
    let blocked_unit = |checker: &mut Checker, code: &str, message: String| {
        checker.unit_state = "blocked";
        checker.push(code, "blocking", message, "Enter the vector's three components and an accepted DEC-018 unit of its dimension; no hidden fallback unit is supplied.", vec![target_ref.to_string()]);
    };
    if dimension != rule_dimension {
        blocked_unit(checker, "OP-UNIT-DIMENSION-MISMATCH", format!("Field `{field_path}` carries dimension `{rule_dimension}`; intent dimension `{dimension}` is not accepted."));
        return None;
    }
    let dimension_enum = Dimension::from_schema_value(rule_dimension).ok()?;
    if !unit_symbol_matches_dimension(unit, dimension_enum) {
        blocked_unit(checker, "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE", format!("Intent unit `{unit}` is not an accepted DEC-018 unit for dimension `{rule_dimension}` on `{field_path}`."));
        return None;
    }
    let payload = serde_json::from_str::<Value>(after.trim()).ok();
    let parsed = payload.as_ref().and_then(Value::as_object).and_then(|record| {
        if record.len() != 4 {
            return None;
        }
        let component = |key: &str| record.get(key).and_then(Value::as_f64).filter(|v| v.is_finite());
        Some((component("x")?, component("y")?, component("z")?, record.get("unit")?.as_str()?.to_string()))
    });
    let Some((x, y, z, payload_unit)) = parsed else {
        checker.push(
            "OP-VECTOR-PAYLOAD-INVALID",
            "blocking",
            format!("Replacement for `{field_path}` must be a JSON object with exactly finite numeric x, y and z and a unit."),
            "Enter all three components; none is assumed.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    if payload_unit != unit {
        blocked_unit(checker, "OP-QUANTITY-PAYLOAD-INVALID", format!("Vector payload unit `{payload_unit}` must match intent unit `{unit}`."));
        return None;
    }
    checker.unit_state = "passed";
    let current = value_at_segments(entity, &segments);
    let current_display = vector_display(current);
    let matches_before = if current_display == "TBD" {
        before.trim() == "TBD"
    } else {
        let stored = current.expect("a displayed vector is present");
        before.trim().rsplit_once(' ').is_some_and(|(numbers, before_unit)| {
            let values: Vec<Option<f64>> = numbers.split(',').map(|n| parse_finite_number(n.trim())).collect();
            before_unit == stored["unit"].as_str().unwrap_or_default()
                && values.len() == 3
                && ["x", "y", "z"].iter().zip(&values).all(|(key, value)| *value == stored[*key].as_f64())
        })
    };
    if matches_before {
        checker.before_state = "passed";
    } else {
        checker.before_state = "blocked_stale";
        checker.push(
            "OP-STALE-BEFORE-VALUE",
            "blocking",
            format!("Intent before-value `{before}` no longer matches the current value `{current_display}` of `{field_path}`."),
            "Re-queue the edit from the current model state; stale intents are not applied.",
            vec![target_ref.to_string()],
        );
    }
    let number = |v: f64| Value::Number(Number::from_f64(v).expect("finite"));
    Some(ResolvedField {
        kind,
        current_display,
        applied_value: serde_json::json!({"x": number(x), "y": number(y), "z": number(z), "unit": unit}),
        segments,
        additional_writes: Vec::new(),
        write_mode: WriteMode::CreatePath,
    })
}

/// Shared resolution for the optional text-shaped slots (`OptionalText`,
/// `OptionalId`, `OptionalEnum`, `OptionalEntityRef`): staleness-checks the
/// current value (absence is the explicit `TBD` sentinel the inspector
/// emits) and requires a non-empty replacement. Returns the trimmed
/// replacement string.
fn resolve_optional_text_common(
    entity: &Value,
    segments: &[String],
    before: &str,
    after: &str,
    target_ref: &str,
    field_path: &str,
    checker: &mut Checker,
) -> Option<String> {
    let current_display = optional_text_current_display(entity, segments);
    check_before(&current_display, before, target_ref, field_path, checker);
    let trimmed = after.trim();
    if trimmed.is_empty() {
        checker.push(
            "OP-VALUE-EMPTY",
            "blocking",
            format!("Replacement value for `{field_path}` is empty."),
            "Provide a non-empty replacement value (or `TBD` to mark an explicit unknown).",
            vec![target_ref.to_string()],
        );
        return None;
    }
    Some(trimmed.to_string())
}

fn optional_text_current_display(entity: &Value, segments: &[String]) -> String {
    value_at_segments(entity, segments)
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| "TBD".to_string())
}

/// Schema `Id` pattern from `schemas/model.schema.yaml`
/// (`^[A-Za-z][A-Za-z0-9_.:-]*$`), implemented directly so the shape check
/// stays dependency-free.
fn is_valid_schema_id(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | ':' | '-'))
}

/// Resolution for optional `{ value, unit }` quantity slots pinned to one
/// schema dimension. Present slots are edited in place (sibling-unit
/// semantics, unit-preserving, no conversion); absent slots are authored
/// from the explicit user-entered unit — never from a default.
#[allow(clippy::too_many_arguments)]
fn resolve_optional_quantity(
    entity: &Value,
    segments: Vec<String>,
    before: &str,
    after: &str,
    unit: &str,
    dimension: &str,
    rule_dimension: &'static str,
    constraint: ValueConstraint,
    kind: FieldKind,
    target_ref: &str,
    field_path: &str,
    checker: &mut Checker,
) -> Option<ResolvedField> {
    if dimension != rule_dimension {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-DIMENSION-MISMATCH",
            "blocking",
            format!(
                "Field `{field_path}` carries dimension `{rule_dimension}`; intent dimension `{dimension}` is not accepted."
            ),
            "Emit the quantity edit with the field's schema dimension.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    let dimension_enum = match Dimension::from_schema_value(rule_dimension) {
        Ok(dimension_enum) => dimension_enum,
        Err(error) => {
            checker.unit_state = "blocked";
            checker.push(
                "OP-UNIT-DIMENSION-UNKNOWN",
                "blocking",
                format!(
                    "Dimension `{rule_dimension}` is outside the DEC-018 catalog vocabulary: {error}."
                ),
                "Use a governed dimension token for quantity edits.",
                vec![target_ref.to_string()],
            );
            return None;
        }
    };

    let quantity_edit = if after.trim_start().starts_with('{') {
        parse_quantity_edit(after, target_ref, field_path, checker)?
    } else {
        None
    };
    if let Some(edit) = quantity_edit.as_ref() {
        if edit.unit != unit {
            checker.unit_state = "blocked";
            checker.push(
                "OP-QUANTITY-PAYLOAD-INVALID",
                "blocking",
                format!(
                    "Quantity payload unit `{}` must match intent unit `{unit}`.",
                    edit.unit
                ),
                "Refresh the quantity edit intent from the selected value and unit fields.",
                vec![target_ref.to_string()],
            );
            return None;
        }
    }
    // Unit shape: the entered unit must be an accepted DEC-018 symbol for the
    // field's dimension. Dimensionless slots also accept the stored `none`
    // marker the preview model uses for user-entered scalar factors.
    let unit_ok = unit_symbol_matches_dimension(unit, dimension_enum)
        || (rule_dimension == "dimensionless" && unit == "none");
    if !unit_ok {
        // A slot that holds a quantity names its stored unit in the refusal,
        // as the stored-pair rule does; an absent slot has none to name.
        let mut unit_segments = segments.clone();
        unit_segments.pop();
        unit_segments.push("unit".to_string());
        let stored_unit = value_at_segments(entity, &segments)
            .and_then(Value::as_f64)
            .and_then(|_| value_at_segments(entity, &unit_segments))
            .and_then(Value::as_str);
        refuse_unit_outside_field_dimension(
            unit,
            rule_dimension,
            stored_unit,
            target_ref,
            field_path,
            checker,
        );
        return None;
    }

    let entered_value = if let Some(edit) = quantity_edit.as_ref() {
        edit.value
    } else {
        let Some(parsed) = parse_finite_number(after) else {
            checker.push(
                "OP-VALUE-NOT-NUMERIC",
                "blocking",
                format!("Replacement value `{after}` for `{field_path}` is not a finite number."),
                "Provide a finite numeric value in the entered unit.",
                vec![target_ref.to_string()],
            );
            return None;
        };
        parsed
    };
    match constraint {
        ValueConstraint::AnyFinite => {}
        ValueConstraint::Positive => {
            if entered_value <= 0.0 {
                checker.push(
                    "OP-VALUE-NOT-POSITIVE",
                    "blocking",
                    format!(
                        "Replacement value `{after}` for `{field_path}` must be greater than zero to remain physically meaningful."
                    ),
                    "Provide a positive value for geometric, modifier, and stiffness quantities.",
                    vec![target_ref.to_string()],
                );
                return None;
            }
        }
        ValueConstraint::NonNegative => {
            if entered_value < 0.0 {
                checker.push(
                    "OP-VALUE-NEGATIVE",
                    "blocking",
                    format!(
                        "Replacement value `{after}` for `{field_path}` must not be negative; an explicit zero is accepted."
                    ),
                    "Provide a non-negative value; the downstream consumer rejects a negative reduction.",
                    vec![target_ref.to_string()],
                );
                return None;
            }
        }
    }
    let Some(number) = Number::from_f64(entered_value) else {
        checker.push(
            "OP-VALUE-NOT-NUMERIC",
            "blocking",
            format!(
                "Replacement value `{after}` for `{field_path}` cannot be encoded as a JSON number."
            ),
            "Provide a finite numeric value in the entered unit.",
            vec![target_ref.to_string()],
        );
        return None;
    };

    let current = value_at_segments(entity, &segments).and_then(Value::as_f64);
    match current {
        Some(current_number) => {
            let mut unit_segments = segments.clone();
            unit_segments.pop();
            unit_segments.push("unit".to_string());
            let stored_unit = value_at_segments(entity, &unit_segments)
                .and_then(Value::as_str)
                .map(str::to_string);
            let Some(stored_unit) = stored_unit else {
                checker.unit_state = "blocked";
                checker.push(
                    "OP-UNIT-METADATA-MISSING",
                    "blocking",
                    format!(
                        "Stored quantity `{field_path}` on `{target_ref}` has no unit metadata."
                    ),
                    "Repair the model document's unit metadata before editing this quantity.",
                    vec![target_ref.to_string()],
                );
                return None;
            };
            if !stored_pair_edit_names_its_unit(
                quantity_edit.is_some(),
                unit,
                &stored_unit,
                target_ref,
                field_path,
                checker,
            ) {
                return None;
            }
            checker.unit_state = "passed";
            check_before_numeric(current_number, before, target_ref, field_path, checker);
            let additional_writes = if quantity_edit.is_some() {
                vec![(unit_segments, Value::String(unit.to_string()))]
            } else {
                Vec::new()
            };
            Some(ResolvedField {
                kind,
                current_display: display_number(current_number),
                applied_value: Value::Number(number),
                segments,
                additional_writes,
                write_mode: WriteMode::RequireExisting,
            })
        }
        None => {
            // Authoring an absent optional slot: the whole `{ value, unit }`
            // record is written from the explicit user entry; absence is
            // staleness-checked as the inspector's `TBD` sentinel.
            checker.unit_state = "passed";
            check_before("TBD", before, target_ref, field_path, checker);
            let mut parent_segments = segments;
            parent_segments.pop();
            Some(ResolvedField {
                kind,
                current_display: "TBD".to_string(),
                applied_value: serde_json::json!({
                    "value": Value::Number(number),
                    "unit": unit,
                }),
                segments: parent_segments,
                additional_writes: Vec::new(),
                write_mode: WriteMode::CreatePath,
            })
        }
    }
}

/// Refuses an entered unit that the unit catalog does not hold for the
/// field's own dimension. Where the quantity is stored beside a unit, the
/// finding names that unit and the two forms an in-place edit takes, so that
/// the refusal of a bare number says the same thing whichever check meets it
/// first (issue 382).
fn refuse_unit_outside_field_dimension(
    unit: &str,
    field_dimension: &str,
    stored_unit: Option<&str>,
    target_ref: &str,
    field_path: &str,
    checker: &mut Checker,
) {
    checker.unit_state = "blocked";
    let (stored, remediation) = match stored_unit {
        Some(stored_unit) => (
            format!(" A bare number is read in the stored unit `{stored_unit}`."),
            "Send the bare number with the stored unit, or send the replacement as an explicit JSON value/unit pair whose unit is an accepted DEC-018 unit of the field's dimension; no hidden fallback unit is supplied.",
        ),
        None => (
            String::new(),
            "Select an accepted DEC-018 unit; no hidden fallback unit is supplied.",
        ),
    };
    checker.push(
        "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
        "blocking",
        format!(
            "Intent unit `{unit}` is not an accepted DEC-018 unit for dimension `{field_dimension}` on `{field_path}`.{stored}"
        ),
        remediation,
        vec![target_ref.to_string()],
    );
}

/// The one rule for editing a stored `{ value, unit }` quantity in place
/// (issue 382; DEL-16-02 REQ-010 and AC-006). It serves every quantity whose
/// unit is stored beside its value: the existing-quantity fields and the
/// present optional quantity slots alike.
///
/// A bare number carries no unit of its own, so it is read in the stored
/// unit: the intent must name that unit, or the edit is refused with the
/// stored unit and the explicit-pair route named. Nothing is converted and
/// the number is never written beside a unit it was not entered in. An
/// explicit `{ value, unit }` payload is the route that changes the unit, and
/// the caller writes its value and unit together.
///
/// The caller has already judged the entered unit against the field's own
/// dimension. Returns whether the edit may proceed.
fn stored_pair_edit_names_its_unit(
    has_explicit_pair: bool,
    unit: &str,
    stored_unit: &str,
    target_ref: &str,
    field_path: &str,
    checker: &mut Checker,
) -> bool {
    if has_explicit_pair || unit == stored_unit {
        return true;
    }
    checker.unit_state = "blocked";
    checker.push(
        "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
        "blocking",
        format!(
            "Intent unit `{unit}` does not match stored unit `{stored_unit}` for `{field_path}`; a bare number is read in the stored unit, changing the stored unit requires the explicit value-and-unit payload, and no silent conversion is performed."
        ),
        "Send the bare number with the stored unit, or send the replacement as an explicit JSON value/unit pair whose unit is the intent's unit.",
        vec![target_ref.to_string()],
    );
    false
}

fn check_before(
    current: &str,
    claimed_before: &str,
    target_ref: &str,
    field_path: &str,
    checker: &mut Checker,
) {
    if current == claimed_before {
        checker.before_state = "passed";
    } else {
        checker.before_state = "blocked_stale";
        checker.push(
            "OP-STALE-BEFORE-VALUE",
            "blocking",
            format!(
                "Intent before-value `{claimed_before}` no longer matches the current value `{current}` of `{field_path}`."
            ),
            "Re-queue the edit from the current model state; stale intents are not applied.",
            vec![target_ref.to_string()],
        );
    }
}

fn check_before_numeric(
    current: f64,
    claimed_before: &str,
    target_ref: &str,
    field_path: &str,
    checker: &mut Checker,
) {
    // Numeric comparison avoids cross-language float formatting differences
    // between the UI (ECMAScript number-to-string) and this crate.
    let matches = parse_finite_number(claimed_before)
        .map(|claimed| claimed == current)
        .unwrap_or(false);
    if matches {
        checker.before_state = "passed";
    } else {
        checker.before_state = "blocked_stale";
        checker.push(
            "OP-STALE-BEFORE-VALUE",
            "blocking",
            format!(
                "Intent before-value `{claimed_before}` no longer matches the current value `{}` of `{field_path}`.",
                display_number(current)
            ),
            "Re-queue the edit from the current model state; stale intents are not applied.",
            vec![target_ref.to_string()],
        );
    }
}

fn apply_resolved_field(
    model: &mut Value,
    object_type: &str,
    target_ref: &str,
    field: &ResolvedField,
    checker: &mut Checker,
) -> bool {
    let Some(collection) = collection_for(object_type) else {
        return false;
    };
    let Some(entity) = find_entity_mut(model, collection, target_ref) else {
        checker.push(
            "OP-TARGET-NOT-FOUND",
            "blocking",
            format!("Target `{target_ref}` disappeared from `{collection}` during apply."),
            "Refresh the editor intent against the current model document.",
            vec![target_ref.to_string()],
        );
        return false;
    };
    let main_written = match field.write_mode {
        WriteMode::RequireExisting => match value_at_segments_mut(entity, &field.segments) {
            Some(slot) => {
                *slot = field.applied_value.clone();
                true
            }
            None => false,
        },
        WriteMode::CreatePath => {
            write_value_creating_path(entity, &field.segments, &field.applied_value)
        }
    };
    if !main_written {
        checker.push(
            "OP-FIELD-NOT-PRESENT",
            "blocking",
            format!(
                "Field path `{}` could not be resolved for write on `{target_ref}`.",
                field.segments.join(".")
            ),
            "Refresh the editor intent against the current model document.",
            vec![target_ref.to_string()],
        );
        return false;
    }
    for (segments, value) in &field.additional_writes {
        let extra_written = match field.write_mode {
            WriteMode::RequireExisting => match value_at_segments_mut(entity, segments) {
                Some(slot) => {
                    *slot = value.clone();
                    true
                }
                None => false,
            },
            WriteMode::CreatePath => write_value_creating_path(entity, segments, value),
        };
        if !extra_written {
            checker.push(
                "OP-FIELD-NOT-PRESENT",
                "blocking",
                format!(
                    "Field path `{}` could not be resolved for write on `{target_ref}`.",
                    segments.join(".")
                ),
                "Refresh the editor intent against the current model document.",
                vec![target_ref.to_string()],
            );
            return false;
        }
    }
    if object_type == "Load"
        && entity
            .get("modulus_basis_ref")
            .is_some_and(|value| !value.is_null())
        && entity
            .get("modulus_basis_temperature")
            .is_some_and(|value| !value.is_null())
    {
        checker.push(
            "OP-MODULUS-BASIS-SELECTION-CONFLICT",
            "blocking",
            "A load case cannot carry both modulus_basis_ref and modulus_basis_temperature."
                .to_string(),
            "Clear the existing exact-id or solve-temperature basis before authoring the alternative DEC-077 selection.",
            vec![target_ref.to_string()],
        );
        return false;
    }
    let _ = field.kind;
    true
}

/// Write `value` at `segments` inside `entity`, creating missing
/// intermediate objects along the way (optional schema slots being
/// authored). Array segments must already exist and resolve by index —
/// arrays are never created implicitly — and an existing non-object
/// intermediate is a failure, never silently overwritten. Deterministic:
/// object-key insertion order does not affect the RFC 8785 canonical form.
fn write_value_creating_path(entity: &mut Value, segments: &[String], value: &Value) -> bool {
    let Some((last, parents)) = segments.split_last() else {
        return false;
    };
    let mut current = entity;
    for segment in parents {
        if current.is_array() {
            let Ok(index) = segment.parse::<usize>() else {
                return false;
            };
            let Some(next) = current.get_mut(index) else {
                return false;
            };
            current = next;
            continue;
        }
        let Some(map) = current.as_object_mut() else {
            return false;
        };
        let next = map
            .entry(segment.clone())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        current = next;
    }
    let Some(map) = current.as_object_mut() else {
        return false;
    };
    map.insert(last.clone(), value.clone());
    true
}

fn apply_created_node(model: &mut Value, node: &Value) -> bool {
    let Some(nodes) = model.get_mut("nodes").and_then(Value::as_array_mut) else {
        return false;
    };
    nodes.push(node.clone());
    true
}

fn apply_deleted_node(model: &mut Value, node_id: &str) -> bool {
    let Some(nodes) = model.get_mut("nodes").and_then(Value::as_array_mut) else {
        return false;
    };
    let Some(index) = nodes
        .iter()
        .position(|node| node.get("id").and_then(Value::as_str) == Some(node_id))
    else {
        return false;
    };
    nodes.remove(index);
    true
}

fn apply_created_pipe(model: &mut Value, pipe: &Value) -> bool {
    let Some(pipes) = model.get_mut("pipe_segments").and_then(Value::as_array_mut) else {
        return false;
    };
    pipes.push(pipe.clone());
    true
}

fn apply_created_component(model: &mut Value, component: &Value) -> bool {
    let Some(components) = model.get_mut("components").and_then(Value::as_array_mut) else {
        return false;
    };
    components.push(component.clone());
    true
}

fn apply_deleted_pipe(model: &mut Value, pipe_id: &str) -> bool {
    let Some(pipes) = model.get_mut("pipe_segments").and_then(Value::as_array_mut) else {
        return false;
    };
    let Some(index) = pipes
        .iter()
        .position(|pipe| pipe.get("id").and_then(Value::as_str) == Some(pipe_id))
    else {
        return false;
    };
    pipes.remove(index);
    // W-13 §3.2: the pipe leaves its line in the same operation.
    model_data_authoring::remove_pipe_from_lines(model, pipe_id);
    true
}

fn apply_created_section(model: &mut Value, section: &Value) -> bool {
    if model.get("sections").is_none() {
        model["sections"] = Value::Array(Vec::new());
    }
    let Some(sections) = model.get_mut("sections").and_then(Value::as_array_mut) else {
        return false;
    };
    sections.push(section.clone());
    true
}

fn apply_created_material(model: &mut Value, material: &Value) -> bool {
    if model.get("materials").is_none() {
        model["materials"] = Value::Array(Vec::new());
    }
    let Some(materials) = model.get_mut("materials").and_then(Value::as_array_mut) else {
        return false;
    };
    materials.push(material.clone());
    true
}

fn apply_created_support(model: &mut Value, support: &Value) -> bool {
    let Some(supports) = model.get_mut("supports").and_then(Value::as_array_mut) else {
        return false;
    };
    supports.push(support.clone());
    true
}

fn apply_created_load_case(model: &mut Value, load_case: &Value) -> bool {
    let Some(load_cases) = model.get_mut("load_cases").and_then(Value::as_array_mut) else {
        return false;
    };
    load_cases.push(load_case.clone());
    true
}

fn apply_deleted_load_case(model: &mut Value, load_case_id: &str) -> bool {
    let Some(load_cases) = model.get_mut("load_cases").and_then(Value::as_array_mut) else {
        return false;
    };
    let Some(index) = load_cases
        .iter()
        .position(|load_case| load_case.get("id").and_then(Value::as_str) == Some(load_case_id))
    else {
        return false;
    };
    load_cases.remove(index);
    true
}

fn apply_created_primitive_load(
    model: &mut Value,
    load_case_id: &str,
    primitive_load: &Value,
) -> bool {
    let Some(load_case) = find_entity_mut(model, "load_cases", load_case_id) else {
        return false;
    };
    if load_case.get("primitive_loads").is_none() {
        load_case["primitive_loads"] = Value::Array(Vec::new());
    }
    let Some(primitive_loads) = load_case
        .get_mut("primitive_loads")
        .and_then(Value::as_array_mut)
    else {
        return false;
    };
    primitive_loads.push(primitive_load.clone());
    true
}

fn apply_deleted_primitive_load(
    model: &mut Value,
    load_case_id: &str,
    primitive_index: usize,
) -> bool {
    let Some(load_case) = find_entity_mut(model, "load_cases", load_case_id) else {
        return false;
    };
    let Some(primitive_loads) = load_case
        .get_mut("primitive_loads")
        .and_then(Value::as_array_mut)
    else {
        return false;
    };
    if primitive_index >= primitive_loads.len() {
        return false;
    }
    primitive_loads.remove(primitive_index);
    true
}

fn apply_created_combination(model: &mut Value, combination: &Value, index: Option<usize>) -> bool {
    if model.get("combinations").is_none() {
        model["combinations"] = Value::Array(Vec::new());
    }
    let Some(combinations) = model.get_mut("combinations").and_then(Value::as_array_mut) else {
        return false;
    };
    match index {
        Some(index) if index <= combinations.len() => combinations.insert(index, combination.clone()),
        Some(_) => return false,
        None => combinations.push(combination.clone()),
    }
    true
}

fn apply_deleted_combination(model: &mut Value, combination_id: &str) -> bool {
    let Some(combinations) = model.get_mut("combinations").and_then(Value::as_array_mut) else {
        return false;
    };
    let Some(index) = combinations.iter().position(|combination| {
        combination.get("id").and_then(Value::as_str) == Some(combination_id)
    }) else {
        return false;
    };
    combinations.remove(index);
    true
}

fn apply_created_combination_term(model: &mut Value, combination_id: &str, term: &Value, index: Option<usize>) -> bool {
    let Some(combination) = find_entity_mut(model, "combinations", combination_id) else {
        return false;
    };
    let Some(terms) = combination.get_mut("terms").and_then(Value::as_array_mut) else {
        return false;
    };
    match index {
        Some(index) if index <= terms.len() => terms.insert(index, term.clone()),
        Some(_) => return false,
        None => terms.push(term.clone()),
    }
    true
}

fn apply_deleted_combination_term(
    model: &mut Value,
    combination_id: &str,
    term_index: usize,
) -> bool {
    let Some(combination) = find_entity_mut(model, "combinations", combination_id) else {
        return false;
    };
    let Some(terms) = combination.get_mut("terms").and_then(Value::as_array_mut) else {
        return false;
    };
    if term_index >= terms.len() {
        return false;
    }
    terms.remove(term_index);
    true
}

fn apply_deleted_support(model: &mut Value, support_id: &str) -> bool {
    let Some(supports) = model.get_mut("supports").and_then(Value::as_array_mut) else {
        return false;
    };
    let Some(index) = supports
        .iter()
        .position(|support| support.get("id").and_then(Value::as_str) == Some(support_id))
    else {
        return false;
    };
    supports.remove(index);
    true
}

fn model_basis_evidence(model: &Value, claimed_model_hash: Option<&Value>) -> ModelBasisEvidence {
    let backend_model_hash = format!("sha256:{}", sha256_hex(&canonical_json(model)));
    match claimed_model_hash {
        Some(claim) if !claim.is_null() => {
            let claimed_value = claim
                .get("value")
                .and_then(Value::as_str)
                .unwrap_or("claimed_hash_value_missing")
                .to_string();
            let claimed_canonicalization = claim
                .get("canonicalization")
                .and_then(Value::as_str)
                .unwrap_or("claimed_canonicalization_missing")
                .to_string();
            ModelBasisEvidence {
                claimed_model_hash: claimed_value,
                claimed_hash_canonicalization: claimed_canonicalization,
                backend_model_hash,
                backend_canonicalization: BACKEND_CANONICALIZATION.to_string(),
                // Conservative initial state. `run` replaces it with the
                // exact matched, mismatched, invalid, or unsupported terminal
                // status in `check_claimed_model_hash` before returning.
                binding_status: "claimed_model_hash_metadata_invalid".to_string(),
            }
        }
        _ => ModelBasisEvidence {
            claimed_model_hash: "not_provided".to_string(),
            claimed_hash_canonicalization: "not_provided".to_string(),
            backend_model_hash,
            backend_canonicalization: BACKEND_CANONICALIZATION.to_string(),
            binding_status: "no_claimed_hash_before_state_check_is_the_staleness_guard".to_string(),
        },
    }
}

/// Fail closed before preview/application when a caller supplies model-hash
/// evidence that is malformed, cannot be compared to this engine's current
/// hash basis, or describes a different model snapshot.
///
/// An absent claim deliberately preserves the established before-state
/// staleness guard. Equality is meaningful only for SHA-256 over the complete
/// RFC 8785/JCS `model_payload`, which is exactly the backend hash computed in
/// `model_basis_evidence`.
fn check_claimed_model_hash(
    claimed_model_hash: Option<&Value>,
    model_basis: &mut ModelBasisEvidence,
    operation_id: &str,
    checker: &mut Checker,
) {
    let Some(claim) = claimed_model_hash.filter(|claim| !claim.is_null()) else {
        return;
    };
    let Some(claim) = claim.as_object() else {
        model_basis.binding_status = "claimed_model_hash_metadata_invalid".to_string();
        checker.schema_blocked = true;
        checker.push(
            "OP-CLAIMED-MODEL-HASH-METADATA-INVALID",
            "blocking",
            "Claimed model hash evidence must be an object with string algorithm, canonicalization, payload_scope, and value fields.".to_string(),
            "Recompute the current model-payload hash through the authoritative engine and retry with complete hash evidence.",
            vec![operation_id.to_string()],
        );
        return;
    };

    let string_field = |name: &str| {
        claim
            .get(name)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
    };
    let (Some(algorithm), Some(canonicalization), Some(payload_scope), Some(value)) = (
        string_field("algorithm"),
        string_field("canonicalization"),
        string_field("payload_scope"),
        string_field("value"),
    ) else {
        model_basis.binding_status = "claimed_model_hash_metadata_invalid".to_string();
        checker.schema_blocked = true;
        checker.push(
            "OP-CLAIMED-MODEL-HASH-METADATA-INVALID",
            "blocking",
            "Claimed model hash evidence must provide non-empty string algorithm, canonicalization, payload_scope, and value fields.".to_string(),
            "Recompute the current model-payload hash through the authoritative engine and retry with complete hash evidence.",
            vec![operation_id.to_string()],
        );
        return;
    };

    if algorithm != "sha256"
        || canonicalization != BACKEND_CANONICALIZATION
        || payload_scope != "model_payload"
    {
        model_basis.binding_status = "claimed_model_hash_metadata_unsupported".to_string();
        checker.schema_blocked = true;
        checker.push(
            "OP-CLAIMED-MODEL-HASH-METADATA-UNSUPPORTED",
            "blocking",
            format!(
                "Claimed model hash metadata `{algorithm}` / `{canonicalization}` / `{payload_scope}` cannot be compared with the backend `sha256` / `{BACKEND_CANONICALIZATION}` / `model_payload` basis."
            ),
            "Recompute the complete model payload with SHA-256 over RFC 8785/JCS canonical JSON before retrying.",
            vec![operation_id.to_string()],
        );
        return;
    }

    let digest = value.strip_prefix("sha256:");
    let hash_is_well_formed = digest.is_some_and(|digest| {
        digest.len() == 64
            && digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    });
    if !hash_is_well_formed {
        model_basis.binding_status = "claimed_model_hash_metadata_invalid".to_string();
        checker.schema_blocked = true;
        checker.push(
            "OP-CLAIMED-MODEL-HASH-METADATA-INVALID",
            "blocking",
            "Claimed SHA-256 model hash value must use the `sha256:` prefix followed by exactly 64 lowercase hexadecimal characters.".to_string(),
            "Recompute the current model-payload hash through the authoritative engine and retry with a well-formed value.",
            vec![operation_id.to_string()],
        );
        return;
    }

    if value != model_basis.backend_model_hash {
        model_basis.binding_status =
            "claimed_model_hash_mismatch_current_backend_model".to_string();
        checker.push(
            "OP-CLAIMED-MODEL-HASH-MISMATCH",
            "blocking",
            format!(
                "Claimed model hash `{value}` does not match the current backend model hash `{}`; the operation is stale and was not applied.",
                model_basis.backend_model_hash
            ),
            "Refresh from the current model snapshot, review the regenerated diff, and explicitly accept a new operation before applying.",
            vec![operation_id.to_string()],
        );
    } else {
        model_basis.binding_status = "claimed_model_hash_matches_current_backend_model".to_string();
    }
}

/// Resolve the stable point id from the exact DEC-092 dynamic edit path:
/// `temperature_points.<point-id>.shear_modulus.value`.
///
/// Prefix/suffix parsing deliberately preserves dots inside schema-valid
/// point ids; treating the whole path as dot-delimited segments would make a
/// valid id such as `temperature.point:hot` impossible to address.
fn material_temperature_point_shear_modulus_id(field_path: &str) -> Option<&str> {
    let point_id = field_path
        .strip_prefix("temperature_points.")?
        .strip_suffix(".shear_modulus.value")?;
    (!point_id.is_empty()).then_some(point_id)
}

/// The dimension a primitive load's magnitude carries, by its authored
/// category: the one mapping that creation checks a new primitive against and
/// that a magnitude edit reads an existing primitive by. `category` is one of
/// the authored categories creation admits, a node-targeted `weight` already
/// read as the concentrated force or moment it is checked as; an imposed
/// displacement is a rotation on a rotational DOF.
fn authored_primitive_magnitude_dimension(category: &str, direction: &str) -> &'static str {
    match category {
        "distributed_force" => "force_per_length",
        "concentrated_moment" => "moment",
        "thermal" => "temperature_interval",
        "imposed_displacement" if matches!(direction, "RX" | "RY" | "RZ") => "rotation",
        "imposed_displacement" => "displacement",
        _ => "force",
    }
}

/// The governed dimension of a stored primitive load's magnitude, from its
/// category, target and direction; `None` where they give no single one.
///
/// This is the load builder's contract for the magnitude it consumes
/// (`core/loads/primitive_loads`: the node, element and imposed dimension
/// rules), read from the stored record, with the directions the solve reads
/// (`parse_direction`, `parse_dof`). A body load (`weight`,
/// `distributed_force`, `wind`, `seismic`, `occasional`, and the concentrated
/// force and moment the builder reads as occasional) is a force at a node, or
/// a moment about a rotational direction, and a force per length along an
/// element in a translational direction. A thermal load on an element is a
/// temperature interval. An imposed displacement at a support is a
/// displacement, or a rotation on a rotational DOF, where the target DOF and
/// the direction name the same frame DOF. A `hydrotest` primitive on an
/// element admits a pressure, which is retired, or a force per length: it is
/// governed only where the record itself states the force per length. A
/// retired `pressure` primitive, a direction the solve does not read, a
/// support motion whose target DOF and direction disagree, and any other
/// category or target are not governed, and are not edited in place: the
/// solve refuses each of them. On every shape creation admits this agrees
/// with `authored_primitive_magnitude_dimension`.
fn stored_primitive_magnitude_dimension(
    category: &str,
    target_type: &str,
    target_dof: &str,
    direction: &str,
    stored_dimension: &str,
) -> Option<&'static str> {
    // The frame DOF a token names: its axis and whether it is rotational.
    let frame_dof = |token: &str| match token {
        "UX" | "Ux" | "ux" => Some(('x', false)),
        "UY" | "Uy" | "uy" => Some(('y', false)),
        "UZ" | "Uz" | "uz" => Some(('z', false)),
        "RX" | "Rx" | "rx" => Some(('x', true)),
        "RY" | "Ry" | "ry" => Some(('y', true)),
        "RZ" | "Rz" | "rz" => Some(('z', true)),
        _ => None,
    };
    let rotational = match direction {
        "global_x" | "GLOBAL_X" | "global_y" | "GLOBAL_Y" | "global_z" | "GLOBAL_Z" => false,
        "rotation_x" | "rotation_y" | "rotation_z" => true,
        token => frame_dof(token)?.1,
    };
    let body_load = matches!(
        category,
        "weight"
            | "distributed_force"
            | "wind"
            | "seismic"
            | "occasional"
            | "concentrated_force"
            | "concentrated_moment"
    );
    match target_type {
        "node" if body_load => Some(if rotational { "moment" } else { "force" }),
        "element" if body_load && !rotational => Some("force_per_length"),
        "element" if category == "thermal" => Some("temperature_interval"),
        "element"
            if category == "hydrotest" && stored_dimension == "force_per_length" && !rotational =>
        {
            Some("force_per_length")
        }
        "support"
            if category == "imposed_displacement"
                && frame_dof(direction).is_some()
                && frame_dof(direction) == frame_dof(target_dof) =>
        {
            Some(if rotational { "rotation" } else { "displacement" })
        }
        _ => None,
    }
}

fn is_primitive_magnitude_path(field_path: &str) -> bool {
    let segments: Vec<&str> = field_path.split('.').collect();
    segments.len() == 4
        && segments[0] == "primitive_loads"
        && segments[1].chars().all(|ch| ch.is_ascii_digit())
        && !segments[1].is_empty()
        && segments[2] == "magnitude"
        && segments[3] == "value"
}

fn parse_quantity_edit(
    after: &str,
    target_ref: &str,
    field_path: &str,
    checker: &mut Checker,
) -> Option<Option<QuantityEdit>> {
    let trimmed = after.trim();
    if !trimmed.starts_with('{') {
        return Some(None);
    }
    let Ok(value) = serde_json::from_str::<Value>(trimmed) else {
        checker.push(
            "OP-QUANTITY-PAYLOAD-INVALID",
            "blocking",
            format!("Quantity payload `{after}` is not valid JSON."),
            "Refresh the quantity edit intent from the selected value and unit fields.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(record) = value.as_object() else {
        checker.push(
            "OP-QUANTITY-PAYLOAD-INVALID",
            "blocking",
            "Quantity payload must be a JSON object with value and unit.".to_string(),
            "Refresh the quantity edit intent from the selected value and unit fields.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let Some(value) = record
        .get("value")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
    else {
        checker.push(
            "OP-VALUE-NOT-NUMERIC",
            "blocking",
            format!("Quantity payload for `{field_path}` must carry a finite numeric value."),
            "Provide a finite quantity value.",
            vec![target_ref.to_string()],
        );
        return None;
    };
    let unit = record
        .get("unit")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if unit.is_empty() {
        checker.unit_state = "blocked";
        checker.push(
            "OP-QUANTITY-PAYLOAD-INVALID",
            "blocking",
            "Quantity payload must carry a non-empty unit.".to_string(),
            "Select an explicit quantity unit.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    Some(Some(QuantityEdit {
        value,
        unit: unit.to_string(),
    }))
}

fn is_combination_term_factor_path(field_path: &str) -> bool {
    let segments: Vec<&str> = field_path.split('.').collect();
    segments.len() == 3
        && segments[0] == "terms"
        && segments[1].chars().all(|ch| ch.is_ascii_digit())
        && !segments[1].is_empty()
        && segments[2] == "factor"
}

fn combination_term_index_from_field_path(field_path: &str) -> Option<usize> {
    let segments: Vec<&str> = field_path.split('.').collect();
    if segments.len() == 2
        && segments[0] == "terms"
        && segments[1].chars().all(|ch| ch.is_ascii_digit())
        && !segments[1].is_empty()
    {
        segments[1].parse::<usize>().ok()
    } else {
        None
    }
}

fn primitive_load_index_from_field_path(field_path: &str) -> Option<usize> {
    let segments: Vec<&str> = field_path.split('.').collect();
    if segments.len() == 2
        && segments[0] == "primitive_loads"
        && segments[1].chars().all(|ch| ch.is_ascii_digit())
        && !segments[1].is_empty()
    {
        segments[1].parse::<usize>().ok()
    } else {
        None
    }
}

fn combination_term_display(load_case: &str, factor: f64) -> String {
    format!("{load_case} x {}", display_number(factor))
}

fn load_case_delete_display(load_case: &Value) -> Option<String> {
    let id = load_case.get("id").and_then(Value::as_str)?.trim();
    let label = load_case
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("TBD")
        .trim();
    let kind = load_case
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("TBD")
        .trim();
    let status = load_case
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("TBD")
        .trim();
    let primitive_count = load_case
        .get("primitive_loads")
        .and_then(Value::as_array)?
        .len();
    if id.is_empty() {
        return None;
    }
    Some(format!(
        "{id}; {label}; {kind}; {status}; primitives={primitive_count}"
    ))
}

/// Returns a blocking description when the stored combination record does not
/// already carry exactly the payload fields the requested basis evaluates;
/// `None` means the basis edit keeps the record honestly evaluable. Cross-
/// shape basis changes are re-authoring (delete + create), not field edits.
fn combination_basis_shape_mismatch(combination: &Value, target_basis: &str) -> Option<String> {
    let terms_is_array = combination.get("terms").is_some_and(Value::is_array);
    let has_terms = combination
        .get("terms")
        .and_then(Value::as_array)
        .is_some_and(|terms| !terms.is_empty());
    let has_field = |field: &str| {
        combination
            .get(field)
            .and_then(Value::as_str)
            .is_some_and(|value| !value.trim().is_empty())
    };
    let operand_ids = combination.get("operand_ids").and_then(Value::as_array);
    let has_operands = operand_ids.is_some_and(|ids| {
        !ids.is_empty()
            && ids
                .iter()
                .all(|id| id.as_str().is_some_and(|value| !value.trim().is_empty()))
    });
    let has_subtraction_fields = has_field("minuend_id") || has_field("subtrahend_id");
    let has_range_fields = operand_ids.is_some() || combination.get("mode").is_some();

    match target_basis {
        "mechanics" | "absolute_sum" | "srss" => {
            if !terms_is_array {
                return Some("the stored record has no terms array.".to_string());
            }
            if has_subtraction_fields || has_range_fields {
                return Some(
                    "the stored record carries subtraction or range-envelope fields that the mechanics basis does not evaluate."
                        .to_string(),
                );
            }
            None
        }
        "result_state_subtraction" => {
            if has_terms || has_range_fields {
                return Some(
                    "the stored record carries terms or range-envelope fields that the subtraction basis does not evaluate."
                        .to_string(),
                );
            }
            if !(has_field("minuend_id") && has_field("subtrahend_id")) {
                return Some(
                    "the stored record does not carry the minuend_id and subtrahend_id load-case references the subtraction basis evaluates."
                        .to_string(),
                );
            }
            None
        }
        "range_envelope" => {
            if has_terms || has_subtraction_fields {
                return Some(
                    "the stored record carries terms or subtraction fields that the range-envelope basis does not evaluate."
                        .to_string(),
                );
            }
            let mode_known = combination
                .get("mode")
                .and_then(Value::as_str)
                .is_some_and(|mode| COMBINATION_RANGE_MODE_TOKENS.contains(&mode.trim()));
            if !has_operands || !mode_known {
                return Some(
                    "the stored record does not carry the non-empty operand_ids list and closed-set mode the range-envelope basis evaluates."
                        .to_string(),
                );
            }
            None
        }
        _ => Some(format!("`{target_basis}` is not an evaluable basis.")),
    }
}

fn combination_delete_display(combination: &Value) -> Option<String> {
    let id = combination.get("id").and_then(Value::as_str)?.trim();
    let label = combination
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("TBD")
        .trim();
    let basis = combination
        .get("basis")
        .and_then(Value::as_str)
        .unwrap_or("TBD")
        .trim();
    let terms = combination.get("terms").and_then(Value::as_array)?;
    let mut term_items = Vec::new();
    for term in terms {
        let load_case = term.get("load_case").and_then(Value::as_str)?.trim();
        let factor = term.get("factor").and_then(Value::as_f64)?;
        if load_case.is_empty() || !factor.is_finite() {
            return None;
        }
        term_items.push(combination_term_display(load_case, factor));
    }
    let term_display = if term_items.is_empty() {
        "none".to_string()
    } else {
        term_items.join("; ")
    };
    Some(format!(
        "{id}; {label}; basis={basis}; terms={term_display}"
    ))
}

fn primitive_load_delete_display(primitive_load: &Value) -> Option<(String, String, String)> {
    let id = primitive_load.get("id").and_then(Value::as_str)?.trim();
    let category = primitive_load
        .get("category")
        .and_then(Value::as_str)
        .unwrap_or("TBD")
        .trim();
    let target = primitive_load_target_display(primitive_load);
    let direction = primitive_load
        .get("direction")
        .and_then(Value::as_str)
        .unwrap_or("TBD")
        .trim();
    let dimension = primitive_load
        .get("dimension")
        .and_then(Value::as_str)?
        .trim();
    let magnitude = primitive_load.get("magnitude")?.as_object()?;
    let value = magnitude.get("value")?.as_f64()?;
    if !value.is_finite() {
        return None;
    }
    let unit = magnitude.get("unit").and_then(Value::as_str)?.trim();
    if id.is_empty() || dimension.is_empty() || unit.is_empty() {
        return None;
    }
    Some((
        format!(
            "{id}; {category}; {target}; {direction}; {} {unit}; {dimension}",
            display_number(value)
        ),
        unit.to_string(),
        dimension.to_string(),
    ))
}

fn primitive_load_target_display(primitive_load: &Value) -> String {
    let Some(target) = primitive_load.get("target").and_then(Value::as_object) else {
        return "target:TBD".to_string();
    };
    let target_type = target
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("target")
        .trim();
    for key in ["pipe", "node", "support"] {
        if let Some(value) = target.get(key).and_then(Value::as_str) {
            return format!("{target_type}:{}", value.trim());
        }
    }
    format!("{target_type}:TBD")
}

fn dimensioned_quantity(
    record: &serde_json::Map<String, Value>,
    path: &[&str],
    dimension: Dimension,
    require_positive: bool,
) -> Option<EnteredQuantity> {
    let quantity = value_in_object(record, path)?.as_object()?;
    let unit = quantity.get("unit").and_then(Value::as_str)?.trim();
    if !unit_symbol_matches_dimension(unit, dimension) {
        return None;
    }
    let value = quantity.get("value").and_then(Value::as_f64)?;
    if !value.is_finite() || (require_positive && value <= 0.0) {
        return None;
    }
    Some(EnteredQuantity {
        value,
        unit: unit.to_string(),
    })
}

fn dimensioned_quantity_any_sign(
    record: &serde_json::Map<String, Value>,
    path: &[&str],
    dimension: Dimension,
) -> Option<EnteredQuantity> {
    dimensioned_quantity(record, path, dimension, false)
}

fn quantity_value_in_unit(
    quantity: &EnteredQuantity,
    target_unit: &str,
    dimension: Dimension,
) -> Option<f64> {
    let from = unit_by_symbol(&quantity.unit, dimension).ok()?;
    let to = unit_by_symbol(target_unit, dimension).ok()?;
    convert_for_dimension(quantity.value, dimension, from, to).ok()
}

fn length_value_in_unit(
    value: f64,
    unit: &str,
    target_unit: &str,
    target_ref: &str,
    label: &str,
    checker: &mut Checker,
) -> Option<f64> {
    let quantity = EnteredQuantity {
        value,
        unit: unit.to_string(),
    };
    let converted = quantity_value_in_unit(&quantity, target_unit, Dimension::Length);
    if converted.is_none() {
        checker.unit_state = "blocked";
        checker.push(
            "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE",
            "blocking",
            format!(
                "{label} unit could not be converted through the accepted DEC-018 length catalog."
            ),
            "Select an accepted length unit from the DEC-018 catalog.",
            vec![target_ref.to_string()],
        );
    }
    converted
}

fn unit_symbol_matches_dimension(symbol: &str, dimension: Dimension) -> bool {
    unit_by_symbol(symbol, dimension).is_ok()
}

fn vector_value(record: &serde_json::Map<String, Value>, key: &str) -> Option<(f64, f64, f64)> {
    let vector = record.get(key)?.as_object()?;
    let x = vector.get("x").and_then(Value::as_f64)?;
    let y = vector.get("y").and_then(Value::as_f64)?;
    let z = vector.get("z").and_then(Value::as_f64)?;
    if !x.is_finite() || !y.is_finite() || !z.is_finite() {
        return None;
    }
    (x != 0.0 || y != 0.0 || z != 0.0).then_some((x, y, z))
}

/// A support whose family is exactly `variable_spring_hanger` and whose hanger stiffness
/// names its acting DOF exactly (`UX`, `UY` or `UZ`) is solved as a spring on that DOF
/// (`LinearSupport::spring`), never through rigid restraint rows; its empty restraint list is
/// the authored form. Exact strings only: no default DOF, trimming or case folding. The rest
/// of the hanger (stiffness value and unit, loads, travel, source) is the rich validator's.
fn variable_spring_hanger_admits_empty_restraints(support: &Value) -> bool {
    support.get("family").and_then(Value::as_str) == Some("variable_spring_hanger")
        && matches!(
            support
                .get("hanger")
                .and_then(|hanger| hanger.get("stiffness"))
                .and_then(|stiffness| stiffness.get("dof"))
                .and_then(Value::as_str),
            Some("UX" | "UY" | "UZ")
        )
}

/// A support whose `nonlinear` member names its behaviour exactly (`one_way`, `gap`,
/// `lift_off` or `friction`) and a DOF exactly from the vocabulary the solve admits for it
/// (`UX`..`RZ` for one-way and lift-off; `UX`, `UY` or `UZ` for gap and friction, whose
/// rotational forms the solve refuses) acts on that DOF through the active-set loop
/// (`build_nonlinear_supports`); with no restraint and no stiffness it forms no linear row,
/// so its empty restraint list is the authored form (the reference system's RS-LO1). Exact
/// strings only, as for the hanger. The rest of the member is the rich validator's, and a
/// linear restraint on the same DOF stays the solve's `SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT`.
fn nonlinear_support_admits_empty_restraints(support: &Value) -> bool {
    let Some(nonlinear) = support.get("nonlinear") else {
        return false;
    };
    let dof = nonlinear.get("dof").and_then(Value::as_str);
    match nonlinear.get("behavior").and_then(Value::as_str) {
        Some("one_way" | "lift_off") => {
            matches!(dof, Some("UX" | "UY" | "UZ" | "RX" | "RY" | "RZ"))
        }
        Some("gap" | "friction") => matches!(dof, Some("UX" | "UY" | "UZ")),
        _ => false,
    }
}

/// The supports whose actually empty restraint list is their authored form; every other
/// support needs at least one restraint, on every route that writes the list.
pub(crate) fn support_admits_empty_restraints(support: &Value) -> bool {
    variable_spring_hanger_admits_empty_restraints(support)
        || nonlinear_support_admits_empty_restraints(support)
}

/// `empty_admitted` is the caller's context-aware exception (an actually empty list on a
/// support that admits it); every other empty result keeps `OP-RESTRAINT-SET-EMPTY`.
fn normalize_restraint_tokens(
    raw_tokens: Vec<String>,
    empty_admitted: bool,
    target_ref: &str,
    checker: &mut Checker,
) -> Option<Vec<String>> {
    let mut tokens: Vec<String> = Vec::new();
    for raw in raw_tokens {
        let token = raw.trim().to_ascii_uppercase();
        if token.is_empty() {
            continue;
        }
        if !RESTRAINT_TOKENS.contains(&token.as_str()) {
            checker.push(
                "OP-RESTRAINT-TOKEN-INVALID",
                "blocking",
                format!(
                    "Restraint token `{token}` is not in the restraint vocabulary {}.",
                    RESTRAINT_TOKENS.join("/")
                ),
                "Use comma-separated restraint direction tokens from the model vocabulary.",
                vec![target_ref.to_string()],
            );
            return None;
        }
        if !tokens.contains(&token) {
            tokens.push(token);
        }
    }
    if tokens.is_empty() && empty_admitted {
        return Some(tokens);
    }
    if tokens.is_empty() {
        checker.push(
            "OP-RESTRAINT-SET-EMPTY",
            "blocking",
            "Replacement restraint set is empty; removing a support entirely is a delete operation, not a field edit.".to_string(),
            "Provide at least one restraint direction token.",
            vec![target_ref.to_string()],
        );
        return None;
    }
    Some(tokens)
}

fn value_in_object<'a>(
    record: &'a serde_json::Map<String, Value>,
    path: &[&str],
) -> Option<&'a Value> {
    let mut current = record.get(*path.first()?)?;
    for segment in &path[1..] {
        current = current.get(*segment)?;
    }
    Some(current)
}

fn find_entity<'a>(model: &'a Value, collection: &str, entity_ref: &str) -> Option<&'a Value> {
    model
        .get(collection)?
        .as_array()?
        .iter()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(entity_ref))
}

fn find_primitive_load<'a>(model: &'a Value, primitive_ref: &str) -> Option<&'a Value> {
    model
        .get("load_cases")?
        .as_array()?
        .iter()
        .filter_map(|load_case| load_case.get("primitive_loads")?.as_array())
        .flat_map(|primitive_loads| primitive_loads.iter())
        .find(|item| item.get("id").and_then(Value::as_str) == Some(primitive_ref))
}

fn node_references(model: &Value, node_ref: &str) -> Vec<String> {
    let mut references = Vec::new();

    if let Some(pipes) = model.get("pipe_segments").and_then(Value::as_array) {
        for pipe in pipes {
            let pipe_id = pipe
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("pipe:unknown");
            let from = pipe.get("from").and_then(Value::as_str);
            let to = pipe.get("to").and_then(Value::as_str);
            if from == Some(node_ref) || to == Some(node_ref) {
                references.push(pipe_id.to_string());
            }
        }
    }

    if let Some(supports) = model.get("supports").and_then(Value::as_array) {
        for support in supports {
            let support_node = support.get("node").and_then(Value::as_str);
            if support_node == Some(node_ref) {
                references.push(
                    support
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or("support:unknown")
                        .to_string(),
                );
            }
        }
    }

    if let Some(components) = model.get("components").and_then(Value::as_array) {
        for component in components {
            let component_node = component.get("node").and_then(Value::as_str);
            if component_node == Some(node_ref) {
                references.push(
                    component
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or("component:unknown")
                        .to_string(),
                );
            }
        }
    }

    if let Some(load_cases) = model.get("load_cases").and_then(Value::as_array) {
        for load_case in load_cases {
            for region in load_case.get("pressure_regions").and_then(Value::as_array).into_iter().flatten() {
                if region.get("terminals").and_then(Value::as_array).is_some_and(|terminals| {
                    terminals.iter().any(|terminal| terminal.get("node_ref").and_then(Value::as_str) == Some(node_ref))
                }) {
                    references.push(format!("{}.pressure_regions.{}", load_case.get("id").and_then(Value::as_str).unwrap_or("load_case:unknown"), region.get("id").and_then(Value::as_str).unwrap_or("region:unknown")));
                }
            }
            let Some(primitive_loads) = load_case.get("primitive_loads").and_then(Value::as_array)
            else {
                continue;
            };
            for primitive_load in primitive_loads {
                let target_node = primitive_load
                    .get("target")
                    .and_then(Value::as_object)
                    .and_then(|target| target.get("node"))
                    .and_then(Value::as_str);
                if target_node == Some(node_ref) {
                    references.push(
                        primitive_load
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or("primitive_load:unknown")
                            .to_string(),
                    );
                }
            }
        }
    }

    references.sort();
    references.dedup();
    references
}

fn node_delete_display(node: &Value) -> String {
    let label = node
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let Some(position) = node.get("position").and_then(Value::as_object) else {
        return String::new();
    };
    let x = position
        .get("x")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite());
    let y = position
        .get("y")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite());
    let z = position
        .get("z")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite());
    if label.is_empty() || x.is_none() || y.is_none() || z.is_none() {
        return String::new();
    }
    format!(
        "{label}; x={}; y={}; z={}",
        display_number(x.unwrap()),
        display_number(y.unwrap()),
        display_number(z.unwrap())
    )
}

fn support_primitive_load_references(model: &Value, support_ref: &str) -> Vec<String> {
    let Some(load_cases) = model.get("load_cases").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut references = Vec::new();
    for load_case in load_cases {
        let Some(primitive_loads) = load_case.get("primitive_loads").and_then(Value::as_array)
        else {
            continue;
        };
        for primitive_load in primitive_loads {
            let target_support = primitive_load
                .get("target")
                .and_then(Value::as_object)
                .and_then(|target| target.get("support"))
                .and_then(Value::as_str);
            if target_support == Some(support_ref) {
                references.push(
                    primitive_load
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or("primitive_load:unknown")
                        .to_string(),
                );
            }
        }
    }
    references.sort();
    references.dedup();
    references
}

fn pipe_primitive_load_references(model: &Value, pipe_ref: &str) -> Vec<String> {
    let Some(load_cases) = model.get("load_cases").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut references = Vec::new();
    for load_case in load_cases {
        for region in load_case.get("pressure_regions").and_then(Value::as_array).into_iter().flatten() {
            if region.get("member_pipe_ids").and_then(Value::as_array).is_some_and(|members| {
                members.iter().any(|member| member.as_str() == Some(pipe_ref))
            }) {
                references.push(format!("{}.pressure_regions.{}", load_case.get("id").and_then(Value::as_str).unwrap_or("load_case:unknown"), region.get("id").and_then(Value::as_str).unwrap_or("region:unknown")));
            }
        }
        let Some(primitive_loads) = load_case.get("primitive_loads").and_then(Value::as_array)
        else {
            continue;
        };
        for primitive_load in primitive_loads {
            let target_pipe = primitive_load
                .get("target")
                .and_then(Value::as_object)
                .and_then(|target| target.get("pipe"))
                .and_then(Value::as_str);
            if target_pipe == Some(pipe_ref) {
                references.push(
                    primitive_load
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or("primitive_load:unknown")
                        .to_string(),
                );
            }
        }
    }
    references.sort();
    references.dedup();
    references
}

fn pipe_delete_display(pipe: &Value) -> String {
    let label = pipe
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let from = pipe
        .get("from")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let to = pipe.get("to").and_then(Value::as_str).unwrap_or("").trim();
    let material = pipe
        .get("material")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if label.is_empty() || from.is_empty() || to.is_empty() || material.is_empty() {
        return String::new();
    }
    format!("{label}; {from}->{to}; material={material}")
}

/// Every other combination's operand that names `combination_ref`: a term's
/// `combination`, `minuend_id`, `subtrahend_id` or an `operand_ids` entry.
fn combination_operand_references(model: &Value, combination_ref: &str) -> Vec<String> {
    let Some(combinations) = model.get("combinations").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut references = Vec::new();
    for combination in combinations {
        let combination_id = combination
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("combination:unknown");
        if combination_id == combination_ref {
            continue;
        }
        if let Some(terms) = combination.get("terms").and_then(Value::as_array) {
            for (index, term) in terms.iter().enumerate() {
                if term.get("combination").and_then(Value::as_str) == Some(combination_ref) {
                    references.push(format!("{combination_id}.terms.{index}"));
                }
            }
        }
        for field in ["minuend_id", "subtrahend_id"] {
            if combination.get(field).and_then(Value::as_str) == Some(combination_ref) {
                references.push(format!("{combination_id}.{field}"));
            }
        }
        if let Some(operand_ids) = combination.get("operand_ids").and_then(Value::as_array) {
            for (index, operand) in operand_ids.iter().enumerate() {
                if operand.as_str() == Some(combination_ref) {
                    references.push(format!("{combination_id}.operand_ids.{index}"));
                }
            }
        }
    }
    references.sort();
    references.dedup();
    references
}

/// Whether `model_settings.pressure_elongation.operating_load_cases` names the load case.
fn load_case_named_by_pressure_elongation(model: &Value, load_case_ref: &str) -> bool {
    model
        .pointer("/model_settings/pressure_elongation/operating_load_cases")
        .and_then(Value::as_array)
        .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(load_case_ref)))
}

fn load_case_combination_references(model: &Value, load_case_ref: &str) -> Vec<String> {
    let Some(combinations) = model.get("combinations").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut references = Vec::new();
    for combination in combinations {
        let combination_id = combination
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("combination:unknown");
        if let Some(terms) = combination.get("terms").and_then(Value::as_array) {
            for (index, term) in terms.iter().enumerate() {
                let term_load_case = term.get("load_case").and_then(Value::as_str);
                if term_load_case == Some(load_case_ref) {
                    references.push(format!("{combination_id}.terms.{index}"));
                }
            }
        }
        for field in ["minuend_id", "subtrahend_id"] {
            if combination.get(field).and_then(Value::as_str) == Some(load_case_ref) {
                references.push(format!("{combination_id}.{field}"));
            }
        }
        if let Some(operand_ids) = combination.get("operand_ids").and_then(Value::as_array) {
            for (index, operand) in operand_ids.iter().enumerate() {
                if operand.as_str() == Some(load_case_ref) {
                    references.push(format!("{combination_id}.operand_ids.{index}"));
                }
            }
        }
    }
    references.sort();
    references.dedup();
    references
}

fn find_entity_mut<'a>(
    model: &'a mut Value,
    collection: &str,
    entity_ref: &str,
) -> Option<&'a mut Value> {
    model
        .get_mut(collection)?
        .as_array_mut()?
        .iter_mut()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(entity_ref))
}

fn value_at<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut current = value;
    for segment in path {
        current = current.get(segment)?;
    }
    Some(current)
}

fn string_at(value: &Value, path: &[&str]) -> Option<String> {
    value_at(value, path)
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn value_at_segments<'a>(value: &'a Value, segments: &[String]) -> Option<&'a Value> {
    let mut current = value;
    for segment in segments {
        current = match current {
            Value::Array(items) => items.get(segment.parse::<usize>().ok()?)?,
            _ => current.get(segment)?,
        };
    }
    Some(current)
}

fn value_at_segments_mut<'a>(value: &'a mut Value, segments: &[String]) -> Option<&'a mut Value> {
    let mut current = value;
    for segment in segments {
        current = match current {
            Value::Array(items) => items.get_mut(segment.parse::<usize>().ok()?)?,
            other => other.get_mut(segment)?,
        };
    }
    Some(current)
}

fn parse_finite_number(raw: &str) -> Option<f64> {
    let parsed = raw.trim().parse::<f64>().ok()?;
    parsed.is_finite().then_some(parsed)
}

/// Format a number the way the inspector displays integers and short floats;
/// used for diagnostics/diff display only — staleness checks are numeric.
/// The engine's number display, exactly as every delete before value and diff row
/// uses it (`display_number`): exported so the desktop takes the text from the engine
/// itself, never from a mirror of it (JavaScript and Rust choose differently between
/// two equally short round-trip digit strings, e.g. 1000000000000000.25).
pub fn display_number_text(value: f64) -> String {
    display_number(value)
}

fn display_number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// The engine's canonical JSON form — RFC 8785 (JCS) since completion-plan
/// H5: object keys sorted by UTF-16 code units, ECMAScript `Number::toString`
/// number rendering, `JSON.stringify` string escaping. Identical values now
/// produce identical canonical bytes in every lane (JS `JSON.stringify`
/// transport, raw-file serde parse, engine-internal serde value). Public
/// because it is the single canonicalization for every frontend hash seam
/// (completion-plan H1 / verification F-5a): the `wasm_api` exports wrap it
/// and the desktop `hashService` consumes those exports — no TypeScript
/// canonicalization exists. Implemented by the shared
/// `open_pipe_stress_canonical_json` crate, which the headless runner
/// checksums also use.
pub use open_pipe_stress_canonical_json::canonical_json;

/// Lowercase-hex SHA-256. Public for the same H1 / F-5a hash seam as
/// [`canonical_json`].
pub fn sha256_hex(payload: &str) -> String {
    let digest = Sha256::digest(payload.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_model() -> Value {
        json!({
            "schema_version": "0.9.0",
            "document_kind": "openpipestress.product_preview.model",
            "project": { "id": "project:test", "name": "Test", "units": { "length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "temperature": "degC" } },
            "materials": [
                {
                    "id": "material:steel",
                    "label": "Invented steel",
                    "elastic_modulus": { "value": 200000000000.0, "unit": "Pa" },
                    "shear_modulus": { "value": 77000000000.0, "unit": "Pa" },
                    "thermal_expansion_coefficient": { "value": 0.000012, "unit": "1/degC" },
                    "provenance": "invented_example"
                }
            ],
            "nodes": [
                { "id": "node:N-1", "label": "Anchor", "position": { "x": 0.0, "y": 0.0, "z": 0.0 }, "provenance": "invented_example" },
                { "id": "node:N-2", "label": "Elbow", "position": { "x": 3.2, "y": 0.0, "z": 0.0 }, "provenance": "invented_example" }
            ],
            "pipe_segments": [
                {
                    "id": "pipe:P-1",
                    "label": "Run",
                    "from": "node:N-1",
                    "to": "node:N-2",
                    "section": {
                        "outside_diameter": { "value": 0.168, "unit": "m" },
                        "wall_thickness": { "value": 0.007, "unit": "m" }
                    },
                    "material": "material:steel",
                    "provenance": "invented_example"
                }
            ],
            "supports": [
                { "id": "support:S-1", "label": "Anchor support", "node": "node:N-1", "restraints": ["UX", "UY", "UZ"], "provenance": "invented_example" }
            ],
            "components": [
                { "id": "component:C-1", "label": "Bend", "kind": "bend", "node": "node:N-2", "provenance": "invented_example" }
            ],
            "load_cases": [
                {
                    "id": "load:L-1",
                    "label": "Weight",
                    "kind": "primitive_user_load",
                    "status": "preview_only",
                    "provenance": "invented_example",
                    "primitive_loads": [
                        {
                            "id": "load:L-1-Z",
                            "category": "distributed_force",
                            "target": { "type": "element", "pipe": "pipe:P-1" },
                            "direction": "global_z",
                            "magnitude": { "value": -190.0, "unit": "N/m" },
                            "dimension": "force_per_length"
                        }
                    ]
                }
            ],
            "combinations": [
                { "id": "combination:C-OP", "label": "Operating", "basis": "mechanics", "terms": [], "provenance": "invented_example" }
            ],
            "diagnostics": []
        })
    }

    fn modify_intent(
        object_type: &str,
        target_ref: &str,
        change_kind: &str,
        field_path: &str,
        before: &str,
        after: &str,
        unit: &str,
        dimension: &str,
    ) -> Value {
        json!({
            "operation_id": format!("op:test-{}", field_path.replace('.', "-")),
            "operation_kind": "modify",
            "operation_status": "proposed",
            "author_type": "user",
            "target": { "object_type": object_type, "ref": target_ref },
            "change": {
                "change_id": format!("change:test-{}", field_path.replace('.', "-")),
                "change_kind": change_kind,
                "field_label": field_path,
                "field_path": field_path,
                "before": before,
                "after": after,
                "unit": unit,
                "dimension": dimension,
                "source_note": "test"
            },
            "validation": {
                "schema_validation": "not_run",
                "constraint_validation": "not_run",
                "unit_validation": "not_run",
                "diff_preview_status": "not_generated",
                "application_status": "not_applied"
            },
            "audit_boundary": {
                "mutation_route": "structured_operations_only",
                "direct_model_mutation_allowed": false,
                "requires_user_acceptance": true,
                "mutates_accepted_model_state": false
            },
            "professional_boundary": {
                "human_review_required": true,
                "software_makes_compliance_claim": false,
                "software_makes_certification_claim": false,
                "software_makes_sealing_claim": false,
                "software_makes_approval_claim": false,
                "software_makes_authentication_claim": false
            },
            "rationale": "test intent"
        })
    }

    fn sample_model_with_temperature_points() -> Value {
        let mut model = sample_model();
        model["materials"][0]["temperature_points"] = json!([
            {
                "id": "temperature-point:cold",
                "temperature": { "value": 20.0, "unit": "degC" },
                "elastic_modulus": { "value": 200000000000.0, "unit": "Pa" },
                "shear_modulus": { "value": 76000000000.0, "unit": "Pa" },
                "provenance": "invented_cold_user_input"
            },
            {
                "id": "temperature.point:hot",
                "temperature": { "value": 200.0, "unit": "degC" },
                "elastic_modulus": { "value": 180000000000.0, "unit": "Pa" },
                "shear_modulus": { "value": 68000000000.0, "unit": "Pa" },
                "provenance": "invented_hot_user_input"
            }
        ]);
        model
    }

    fn codes(outcome: &OperationOutcome) -> Vec<&str> {
        outcome
            .diagnostics
            .iter()
            .map(|item| item.code.as_str())
            .collect()
    }

    fn expansion_joint_payload() -> Value {
        json!({
            "id": "component:C-expansion-joint",
            "label": "User expansion joint",
            "kind": "expansion_joint",
            "node": "node:N-2",
            "geometry": {
                "expansion_joint_pipe_ref": "pipe:P-1",
                "effective_area": { "value": 27.9, "unit": "in^2" },
                "movement_limit": { "value": 1.75, "unit": "in" },
                "hardware_reference": "user_entered_tie_rod_limit_metadata",
                "manufacturer_reference": "user_entered_manufacturer_reference",
                "pressure_thrust_reference": "user_entered_pressure_thrust_review",
                "expansion_joint_source_reference": "user_entered_expansion_joint_geometry"
            },
            "modifiers": {
                "axial_stiffness_user_value": { "value": 3200000.0, "unit": "N/m" },
                "lateral_stiffness_user_value": { "value": 900000.0, "unit": "N/m" },
                "angular_stiffness_user_value": { "value": 480000.0, "unit": "N*m/rad" },
                "torsional_stiffness_user_value": { "value": 620000.0, "unit": "N*m/rad" },
                "source_reference": "user_entered_expansion_joint_stiffness"
            },
            "provenance": "user_entered_local_preview"
        })
    }

    fn expansion_joint_intent(payload: &Value) -> Value {
        let mut intent = modify_intent(
            "Component",
            "component:C-expansion-joint",
            "insert_component_symbol",
            "components",
            "not_present",
            &payload.to_string(),
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("insert");
        intent
    }

    fn binding_intent(model: &Value, pipe_id: &str, detach: bool) -> Value {
        let mut intent = modify_intent(
            "Element",
            pipe_id,
            if detach {
                "detach_section"
            } else {
                "assign_section"
            },
            "section_ref",
            &canonical_json(find_entity(model, "pipe_segments", pipe_id).unwrap()),
            if detach {
                r#"{"source_section_ref":"section:test"}"#
            } else {
                r#"{"section_ref":"section:test"}"#
            },
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("modify");
        intent
    }

    fn bound_test_model() -> Value {
        let mut model = entity_test_model();
        let mut second = model["pipe_segments"][0].clone();
        second["id"] = json!("pipe:P-2");
        let mut third = second.clone();
        third["id"] = json!("pipe:unbound");
        model["pipe_segments"]
            .as_array_mut()
            .unwrap()
            .extend([second, third]);
        for id in ["pipe:P-1", "pipe:P-2"] {
            let intent = binding_intent(&model, id, false);
            let outcome = apply_operation(&model, &intent, None);
            assert!(outcome.applied_model.is_some(), "{:?}", outcome.diagnostics);
            model = outcome.applied_model.unwrap();
        }
        model
    }

    #[test]
    fn shared_section_propagates_atomic_geometry_and_full_diffs_then_detaches() {
        let mut model = bound_test_model();
        model["pipe_segments"][0]["section"]["material_density"] =
            json!({"value":7850,"unit":"kg/m^3"});
        model["pipe_segments"][1]["section"]["mill_tolerance"] = json!({"value":1,"unit":"mm"});
        let saved = model.clone();
        let edit = modify_intent(
            "Section",
            "section:test",
            "set_field",
            "properties.outside_diameter.value",
            "100",
            r#"{"value":0.2,"unit":"m"}"#,
            "m",
            "length",
        );
        let preview = validate_operation(&model, &edit, None);
        let outcome = apply_operation(&model, &edit, None);
        assert_eq!(preview.diff_preview.len(), 3);
        assert_eq!(
            serde_json::to_value(&preview.diff_preview).unwrap(),
            serde_json::to_value(&outcome.diff_preview).unwrap()
        );
        let next = outcome.applied_model.unwrap();
        for index in [0, 1] {
            assert_eq!(
                next["pipe_segments"][index]["section"]["outside_diameter"],
                json!({"value":0.2,"unit":"m"})
            );
        }
        assert_eq!(
            next["pipe_segments"][0]["section"]["material_density"],
            saved["pipe_segments"][0]["section"]["material_density"]
        );
        assert_eq!(
            next["pipe_segments"][1]["section"]["mill_tolerance"],
            saved["pipe_segments"][1]["section"]["mill_tolerance"]
        );
        assert_eq!(next["pipe_segments"][2], saved["pipe_segments"][2]);
        assert_eq!(model, saved);
        let detach = binding_intent(&next, "pipe:P-1", true);
        let detached = apply_operation(&next, &detach, None).applied_model.unwrap();
        assert!(detached["pipe_segments"][0].get("section_ref").is_none());
        assert_eq!(
            detached["pipe_segments"][0]["section"],
            next["pipe_segments"][0]["section"]
        );
        let local = modify_intent(
            "Element",
            "pipe:P-1",
            "set_field",
            "section.outside_diameter.value",
            "0.2",
            "0.3",
            "m",
            "length",
        );
        assert!(apply_operation(&next, &local, None).applied_model.is_none());
        assert!(apply_operation(&detached, &local, None)
            .applied_model
            .is_some());
    }

    #[test]
    fn section_binding_rejects_stale_missing_duplicate_unsupported_and_invalid_sources() {
        let base = entity_test_model();
        let intent = binding_intent(&base, "pipe:P-1", false);
        assert_eq!(
            validate_operation(&base, &intent, None).diff_preview.len(),
            2
        );
        let mut cases = Vec::new();
        let mut m = base.clone();
        m["sections"][0].as_object_mut().unwrap().remove("name");
        cases.push(m);
        let mut m = base.clone();
        m["sections"][0]
            .as_object_mut()
            .unwrap()
            .remove("provenance");
        cases.push(m);
        let mut m = base.clone();
        m["sections"] = json!([]);
        cases.push(m);
        let mut m = base.clone();
        m["sections"]
            .as_array_mut()
            .unwrap()
            .push(base["sections"][0].clone());
        cases.push(m);
        let mut m = base.clone();
        m["sections"][0]["section_type"] = json!("rigid");
        cases.push(m);
        let mut m = base.clone();
        m["sections"][0]["properties"]["area"] = json!({"value":1,"unit":"m^2"});
        cases.push(m);
        let mut m = base.clone();
        m["sections"][0]["properties"]["wall_thickness"]["value"] = json!(0.06);
        cases.push(m);
        let mut m = base.clone();
        m["sections"][0]["properties"]["wall_thickness"]["unit"] = json!("Pa");
        cases.push(m);
        let mut m = base.clone();
        m["pipe_segments"][0]["section"]["mill_tolerance"] = json!({"value":5,"unit":"mm"});
        cases.push(m);
        let mut m = base.clone();
        m["pipe_segments"][0]["section_ref"] = json!(null);
        cases.push(m);
        for model in cases {
            let current = binding_intent(&model, "pipe:P-1", false);
            for out in [
                validate_operation(&model, &current, None),
                apply_operation(&model, &current, None),
            ] {
                assert!(out.applied_model.is_none());
                assert!(out.diff_preview.is_empty());
            }
        }
        let mut missing = intent.clone();
        missing["target"]["ref"] = json!("pipe:missing");
        assert!(apply_operation(&base, &missing, None)
            .applied_model
            .is_none());
        let mut duplicate = base.clone();
        duplicate["pipe_segments"]
            .as_array_mut()
            .unwrap()
            .push(base["pipe_segments"][0].clone());
        assert!(apply_operation(&duplicate, &intent, None)
            .applied_model
            .is_none());
        let bad_hash = json!({"algorithm":"sha256","canonicalization":"rfc8785_jcs","payload_scope":"model_payload","value":format!("sha256:{}", "0".repeat(64))});
        assert!(apply_operation(&base, &intent, Some(&bad_hash))
            .applied_model
            .is_none());
        let mut stale = intent.clone();
        stale["change"]["before"] = json!("{}");
        assert!(apply_operation(&base, &stale, None).applied_model.is_none());
        let mut malformed = intent.clone();
        malformed["change"]["after"] = json!(r#"{"section_ref":"section:test","extra":1}"#);
        assert!(apply_operation(&base, &malformed, None)
            .applied_model
            .is_none());
        let mut bound = bound_test_model();
        bound["pipe_segments"][1]["section"]["outside_diameter"]["value"] = json!(999);
        let shared = modify_intent(
            "Section",
            "section:test",
            "set_field",
            "name",
            "Test",
            "Changed",
            "none",
            "dimensionless",
        );
        assert!(apply_operation(&bound, &shared, None)
            .applied_model
            .is_none());
        assert!(
            apply_operation(&bound, &binding_intent(&bound, "pipe:P-2", true), None)
                .applied_model
                .is_none()
        );
        let bound = bound_test_model();
        let mut detach = binding_intent(&bound, "pipe:P-1", true);
        detach["change"]["after"] = json!(r#"{"source_section_ref":"wrong"}"#);
        assert!(apply_operation(&bound, &detach, None)
            .applied_model
            .is_none());
    }

    #[test]
    fn shared_wall_update_fails_atomically_on_one_local_mill_tolerance() {
        let mut model = bound_test_model();
        model["pipe_segments"][1]["section"]["mill_tolerance"] = json!({"value":4,"unit":"mm"});
        let original = model.clone();
        let edit = modify_intent(
            "Section",
            "section:test",
            "set_field",
            "properties.wall_thickness.value",
            "0.005",
            "0.003",
            "m",
            "length",
        );
        for out in [
            validate_operation(&model, &edit, None),
            apply_operation(&model, &edit, None),
        ] {
            assert!(out.applied_model.is_none());
            assert!(out.diff_preview.is_empty());
        }
        assert_eq!(model, original);
        let local = modify_intent(
            "Element",
            "pipe:P-2",
            "set_field",
            "section.mill_tolerance.value",
            "4",
            r#"{"value":5,"unit":"mm"}"#,
            "mm",
            "length",
        );
        assert!(apply_operation(&model, &local, None)
            .applied_model
            .is_none());
    }

    #[test]
    fn optional_mass_quantities_preserve_explicit_units_and_warn_on_incomplete_insulation() {
        let model = bound_test_model();
        for (key, dimension, unit, value) in [
            ("material_density", "density", "kg/m^3", 7850.0),
            ("contents_density", "density", "kg/m^3", 0.0),
            ("insulation_thickness", "length", "mm", 0.0),
            ("insulation_density", "density", "kg/m^3", 0.0),
        ] {
            let path = format!("section.{key}.value");
            let intent = modify_intent(
                "Element",
                "pipe:P-1",
                "set_field",
                &path,
                "TBD",
                &json!({"value":value,"unit":unit}).to_string(),
                unit,
                dimension,
            );
            let out = apply_operation(&model, &intent, None);
            assert!(out.applied_model.is_some(), "{:?}", out.diagnostics);
            if key.starts_with("insulation_") {
                assert!(codes(&out).contains(&"OP-MASS-NOT-SOLVE-READY"));
            }
            assert_eq!(
                out.applied_model.unwrap()["pipe_segments"][0]["section"][key],
                json!({"value":value,"unit":unit})
            );
            for (after, unit, dim) in [
                (json!({"value":-1,"unit":unit}).to_string(), unit, dimension),
                (json!({"value":1,"unit":"Pa"}).to_string(), "Pa", dimension),
                (json!({"value":1,"unit":unit}).to_string(), unit, "stress"),
            ] {
                let bad = modify_intent(
                    "Element",
                    "pipe:P-1",
                    "set_field",
                    &path,
                    "TBD",
                    &after,
                    unit,
                    dim,
                );
                assert!(apply_operation(&model, &bad, None).applied_model.is_none());
            }
        }
        let zero = modify_intent(
            "Element",
            "pipe:P-1",
            "set_field",
            "section.material_density.value",
            "TBD",
            r#"{"value":0,"unit":"kg/m^3"}"#,
            "kg/m^3",
            "density",
        );
        assert!(apply_operation(&model, &zero, None).applied_model.is_none());
    }

    fn entity_test_model() -> Value {
        let mut model = sample_model();
        model["sections"] = json!([{"id":"section:test", "name":"Test", "section_type":"pipe", "properties":{"outside_diameter":{"value":100.0,"unit":"mm"},"wall_thickness":{"value":0.005,"unit":"m"}},"provenance":"user"}]);
        model["materials"].as_array_mut().unwrap().push(json!({"id":"material:unused","label":"Unused","temperature_points":[{"id":"temperature:owned"}]}));
        model["components"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"component:unused","label":"Unused"}));
        model
    }

    #[test]
    fn section_grid_edits_validate_and_apply_same_geometry() {
        let model = entity_test_model();
        for (path, before, after, unit, dimension) in [
            ("name", "Test", "Renamed", "none", "dimensionless"),
            ("provenance", "user", "edited", "none", "dimensionless"),
            ("section_type", "pipe", "pipe", "none", "dimensionless"),
            (
                "properties.outside_diameter.value",
                "100",
                r#"{"value":0.2,"unit":"m"}"#,
                "m",
                "length",
            ),
            (
                "properties.wall_thickness.value",
                "0.005",
                r#"{"value":0.2,"unit":"in"}"#,
                "in",
                "length",
            ),
        ] {
            let intent = modify_intent(
                "Section",
                "section:test",
                "set_field",
                path,
                before,
                after,
                unit,
                dimension,
            );
            let preview = validate_operation(&model, &intent, None);
            let applied = apply_operation(&model, &intent, None);
            assert!(applied.applied_model.is_some(), "{:?}", applied.diagnostics);
            assert_eq!(preview.diff_preview.len(), 1);
            assert!(preview.applied_model.is_none());
        }
        for (path, before, after, unit, dimension) in [
            ("section_type", "pipe", "box", "none", "dimensionless"),
            (
                "properties.wall_thickness.value",
                "0.005",
                "0.05",
                "m",
                "length",
            ),
            (
                "properties.outside_diameter.value",
                "100",
                "9",
                "mm",
                "length",
            ),
            (
                "properties.outside_diameter.value",
                "100",
                "100",
                "mm",
                "stress",
            ),
            (
                "properties.wall_thickness.value",
                "0.005",
                r#"{"value":2,"unit":"in"}"#,
                "in",
                "length",
            ),
            (
                "properties.wall_thickness.value",
                "0.005",
                "0",
                "m",
                "length",
            ),
            ("name", "stale", "Renamed", "none", "dimensionless"),
        ] {
            let intent = modify_intent(
                "Section",
                "section:test",
                "set_field",
                path,
                before,
                after,
                unit,
                dimension,
            );
            for outcome in [
                validate_operation(&model, &intent, None),
                apply_operation(&model, &intent, None),
            ] {
                assert!(outcome.diff_preview.is_empty());
                assert!(
                    outcome.applied_model.is_none(),
                    "{path}: {:?}",
                    outcome.diagnostics
                );
            }
        }
    }

    fn entity_delete_intent(
        model: &Value,
        object_type: &str,
        collection: &str,
        id: &str,
        kind: &str,
    ) -> Value {
        let mut intent = modify_intent(
            object_type,
            id,
            kind,
            collection,
            &canonical_json(find_entity(model, collection, id).unwrap()),
            "deleted",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("delete");
        intent
    }

    #[test]
    fn entity_deletes_guard_record_staleness_missing_ids_and_all_reference_forms() {
        for (object_type, collection, id, kind) in [
            (
                "Material",
                "materials",
                "material:unused",
                "delete_material",
            ),
            ("Section", "sections", "section:test", "delete_section"),
            (
                "Component",
                "components",
                "component:unused",
                "delete_component",
            ),
        ] {
            let model = entity_test_model();
            let input = model.clone();
            let intent = entity_delete_intent(&model, object_type, collection, id, kind);
            let preview = validate_operation(&model, &intent, None);
            assert_eq!(preview.diff_preview.len(), 1);
            let applied = apply_operation(&model, &intent, None);
            assert!(applied.applied_model.is_some(), "{:?}", applied.diagnostics);
            assert!(find_entity(&applied.applied_model.unwrap(), collection, id).is_none());
            assert_eq!(model, input);
            let bad_hash = json!({"algorithm":"sha256", "canonicalization":"rfc8785_jcs", "payload_scope":"model_payload", "value":format!("sha256:{}", "0".repeat(64))});
            assert!(apply_operation(&model, &intent, Some(&bad_hash))
                .applied_model
                .is_none());
            let mut duplicate = model.clone();
            duplicate[collection]
                .as_array_mut()
                .unwrap()
                .push(find_entity(&model, collection, id).unwrap().clone());
            assert!(apply_operation(&duplicate, &intent, None)
                .applied_model
                .is_none());
            let mut stale = intent.clone();
            stale["change"]["before"] = json!("{}");
            assert!(apply_operation(&model, &stale, None)
                .applied_model
                .is_none());
            let mut missing = intent.clone();
            missing["target"]["ref"] = json!("missing");
            assert!(apply_operation(&model, &missing, None)
                .applied_model
                .is_none());
            let mut invalid = intent.clone();
            invalid["change"]["unit"] = json!("m");
            assert!(apply_operation(&model, &invalid, None)
                .applied_model
                .is_none());
            let mut invalid = intent.clone();
            invalid["change"]["after"] = json!("not_present");
            assert!(apply_operation(&model, &invalid, None)
                .applied_model
                .is_none());
            for reference in [
                json!({"material":id}),
                json!({"section_ref":id}),
                json!({"component_ref":{"object_type":object_type,"ref":id}}),
                json!({"component_ref":{"object_type":object_type,"id":id}}),
                json!({"required_input_refs":[id]}),
                json!({"target_ref":id}),
            ] {
                let mut referenced = model.clone();
                referenced["dependencies"] = json!([reference]);
                let outcome = apply_operation(&referenced, &intent, None);
                assert!(codes(&outcome).contains(&"OP-ENTITY-DELETE-REFERENCED"));
                assert!(outcome.applied_model.is_none());
            }
            let mut prose = model.clone();
            prose["note"] = json!({"label":id,"provenance":id});
            assert!(apply_operation(&prose, &intent, None)
                .applied_model
                .is_some());
        }
        let mut model = entity_test_model();
        let intent = entity_delete_intent(
            &model,
            "Material",
            "materials",
            "material:unused",
            "delete_material",
        );
        model["load_cases"][0]["modulus_basis_ref"] = json!("temperature:owned");
        assert!(
            codes(&apply_operation(&model, &intent, None)).contains(&"OP-ENTITY-DELETE-REFERENCED")
        );
    }

    #[test]
    fn derived_normal_source_survives_delete_and_scalar_restraint_routes() {
        let mut model = sample_model();
        let source = model["supports"][0].clone();
        let source_id = source["id"].as_str().unwrap();
        model["supports"].as_array_mut().unwrap().push(json!({"id":"support:derived","label":"Derived","node":source["node"],"restraints":[],"provenance":"user","nonlinear":{"behavior":"friction","dof":"UX","initial_state":"sticking","friction_coefficient":{"value":0.2,"unit":"none"},"normal_reaction_source":{"support_ref":source_id,"dof":"UZ"}}}));
        let mut deletion = modify_intent(
            "Support",
            source_id,
            "delete_support",
            "supports",
            source["label"].as_str().unwrap(),
            "not_present",
            "none",
            "dimensionless",
        );
        deletion["operation_kind"] = json!("delete");
        let before = source["restraints"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect::<Vec<_>>()
            .join(", ");
        let removal = modify_intent(
            "Support",
            source_id,
            "update_support",
            "restraints",
            &before,
            "UX",
            "none",
            "dimensionless",
        );
        for intent in [deletion, removal] {
            for outcome in [
                validate_operation(&model, &intent, None),
                apply_operation(&model, &intent, None),
            ] {
                assert!(outcome.applied_model.is_none());
                assert!(outcome.diff_preview.is_empty());
                assert!(outcome
                    .diagnostics
                    .iter()
                    .any(|d| d.code == "OP-SUPPORT-DELETE-REFERENCED"
                        || d.code == "OP-SUPPORT-DEPENDENT-INVALID"));
            }
        }
        let retained = modify_intent(
            "Support",
            source_id,
            "update_support",
            "restraints",
            &before,
            "UZ",
            "none",
            "dimensionless",
        );
        assert!(apply_operation(&model, &retained, None)
            .applied_model
            .is_some());
    }

    #[test]
    fn wind_no_op_preserves_optional_array_presence_and_hash() {
        for arrays in [
            json!({}),
            json!({"exposed_pipe_refs":[]}),
            json!({"exposed_spans":[]}),
            json!({"exposed_pipe_refs":[],"exposed_spans":[]}),
        ] {
            let mut model = sample_model();
            let mut wind = arrays;
            wind["pressure"] = json!({"value":100,"unit":"Pa"});
            model["load_cases"][0]["equivalent_static"] = json!({"wind":wind});
            let exposure = canonical_json(&json!({"exposed_pipe_refs":[],"exposed_spans":[]}));
            let intent = modify_intent(
                "Load",
                model["load_cases"][0]["id"].as_str().unwrap(),
                "update_load",
                "equivalent_static.wind.exposure",
                &exposure,
                &exposure,
                "none",
                "dimensionless",
            );
            let result = apply_operation(&model, &intent, None);
            assert_eq!(result.applied_model, Some(model.clone()));
            assert_eq!(
                result.applied_model_backend_hash,
                Some(format!("sha256:{}", sha256_hex(&canonical_json(&model))))
            );
        }
    }

    #[test]
    fn rich_support_create_rejects_raw_data_that_legacy_projection_would_drop() {
        let model = sample_model();
        let base = json!({"id":"support:new","label":"New","node":model["nodes"][0]["id"],"restraints":["UY"],"provenance":"user","family":"vertical_support"});
        for (key, value) in [
            ("restraints", json!(["UY", 7])),
            ("properties", json!({"unexpected":1})),
            (
                "properties",
                json!({"linear_stiffness":{"value":1,"unit":"N/m","unexpected":1}}),
            ),
        ] {
            let mut payload = base.clone();
            payload[key] = value;
            let mut intent = modify_intent(
                "Support",
                "support:new",
                "create_support",
                "supports",
                "not_present",
                &canonical_json(&payload),
                "none",
                "dimensionless",
            );
            intent["operation_kind"] = json!("create");
            for result in [
                validate_operation(&model, &intent, None),
                apply_operation(&model, &intent, None),
            ] {
                assert!(result.applied_model.is_none());
                assert!(result.diff_preview.is_empty());
            }
        }
    }

    #[test]
    fn rich_authoring_uses_common_preview_apply_and_stale_guards() {
        let mut model = sample_model();
        model["load_cases"][0]["equivalent_static"] =
            json!({"wind":{"pressure":{"value":100,"unit":"Pa"},"direction":"global_x"}});
        let material = model["materials"][0]["id"].as_str().unwrap();
        let load = model["load_cases"][0]["id"].as_str().unwrap();
        for (object_type, id, kind, path, before, after) in [
            (
                "Material",
                material,
                "set_field",
                "temperature_points",
                "not_present".to_string(),
                json!([{"id":"point:unselected","provenance":"user"}]),
            ),
            (
                "Load",
                load,
                "update_load",
                "equivalent_static.wind.exposure",
                canonical_json(&json!({"exposed_pipe_refs":[],"exposed_spans":[]})),
                json!({"exposed_pipe_refs":[],"exposed_spans":[]}),
            ),
        ] {
            let intent = modify_intent(
                object_type,
                id,
                kind,
                path,
                &before,
                &canonical_json(&after),
                "none",
                "dimensionless",
            );
            let original = model.clone();
            let preview = validate_operation(&model, &intent, None);
            let applied = apply_operation(&model, &intent, None);
            assert!(applied.applied_model.is_some(), "{:?}", applied.diagnostics);
            assert_eq!(preview.diff_preview.len(), 1);
            assert!(preview.applied_model.is_none());
            assert_eq!(model, original);
            let mut stale = intent.clone();
            stale["change"]["before"] = json!("stale");
            assert!(apply_operation(&model, &stale, None)
                .applied_model
                .is_none());
            let mut wrong = intent.clone();
            wrong["change"]["change_kind"] = json!("update_support");
            assert!(apply_operation(&model, &wrong, None)
                .applied_model
                .is_none());
        }
    }

    #[test]
    fn validate_passes_and_never_mutates_for_a_current_quantity_edit() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let intent = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            "elastic_modulus.value",
            "200000000000",
            "195000000000",
            "Pa",
            "stress",
        );
        let outcome = validate_operation(&model, &intent, None);
        assert_eq!(
            model, before_snapshot,
            "validate must not mutate the input model"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(outcome.validation.application_status, "not_applied");
        assert_eq!(outcome.validation.diff_preview_status, "generated");
        assert_eq!(outcome.validation.before_state_validation, "passed");
        assert!(outcome.applied_model.is_none());
        assert_eq!(outcome.diff_preview.len(), 1);
        assert_eq!(outcome.diff_preview[0].before, "200000000000");
        assert_eq!(outcome.diff_preview[0].after, "195000000000");
        assert!(outcome.input_model_unchanged);
        assert_eq!(outcome.acceptance.acceptance_basis, "none_validation_only");
    }

    #[test]
    fn apply_returns_a_new_model_with_only_the_requested_field_changed() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let intent = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            "elastic_modulus.value",
            "200000000000",
            "195000000000",
            "Pa",
            "stress",
        );
        let outcome = apply_operation(&model, &intent, None);
        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(
            outcome.acceptance.acceptance_basis,
            "user_initiated_apply_in_local_session"
        );
        assert!(!outcome.acceptance.acceptance_is_professional_approval);
        let applied = outcome
            .applied_model
            .expect("applied model must be returned");
        assert_eq!(
            applied["materials"][0]["elastic_modulus"]["value"],
            json!(195000000000.0)
        );
        let mut expected = before_snapshot.clone();
        expected["materials"][0]["elastic_modulus"]["value"] = json!(195000000000.0);
        assert_eq!(applied, expected, "only the requested field may change");
        assert!(outcome
            .applied_model_backend_hash
            .unwrap()
            .starts_with("sha256:"));
    }

    #[test]
    fn material_temperature_point_shear_modulus_edit_targets_stable_point_id() {
        let model = sample_model_with_temperature_points();
        let before_snapshot = model.clone();
        let path = "temperature_points.temperature.point:hot.shear_modulus.value";
        let intent = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            path,
            "68000000000",
            "65000000000",
            "Pa",
            "stress",
        );

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(model, before_snapshot, "the input model remains immutable");
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(outcome.validation.reference_validation, "passed");
        assert_eq!(outcome.validation.unit_validation, "passed");
        assert_eq!(outcome.validation.before_state_validation, "passed");
        assert_eq!(outcome.diff_preview[0].field_path, path);
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["materials"][0]["temperature_points"][1]["shear_modulus"]["value"],
            json!(65000000000.0)
        );
        let mut expected = before_snapshot;
        expected["materials"][0]["temperature_points"][1]["shear_modulus"]["value"] =
            json!(65000000000.0);
        assert_eq!(applied, expected, "only the named point G may change");
    }

    #[test]
    fn material_temperature_point_shear_modulus_edit_blocks_missing_stale_and_invalid() {
        let model = sample_model_with_temperature_points();

        let missing = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            "temperature_points.temperature-point:missing.shear_modulus.value",
            "68000000000",
            "65000000000",
            "Pa",
            "stress",
        );
        let missing_outcome = apply_operation(&model, &missing, None);
        assert!(codes(&missing_outcome).contains(&"OP-MATERIAL-TEMPERATURE-POINT-NOT-FOUND"));
        assert_eq!(missing_outcome.validation.reference_validation, "blocked");
        assert!(missing_outcome.applied_model.is_none());

        let path = "temperature_points.temperature.point:hot.shear_modulus.value";
        let stale = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            path,
            "67000000000",
            "65000000000",
            "Pa",
            "stress",
        );
        let stale_outcome = apply_operation(&model, &stale, None);
        assert!(codes(&stale_outcome).contains(&"OP-STALE-BEFORE-VALUE"));
        assert!(stale_outcome.applied_model.is_none());

        let non_positive = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            path,
            "68000000000",
            "0",
            "Pa",
            "stress",
        );
        let non_positive_outcome = apply_operation(&model, &non_positive, None);
        assert!(codes(&non_positive_outcome).contains(&"OP-VALUE-NOT-POSITIVE"));
        assert!(non_positive_outcome.applied_model.is_none());

        let non_finite = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            path,
            "68000000000",
            "NaN",
            "Pa",
            "stress",
        );
        let non_finite_outcome = apply_operation(&model, &non_finite, None);
        assert!(codes(&non_finite_outcome).contains(&"OP-VALUE-NOT-NUMERIC"));
        assert!(non_finite_outcome.applied_model.is_none());

        let invalid_unit = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            path,
            "68000000000",
            "65000000000",
            "m",
            "stress",
        );
        let invalid_unit_outcome = apply_operation(&model, &invalid_unit, None);
        assert!(codes(&invalid_unit_outcome).contains(&"OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE"));
        assert!(invalid_unit_outcome.applied_model.is_none());

        let invalid_dimension = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            path,
            "68000000000",
            "65000000000",
            "Pa",
            "length",
        );
        let invalid_dimension_outcome = apply_operation(&model, &invalid_dimension, None);
        assert!(codes(&invalid_dimension_outcome).contains(&"OP-UNIT-DIMENSION-MISMATCH"));
        assert!(invalid_dimension_outcome.applied_model.is_none());
    }

    #[test]
    fn apply_blocks_a_stale_before_value_without_application() {
        let model = sample_model();
        let intent = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            "elastic_modulus.value",
            "123",
            "195000000000",
            "Pa",
            "stress",
        );
        let outcome = apply_operation(&model, &intent, None);
        assert!(codes(&outcome).contains(&"OP-STALE-BEFORE-VALUE"));
        assert_eq!(outcome.validation.application_status, "blocked");
        assert_eq!(outcome.validation.before_state_validation, "blocked_stale");
        assert!(outcome.applied_model.is_none());
    }

    #[test]
    fn explicit_create_node_payload_applies_without_mutating_input() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let payload = json!({
            "id": "node:N-3",
            "label": "New node",
            "position": { "x": 4.5, "y": 1.25, "z": 0.75 },
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Node",
            "node:N-3",
            "create_node",
            "nodes",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "m",
            "length",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.reference_validation, "passed");
        assert_eq!(outcome.validation.unit_validation, "passed");
        assert_eq!(outcome.diff_preview.len(), 1);
        assert_eq!(outcome.diff_preview[0].field_path, "nodes");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["nodes"].as_array().expect("nodes array").len(), 3);
        assert_eq!(applied["nodes"][2], payload);
        assert_eq!(
            outcome.professional_boundary["software_makes_approval_claim"],
            json!(false)
        );
    }

    #[test]
    fn explicit_create_node_payload_normalizes_compatible_entered_length_units() {
        let model = sample_model();
        let payload = json!({
            "id": "node:N-3",
            "label": "Metric draft node",
            "position": { "x": 4500.0, "y": 1250.0, "z": 750.0 },
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Node",
            "node:N-3",
            "create_node",
            "nodes",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "mm",
            "length",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(outcome.validation.unit_validation, "passed");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["nodes"][2]["position"]["x"], json!(4.5));
        assert_eq!(applied["nodes"][2]["position"]["y"], json!(1.25));
        assert_eq!(applied["nodes"][2]["position"]["z"], json!(0.75));
    }

    #[test]
    fn explicit_delete_node_removes_unreferenced_node_only() {
        let mut model = sample_model();
        model["nodes"]
            .as_array_mut()
            .expect("nodes array")
            .push(json!({
                "id": "node:N-3",
                "label": "Free node",
                "position": { "x": 4.0, "y": 1.5, "z": 0.0 },
                "provenance": "invented_example"
            }));
        let before_snapshot = model.clone();
        let mut intent = modify_intent(
            "Node",
            "node:N-3",
            "delete_node",
            "nodes",
            "Free node; x=4; y=1.5; z=0",
            "not_present",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("delete");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.reference_validation, "passed");
        assert_eq!(outcome.diff_preview.len(), 1);
        assert_eq!(outcome.diff_preview[0].field_path, "nodes");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["nodes"].as_array().expect("nodes array").len(), 2);
        assert!(find_entity(&applied, "nodes", "node:N-3").is_none());

        let mut stale = modify_intent(
            "Node",
            "node:N-3",
            "delete_node",
            "nodes",
            "Renamed node; x=4; y=1.5; z=0",
            "not_present",
            "none",
            "dimensionless",
        );
        stale["operation_kind"] = json!("delete");
        let stale_outcome = apply_operation(&model, &stale, None);
        assert!(codes(&stale_outcome).contains(&"OP-STALE-BEFORE-VALUE"));
        assert!(stale_outcome.applied_model.is_none());

        let mut missing = modify_intent(
            "Node",
            "node:missing",
            "delete_node",
            "nodes",
            "Missing node; x=0; y=0; z=0",
            "not_present",
            "none",
            "dimensionless",
        );
        missing["operation_kind"] = json!("delete");
        let blocked = apply_operation(&model, &missing, None);
        assert!(codes(&blocked).contains(&"OP-TARGET-NOT-FOUND"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn delete_node_blocks_model_references() {
        let mut model = sample_model();
        model["components"][0]["node"] = json!("node:N-1");
        model["load_cases"][0]["primitive_loads"][0] = json!({
            "id": "load:L-1-Y",
            "category": "concentrated_force",
            "target": { "type": "node", "node": "node:N-1" },
            "direction": "global_y",
            "magnitude": { "value": 12.0, "unit": "N" },
            "dimension": "force",
            "provenance": "invented_example"
        });
        let mut intent = modify_intent(
            "Node",
            "node:N-1",
            "delete_node",
            "nodes",
            "Anchor; x=0; y=0; z=0",
            "not_present",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("delete");

        let outcome = apply_operation(&model, &intent, None);

        assert!(codes(&outcome).contains(&"OP-NODE-DELETE-REFERENCED"));
        assert_eq!(outcome.validation.application_status, "blocked");
        assert!(outcome.applied_model.is_none());
        assert_eq!(
            outcome.diagnostics[0].affected_refs,
            vec![
                "node:N-1".to_string(),
                "component:C-1".to_string(),
                "load:L-1-Y".to_string(),
                "pipe:P-1".to_string(),
                "support:S-1".to_string(),
            ]
        );
    }

    #[test]
    fn explicit_create_material_payload_applies_without_mutating_input() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let payload = json!({
            "id": "material:user-alloy",
            "label": "User alloy",
            "elastic_modulus": { "value": 125000000000.0, "unit": "Pa" },
            "shear_modulus": { "value": 48000000000.0, "unit": "Pa" },
            "thermal_expansion_coefficient": { "value": 0.000010, "unit": "1/degC" },
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Material",
            "material:user-alloy",
            "create_material",
            "materials",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "Pa",
            "stress",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.reference_validation, "passed");
        assert_eq!(outcome.validation.unit_validation, "passed");
        assert_eq!(outcome.diff_preview.len(), 1);
        assert_eq!(outcome.diff_preview[0].field_path, "materials");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["materials"]
                .as_array()
                .expect("materials array")
                .len(),
            2
        );
        assert_eq!(applied["materials"][1], payload);
    }

    #[test]
    fn explicit_create_material_payload_preserves_compatible_entered_units() {
        let model = sample_model();
        let payload = json!({
            "id": "material:user-mpa-alloy",
            "label": "User MPa alloy",
            "elastic_modulus": { "value": 125000.0, "unit": "MPa" },
            "shear_modulus": { "value": 48000.0, "unit": "MPa" },
            "thermal_expansion_coefficient": { "value": 0.000010, "unit": "1/K" },
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Material",
            "material:user-mpa-alloy",
            "create_material",
            "materials",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "MPa",
            "stress",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.unit_validation, "passed");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["materials"][1], payload);
    }

    #[test]
    fn create_material_blocks_duplicate_id_and_invalid_quantity_payloads() {
        let model = sample_model();
        let duplicate_payload = json!({
            "id": "material:steel",
            "label": "Duplicate material",
            "elastic_modulus": { "value": 125000000000.0, "unit": "Pa" },
            "shear_modulus": { "value": 48000000000.0, "unit": "Pa" },
            "provenance": "user_entered_local_preview"
        });
        let mut duplicate = modify_intent(
            "Material",
            "material:steel",
            "create_material",
            "materials",
            "not_present",
            &serde_json::to_string(&duplicate_payload).expect("payload json"),
            "Pa",
            "stress",
        );
        duplicate["operation_kind"] = json!("create");
        let outcome = apply_operation(&model, &duplicate, None);
        assert!(codes(&outcome).contains(&"OP-TARGET-ALREADY-EXISTS"));
        assert_eq!(outcome.validation.application_status, "blocked");
        assert!(outcome.applied_model.is_none());

        let invalid_payload = json!({
            "id": "material:user-alloy",
            "label": "Invalid material",
            "elastic_modulus": { "value": -1.0, "unit": "Pa" },
            "shear_modulus": { "value": 48000000000.0, "unit": "Pa" },
            "provenance": "user_entered_local_preview"
        });
        let mut invalid = modify_intent(
            "Material",
            "material:user-alloy",
            "create_material",
            "materials",
            "not_present",
            &serde_json::to_string(&invalid_payload).expect("payload json"),
            "Pa",
            "stress",
        );
        invalid["operation_kind"] = json!("create");
        let outcome = apply_operation(&model, &invalid, None);
        assert!(codes(&outcome).contains(&"OP-CREATE-MATERIAL-PAYLOAD-INVALID"));
        assert_eq!(outcome.validation.application_status, "blocked");
        assert!(outcome.applied_model.is_none());

        let incompatible_payload = json!({
            "id": "material:user-length-alloy",
            "label": "Invalid material unit",
            "elastic_modulus": { "value": 125000.0, "unit": "m" },
            "shear_modulus": { "value": 48000.0, "unit": "m" },
            "provenance": "user_entered_local_preview"
        });
        let mut incompatible = modify_intent(
            "Material",
            "material:user-length-alloy",
            "create_material",
            "materials",
            "not_present",
            &serde_json::to_string(&incompatible_payload).expect("payload json"),
            "m",
            "stress",
        );
        incompatible["operation_kind"] = json!("create");
        let outcome = apply_operation(&model, &incompatible, None);
        assert!(codes(&outcome).contains(&"OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE"));
        assert_eq!(outcome.validation.application_status, "blocked");
        assert!(outcome.applied_model.is_none());
    }

    #[test]
    fn explicit_create_section_payload_applies_without_mutating_input() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let payload = json!({
            "id": "section:user-pipe",
            "name": "User pipe section",
            "section_type": "pipe",
            "properties": {
                "outside_diameter": { "value": 0.114, "unit": "m" },
                "wall_thickness": { "value": 0.006, "unit": "m" }
            },
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Section",
            "section:user-pipe",
            "create_section",
            "sections",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "m",
            "length",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.reference_validation, "passed");
        assert_eq!(outcome.validation.unit_validation, "passed");
        assert_eq!(outcome.diff_preview.len(), 1);
        assert_eq!(outcome.diff_preview[0].field_path, "sections");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["sections"]
                .as_array()
                .expect("sections array")
                .len(),
            1
        );
        assert_eq!(applied["sections"][0], payload);
    }

    #[test]
    fn explicit_create_section_payload_preserves_compatible_entered_length_unit() {
        let model = sample_model();
        let payload = json!({
            "id": "section:user-mm-pipe",
            "name": "User millimeter pipe section",
            "section_type": "pipe",
            "properties": {
                "outside_diameter": { "value": 114.0, "unit": "mm" },
                "wall_thickness": { "value": 6.0, "unit": "mm" }
            },
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Section",
            "section:user-mm-pipe",
            "create_section",
            "sections",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "mm",
            "length",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.unit_validation, "passed");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["sections"][0], payload);
    }

    #[test]
    fn create_section_blocks_duplicate_id_and_invalid_geometry_payloads() {
        let mut model = sample_model();
        model["sections"] = json!([
            {
                "id": "section:existing",
                "name": "Existing pipe section",
                "section_type": "pipe",
                "properties": {
                    "outside_diameter": { "value": 0.114, "unit": "m" },
                    "wall_thickness": { "value": 0.006, "unit": "m" }
                },
                "provenance": "invented_example"
            }
        ]);
        let duplicate_payload = json!({
            "id": "section:existing",
            "name": "Duplicate section",
            "section_type": "pipe",
            "properties": {
                "outside_diameter": { "value": 0.114, "unit": "m" },
                "wall_thickness": { "value": 0.006, "unit": "m" }
            },
            "provenance": "user_entered_local_preview"
        });
        let mut duplicate = modify_intent(
            "Section",
            "section:existing",
            "create_section",
            "sections",
            "not_present",
            &serde_json::to_string(&duplicate_payload).expect("payload json"),
            "m",
            "length",
        );
        duplicate["operation_kind"] = json!("create");
        let outcome = apply_operation(&model, &duplicate, None);
        assert!(codes(&outcome).contains(&"OP-TARGET-ALREADY-EXISTS"));
        assert_eq!(outcome.validation.application_status, "blocked");
        assert!(outcome.applied_model.is_none());

        let invalid_payload = json!({
            "id": "section:user-pipe",
            "name": "Invalid pipe section",
            "section_type": "pipe",
            "properties": {
                "outside_diameter": { "value": 0.114, "unit": "m" },
                "wall_thickness": { "value": 0.06, "unit": "m" }
            },
            "provenance": "user_entered_local_preview"
        });
        let mut invalid = modify_intent(
            "Section",
            "section:user-pipe",
            "create_section",
            "sections",
            "not_present",
            &serde_json::to_string(&invalid_payload).expect("payload json"),
            "m",
            "length",
        );
        invalid["operation_kind"] = json!("create");
        let outcome = apply_operation(&model, &invalid, None);
        assert!(codes(&outcome).contains(&"OP-CREATE-SECTION-PAYLOAD-INVALID"));
        assert_eq!(outcome.validation.application_status, "blocked");
        assert!(outcome.applied_model.is_none());
    }

    #[test]
    fn explicit_create_support_payload_applies_without_mutating_input() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let payload = json!({
            "id": "support:S-2",
            "label": "New guide support",
            "node": "node:N-2",
            "restraints": ["UY", "UZ", "RX"],
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Support",
            "support:S-2",
            "create_support",
            "supports",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.reference_validation, "passed");
        assert_eq!(outcome.validation.unit_validation, "passed");
        assert_eq!(outcome.diff_preview.len(), 1);
        assert_eq!(outcome.diff_preview[0].field_path, "supports");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["supports"]
                .as_array()
                .expect("supports array")
                .len(),
            2
        );
        assert_eq!(applied["supports"][1], payload);
    }

    #[test]
    fn explicit_create_support_preserves_entered_linear_stiffness_unit() {
        let model = sample_model();
        let payload = json!({
            "id": "support:S-2",
            "label": "New spring support",
            "node": "node:N-2",
            "restraints": ["UY"],
            "properties": {
                "linear_stiffness": { "value": 12500.0, "unit": "N/m" }
            },
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Support",
            "support:S-2",
            "create_support",
            "supports",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "N/m",
            "linear_stiffness",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.unit_validation, "passed");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["supports"][1], payload);
    }

    #[test]
    fn create_support_blocks_duplicate_id_and_missing_node_reference() {
        let model = sample_model();
        let duplicate_payload = json!({
            "id": "support:S-1",
            "label": "Duplicate support",
            "node": "node:N-2",
            "restraints": ["UX"],
            "provenance": "user_entered_local_preview"
        });
        let mut duplicate = modify_intent(
            "Support",
            "support:S-1",
            "create_support",
            "supports",
            "not_present",
            &serde_json::to_string(&duplicate_payload).expect("payload json"),
            "none",
            "dimensionless",
        );
        duplicate["operation_kind"] = json!("create");
        let outcome = apply_operation(&model, &duplicate, None);
        assert!(codes(&outcome).contains(&"OP-TARGET-ALREADY-EXISTS"));
        assert_eq!(outcome.validation.application_status, "blocked");
        assert!(outcome.applied_model.is_none());

        let missing_node_payload = json!({
            "id": "support:S-2",
            "label": "Dangling support",
            "node": "node:missing",
            "restraints": ["UX"],
            "provenance": "user_entered_local_preview"
        });
        let mut missing_node = modify_intent(
            "Support",
            "support:S-2",
            "create_support",
            "supports",
            "not_present",
            &serde_json::to_string(&missing_node_payload).expect("payload json"),
            "none",
            "dimensionless",
        );
        missing_node["operation_kind"] = json!("create");
        let outcome = apply_operation(&model, &missing_node, None);
        assert!(codes(&outcome).contains(&"OP-SUPPORT-NODE-NOT-FOUND"));
        assert_eq!(outcome.validation.application_status, "blocked");
        assert!(outcome.applied_model.is_none());
    }

    #[test]
    fn explicit_create_load_case_payload_applies_empty_shell_only() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let payload = json!({
            "id": "load:L-2",
            "label": "User load case",
            "kind": "primitive_user_load",
            "status": "draft",
            "provenance": "user_entered_local_preview",
            "primitive_loads": []
        });
        let mut intent = modify_intent(
            "Load",
            "load:L-2",
            "create_load_case",
            "load_cases",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.reference_validation, "passed");
        assert_eq!(outcome.validation.unit_validation, "passed");
        assert_eq!(outcome.diff_preview.len(), 1);
        assert_eq!(outcome.diff_preview[0].field_path, "load_cases");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["load_cases"]
                .as_array()
                .expect("load cases array")
                .len(),
            2
        );
        assert_eq!(applied["load_cases"][1], payload);
        assert_eq!(applied["load_cases"][0], before_snapshot["load_cases"][0]);

        let non_empty_payload = json!({
            "id": "load:L-3",
            "label": "Bad load case",
            "kind": "primitive_user_load",
            "status": "draft",
            "provenance": "user_entered_local_preview",
            "primitive_loads": [{ "id": "load:L-3-F" }]
        });
        let mut non_empty = modify_intent(
            "Load",
            "load:L-3",
            "create_load_case",
            "load_cases",
            "not_present",
            &serde_json::to_string(&non_empty_payload).expect("payload json"),
            "none",
            "dimensionless",
        );
        non_empty["operation_kind"] = json!("create");
        let blocked = apply_operation(&model, &non_empty, None);
        assert!(codes(&blocked).contains(&"OP-CREATE-LOAD-CASE-PAYLOAD-INVALID"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn node_targeted_weight_primitives_are_created_as_force_or_moment() {
        // W-15 slice b: a component's weight is a node-targeted `weight`
        // force, with `weight` moments about rotation axes.
        let model = sample_model();
        let create = |payload: Value, unit: &str, dimension: &str| {
            let mut intent = modify_intent("Load", "load:L-1", "create_primitive_load", "primitive_loads", "not_present", &payload.to_string(), unit, dimension);
            intent["operation_kind"] = json!("create");
            apply_operation(&model, &intent, None)
        };
        let force = json!({"id": "load:W-F", "category": "weight", "target": {"type": "node", "node": "node:N-2"},
            "direction": "global_y", "magnitude": {"value": -420.0, "unit": "N"}, "dimension": "force", "provenance": "user"});
        let outcome = create(force.clone(), "N", "force");
        assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
        assert_eq!(outcome.applied_model.unwrap()["load_cases"][0]["primitive_loads"][1], force);
        let moment = json!({"id": "load:W-M", "category": "weight", "target": {"type": "node", "node": "node:N-2"},
            "direction": "rotation_z", "magnitude": {"value": -50.4, "unit": "N*m"}, "dimension": "moment", "provenance": "user"});
        let outcome = create(moment.clone(), "N*m", "moment");
        assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
        assert_eq!(outcome.applied_model.unwrap()["load_cases"][0]["primitive_loads"][1], moment);
        // A moment dimension along a translation, an element target and a
        // missing node are refused.
        let mut wrong = moment.clone();
        wrong["direction"] = json!("global_y");
        assert!(create(wrong, "N*m", "moment").applied_model.is_none());
        let element = json!({"id": "load:W-E", "category": "weight", "target": {"type": "element", "pipe": "pipe:P-1"},
            "direction": "global_y", "magnitude": {"value": -1.0, "unit": "N/m"}, "dimension": "force_per_length", "provenance": "user"});
        assert!(codes(&create(element, "N/m", "force_per_length")).contains(&"OP-CREATE-PRIMITIVE-LOAD-PAYLOAD-INVALID"));
        let mut missing = force;
        missing["target"]["node"] = json!("node:missing");
        assert!(codes(&create(missing, "N", "force")).contains(&"OP-PRIMITIVE-LOAD-TARGET-NOT-FOUND"));
    }

    #[test]
    fn explicit_create_primitive_load_payload_applies_concentrated_force_only() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let payload = json!({
            "id": "load:L-1-F1",
            "category": "concentrated_force",
            "target": { "type": "node", "node": "node:N-2" },
            "direction": "global_y",
            "magnitude": { "value": 250.0, "unit": "N" },
            "dimension": "force",
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "N",
            "force",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.reference_validation, "passed");
        assert_eq!(outcome.validation.unit_validation, "passed");
        assert_eq!(outcome.diff_preview.len(), 1);
        assert_eq!(outcome.diff_preview[0].field_path, "primitive_loads");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["load_cases"][0]["primitive_loads"]
                .as_array()
                .expect("primitive loads array")
                .len(),
            2
        );
        assert_eq!(applied["load_cases"][0]["primitive_loads"][1], payload);

        let duplicate = apply_operation(&applied, &intent, None);
        assert!(codes(&duplicate).contains(&"OP-TARGET-ALREADY-EXISTS"));
        assert!(duplicate.applied_model.is_none());

        let missing_node_payload = json!({
            "id": "load:L-1-F2",
            "category": "concentrated_force",
            "target": { "type": "node", "node": "node:missing" },
            "direction": "global_y",
            "magnitude": { "value": 250.0, "unit": "N" },
            "dimension": "force",
            "provenance": "user_entered_local_preview"
        });
        let mut missing_node = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&missing_node_payload).expect("payload json"),
            "N",
            "force",
        );
        missing_node["operation_kind"] = json!("create");
        let blocked = apply_operation(&model, &missing_node, None);
        assert!(codes(&blocked).contains(&"OP-PRIMITIVE-LOAD-TARGET-NOT-FOUND"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn explicit_create_primitive_load_payload_applies_distributed_force_only() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let payload = json!({
            "id": "load:L-1-D1",
            "category": "distributed_force",
            "target": { "type": "element", "pipe": "pipe:P-1" },
            "direction": "global_z",
            "magnitude": { "value": 125.0, "unit": "N/m" },
            "dimension": "force_per_length",
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "N/m",
            "force_per_length",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.reference_validation, "passed");
        assert_eq!(outcome.validation.unit_validation, "passed");
        assert_eq!(outcome.diff_preview.len(), 1);
        assert_eq!(outcome.diff_preview[0].unit, "N/m");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["load_cases"][0]["primitive_loads"]
                .as_array()
                .expect("primitive loads array")
                .len(),
            2
        );
        assert_eq!(applied["load_cases"][0]["primitive_loads"][1], payload);

        let duplicate = apply_operation(&applied, &intent, None);
        assert!(codes(&duplicate).contains(&"OP-TARGET-ALREADY-EXISTS"));
        assert!(duplicate.applied_model.is_none());

        let missing_pipe_payload = json!({
            "id": "load:L-1-D2",
            "category": "distributed_force",
            "target": { "type": "element", "pipe": "pipe:missing" },
            "direction": "global_z",
            "magnitude": { "value": 125.0, "unit": "N/m" },
            "dimension": "force_per_length",
            "provenance": "user_entered_local_preview"
        });
        let mut missing_pipe = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&missing_pipe_payload).expect("payload json"),
            "N/m",
            "force_per_length",
        );
        missing_pipe["operation_kind"] = json!("create");
        let blocked = apply_operation(&model, &missing_pipe, None);
        assert!(codes(&blocked).contains(&"OP-PRIMITIVE-LOAD-TARGET-NOT-FOUND"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn explicit_create_primitive_load_payload_applies_concentrated_moment_only() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let payload = json!({
            "id": "load:L-1-M1",
            "category": "concentrated_moment",
            "target": { "type": "node", "node": "node:N-2" },
            "direction": "rotation_z",
            "magnitude": { "value": 80.0, "unit": "N*m" },
            "dimension": "moment",
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "N*m",
            "moment",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.reference_validation, "passed");
        assert_eq!(outcome.validation.unit_validation, "passed");
        assert_eq!(outcome.diff_preview.len(), 1);
        assert_eq!(outcome.diff_preview[0].dimension, "moment");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["load_cases"][0]["primitive_loads"]
                .as_array()
                .expect("primitive loads array")
                .len(),
            2
        );
        assert_eq!(applied["load_cases"][0]["primitive_loads"][1], payload);

        let duplicate = apply_operation(&applied, &intent, None);
        assert!(codes(&duplicate).contains(&"OP-TARGET-ALREADY-EXISTS"));
        assert!(duplicate.applied_model.is_none());

        let missing_node_payload = json!({
            "id": "load:L-1-M2",
            "category": "concentrated_moment",
            "target": { "type": "node", "node": "node:missing" },
            "direction": "rotation_z",
            "magnitude": { "value": 80.0, "unit": "N*m" },
            "dimension": "moment",
            "provenance": "user_entered_local_preview"
        });
        let mut missing_node = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&missing_node_payload).expect("payload json"),
            "N*m",
            "moment",
        );
        missing_node["operation_kind"] = json!("create");
        let blocked = apply_operation(&model, &missing_node, None);
        assert!(codes(&blocked).contains(&"OP-PRIMITIVE-LOAD-TARGET-NOT-FOUND"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn primitive_creation_validates_project_tokens_and_preserves_legacy_c() {
        for unit in ["C", "degC", "unknown-temperature"] {
            let mut model = sample_model();
            model["project"]["units"]["temperature"] = json!(unit);
            let before = model.clone();
            let payload = json!({
                "id": "load:L-1-T-compat", "category": "thermal",
                "target": { "type": "element", "pipe": "pipe:P-1" },
                "direction": "global_x", "magnitude": { "value": 10.0, "unit": unit },
                "dimension": "temperature_interval", "provenance": "unit compatibility regression"
            });
            let mut intent = modify_intent("Load", "load:L-1", "create_primitive_load",
                "primitive_loads", "not_present", &payload.to_string(), unit, "temperature_interval");
            intent["operation_kind"] = json!("create");
            let outcome = apply_operation(&model, &intent, None);
            assert_eq!(model, before);
            if unit == "unknown-temperature" {
                assert!(outcome.applied_model.is_none());
                assert!(codes(&outcome).contains(&"OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE"));
            } else {
                let applied = outcome.applied_model.expect("known temperature must apply");
                assert_eq!(applied["project"]["units"]["temperature"], unit);
                assert_eq!(applied["load_cases"][0]["primitive_loads"][1], payload);
            }
        }
    }

    #[test]
    fn explicit_create_primitive_load_payload_refuses_retired_pressure_and_applies_thermal() {
        let model = sample_model();
        let before_snapshot = model.clone();
        // U3 (D-2 A1): a pressure primitive of any value, zero included, is retired;
        // pressure is authored only as exact pressure regions.
        for value in [1200000.0, 0.0] {
            let pressure_payload = json!({
                "id": "load:L-1-P1",
                "category": "pressure",
                "target": { "type": "element", "pipe": "pipe:P-1" },
                "direction": "global_x",
                "magnitude": { "value": value, "unit": "Pa" },
                "dimension": "pressure",
                "provenance": "user_entered_local_preview"
            });
            let mut pressure_intent = modify_intent(
                "Load",
                "load:L-1",
                "create_primitive_load",
                "primitive_loads",
                "not_present",
                &serde_json::to_string(&pressure_payload).expect("payload json"),
                "Pa",
                "pressure",
            );
            pressure_intent["operation_kind"] = json!("create");
            let refused = apply_operation(&model, &pressure_intent, None);
            assert_eq!(
                model, before_snapshot,
                "apply must not mutate the input model in place"
            );
            assert_eq!(codes(&refused), ["OP-PRESSURE-PRIMITIVE-RETIRED"], "{value}");
            assert!(refused.applied_model.is_none());
            let diagnostic = &refused.diagnostics[0];
            assert_eq!(diagnostic.severity, "blocking");
            assert!(diagnostic.message.contains("PRESSURE_MODEL_REAUTHOR_REQUIRED"));
            assert!(diagnostic.remediation.contains("3.0.0/exact_pressure_v3"));
            // T4-U8 (D-6/O3): both admitted shear models are named, the default first.
            assert!(diagnostic.remediation.contains("shear_model timoshenko_annulus_energy_v1, the default, or euler_bernoulli"));
            assert!(!diagnostic.remediation.contains("exact_straight_pressure_v2"));
        }

        let thermal_payload = json!({
            "id": "load:L-1-T1",
            "category": "thermal",
            "target": { "type": "element", "pipe": "pipe:P-1" },
            "direction": "global_z",
            "magnitude": { "value": 12.5, "unit": "degC" },
            "dimension": "temperature_interval",
            "provenance": "user_entered_local_preview"
        });
        let mut thermal_intent = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&thermal_payload).expect("payload json"),
            "degC",
            "temperature_interval",
        );
        thermal_intent["operation_kind"] = json!("create");
        let thermal_outcome = apply_operation(&model, &thermal_intent, None);

        assert!(
            thermal_outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            thermal_outcome.diagnostics
        );
        assert_eq!(
            thermal_outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(thermal_outcome.validation.reference_validation, "passed");
        assert_eq!(thermal_outcome.validation.unit_validation, "passed");
        let thermal_applied = thermal_outcome.applied_model.expect("applied model");
        assert_eq!(
            thermal_applied["load_cases"][0]["primitive_loads"][1],
            thermal_payload
        );

        let missing_pipe_payload = json!({
            "id": "load:L-1-T2",
            "category": "thermal",
            "target": { "type": "element", "pipe": "pipe:missing" },
            "direction": "global_z",
            "magnitude": { "value": 12.5, "unit": "degC" },
            "dimension": "temperature_interval",
            "provenance": "user_entered_local_preview"
        });
        let mut missing_pipe = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&missing_pipe_payload).expect("payload json"),
            "degC",
            "temperature_interval",
        );
        missing_pipe["operation_kind"] = json!("create");
        let blocked = apply_operation(&model, &missing_pipe, None);
        assert!(codes(&blocked).contains(&"OP-PRIMITIVE-LOAD-TARGET-NOT-FOUND"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn explicit_create_primitive_load_payload_applies_imposed_displacement_only() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let displacement_payload = json!({
            "id": "load:L-1-I1",
            "category": "imposed_displacement",
            "target": { "type": "support", "support": "support:S-1", "dof": "UZ" },
            "direction": "UZ",
            "magnitude": { "value": -0.006, "unit": "m" },
            "dimension": "displacement",
            "provenance": "user_entered_local_preview"
        });
        let mut displacement_intent = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&displacement_payload).expect("payload json"),
            "m",
            "displacement",
        );
        displacement_intent["operation_kind"] = json!("create");

        let displacement_outcome = apply_operation(&model, &displacement_intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            displacement_outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            displacement_outcome.diagnostics
        );
        assert_eq!(
            displacement_outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(
            displacement_outcome.validation.reference_validation,
            "passed"
        );
        assert_eq!(displacement_outcome.validation.unit_validation, "passed");
        let displacement_applied = displacement_outcome.applied_model.expect("applied model");
        assert_eq!(
            displacement_applied["load_cases"][0]["primitive_loads"][1],
            displacement_payload
        );

        let rotation_payload = json!({
            "id": "load:L-1-I2",
            "category": "imposed_displacement",
            "target": { "type": "support", "support": "support:S-1", "dof": "RX" },
            "direction": "RX",
            "magnitude": { "value": 0.01, "unit": "rad" },
            "dimension": "rotation",
            "provenance": "user_entered_local_preview"
        });
        let mut rotation_intent = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&rotation_payload).expect("payload json"),
            "rad",
            "rotation",
        );
        rotation_intent["operation_kind"] = json!("create");
        let rotation_outcome = apply_operation(&displacement_applied, &rotation_intent, None);

        assert!(
            rotation_outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            rotation_outcome.diagnostics
        );
        assert_eq!(
            rotation_outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(rotation_outcome.validation.reference_validation, "passed");
        assert_eq!(rotation_outcome.validation.unit_validation, "passed");
        let rotation_applied = rotation_outcome.applied_model.expect("applied model");
        assert_eq!(
            rotation_applied["load_cases"][0]["primitive_loads"][2],
            rotation_payload
        );

        let missing_support_payload = json!({
            "id": "load:L-1-I3",
            "category": "imposed_displacement",
            "target": { "type": "support", "support": "support:missing", "dof": "UZ" },
            "direction": "UZ",
            "magnitude": { "value": -0.006, "unit": "m" },
            "dimension": "displacement",
            "provenance": "user_entered_local_preview"
        });
        let mut missing_support = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&missing_support_payload).expect("payload json"),
            "m",
            "displacement",
        );
        missing_support["operation_kind"] = json!("create");
        let blocked = apply_operation(&model, &missing_support, None);
        assert!(codes(&blocked).contains(&"OP-PRIMITIVE-LOAD-TARGET-NOT-FOUND"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn explicit_create_primitive_load_preserves_compatible_entered_units() {
        let model = sample_model();
        let force_payload = json!({
            "id": "load:L-1-F2",
            "category": "concentrated_force",
            "target": { "type": "node", "node": "node:N-2" },
            "direction": "global_y",
            "magnitude": { "value": 55.0, "unit": "lbf" },
            "dimension": "force",
            "provenance": "user_entered_local_preview"
        });
        let mut force_intent = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&force_payload).expect("payload json"),
            "lbf",
            "force",
        );
        force_intent["operation_kind"] = json!("create");

        let force_outcome = apply_operation(&model, &force_intent, None);

        assert!(
            force_outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            force_outcome.diagnostics
        );
        assert_eq!(force_outcome.validation.unit_validation, "passed");
        let force_applied = force_outcome.applied_model.expect("applied model");
        assert_eq!(
            force_applied["load_cases"][0]["primitive_loads"][1],
            force_payload
        );

        // U3: the compound-unit case formerly used a (retired) pressure primitive
        // in kPa; a distributed force in kN/m exercises the same preservation.
        let distributed_payload = json!({
            "id": "load:L-1-W2",
            "category": "distributed_force",
            "target": { "type": "element", "pipe": "pipe:P-1" },
            "direction": "global_z",
            "magnitude": { "value": -0.85, "unit": "kN/m" },
            "dimension": "force_per_length",
            "provenance": "user_entered_local_preview"
        });
        let mut distributed_intent = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&distributed_payload).expect("payload json"),
            "kN/m",
            "force_per_length",
        );
        distributed_intent["operation_kind"] = json!("create");

        let distributed_outcome = apply_operation(&force_applied, &distributed_intent, None);

        assert!(
            distributed_outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            distributed_outcome.diagnostics
        );
        assert_eq!(distributed_outcome.validation.unit_validation, "passed");
        let distributed_applied = distributed_outcome.applied_model.expect("applied model");
        assert_eq!(
            distributed_applied["load_cases"][0]["primitive_loads"][2],
            distributed_payload
        );

        let incompatible_payload = json!({
            "id": "load:L-1-F3",
            "category": "concentrated_force",
            "target": { "type": "node", "node": "node:N-2" },
            "direction": "global_y",
            "magnitude": { "value": 55.0, "unit": "mm" },
            "dimension": "force",
            "provenance": "user_entered_local_preview"
        });
        let mut incompatible = modify_intent(
            "Load",
            "load:L-1",
            "create_primitive_load",
            "primitive_loads",
            "not_present",
            &serde_json::to_string(&incompatible_payload).expect("payload json"),
            "mm",
            "force",
        );
        incompatible["operation_kind"] = json!("create");

        let blocked = apply_operation(&model, &incompatible, None);
        assert!(codes(&blocked).contains(&"OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE"));
        assert_eq!(blocked.validation.unit_validation, "blocked");
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn explicit_connect_pipe_payload_applies_without_mutating_input() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let payload = json!({
            "id": "pipe:P-2",
            "label": "User pipe",
            "from": "node:N-1",
            "to": "node:N-2",
            "section": {
                "outside_diameter": { "value": 0.114, "unit": "m" },
                "wall_thickness": { "value": 0.006, "unit": "m" }
            },
            "material": "material:steel",
            "y_reference": { "x": 0.0, "y": 0.0, "z": 1.0 },
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Element",
            "pipe:P-2",
            "connect_pipe_run",
            "pipe_segments",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "m",
            "length",
        );
        intent["operation_kind"] = json!("connect");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.reference_validation, "passed");
        assert_eq!(outcome.validation.unit_validation, "passed");
        assert_eq!(outcome.diff_preview.len(), 1);
        assert_eq!(outcome.diff_preview[0].field_path, "pipe_segments");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["pipe_segments"]
                .as_array()
                .expect("pipe segments array")
                .len(),
            2
        );
        assert_eq!(applied["pipe_segments"][1], payload);
        assert_eq!(
            outcome.professional_boundary["software_makes_approval_claim"],
            json!(false)
        );
    }

    #[test]
    fn explicit_connect_pipe_payload_preserves_compatible_entered_length_units() {
        let model = sample_model();
        let payload = json!({
            "id": "pipe:P-2",
            "label": "Millimeter pipe",
            "from": "node:N-1",
            "to": "node:N-2",
            "section": {
                "outside_diameter": { "value": 114.0, "unit": "mm" },
                "wall_thickness": { "value": 6.0, "unit": "mm" }
            },
            "material": "material:steel",
            "y_reference": { "x": 0.0, "y": 0.0, "z": 1.0 },
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Element",
            "pipe:P-2",
            "connect_pipe_run",
            "pipe_segments",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "mm",
            "length",
        );
        intent["operation_kind"] = json!("connect");

        let outcome = apply_operation(&model, &intent, None);

        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(outcome.validation.unit_validation, "passed");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["pipe_segments"][1]["section"]["outside_diameter"]["value"],
            json!(114.0)
        );
        assert_eq!(
            applied["pipe_segments"][1]["section"]["outside_diameter"]["unit"],
            json!("mm")
        );
        assert_eq!(
            applied["pipe_segments"][1]["section"]["wall_thickness"]["value"],
            json!(6.0)
        );
        assert_eq!(
            applied["pipe_segments"][1]["section"]["wall_thickness"]["unit"],
            json!("mm")
        );
    }

    #[test]
    fn underspecified_connect_pipe_gesture_remains_blocked() {
        let model = sample_model();
        let mut intent = modify_intent(
            "Element",
            "pipe:viewport-preview:node:N-1-to-node:N-2",
            "connect_pipe_run",
            "viewport.connect_pipe_run",
            "not_present",
            "node:N-1 -> node:N-2",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("connect");

        let outcome = apply_operation(&model, &intent, None);

        assert!(codes(&outcome).contains(&"OP-CONNECT-PIPE-SHAPE-INVALID"));
        assert_eq!(outcome.validation.application_status, "blocked");
        assert!(outcome.applied_model.is_none());
    }

    #[test]
    fn apply_blocks_unit_mismatch_without_conversion() {
        let model = sample_model();
        let intent = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            "elastic_modulus.value",
            "200000000000",
            "29000",
            "m",
            "stress",
        );
        let outcome = apply_operation(&model, &intent, None);
        assert!(codes(&outcome).contains(&"OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE"));
        assert_eq!(outcome.validation.unit_validation, "blocked");
        assert!(outcome.applied_model.is_none());
    }

    #[test]
    fn apply_blocks_unknown_dimension_tokens() {
        let model = sample_model();
        let intent = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            "elastic_modulus.value",
            "200000000000",
            "195000000000",
            "Pa",
            "made_up_dimension",
        );
        let outcome = apply_operation(&model, &intent, None);
        assert!(codes(&outcome).contains(&"OP-UNIT-DIMENSION-UNKNOWN"));
        assert!(outcome.applied_model.is_none());
    }

    #[test]
    fn apply_blocks_non_numeric_and_non_positive_quantities() {
        let model = sample_model();
        let non_numeric = modify_intent(
            "Element",
            "pipe:P-1",
            "set_field",
            "section.wall_thickness.value",
            "0.007",
            "thick",
            "m",
            "length",
        );
        let outcome = apply_operation(&model, &non_numeric, None);
        assert!(codes(&outcome).contains(&"OP-VALUE-NOT-NUMERIC"));

        let non_positive = modify_intent(
            "Element",
            "pipe:P-1",
            "set_field",
            "section.wall_thickness.value",
            "0.007",
            "0",
            "m",
            "length",
        );
        let outcome = apply_operation(&model, &non_positive, None);
        assert!(codes(&outcome).contains(&"OP-VALUE-NOT-POSITIVE"));
    }

    #[test]
    fn negative_load_magnitudes_remain_editable() {
        let model = sample_model();
        let intent = modify_intent(
            "Load",
            "load:L-1",
            "update_load",
            "primitive_loads.0.magnitude.value",
            "-190",
            "-240",
            "N/m",
            "force_per_length",
        );
        let outcome = apply_operation(&model, &intent, None);
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"],
            json!(-240.0)
        );
    }

    #[test]
    fn primitive_magnitude_edit_preserves_compatible_entered_unit() {
        let model = sample_model();
        let payload = json!({ "value": -28.0, "unit": "lbf/ft" });
        let intent = modify_intent(
            "Load",
            "load:L-1",
            "update_load",
            "primitive_loads.0.magnitude.value",
            "-190",
            &payload.to_string(),
            "lbf/ft",
            "force_per_length",
        );

        let outcome = apply_operation(&model, &intent, None);

        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(outcome.validation.unit_validation, "passed");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"],
            json!(-28.0)
        );
        assert_eq!(
            applied["load_cases"][0]["primitive_loads"][0]["magnitude"]["unit"],
            json!("lbf/ft")
        );

        let incompatible_payload = json!({ "value": -28.0, "unit": "mm" });
        let incompatible = modify_intent(
            "Load",
            "load:L-1",
            "update_load",
            "primitive_loads.0.magnitude.value",
            "-190",
            &incompatible_payload.to_string(),
            "mm",
            "force_per_length",
        );

        let blocked = apply_operation(&model, &incompatible, None);
        assert!(codes(&blocked).contains(&"OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE"));
        assert_eq!(blocked.validation.unit_validation, "blocked");
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn sibling_quantity_edit_preserves_compatible_entered_units() {
        let model = sample_model();
        let material_payload = json!({ "value": 210000.0, "unit": "MPa" });
        let material_intent = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            "elastic_modulus.value",
            "200000000000",
            &material_payload.to_string(),
            "MPa",
            "stress",
        );

        let material_outcome = apply_operation(&model, &material_intent, None);

        assert!(
            material_outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            material_outcome.diagnostics
        );
        assert_eq!(material_outcome.validation.unit_validation, "passed");
        let applied_material = material_outcome.applied_model.expect("applied model");
        assert_eq!(
            applied_material["materials"][0]["elastic_modulus"]["value"],
            json!(210000.0)
        );
        assert_eq!(
            applied_material["materials"][0]["elastic_modulus"]["unit"],
            json!("MPa")
        );

        let section_payload = json!({ "value": 168.0, "unit": "mm" });
        let section_intent = modify_intent(
            "Element",
            "pipe:P-1",
            "set_field",
            "section.outside_diameter.value",
            "0.168",
            &section_payload.to_string(),
            "mm",
            "length",
        );

        let section_outcome = apply_operation(&model, &section_intent, None);

        assert!(
            section_outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            section_outcome.diagnostics
        );
        assert_eq!(section_outcome.validation.unit_validation, "passed");
        let applied_section = section_outcome.applied_model.expect("applied model");
        assert_eq!(
            applied_section["pipe_segments"][0]["section"]["outside_diameter"]["value"],
            json!(168.0)
        );
        assert_eq!(
            applied_section["pipe_segments"][0]["section"]["outside_diameter"]["unit"],
            json!("mm")
        );

        let incompatible_payload = json!({ "value": 210000.0, "unit": "mm" });
        let incompatible = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            "elastic_modulus.value",
            "200000000000",
            &incompatible_payload.to_string(),
            "mm",
            "stress",
        );

        let blocked = apply_operation(&model, &incompatible, None);
        assert!(codes(&blocked).contains(&"OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE"));
        assert_eq!(blocked.validation.unit_validation, "blocked");
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn load_case_status_and_kind_metadata_apply_without_mutating_input() {
        let model = sample_model();
        let before_snapshot = model.clone();

        let status_intent = modify_intent(
            "Load",
            "load:L-1",
            "update_load",
            "status",
            "preview_only",
            "TBD",
            "none",
            "dimensionless",
        );
        let status_outcome = apply_operation(&model, &status_intent, None);
        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            status_outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            status_outcome.diagnostics
        );
        assert_eq!(
            status_outcome.validation.application_status,
            "applied_to_session_model"
        );
        let status_applied = status_outcome.applied_model.expect("status applied model");
        assert_eq!(status_applied["load_cases"][0]["status"], json!("TBD"));
        assert_eq!(
            status_applied["load_cases"][0]["kind"],
            before_snapshot["load_cases"][0]["kind"]
        );

        let kind_intent = modify_intent(
            "Load",
            "load:L-1",
            "update_load",
            "kind",
            "primitive_user_load",
            "TBD",
            "none",
            "dimensionless",
        );
        let kind_outcome = apply_operation(&model, &kind_intent, None);
        assert!(
            kind_outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            kind_outcome.diagnostics
        );
        let kind_applied = kind_outcome.applied_model.expect("kind applied model");
        assert_eq!(kind_applied["load_cases"][0]["kind"], json!("TBD"));
        assert_eq!(
            kind_applied["load_cases"][0]["status"],
            before_snapshot["load_cases"][0]["status"]
        );
    }

    #[test]
    fn combination_term_factor_applies_without_whole_term_editing() {
        let mut model = sample_model();
        model["combinations"][0]["terms"] = json!([
            { "load_case": "load:L-1", "factor": 1.0 },
            { "load_case": "load:L-1", "factor": 0.5 }
        ]);
        let before_snapshot = model.clone();
        let intent = modify_intent(
            "Combination",
            "combination:C-OP",
            "update_load",
            "terms.1.factor",
            "0.5",
            "0.75",
            "none",
            "dimensionless",
        );
        let outcome = apply_operation(&model, &intent, None);
        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["combinations"][0]["terms"][0]["factor"], json!(1.0));
        assert_eq!(
            applied["combinations"][0]["terms"][1]["factor"],
            json!(0.75)
        );
        assert_eq!(
            applied["combinations"][0]["terms"][1]["load_case"],
            json!("load:L-1")
        );

        let whole_terms = modify_intent(
            "Combination",
            "combination:C-OP",
            "update_load",
            "terms",
            "load:L-1 x 1; load:L-1 x 0.5",
            "load:L-1 x 1; load:L-1 x 0.75",
            "none",
            "dimensionless",
        );
        let blocked = apply_operation(&model, &whole_terms, None);
        assert!(codes(&blocked).contains(&"OP-FIELD-EDIT-DEFERRED"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn combination_basis_edits_validate_the_closed_set_and_payload_shape() {
        // Legacy repair path: a free-text basis recorded before the closed
        // set existed can be set back to `mechanics` because the stored
        // payload already carries the mechanics shape.
        let mut model = sample_model();
        model["combinations"][0]["basis"] = json!("mechanics_user_review");
        model["combinations"][0]["terms"] = json!([{ "load_case": "load:L-1", "factor": 1.0 }]);
        let before_snapshot = model.clone();
        let repair = modify_intent(
            "Combination",
            "combination:C-OP",
            "update_load",
            "basis",
            "mechanics_user_review",
            "mechanics",
            "none",
            "dimensionless",
        );
        let outcome = apply_operation(&model, &repair, None);
        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["combinations"][0]["basis"], json!("mechanics"));
        assert_eq!(
            applied["combinations"][0]["terms"],
            before_snapshot["combinations"][0]["terms"]
        );
        assert_eq!(
            applied["combinations"][0]["provenance"],
            before_snapshot["combinations"][0]["provenance"]
        );

        // Free-text basis tokens are no longer accepted (behavior change
        // recorded by TP-APP-R2-COMBEXPR-001): the closed set is
        // mechanics / result_state_subtraction / range_envelope.
        let free_text = modify_intent(
            "Combination",
            "combination:C-OP",
            "update_load",
            "basis",
            "mechanics_user_review",
            "owner_design_basis",
            "none",
            "dimensionless",
        );
        let blocked = apply_operation(&model, &free_text, None);
        assert!(codes(&blocked).contains(&"OP-COMBINATION-BASIS-UNSUPPORTED"));
        assert!(blocked.applied_model.is_none());

        // Cross-shape basis edits are re-authoring, not field edits: the
        // stored mechanics payload has no minuend/subtrahend references.
        let cross_shape = modify_intent(
            "Combination",
            "combination:C-OP",
            "update_load",
            "basis",
            "mechanics_user_review",
            "result_state_subtraction",
            "none",
            "dimensionless",
        );
        let blocked = apply_operation(&model, &cross_shape, None);
        assert!(codes(&blocked).contains(&"OP-COMBINATION-BASIS-SHAPE-MISMATCH"));
        assert!(blocked.applied_model.is_none());

        let empty = modify_intent(
            "Combination",
            "combination:C-OP",
            "update_load",
            "basis",
            "mechanics_user_review",
            " ",
            "none",
            "dimensionless",
        );
        let blocked = apply_operation(&model, &empty, None);
        assert!(codes(&blocked).contains(&"OP-VALUE-EMPTY"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn explicit_create_combination_payload_creates_mechanics_record_with_initial_term() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let payload = json!({
            "id": "combination:C-NEW",
            "label": "User mechanics combination",
            "basis": "mechanics",
            "terms": [{ "load_case": "load:L-1", "factor": 1.25 }],
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Combination",
            "combination:C-NEW",
            "create_combination",
            "combinations",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.before_state_validation, "passed");
        assert_eq!(outcome.validation.reference_validation, "passed");
        assert_eq!(outcome.validation.unit_validation, "passed");
        assert_eq!(outcome.diff_preview[0].field_path, "combinations");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["combinations"][1], payload);

        let mut missing_load = modify_intent(
            "Combination",
            "combination:C-BAD",
            "create_combination",
            "combinations",
            "not_present",
            &serde_json::to_string(&json!({
                "id": "combination:C-BAD",
                "label": "Bad combination",
                "basis": "mechanics",
                "terms": [{ "load_case": "load:missing", "factor": 1.0 }],
                "provenance": "user_entered_local_preview"
            }))
            .expect("payload json"),
            "none",
            "dimensionless",
        );
        missing_load["operation_kind"] = json!("create");
        let missing_outcome = apply_operation(&model, &missing_load, None);
        assert_eq!(missing_outcome.validation.application_status, "blocked");
        assert!(codes(&missing_outcome).contains(&"OP-COMBINATION-TERM-LOAD-NOT-FOUND"));

        let mut duplicate = modify_intent(
            "Combination",
            "combination:C-OP",
            "create_combination",
            "combinations",
            "not_present",
            &serde_json::to_string(&json!({
                "id": "combination:C-OP",
                "label": "Duplicate",
                "basis": "mechanics",
                "terms": [{ "load_case": "load:L-1", "factor": 1.0 }],
                "provenance": "user_entered_local_preview"
            }))
            .expect("payload json"),
            "none",
            "dimensionless",
        );
        duplicate["operation_kind"] = json!("create");
        let duplicate_outcome = apply_operation(&model, &duplicate, None);
        assert_eq!(duplicate_outcome.validation.application_status, "blocked");
        assert!(codes(&duplicate_outcome).contains(&"OP-TARGET-ALREADY-EXISTS"));
    }

    #[test]
    fn explicit_create_combination_term_payload_appends_one_term_only() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let payload = json!({ "load_case": "load:L-1", "factor": 0.25 });
        let mut intent = modify_intent(
            "Combination",
            "combination:C-OP",
            "create_combination_term",
            "terms",
            "not_present",
            &serde_json::to_string(&payload).expect("payload json"),
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("create");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.reference_validation, "passed");
        assert_eq!(outcome.validation.unit_validation, "passed");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["combinations"][0]["terms"], json!([payload]));
        assert_eq!(
            applied["combinations"][0]["basis"],
            before_snapshot["combinations"][0]["basis"]
        );

        let mut missing_load = modify_intent(
            "Combination",
            "combination:C-OP",
            "create_combination_term",
            "terms",
            "not_present",
            r#"{"load_case":"load:missing","factor":1}"#,
            "none",
            "dimensionless",
        );
        missing_load["operation_kind"] = json!("create");
        let blocked = apply_operation(&model, &missing_load, None);
        assert!(codes(&blocked).contains(&"OP-COMBINATION-TERM-LOAD-NOT-FOUND"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn explicit_delete_combination_term_removes_one_indexed_term_only() {
        let mut model = sample_model();
        model["combinations"][0]["terms"] = json!([
            { "load_case": "load:L-1", "factor": 0.25 },
            { "load_case": "load:L-2", "factor": 1.0 }
        ]);
        let before_snapshot = model.clone();
        let mut intent = modify_intent(
            "Combination",
            "combination:C-OP",
            "delete_combination_term",
            "terms.0",
            "load:L-1 x 0.25",
            "not_present",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("delete");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.before_state_validation, "passed");
        assert_eq!(outcome.validation.reference_validation, "passed");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["combinations"][0]["terms"],
            json!([{ "load_case": "load:L-2", "factor": 1.0 }])
        );

        let mut stale = modify_intent(
            "Combination",
            "combination:C-OP",
            "delete_combination_term",
            "terms.0",
            "load:L-1 x 1",
            "not_present",
            "none",
            "dimensionless",
        );
        stale["operation_kind"] = json!("delete");
        let stale_outcome = apply_operation(&model, &stale, None);
        assert!(codes(&stale_outcome).contains(&"OP-STALE-BEFORE-VALUE"));
        assert!(stale_outcome.applied_model.is_none());

        let mut missing_term = modify_intent(
            "Combination",
            "combination:C-OP",
            "delete_combination_term",
            "terms.9",
            "load:L-9 x 1",
            "not_present",
            "none",
            "dimensionless",
        );
        missing_term["operation_kind"] = json!("delete");
        let blocked = apply_operation(&model, &missing_term, None);
        assert!(codes(&blocked).contains(&"OP-COMBINATION-TERM-NOT-FOUND"));
        assert!(blocked.applied_model.is_none());
    }

    fn sample_model_with_second_load_case() -> Value {
        let mut model = sample_model();
        model["load_cases"].as_array_mut().unwrap().push(json!({
            "id": "load:L-2",
            "label": "Alternate",
            "kind": "primitive_user_load",
            "status": "preview_only",
            "provenance": "invented_example",
            "primitive_loads": []
        }));
        model
    }

    fn create_combination_intent(target_ref: &str, payload: &Value) -> Value {
        let mut intent = modify_intent(
            "Combination",
            target_ref,
            "create_combination",
            "combinations",
            "not_present",
            &serde_json::to_string(payload).expect("payload json"),
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("create");
        intent
    }

    #[test]
    fn explicit_create_subtraction_combination_creates_minuend_subtrahend_record() {
        let model = sample_model_with_second_load_case();
        let before_snapshot = model.clone();
        let payload = json!({
            "id": "combination:C-DIFF",
            "label": "User subtraction combination",
            "basis": "result_state_subtraction",
            "minuend_id": "load:L-1",
            "subtrahend_id": "load:L-2",
            "provenance": "user_entered_local_preview"
        });

        let outcome = apply_operation(
            &model,
            &create_combination_intent("combination:C-DIFF", &payload),
            None,
        );

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["combinations"][1],
            json!({
                "id": "combination:C-DIFF",
                "label": "User subtraction combination",
                "basis": "result_state_subtraction",
                "minuend_id": "load:L-1",
                "subtrahend_id": "load:L-2",
                "terms": [],
                "provenance": "user_entered_local_preview"
            })
        );

        let mut wrong_shape = payload.clone();
        wrong_shape["id"] = json!("combination:C-DIFF-TERMS");
        wrong_shape["terms"] = json!([{ "load_case": "load:L-1", "factor": 1.0 }]);
        let blocked = apply_operation(
            &model,
            &create_combination_intent("combination:C-DIFF-TERMS", &wrong_shape),
            None,
        );
        assert!(codes(&blocked).contains(&"OP-CREATE-COMBINATION-PAYLOAD-INVALID"));
        assert!(blocked.applied_model.is_none());

        let mut self_reference = payload.clone();
        self_reference["id"] = json!("combination:C-DIFF-SELF");
        self_reference["subtrahend_id"] = json!("load:L-1");
        let blocked = apply_operation(
            &model,
            &create_combination_intent("combination:C-DIFF-SELF", &self_reference),
            None,
        );
        assert!(codes(&blocked).contains(&"OP-COMBINATION-OPERAND-DUPLICATE"));
        assert!(blocked.applied_model.is_none());

        let mut missing_ref = payload.clone();
        missing_ref["id"] = json!("combination:C-DIFF-MISSING");
        missing_ref["subtrahend_id"] = json!("load:missing");
        let blocked = apply_operation(
            &model,
            &create_combination_intent("combination:C-DIFF-MISSING", &missing_ref),
            None,
        );
        assert!(codes(&blocked).contains(&"OP-COMBINATION-OPERAND-LOAD-NOT-FOUND"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn explicit_create_range_envelope_combination_creates_operand_mode_record() {
        let model = sample_model_with_second_load_case();
        let payload = json!({
            "id": "combination:C-ENV",
            "label": "User range envelope combination",
            "basis": "range_envelope",
            "operand_ids": ["load:L-1", "load:L-2"],
            "mode": "max_abs",
            "provenance": "user_entered_local_preview"
        });

        let outcome = apply_operation(
            &model,
            &create_combination_intent("combination:C-ENV", &payload),
            None,
        );

        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["combinations"][1],
            json!({
                "id": "combination:C-ENV",
                "label": "User range envelope combination",
                "basis": "range_envelope",
                "operand_ids": ["load:L-1", "load:L-2"],
                "mode": "max_abs",
                "terms": [],
                "provenance": "user_entered_local_preview"
            })
        );

        let mut unknown_mode = payload.clone();
        unknown_mode["id"] = json!("combination:C-ENV-MODE");
        unknown_mode["mode"] = json!("largest");
        let blocked = apply_operation(
            &model,
            &create_combination_intent("combination:C-ENV-MODE", &unknown_mode),
            None,
        );
        assert!(codes(&blocked).contains(&"OP-COMBINATION-RANGE-MODE-UNKNOWN"));
        assert!(blocked.applied_model.is_none());

        let mut duplicate_operand = payload.clone();
        duplicate_operand["id"] = json!("combination:C-ENV-DUP");
        duplicate_operand["operand_ids"] = json!(["load:L-1", "load:L-1"]);
        let blocked = apply_operation(
            &model,
            &create_combination_intent("combination:C-ENV-DUP", &duplicate_operand),
            None,
        );
        assert!(codes(&blocked).contains(&"OP-COMBINATION-OPERAND-DUPLICATE"));
        assert!(blocked.applied_model.is_none());

        let mut wrong_shape = payload.clone();
        wrong_shape["id"] = json!("combination:C-ENV-SHAPE");
        wrong_shape["minuend_id"] = json!("load:L-1");
        let blocked = apply_operation(
            &model,
            &create_combination_intent("combination:C-ENV-SHAPE", &wrong_shape),
            None,
        );
        assert!(codes(&blocked).contains(&"OP-CREATE-COMBINATION-PAYLOAD-INVALID"));
        assert!(blocked.applied_model.is_none());

        let mut empty_operands = payload.clone();
        empty_operands["id"] = json!("combination:C-ENV-EMPTY");
        empty_operands["operand_ids"] = json!([]);
        let blocked = apply_operation(
            &model,
            &create_combination_intent("combination:C-ENV-EMPTY", &empty_operands),
            None,
        );
        assert!(codes(&blocked).contains(&"OP-CREATE-COMBINATION-PAYLOAD-INVALID"));
        assert!(blocked.applied_model.is_none());

        let mut unknown_basis = payload.clone();
        unknown_basis["id"] = json!("combination:C-ENV-BASIS");
        unknown_basis["basis"] = json!("user_rule_pack");
        let blocked = apply_operation(
            &model,
            &create_combination_intent("combination:C-ENV-BASIS", &unknown_basis),
            None,
        );
        assert!(codes(&blocked).contains(&"OP-COMBINATION-BASIS-UNSUPPORTED"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn combination_term_creation_requires_a_mechanics_basis_target() {
        let mut model = sample_model_with_second_load_case();
        model["combinations"] = json!([{
            "id": "combination:C-DIFF",
            "label": "User subtraction combination",
            "basis": "result_state_subtraction",
            "minuend_id": "load:L-1",
            "subtrahend_id": "load:L-2",
            "terms": [],
            "provenance": "user_entered_local_preview"
        }]);
        let mut intent = modify_intent(
            "Combination",
            "combination:C-DIFF",
            "create_combination_term",
            "terms",
            "not_present",
            "{\"load_case\":\"load:L-1\",\"factor\":1.0}",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("create");

        let blocked = apply_operation(&model, &intent, None);

        assert!(codes(&blocked).contains(&"OP-COMBINATION-TERM-BASIS-UNSUPPORTED"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn load_case_delete_stays_blocked_for_subtraction_and_range_references() {
        let mut model = sample_model_with_second_load_case();
        model["combinations"] = json!([
            {
                "id": "combination:C-DIFF",
                "label": "User subtraction combination",
                "basis": "result_state_subtraction",
                "minuend_id": "load:L-1",
                "subtrahend_id": "load:L-2",
                "terms": [],
                "provenance": "user_entered_local_preview"
            },
            {
                "id": "combination:C-ENV",
                "label": "User range envelope combination",
                "basis": "range_envelope",
                "operand_ids": ["load:L-2"],
                "mode": "max",
                "terms": [],
                "provenance": "user_entered_local_preview"
            }
        ]);
        let mut intent = modify_intent(
            "Load",
            "load:L-2",
            "delete_load_case",
            "load_cases",
            "load:L-2; Alternate; primitive_user_load; preview_only; primitives=0",
            "not_present",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("delete");

        let blocked = apply_operation(&model, &intent, None);

        assert!(codes(&blocked).contains(&"OP-LOAD-CASE-DELETE-REFERENCED"));
        assert!(blocked.applied_model.is_none());
        assert!(blocked.diagnostics.iter().any(|item| {
            item.code == "OP-LOAD-CASE-DELETE-REFERENCED"
                && item.message.contains("combination:C-DIFF.subtrahend_id")
                && item.message.contains("combination:C-ENV.operand_ids.0")
        }));
    }

    #[test]
    fn explicit_delete_combination_removes_one_combination_only() {
        let mut model = sample_model();
        model["combinations"] = json!([
            {
                "id": "combination:C-OP",
                "label": "Operating",
                "basis": "mechanics",
                "terms": [
                    { "load_case": "load:L-1", "factor": 0.25 },
                    { "load_case": "load:L-2", "factor": 1.0 }
                ],
                "provenance": "invented_example"
            },
            {
                "id": "combination:C-KEEP",
                "label": "Keep",
                "basis": "mechanics",
                "terms": [
                    { "load_case": "load:L-1", "factor": 1.0 }
                ],
                "provenance": "invented_example"
            }
        ]);
        let before_snapshot = model.clone();
        let mut intent = modify_intent(
            "Combination",
            "combination:C-OP",
            "delete_combination",
            "combinations",
            "combination:C-OP; Operating; basis=mechanics; terms=load:L-1 x 0.25; load:L-2 x 1",
            "not_present",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("delete");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.before_state_validation, "passed");
        assert_eq!(outcome.validation.reference_validation, "passed");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["combinations"],
            json!([
                {
                    "id": "combination:C-KEEP",
                    "label": "Keep",
                    "basis": "mechanics",
                    "terms": [
                        { "load_case": "load:L-1", "factor": 1.0 }
                    ],
                    "provenance": "invented_example"
                }
            ])
        );

        let mut stale = modify_intent(
            "Combination",
            "combination:C-OP",
            "delete_combination",
            "combinations",
            "combination:C-OP; Operating; basis=mechanics; terms=load:L-1 x 1",
            "not_present",
            "none",
            "dimensionless",
        );
        stale["operation_kind"] = json!("delete");
        let stale_outcome = apply_operation(&model, &stale, None);
        assert!(codes(&stale_outcome).contains(&"OP-STALE-BEFORE-VALUE"));
        assert!(stale_outcome.applied_model.is_none());

        let mut missing = modify_intent(
            "Combination",
            "combination:C-MISSING",
            "delete_combination",
            "combinations",
            "combination:C-MISSING; Missing; basis=mechanics; terms=none",
            "not_present",
            "none",
            "dimensionless",
        );
        missing["operation_kind"] = json!("delete");
        let blocked = apply_operation(&model, &missing, None);
        assert!(codes(&blocked).contains(&"OP-TARGET-NOT-FOUND"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn explicit_delete_primitive_load_removes_one_indexed_load_only() {
        let mut model = sample_model();
        model["load_cases"][0]["primitive_loads"] = json!([
            {
                "id": "load:L-1-Z",
                "category": "distributed_force",
                "target": { "type": "element", "pipe": "pipe:P-1" },
                "direction": "global_z",
                "magnitude": { "value": -190.0, "unit": "N/m" },
                "dimension": "force_per_length",
                "provenance": "invented_example"
            },
            {
                "id": "load:L-1-Y",
                "category": "concentrated_force",
                "target": { "type": "node", "node": "node:N-2" },
                "direction": "global_y",
                "magnitude": { "value": 125.0, "unit": "N" },
                "dimension": "force",
                "provenance": "invented_example"
            }
        ]);
        let before_snapshot = model.clone();
        let mut intent = modify_intent(
            "Load",
            "load:L-1",
            "delete_primitive_load",
            "primitive_loads.0",
            "load:L-1-Z; distributed_force; element:pipe:P-1; global_z; -190 N/m; force_per_length",
            "not_present",
            "N/m",
            "force_per_length",
        );
        intent["operation_kind"] = json!("delete");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.before_state_validation, "passed");
        assert_eq!(outcome.validation.reference_validation, "passed");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["load_cases"][0]["primitive_loads"],
            json!([{
                "id": "load:L-1-Y",
                "category": "concentrated_force",
                "target": { "type": "node", "node": "node:N-2" },
                "direction": "global_y",
                "magnitude": { "value": 125.0, "unit": "N" },
                "dimension": "force",
                "provenance": "invented_example"
            }])
        );

        let mut stale = modify_intent(
            "Load",
            "load:L-1",
            "delete_primitive_load",
            "primitive_loads.0",
            "load:L-1-Z; distributed_force; element:pipe:P-1; global_z; -95 N/m; force_per_length",
            "not_present",
            "N/m",
            "force_per_length",
        );
        stale["operation_kind"] = json!("delete");
        let stale_outcome = apply_operation(&model, &stale, None);
        assert!(codes(&stale_outcome).contains(&"OP-STALE-BEFORE-VALUE"));
        assert!(stale_outcome.applied_model.is_none());

        let mut missing_load = modify_intent(
            "Load",
            "load:L-1",
            "delete_primitive_load",
            "primitive_loads.9",
            "load:L-1-X; distributed_force; element:pipe:P-1; global_z; -95 N/m; force_per_length",
            "not_present",
            "N/m",
            "force_per_length",
        );
        missing_load["operation_kind"] = json!("delete");
        let blocked = apply_operation(&model, &missing_load, None);
        assert!(codes(&blocked).contains(&"OP-PRIMITIVE-LOAD-NOT-FOUND"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn explicit_delete_load_case_removes_unreferenced_case_only() {
        let mut model = sample_model();
        model["load_cases"] = json!([
            {
                "id": "load:L-1",
                "label": "Weight",
                "kind": "primitive_user_load",
                "status": "preview_only",
                "provenance": "invented_example",
                "primitive_loads": []
            },
            {
                "id": "load:L-2",
                "label": "Alternate",
                "kind": "primitive_user_load",
                "status": "preview_only",
                "provenance": "invented_example",
                "primitive_loads": [
                    {
                        "id": "load:L-2-Y",
                        "category": "concentrated_force",
                        "target": { "type": "node", "node": "node:N-2" },
                        "direction": "global_y",
                        "magnitude": { "value": 125.0, "unit": "N" },
                        "dimension": "force",
                        "provenance": "invented_example"
                    }
                ]
            }
        ]);
        model["combinations"][0]["terms"] = json!([{ "load_case": "load:L-1", "factor": 1.0 }]);
        let before_snapshot = model.clone();
        let mut intent = modify_intent(
            "Load",
            "load:L-2",
            "delete_load_case",
            "load_cases",
            "load:L-2; Alternate; primitive_user_load; preview_only; primitives=1",
            "not_present",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("delete");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.before_state_validation, "passed");
        assert_eq!(outcome.validation.reference_validation, "passed");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["load_cases"].as_array().unwrap().len(), 1);
        assert_eq!(applied["load_cases"][0]["id"], json!("load:L-1"));

        let mut stale = modify_intent(
            "Load",
            "load:L-2",
            "delete_load_case",
            "load_cases",
            "load:L-2; Alternate; primitive_user_load; preview_only; primitives=0",
            "not_present",
            "none",
            "dimensionless",
        );
        stale["operation_kind"] = json!("delete");
        let stale_outcome = apply_operation(&model, &stale, None);
        assert!(codes(&stale_outcome).contains(&"OP-STALE-BEFORE-VALUE"));
        assert!(stale_outcome.applied_model.is_none());

        let mut referenced = modify_intent(
            "Load",
            "load:L-1",
            "delete_load_case",
            "load_cases",
            "load:L-1; Weight; primitive_user_load; preview_only; primitives=0",
            "not_present",
            "none",
            "dimensionless",
        );
        referenced["operation_kind"] = json!("delete");
        let blocked = apply_operation(&model, &referenced, None);
        assert!(codes(&blocked).contains(&"OP-LOAD-CASE-DELETE-REFERENCED"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn explicit_delete_pipe_run_removes_unreferenced_pipe_only() {
        let mut model = sample_model();
        model["load_cases"][0]["primitive_loads"] = json!([]);
        model["pipe_segments"].as_array_mut().unwrap().push(json!({
            "id": "pipe:P-2",
            "label": "Branch run",
            "from": "node:N-1",
            "to": "node:N-2",
            "section": {
                "outside_diameter": { "value": 0.114, "unit": "m" },
                "wall_thickness": { "value": 0.006, "unit": "m" }
            },
            "material": "material:steel",
            "provenance": "invented_example"
        }));
        let before_snapshot = model.clone();
        let mut intent = modify_intent(
            "Element",
            "pipe:P-1",
            "delete_pipe_run",
            "pipe_segments",
            "Run; node:N-1->node:N-2; material=material:steel",
            "not_present",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("delete");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.before_state_validation, "passed");
        assert_eq!(outcome.validation.reference_validation, "passed");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["pipe_segments"].as_array().unwrap().len(), 1);
        assert_eq!(applied["pipe_segments"][0]["id"], json!("pipe:P-2"));

        let mut stale = modify_intent(
            "Element",
            "pipe:P-1",
            "delete_pipe_run",
            "pipe_segments",
            "Renamed run; node:N-1->node:N-2; material=material:steel",
            "not_present",
            "none",
            "dimensionless",
        );
        stale["operation_kind"] = json!("delete");
        let stale_outcome = apply_operation(&model, &stale, None);
        assert!(codes(&stale_outcome).contains(&"OP-STALE-BEFORE-VALUE"));
        assert!(stale_outcome.applied_model.is_none());

        let mut missing = modify_intent(
            "Element",
            "pipe:P-missing",
            "delete_pipe_run",
            "pipe_segments",
            "Missing run; node:N-1->node:N-2; material=material:steel",
            "not_present",
            "none",
            "dimensionless",
        );
        missing["operation_kind"] = json!("delete");
        let blocked = apply_operation(&model, &missing, None);
        assert!(codes(&blocked).contains(&"OP-TARGET-NOT-FOUND"));
        assert!(blocked.applied_model.is_none());
    }

    #[test]
    fn delete_pipe_run_blocks_primitive_load_reference() {
        let mut model = sample_model();
        model["load_cases"][0]["primitive_loads"][0] = json!({
            "id": "load:L-1-Z",
            "category": "distributed_force",
            "target": { "type": "element", "pipe": "pipe:P-1" },
            "direction": "global_z",
            "magnitude": { "value": -190.0, "unit": "N/m" },
            "dimension": "force_per_length",
            "provenance": "invented_example"
        });
        let mut intent = modify_intent(
            "Element",
            "pipe:P-1",
            "delete_pipe_run",
            "pipe_segments",
            "Run; node:N-1->node:N-2; material=material:steel",
            "not_present",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("delete");

        let outcome = apply_operation(&model, &intent, None);

        assert!(codes(&outcome).contains(&"OP-PIPE-DELETE-REFERENCED"));
        assert_eq!(outcome.validation.application_status, "blocked");
        assert!(outcome.applied_model.is_none());
        assert_eq!(
            outcome.diagnostics[0].affected_refs,
            vec!["pipe:P-1".to_string(), "load:L-1-Z".to_string()]
        );
    }

    #[test]
    fn explicit_delete_support_removes_unreferenced_support_only() {
        let model = sample_model();
        let before_snapshot = model.clone();
        let mut intent = modify_intent(
            "Support",
            "support:S-1",
            "delete_support",
            "supports",
            "Anchor support",
            "not_present",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("delete");

        let outcome = apply_operation(&model, &intent, None);

        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert_eq!(outcome.validation.before_state_validation, "passed");
        assert_eq!(outcome.validation.reference_validation, "passed");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["supports"]
                .as_array()
                .expect("supports array")
                .len(),
            0
        );

        let mut stale = modify_intent(
            "Support",
            "support:S-1",
            "delete_support",
            "supports",
            "Renamed support",
            "not_present",
            "none",
            "dimensionless",
        );
        stale["operation_kind"] = json!("delete");
        let stale_outcome = apply_operation(&model, &stale, None);
        assert!(codes(&stale_outcome).contains(&"OP-STALE-BEFORE-VALUE"));
        assert!(stale_outcome.applied_model.is_none());
    }

    #[test]
    fn delete_support_blocks_imposed_displacement_reference() {
        let mut model = sample_model();
        model["load_cases"][0]["primitive_loads"][0] = json!({
            "id": "load:L-1-I1",
            "category": "imposed_displacement",
            "target": { "type": "support", "support": "support:S-1", "dof": "UZ" },
            "direction": "UZ",
            "magnitude": { "value": -0.006, "unit": "m" },
            "dimension": "displacement",
            "provenance": "invented_example"
        });
        let mut intent = modify_intent(
            "Support",
            "support:S-1",
            "delete_support",
            "supports",
            "Anchor support",
            "not_present",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("delete");

        let outcome = apply_operation(&model, &intent, None);

        assert!(codes(&outcome).contains(&"OP-SUPPORT-DELETE-REFERENCED"));
        assert_eq!(outcome.validation.application_status, "blocked");
        assert!(outcome.applied_model.is_none());
    }

    #[test]
    fn apply_blocks_missing_targets_and_dangling_references() {
        let model = sample_model();
        let missing_target = modify_intent(
            "Material",
            "material:missing",
            "set_field",
            "label",
            "x",
            "y",
            "none",
            "dimensionless",
        );
        let outcome = apply_operation(&model, &missing_target, None);
        assert!(codes(&outcome).contains(&"OP-TARGET-NOT-FOUND"));
        assert_eq!(outcome.validation.reference_validation, "blocked");

        let dangling = modify_intent(
            "Element",
            "pipe:P-1",
            "set_field",
            "material",
            "material:steel",
            "material:unknown",
            "none",
            "dimensionless",
        );
        let outcome = apply_operation(&model, &dangling, None);
        assert!(codes(&outcome).contains(&"OP-REFERENCE-NOT-FOUND"));
        assert!(outcome.applied_model.is_none());
    }

    #[test]
    fn support_restraints_apply_with_vocabulary_enforcement() {
        let model = sample_model();
        let valid = modify_intent(
            "Support",
            "support:S-1",
            "update_support",
            "restraints",
            "UX, UY, UZ",
            "UX, UZ",
            "none",
            "dimensionless",
        );
        let outcome = apply_operation(&model, &valid, None);
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["supports"][0]["restraints"], json!(["UX", "UZ"]));

        let invalid = modify_intent(
            "Support",
            "support:S-1",
            "update_support",
            "restraints",
            "UX, UY, UZ",
            "UX, FLY",
            "none",
            "dimensionless",
        );
        let outcome = apply_operation(&model, &invalid, None);
        assert!(codes(&outcome).contains(&"OP-RESTRAINT-TOKEN-INVALID"));

        let empty = modify_intent(
            "Support",
            "support:S-1",
            "update_support",
            "restraints",
            "UX, UY, UZ",
            " ",
            "none",
            "dimensionless",
        );
        let outcome = apply_operation(&model, &empty, None);
        assert!(codes(&outcome).contains(&"OP-RESTRAINT-SET-EMPTY"));
    }

    #[test]
    fn underspecified_viewport_node_gestures_block_instead_of_invention() {
        let model = sample_model();
        let mut intent = modify_intent(
            "Node",
            "node:viewport-preview-created",
            "create_node",
            "viewport.create_node",
            "not_present",
            "node:viewport-preview-created",
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("create");
        let outcome = apply_operation(&model, &intent, None);
        assert!(codes(&outcome).contains(&"OP-CREATE-NODE-SHAPE-INVALID"));
        assert_eq!(outcome.validation.application_status, "blocked");
        assert!(outcome.applied_model.is_none());
    }

    #[test]
    fn explicit_bend_creation_applies_with_geometry_connectivity_and_claimed_hash_gate() {
        let model = sample_model();
        let payload = json!({
            "id": "component:C-2",
            "label": "User bend",
            "kind": "bend",
            "node": "node:N-2",
            "geometry": {
                "bend_pipe_ref": "pipe:P-1",
                "bend_radius": { "value": 0.45, "unit": "m" },
                "bend_angle": { "value": 90.0, "unit": "deg" },
                "bend_geometry_source_reference": "user_entered_component_form"
            },
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Component",
            "component:C-2",
            "insert_component_symbol",
            "components",
            "not_present",
            &payload.to_string(),
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("insert");
        let current_hash = format!("sha256:{}", sha256_hex(&canonical_json(&model)));
        let matching = json!({
            "algorithm": "sha256",
            "canonicalization": "rfc8785_jcs",
            "value": current_hash,
            "payload_scope": "model_payload"
        });

        let outcome = apply_operation(&model, &intent, Some(&matching));
        assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
        assert_eq!(
            outcome.model_basis.binding_status,
            "claimed_model_hash_matches_current_backend_model"
        );
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["components"].as_array().unwrap().len(), 2);
        assert_eq!(applied["components"][1], payload);

        let padded_payload = json!({
            "id": " component:C-3 ",
            "label": " User bend with padded input ",
            "kind": "bend",
            "node": " node:N-2 ",
            "geometry": {
                "bend_pipe_ref": " pipe:P-1 ",
                "bend_radius": { "value": 0.5, "unit": "m" },
                "bend_angle": { "value": 1.5708, "unit": "rad" },
                // D-B: the plane comes from the span's y_reference; a
                // supplied plane note is not canonical bend geometry.
                "bend_plane_orientation": " +Z ",
                "bend_geometry_source_reference": " user_form "
            },
            "provenance": " user_entered "
        });
        let mut padded_intent = modify_intent(
            "Component",
            "component:C-3",
            "insert_component_symbol",
            "components",
            "not_present",
            &padded_payload.to_string(),
            "none",
            "dimensionless",
        );
        padded_intent["operation_kind"] = json!("insert");
        let padded_outcome = apply_operation(&model, &padded_intent, None);
        assert!(padded_outcome.diagnostics.is_empty());
        let canonical = &padded_outcome.applied_model.unwrap()["components"][1];
        assert_eq!(canonical["id"], json!("component:C-3"));
        assert_eq!(canonical["label"], json!("User bend with padded input"));
        assert_eq!(canonical["node"], json!("node:N-2"));
        assert_eq!(canonical["geometry"]["bend_pipe_ref"], json!("pipe:P-1"));
        assert!(canonical["geometry"].get("bend_plane_orientation").is_none());
        assert_eq!(
            canonical["geometry"]["bend_geometry_source_reference"],
            json!("user_form")
        );
        assert_eq!(canonical["provenance"], json!("user_entered"));
    }

    #[test]
    fn bend_creation_blocks_missing_and_inconsistent_explicit_connectivity() {
        let model = sample_model();
        let mut intent = modify_intent(
            "Component",
            "component:C-2",
            "insert_component_symbol",
            "components",
            "not_present",
            r#"{"id":"component:C-2","label":"Bend","kind":"bend","node":"node:N-1","geometry":{"bend_pipe_ref":"pipe:missing","bend_radius":{"value":0.45,"unit":"m"},"bend_angle":{"value":90,"unit":"deg"},"bend_geometry_source_reference":"user"},"provenance":"user"}"#,
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("insert");
        let missing = apply_operation(&model, &intent, None);
        assert!(codes(&missing).contains(&"OP-COMPONENT-PIPE-NOT-FOUND"));
        assert!(missing.applied_model.is_none());

        intent["change"]["after"] = json!(
            r#"{"id":"component:C-2","label":"Bend","kind":"bend","node":"node:N-1","geometry":{"bend_pipe_ref":"pipe:P-1","bend_radius":{"value":0.45,"unit":"m"},"bend_angle":{"value":90,"unit":"deg"},"bend_geometry_source_reference":"user"},"provenance":"user"}"#
        );
        // node:N-1 is a valid endpoint; use a third node to exercise the
        // explicit endpoint relationship rather than mere reference presence.
        let mut disconnected_model = model.clone();
        disconnected_model["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "id": "node:N-3",
                "label": "Disconnected",
                "position": { "x": 5.0, "y": 0.0, "z": 0.0 },
                "provenance": "invented_example"
            }));
        intent["change"]["after"] = json!(
            r#"{"id":"component:C-2","label":"Bend","kind":"bend","node":"node:N-3","geometry":{"bend_pipe_ref":"pipe:P-1","bend_radius":{"value":0.45,"unit":"m"},"bend_angle":{"value":90,"unit":"deg"},"bend_geometry_source_reference":"user"},"provenance":"user"}"#
        );
        let disconnected = apply_operation(&disconnected_model, &intent, None);
        assert!(codes(&disconnected).contains(&"OP-COMPONENT-CONNECTIVITY-INVALID"));
        assert!(disconnected.applied_model.is_none());
    }

    #[test]
    fn explicit_tee_creation_applies_with_two_incident_pipes_and_explicit_geometry() {
        let mut model = sample_model();
        model["nodes"].as_array_mut().unwrap().push(json!({
            "id": "node:N-3",
            "label": "Branch end",
            "position": { "x": 3.2, "y": 2.0, "z": 0.0 },
            "provenance": "invented_example"
        }));
        model["pipe_segments"].as_array_mut().unwrap().push(json!({
            "id": "pipe:P-2",
            "label": "Branch",
            "from": "node:N-2",
            "to": "node:N-3",
            "section": {
                "outside_diameter": { "value": 0.114, "unit": "m" },
                "wall_thickness": { "value": 0.006, "unit": "m" }
            },
            "material": "material:steel",
            "provenance": "invented_example"
        }));
        let payload = json!({
            "id": "component:C-tee",
            "label": "User tee",
            "kind": "tee",
            "node": "node:N-2",
            "geometry": {
                "branch_header_pipe_ref": "pipe:P-1",
                "branch_branch_pipe_ref": "pipe:P-2",
                "branch_run_size": { "value": 168.0, "unit": "mm" },
                "branch_header_size": { "value": 114.0, "unit": "mm" },
                "branch_connection_angle": { "value": 90.0, "unit": "deg" },
                "branch_connection_type": "user_entered_tee",
                "branch_reinforcement_reference": "user_entered_no_reinforcement",
                "branch_geometry_source_reference": "user_entered_component_form"
            },
            "provenance": "user_entered_local_preview"
        });
        let mut intent = modify_intent(
            "Component",
            "component:C-tee",
            "insert_component_symbol",
            "components",
            "not_present",
            &payload.to_string(),
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("insert");

        let outcome = apply_operation(&model, &intent, None);
        assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["components"].as_array().unwrap().len(), 2);
        assert_eq!(applied["components"][1], payload);
    }

    #[test]
    fn explicit_reducer_valve_and_flange_creation_apply_through_rigid_geometry_contract() {
        for kind in ["reducer", "valve", "flange"] {
            let model = sample_model();
            let component_id = format!("component:C-{kind}");
            let payload = json!({
                "id": component_id,
                "label": format!("User {kind}"),
                "kind": kind,
                "node": "node:N-2",
                "geometry": {
                    "rigid_pipe_ref": "pipe:P-1",
                    "rigid_body_length": { "value": 320.0, "unit": "mm" },
                    "end_a_size": { "value": 168.0, "unit": "mm" },
                    "end_b_size": { "value": 114.0, "unit": "mm" },
                    "weight": { "value": 420.0, "unit": "N" },
                    "center_of_gravity": { "x": 120.0, "y": 0.0, "z": 0.0, "unit": "mm" },
                    "connection_end_a_reference": "user_entered_end_a",
                    "connection_end_b_reference": "user_entered_end_b",
                    "stiffness_behavior_reference": "user_entered_rigid_behavior",
                    "rigid_component_source_reference": "user_entered_component_form"
                },
                "provenance": "user_entered_local_preview"
            });
            let mut intent = modify_intent(
                "Component",
                &component_id,
                "insert_component_symbol",
                "components",
                "not_present",
                &payload.to_string(),
                "none",
                "dimensionless",
            );
            intent["operation_kind"] = json!("insert");

            let outcome = apply_operation(&model, &intent, None);
            assert!(
                outcome.diagnostics.is_empty(),
                "{kind}: {:?}",
                outcome.diagnostics
            );
            let applied = outcome.applied_model.expect("applied model");
            assert_eq!(applied["components"].as_array().unwrap().len(), 2);
            assert_eq!(applied["components"][1], payload);
        }
    }

    /// W-15 slice c: a reducer may be created with an explicit offset vector; a
    /// valve or flange may not, and a malformed vector is refused.
    #[test]
    fn reducer_creation_accepts_an_explicit_eccentric_offset_and_other_kinds_refuse_it() {
        for (kind, offset, ok) in [
            ("reducer", json!({"x": 0.0, "y": -50.0, "z": 0.0, "unit": "mm"}), true),
            ("valve", json!({"x": 0.0, "y": -50.0, "z": 0.0, "unit": "mm"}), false),
            ("reducer", json!({"x": 0.0, "y": -50.0, "unit": "mm"}), false),
            ("reducer", json!({"x": 0.0, "y": -50.0, "z": 0.0, "unit": "N"}), false),
        ] {
            let model = sample_model();
            let component_id = format!("component:C-{kind}");
            let payload = json!({
                "id": component_id, "label": format!("User {kind}"), "kind": kind, "node": "node:N-2",
                "geometry": {
                    "rigid_pipe_ref": "pipe:P-1",
                    "rigid_body_length": { "value": 320.0, "unit": "mm" },
                    "end_a_size": { "value": 168.0, "unit": "mm" },
                    "end_b_size": { "value": 114.0, "unit": "mm" },
                    "weight": { "value": 420.0, "unit": "N" },
                    "center_of_gravity": { "x": 120.0, "y": 0.0, "z": 0.0, "unit": "mm" },
                    "eccentric_offset": offset,
                    "connection_end_a_reference": "user_entered_end_a",
                    "connection_end_b_reference": "user_entered_end_b",
                    "stiffness_behavior_reference": "user_entered_rigid_behavior",
                    "rigid_component_source_reference": "user_entered_component_form"
                },
                "provenance": "user_entered_local_preview"
            });
            let mut intent = modify_intent("Component", &component_id, "insert_component_symbol", "components", "not_present",
                &payload.to_string(), "none", "dimensionless");
            intent["operation_kind"] = json!("insert");
            let outcome = apply_operation(&model, &intent, None);
            if ok {
                assert!(outcome.diagnostics.is_empty(), "{kind}: {:?}", outcome.diagnostics);
                assert_eq!(outcome.applied_model.expect("applied")["components"][1], payload);
            } else {
                assert!(outcome.applied_model.is_none(), "{kind} {offset}");
                assert!(codes(&outcome).iter().any(|c| c.starts_with("OP-CREATE-RIGID-COMPONENT-GEOMETRY-INVALID") || *c == "OP-UNIT-DIMENSION-MISMATCH" || c.starts_with("OP-UNIT")), "{kind} {offset}: {:?}", outcome.diagnostics);
            }
        }
    }

    #[test]
    fn tee_and_rigid_component_creation_block_incomplete_or_disconnected_geometry() {
        let model = sample_model();
        let mut tee_intent = modify_intent(
            "Component",
            "component:C-tee",
            "insert_component_symbol",
            "components",
            "not_present",
            r#"{"id":"component:C-tee","label":"Tee","kind":"tee","node":"node:N-2","geometry":{"branch_header_pipe_ref":"pipe:P-1","branch_branch_pipe_ref":"pipe:missing","branch_run_size":{"value":0.168,"unit":"m"},"branch_header_size":{"value":0.114,"unit":"m"},"branch_connection_angle":{"value":90,"unit":"deg"},"branch_connection_type":"user","branch_reinforcement_reference":"user","branch_geometry_source_reference":"user"},"provenance":"user"}"#,
            "none",
            "dimensionless",
        );
        tee_intent["operation_kind"] = json!("insert");
        let missing_pipe = apply_operation(&model, &tee_intent, None);
        assert!(codes(&missing_pipe).contains(&"OP-COMPONENT-PIPE-NOT-FOUND"));
        assert!(missing_pipe.applied_model.is_none());

        let mut rigid_intent = modify_intent(
            "Component",
            "component:C-valve",
            "insert_component_symbol",
            "components",
            "not_present",
            r#"{"id":"component:C-valve","label":"Valve","kind":"valve","node":"node:N-2","geometry":{"rigid_pipe_ref":"pipe:P-1","rigid_body_length":{"value":0.32,"unit":"m"},"end_a_size":{"value":0.168,"unit":"m"},"end_b_size":{"value":0.168,"unit":"m"},"weight":{"value":420,"unit":"N"},"center_of_gravity":{"x":0.12,"y":0,"z":0,"unit":"s"},"connection_end_a_reference":"user","connection_end_b_reference":"user","stiffness_behavior_reference":"user","rigid_component_source_reference":"user"},"provenance":"user"}"#,
            "none",
            "dimensionless",
        );
        rigid_intent["operation_kind"] = json!("insert");
        let invalid_cog_unit = apply_operation(&model, &rigid_intent, None);
        assert!(codes(&invalid_cog_unit).contains(&"OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE"));
        assert!(invalid_cog_unit.applied_model.is_none());
    }

    #[test]
    fn tee_creation_blocks_equal_header_and_branch_pipe_refs_without_applied_model() {
        let model = sample_model();
        let mut intent = modify_intent(
            "Component",
            "component:C-tee",
            "insert_component_symbol",
            "components",
            "not_present",
            r#"{"id":"component:C-tee","label":"Tee","kind":"tee","node":"node:N-2","geometry":{"branch_header_pipe_ref":"pipe:P-1","branch_branch_pipe_ref":"pipe:P-1","branch_run_size":{"value":0.168,"unit":"m"},"branch_header_size":{"value":0.114,"unit":"m"},"branch_connection_angle":{"value":90,"unit":"deg"},"branch_connection_type":"user","branch_reinforcement_reference":"user","branch_geometry_source_reference":"user"},"provenance":"user"}"#,
            "none",
            "dimensionless",
        );
        intent["operation_kind"] = json!("insert");

        let outcome = apply_operation(&model, &intent, None);
        assert!(codes(&outcome).contains(&"OP-COMPONENT-CONNECTIVITY-INVALID"));
        assert_eq!(outcome.validation.reference_validation, "blocked");
        assert_eq!(outcome.validation.application_status, "blocked");
        assert!(outcome.applied_model.is_none());
    }

    /// T4-U3 (D-4, N-9): legacy four-rate creation is retired on every
    /// document; a 0.1.0/0.2.0 document offers the annotation mode only.
    #[test]
    fn legacy_expansion_joint_creation_is_retired_and_the_annotation_is_offered() {
        let model = sample_model();
        let legacy = expansion_joint_payload();
        let outcome = apply_operation(&model, &expansion_joint_intent(&legacy), None);
        assert_eq!(codes(&outcome), vec!["OP-CREATE-EXPANSION-JOINT-LEGACY-RETIRED"]);
        assert!(outcome.applied_model.is_none());
        let annotation = json!({
            "id": "component:C-expansion-joint", "label": "User expansion joint",
            "kind": "expansion_joint", "node": "node:N-2",
            "mechanics_interface": {"solver_consumption": "not_solver_consumed"},
            "provenance": "user_entered_local_preview"
        });
        let outcome = apply_operation(&model, &expansion_joint_intent(&annotation), None);
        assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
        assert_eq!(outcome.validation.application_status, "applied_to_session_model");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["components"][1], annotation);
        // Anything other than the annotation is refused on a pressure-free document.
        let mut not_annotation = annotation.clone();
        not_annotation["mechanics_interface"]["solver_consumption"] = json!("mechanics_geometry_only");
        let outcome = apply_operation(&model, &expansion_joint_intent(&not_annotation), None);
        assert_eq!(codes(&outcome), vec!["OP-CREATE-EXPANSION-JOINT-ANNOTATION-ONLY"]);
        // B7a: the contract's absence selects the annotation, not the version string. A
        // 0.9.0 document that declares a contract, and a retired 0.1.0/0.2.0 document,
        // take neither form.
        let mut with_contract = model.clone();
        with_contract["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3"});
        let outcome = apply_operation(&with_contract, &expansion_joint_intent(&annotation), None);
        assert_eq!(codes(&outcome), vec!["OP-CREATE-EXPANSION-JOINT-CONTRACT-UNSUPPORTED"]);
        // A retired document is refused by name before any operation is checked
        // (model document 0.8.0, r6).
        for retired in ["0.1.0", "0.2.0"] {
            let mut retired_model = model.clone();
            retired_model["schema_version"] = json!(retired);
            let outcome = apply_operation(&retired_model, &expansion_joint_intent(&annotation), None);
            assert_eq!(codes(&outcome), vec!["MODEL_SCHEMA_VERSION_RETIRED"], "{retired}");
        }
    }

    /// A v3 document: the objective connector for the replaced span between
    /// its end nodes.
    fn v3_model() -> Value {
        // B7b: the current 0.9.0 exact document (sample_model is already 0.9.0).
        let mut model = sample_model();
        model["pressure_contract"] =
            json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
        model
    }

    fn connector_payload() -> Value {
        json!({
            "id": "component:C-expansion-joint", "label": "User expansion joint",
            "kind": "expansion_joint", "node": "node:N-2",
            "objective_connector": {
                "version": "1.0.0",
                "end_i": {"node_ref": "node:N-1"},
                "end_j": {"node_ref": "node:N-2"},
                "topology": {"type": "replaces_span", "span_ref": "pipe:P-1"}
            },
            "provenance": "user_entered_local_preview"
        })
    }

    #[test]
    fn v3_expansion_joint_creation_is_an_objective_connector() {
        let model = v3_model();
        let payload = connector_payload();
        let outcome = apply_operation(&model, &expansion_joint_intent(&payload), None);
        assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(applied["components"][1], payload);
        // Legacy rates are retired on v3 as well.
        let outcome = apply_operation(&model, &expansion_joint_intent(&expansion_joint_payload()), None);
        assert_eq!(codes(&outcome), vec!["OP-CREATE-EXPANSION-JOINT-LEGACY-RETIRED"]);
        // An unknown span, a span not joining the end nodes, another
        // topology, a node off the connector or a contradictory consumption.
        for change in [
            ("/objective_connector/topology/span_ref", json!("pipe:missing")),
            ("/objective_connector/end_i/node_ref", json!("node:N-2")),
            ("/objective_connector/topology/type", json!("parallel_with_elements")),
            ("/node", json!("node:N-9")),
            ("/mechanics_interface", json!({"solver_consumption": "not_solver_consumed"})),
        ] {
            let mut invalid = payload.clone();
            let (parent, key) = change.0.rsplit_once('/').unwrap();
            let target = if parent.is_empty() { &mut invalid } else { invalid.pointer_mut(parent).unwrap() };
            target[key] = change.1.clone();
            let outcome = apply_operation(&model, &expansion_joint_intent(&invalid), None);
            assert!(outcome.applied_model.is_none(), "{change:?}");
            assert!(!codes(&outcome).is_empty(), "{change:?}");
        }
        // A document with the retired 2.0.0 contract admits neither form.
        let mut v2 = v3_model();
        v2["pressure_contract"] = json!({"version": "2.0.0", "mode": "exact_straight_pressure_v2"});
        let outcome = apply_operation(&v2, &expansion_joint_intent(&payload), None);
        assert_eq!(codes(&outcome), vec!["OP-CREATE-EXPANSION-JOINT-CONTRACT-UNSUPPORTED"]);
    }

    #[test]
    fn deferred_inspector_fields_block_with_explicit_scope_finding() {
        let model = sample_model();
        let intent = modify_intent(
            "Component",
            "component:C-1",
            "set_field",
            "kind",
            "bend",
            "tee",
            "none",
            "dimensionless",
        );
        let outcome = apply_operation(&model, &intent, None);
        assert!(codes(&outcome).contains(&"OP-FIELD-EDIT-DEFERRED"));
        assert!(outcome.applied_model.is_none());
    }

    #[test]
    fn direct_mutation_requests_are_blocked() {
        let model = sample_model();
        let mut intent = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            "label",
            "Invented steel",
            "Renamed",
            "none",
            "dimensionless",
        );
        intent["audit_boundary"]["direct_model_mutation_allowed"] = json!(true);
        let outcome = apply_operation(&model, &intent, None);
        assert!(codes(&outcome).contains(&"OP-DIRECT-MUTATION-BLOCKED"));
        assert!(outcome.applied_model.is_none());
    }

    #[test]
    fn unsupported_field_paths_and_object_types_are_blocked() {
        let model = sample_model();
        let unsupported_field = modify_intent(
            "Node",
            "node:N-1",
            "set_field",
            "secret.path",
            "a",
            "b",
            "none",
            "dimensionless",
        );
        let outcome = apply_operation(&model, &unsupported_field, None);
        assert!(codes(&outcome).contains(&"OP-FIELD-PATH-UNSUPPORTED"));

        let unsupported_type = modify_intent(
            "Diagnostic",
            "diagnostic:D-1",
            "set_field",
            "label",
            "a",
            "b",
            "none",
            "dimensionless",
        );
        let outcome = apply_operation(&model, &unsupported_type, None);
        assert!(codes(&outcome).contains(&"OP-OBJECT-TYPE-UNSUPPORTED"));
    }

    #[test]
    fn claimed_model_hash_gate_accepts_only_the_current_supported_model_basis() {
        let model = sample_model();
        let current_hash = format!("sha256:{}", sha256_hex(&canonical_json(&model)));
        let matching = json!({
            "algorithm": "sha256",
            "canonicalization": "rfc8785_jcs",
            "value": current_hash,
            "payload_scope": "model_payload"
        });
        let intent = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            "label",
            "Invented steel",
            "Renamed steel",
            "none",
            "dimensionless",
        );
        let matching_outcome = apply_operation(&model, &intent, Some(&matching));
        assert_eq!(
            matching_outcome.validation.application_status,
            "applied_to_session_model"
        );
        assert!(matching_outcome.applied_model.is_some());
        assert!(matching_outcome.diagnostics.is_empty());
        assert_eq!(
            matching_outcome.model_basis.backend_canonicalization,
            BACKEND_CANONICALIZATION
        );
        assert_eq!(
            matching_outcome.model_basis.binding_status,
            "claimed_model_hash_matches_current_backend_model"
        );

        let stale = json!({
            "algorithm": "sha256",
            "canonicalization": "rfc8785_jcs",
            "value": "sha256:1111111111111111111111111111111111111111111111111111111111111111",
            "payload_scope": "model_payload"
        });
        let stale_outcome = apply_operation(&model, &intent, Some(&stale));
        assert!(codes(&stale_outcome).contains(&"OP-CLAIMED-MODEL-HASH-MISMATCH"));
        assert_eq!(stale_outcome.validation.application_status, "blocked");
        assert_eq!(
            stale_outcome.model_basis.binding_status,
            "claimed_model_hash_mismatch_current_backend_model"
        );
        assert!(stale_outcome.applied_model.is_none());
        assert!(stale_outcome.applied_model_backend_hash.is_none());
        assert_eq!(
            stale_outcome.acceptance.acceptance_basis,
            "none_validation_only"
        );

        for malformed in [
            json!({
                "algorithm": "sha256",
                "canonicalization": "rfc8785_jcs",
                "payload_scope": "model_payload"
            }),
            json!({
                "algorithm": "sha256",
                "canonicalization": "rfc8785_jcs",
                "value": "sha256:not-a-digest",
                "payload_scope": "model_payload"
            }),
        ] {
            let outcome = apply_operation(&model, &intent, Some(&malformed));
            assert!(codes(&outcome).contains(&"OP-CLAIMED-MODEL-HASH-METADATA-INVALID"));
            assert_eq!(outcome.validation.schema_validation, "blocked");
            assert_eq!(outcome.validation.application_status, "blocked");
            assert_eq!(
                outcome.model_basis.binding_status,
                "claimed_model_hash_metadata_invalid"
            );
            assert!(outcome.applied_model.is_none());
        }

        for unsupported in [
            json!({
                "algorithm": "sha512",
                "canonicalization": "rfc8785_jcs",
                "value": "sha512:1111",
                "payload_scope": "model_payload"
            }),
            json!({
                "algorithm": "sha256",
                "canonicalization": "sorted_json",
                "value": "sha256:1111111111111111111111111111111111111111111111111111111111111111",
                "payload_scope": "model_payload"
            }),
            json!({
                "algorithm": "sha256",
                "canonicalization": "rfc8785_jcs",
                "value": "sha256:1111111111111111111111111111111111111111111111111111111111111111",
                "payload_scope": "model_state_record"
            }),
        ] {
            let outcome = apply_operation(&model, &intent, Some(&unsupported));
            assert!(codes(&outcome).contains(&"OP-CLAIMED-MODEL-HASH-METADATA-UNSUPPORTED"));
            assert_eq!(outcome.validation.schema_validation, "blocked");
            assert_eq!(outcome.validation.application_status, "blocked");
            assert_eq!(
                outcome.model_basis.binding_status,
                "claimed_model_hash_metadata_unsupported"
            );
            assert!(outcome.applied_model.is_none());
        }

        let without = validate_operation(&model, &intent, None);
        assert_eq!(without.model_basis.claimed_model_hash, "not_provided");
        assert_eq!(
            without.model_basis.binding_status,
            "no_claimed_hash_before_state_check_is_the_staleness_guard"
        );
    }

    #[test]
    fn outcomes_are_deterministic_for_identical_inputs() {
        let model = sample_model();
        let intent = modify_intent(
            "Node",
            "node:N-2",
            "set_field",
            "position.x",
            "3.2",
            "3.5",
            "m",
            "length",
        );
        let first_outcome = apply_operation(&model, &intent, None);
        assert_eq!(
            first_outcome.validation.application_status, "applied_to_session_model",
            "determinism check must compare applied outcomes, not identically blocked ones: {:?}",
            first_outcome.diagnostics
        );
        let first = serde_json::to_string(&first_outcome).unwrap();
        let second = serde_json::to_string(&apply_operation(&model, &intent, None)).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn node_position_edits_resolve_units_from_the_project_unit_system() {
        let model = sample_model();
        let applied = apply_operation(
            &model,
            &modify_intent(
                "Node",
                "node:N-2",
                "set_field",
                "position.y",
                "0",
                "1.1",
                "m",
                "length",
            ),
            None,
        );
        assert!(
            applied.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            applied.diagnostics
        );
        assert_eq!(
            applied.applied_model.expect("applied model")["nodes"][1]["position"]["y"],
            json!(1.1)
        );

        let converted = apply_operation(
            &model,
            &modify_intent(
                "Node",
                "node:N-2",
                "set_field",
                "position.y",
                "0",
                "3.280839895013123",
                "ft",
                "length",
            ),
            None,
        );
        assert!(
            converted.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            converted.diagnostics
        );
        let converted_model = converted.applied_model.expect("applied model");
        let converted_y = converted_model["nodes"][1]["position"]["y"]
            .as_f64()
            .expect("converted y coordinate");
        assert!((converted_y - 1.0).abs() <= 1.0e-12);

        let payload = json!({ "value": 1200.0, "unit": "mm" });
        let payload_converted = apply_operation(
            &model,
            &modify_intent(
                "Node",
                "node:N-2",
                "set_field",
                "position.y",
                "0",
                &payload.to_string(),
                "mm",
                "length",
            ),
            None,
        );
        assert!(
            payload_converted.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            payload_converted.diagnostics
        );
        assert_eq!(
            payload_converted.applied_model.expect("applied model")["nodes"][1]["position"]["y"],
            json!(1.2)
        );

        let incompatible = apply_operation(
            &model,
            &modify_intent(
                "Node",
                "node:N-2",
                "set_field",
                "position.y",
                "0",
                "3.6",
                "Pa",
                "length",
            ),
            None,
        );
        assert!(codes(&incompatible).contains(&"OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE"));

        let mut unitless_model = sample_model();
        unitless_model["project"]["units"]
            .as_object_mut()
            .unwrap()
            .remove("length");
        let missing = apply_operation(
            &unitless_model,
            &modify_intent(
                "Node",
                "node:N-2",
                "set_field",
                "position.y",
                "0",
                "1.1",
                "m",
                "length",
            ),
            None,
        );
        assert!(codes(&missing).contains(&"OP-UNIT-METADATA-MISSING"));
    }

    #[test]
    fn missing_intent_fields_are_reported_per_field() {
        let model = sample_model();
        let intent = json!({ "operation_id": "op:incomplete" });
        let outcome = validate_operation(&model, &intent, None);
        assert!(
            codes(&outcome)
                .iter()
                .filter(|code| **code == "OP-INTENT-FIELD-MISSING")
                .count()
                >= 5
        );
        assert_eq!(outcome.validation.schema_validation, "blocked");
        assert_eq!(outcome.validation.application_status, "not_applied");
    }

    #[test]
    fn professional_boundary_never_claims_compliance_or_approval() {
        let model = sample_model();
        let intent = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            "label",
            "Invented steel",
            "Renamed",
            "none",
            "dimensionless",
        );
        for outcome in [
            validate_operation(&model, &intent, None),
            apply_operation(&model, &intent, None),
        ] {
            assert_eq!(
                outcome.professional_boundary["human_review_required"],
                json!(true)
            );
            for claim in [
                "software_makes_compliance_claim",
                "software_makes_certification_claim",
                "software_makes_sealing_claim",
                "software_makes_approval_claim",
                "software_makes_authentication_claim",
            ] {
                assert_eq!(
                    outcome.professional_boundary[claim],
                    json!(false),
                    "claim {claim} must stay false"
                );
            }
            assert!(!outcome.acceptance.acceptance_is_professional_approval);
        }
    }

    /// Live probe for TP-APP-R5-FIELDRULES-001: GUI inspector bend-geometry
    /// intents must apply to the session model instead of blocking on
    /// `OP-FIELD-PATH-UNSUPPORTED`.
    #[test]
    fn bend_radius_value_edit_applies_to_existing_component_geometry() {
        let mut model = sample_model();
        model["components"][0]["geometry"] = json!({
            "bend_radius": { "value": 0.45, "unit": "m" }
        });
        let intent = modify_intent(
            "Component",
            "component:C-1",
            "set_field",
            "geometry.bend_radius.value",
            "0.45",
            "{\"value\":0.5,\"unit\":\"m\"}",
            "m",
            "length",
        );
        let outcome = apply_operation(&model, &intent, None);
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.validation.application_status,
            "applied_to_session_model"
        );
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["components"][0]["geometry"]["bend_radius"]["value"],
            json!(0.5)
        );
        assert_eq!(
            applied["components"][0]["geometry"]["bend_radius"]["unit"],
            json!("m")
        );
    }

    #[test]
    fn bend_geometry_authoring_creates_absent_optional_slots_from_explicit_entry() {
        // sample_model's component:C-1 carries no geometry block at all.
        let model = sample_model();
        let before_snapshot = model.clone();
        let intent = modify_intent(
            "Component",
            "component:C-1",
            "set_field",
            "geometry.bend_radius.value",
            "TBD",
            "{\"value\":0.45,\"unit\":\"m\"}",
            "m",
            "length",
        );
        let outcome = apply_operation(&model, &intent, None);
        assert_eq!(
            model, before_snapshot,
            "apply must not mutate the input model in place"
        );
        assert!(
            outcome.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            outcome.diagnostics
        );
        assert_eq!(outcome.validation.unit_validation, "passed");
        assert_eq!(outcome.validation.before_state_validation, "passed");
        assert_eq!(outcome.diff_preview.len(), 1);
        assert_eq!(outcome.diff_preview[0].before, "TBD");
        let applied = outcome.applied_model.expect("applied model");
        assert_eq!(
            applied["components"][0]["geometry"]["bend_radius"],
            json!({ "value": 0.45, "unit": "m" })
        );
        let mut expected = before_snapshot.clone();
        expected["components"][0]["geometry"] =
            json!({ "bend_radius": { "value": 0.45, "unit": "m" } });
        assert_eq!(applied, expected, "only the requested slot may be created");
    }

    #[test]
    fn bend_pipe_ref_requires_an_existing_pipe_segment() {
        let model = sample_model();
        let accepted = apply_operation(
            &model,
            &modify_intent(
                "Component",
                "component:C-1",
                "set_field",
                "geometry.bend_pipe_ref",
                "TBD",
                "pipe:P-1",
                "none",
                "dimensionless",
            ),
            None,
        );
        assert!(
            accepted.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            accepted.diagnostics
        );
        assert_eq!(accepted.validation.reference_validation, "passed");
        assert_eq!(
            accepted.applied_model.expect("applied model")["components"][0]["geometry"]
                ["bend_pipe_ref"],
            json!("pipe:P-1")
        );

        let dangling = apply_operation(
            &model,
            &modify_intent(
                "Component",
                "component:C-1",
                "set_field",
                "geometry.bend_pipe_ref",
                "TBD",
                "pipe:P-999",
                "none",
                "dimensionless",
            ),
            None,
        );
        assert!(codes(&dangling).contains(&"OP-REFERENCE-NOT-FOUND"));
        assert!(dangling.applied_model.is_none());
    }

    #[test]
    fn optional_quantity_rules_enforce_dimension_unit_and_positivity() {
        let model = sample_model();
        // Wrong dimension token for the pinned rule dimension.
        let wrong_dimension = apply_operation(
            &model,
            &modify_intent(
                "Component",
                "component:C-1",
                "set_field",
                "geometry.bend_radius.value",
                "TBD",
                "{\"value\":0.45,\"unit\":\"m\"}",
                "m",
                "area",
            ),
            None,
        );
        assert!(codes(&wrong_dimension).contains(&"OP-UNIT-DIMENSION-MISMATCH"));

        // Unit outside the accepted catalog set for the dimension.
        let wrong_unit = apply_operation(
            &model,
            &modify_intent(
                "Component",
                "component:C-1",
                "set_field",
                "geometry.bend_radius.value",
                "TBD",
                "{\"value\":0.45,\"unit\":\"Pa\"}",
                "Pa",
                "length",
            ),
            None,
        );
        assert!(codes(&wrong_unit).contains(&"OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE"));

        // Non-physical zero geometry value.
        let non_positive = apply_operation(
            &model,
            &modify_intent(
                "Component",
                "component:C-1",
                "set_field",
                "geometry.bend_radius.value",
                "TBD",
                "{\"value\":0,\"unit\":\"m\"}",
                "m",
                "length",
            ),
            None,
        );
        assert!(codes(&non_positive).contains(&"OP-VALUE-NOT-POSITIVE"));

        // Authoring an absent slot claims a numeric before-value: stale.
        let stale = apply_operation(
            &model,
            &modify_intent(
                "Component",
                "component:C-1",
                "set_field",
                "geometry.bend_radius.value",
                "0.45",
                "{\"value\":0.5,\"unit\":\"m\"}",
                "m",
                "length",
            ),
            None,
        );
        assert!(codes(&stale).contains(&"OP-STALE-BEFORE-VALUE"));
    }

    #[test]
    fn expansion_joint_stiffness_edits_apply_and_preserve_entered_units() {
        let mut model = sample_model();
        model["components"][0]["kind"] = json!("expansion_joint");
        model["components"][0]["modifiers"] = json!({
            "axial_stiffness_user_value": { "value": 3200000.0, "unit": "N/m" }
        });
        // In-place edit of the existing user-entered stiffness value.
        let edited = apply_operation(
            &model,
            &modify_intent(
                "Component",
                "component:C-1",
                "set_field",
                "modifiers.axial_stiffness_user_value.value",
                "3200000",
                "{\"value\":3400000,\"unit\":\"N/m\"}",
                "N/m",
                "linear_stiffness",
            ),
            None,
        );
        assert!(
            edited.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            edited.diagnostics
        );
        let applied = edited.applied_model.expect("applied model");
        assert_eq!(
            applied["components"][0]["modifiers"]["axial_stiffness_user_value"],
            json!({ "value": 3400000.0, "unit": "N/m" })
        );

        // Authoring the absent torsional slot creates the record verbatim.
        let authored = apply_operation(
            &model,
            &modify_intent(
                "Component",
                "component:C-1",
                "set_field",
                "modifiers.torsional_stiffness_user_value.value",
                "TBD",
                "{\"value\":620000,\"unit\":\"N*m/rad\"}",
                "N*m/rad",
                "rotational_stiffness",
            ),
            None,
        );
        assert!(
            authored.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            authored.diagnostics
        );
        assert_eq!(
            authored.applied_model.expect("applied model")["components"][0]["modifiers"]
                ["torsional_stiffness_user_value"],
            json!({ "value": 620000.0, "unit": "N*m/rad" })
        );

        // A plain-number edit may not silently change the stored unit.
        let unit_drift = apply_operation(
            &model,
            &modify_intent(
                "Component",
                "component:C-1",
                "set_field",
                "modifiers.axial_stiffness_user_value.value",
                "3200000",
                "3400",
                "N/mm",
                "linear_stiffness",
            ),
            None,
        );
        assert!(codes(&unit_drift).contains(&"OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE"));
    }

    #[test]
    fn dimensionless_modifier_values_accept_the_stored_none_unit_marker() {
        let mut model = sample_model();
        model["components"][0]["modifiers"] = json!({
            "sif_user_value": { "value": 1.15, "unit": "none" }
        });
        let edited = apply_operation(
            &model,
            &modify_intent(
                "Component",
                "component:C-1",
                "set_field",
                "modifiers.sif_user_value.value",
                "1.15",
                "1.3",
                "none",
                "dimensionless",
            ),
            None,
        );
        assert!(
            edited.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            edited.diagnostics
        );
        assert_eq!(
            edited.applied_model.expect("applied model")["components"][0]["modifiers"]
                ["sif_user_value"],
            json!({ "value": 1.3, "unit": "none" })
        );

        let authored = apply_operation(
            &model,
            &modify_intent(
                "Component",
                "component:C-1",
                "set_field",
                "modifiers.flexibility_factor_user_value.value",
                "TBD",
                "1.08",
                "none",
                "dimensionless",
            ),
            None,
        );
        assert!(
            authored.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            authored.diagnostics
        );
        assert_eq!(
            authored.applied_model.expect("applied model")["components"][0]["modifiers"]
                ["flexibility_factor_user_value"],
            json!({ "value": 1.08, "unit": "none" })
        );
    }

    #[test]
    fn mill_tolerance_accepts_explicit_zero_and_rejects_negative_entries() {
        let model = sample_model();
        let zero = apply_operation(
            &model,
            &modify_intent(
                "Element",
                "pipe:P-1",
                "set_field",
                "section.mill_tolerance.value",
                "TBD",
                "{\"value\":0,\"unit\":\"m\"}",
                "m",
                "length",
            ),
            None,
        );
        assert!(
            zero.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            zero.diagnostics
        );
        assert_eq!(
            zero.applied_model.expect("applied model")["pipe_segments"][0]["section"]
                ["mill_tolerance"],
            json!({ "value": 0.0, "unit": "m" })
        );

        let negative = apply_operation(
            &model,
            &modify_intent(
                "Element",
                "pipe:P-1",
                "set_field",
                "section.mill_tolerance.value",
                "TBD",
                "{\"value\":-0.0005,\"unit\":\"m\"}",
                "m",
                "length",
            ),
            None,
        );
        assert!(codes(&negative).contains(&"OP-VALUE-NEGATIVE"));
        assert!(negative.applied_model.is_none());
    }

    #[test]
    fn modulus_basis_ref_enforces_the_schema_id_shape() {
        let model = sample_model();
        let accepted = apply_operation(
            &model,
            &modify_intent(
                "Load",
                "load:L-1",
                "update_load",
                "modulus_basis_ref",
                "TBD",
                "tpoint:200C",
                "none",
                "dimensionless",
            ),
            None,
        );
        assert!(
            accepted.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            accepted.diagnostics
        );
        assert_eq!(
            accepted.applied_model.expect("applied model")["load_cases"][0]["modulus_basis_ref"],
            json!("tpoint:200C")
        );

        let reserved = apply_operation(
            &model,
            &modify_intent(
                "Load",
                "load:L-1",
                "update_load",
                "modulus_basis_ref",
                "TBD",
                "material_base_values",
                "none",
                "dimensionless",
            ),
            None,
        );
        assert!(
            reserved.diagnostics.is_empty(),
            "the reserved material_base_values label must stay accepted: {:?}",
            reserved.diagnostics
        );

        let malformed = apply_operation(
            &model,
            &modify_intent(
                "Load",
                "load:L-1",
                "update_load",
                "modulus_basis_ref",
                "TBD",
                "9bad id",
                "none",
                "dimensionless",
            ),
            None,
        );
        assert!(codes(&malformed).contains(&"OP-ID-PATTERN-INVALID"));
        assert!(malformed.applied_model.is_none());
    }

    #[test]
    fn modulus_basis_temperature_authors_an_explicit_temperature_quantity() {
        let model = sample_model();
        let accepted = apply_operation(
            &model,
            &modify_intent(
                "Load",
                "load:L-1",
                "update_load",
                "modulus_basis_temperature.value",
                "TBD",
                "{\"value\":400.0,\"unit\":\"K\"}",
                "K",
                "temperature",
            ),
            None,
        );
        assert!(
            accepted.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            accepted.diagnostics
        );
        assert_eq!(
            accepted.applied_model.expect("applied model")["load_cases"][0]
                ["modulus_basis_temperature"],
            json!({ "value": 400.0, "unit": "K" })
        );
    }

    #[test]
    fn modulus_basis_temperature_blocks_when_exact_basis_is_present() {
        let mut model = sample_model();
        model["load_cases"][0]["modulus_basis_ref"] = json!("tpoint:200C");
        let outcome = apply_operation(
            &model,
            &modify_intent(
                "Load",
                "load:L-1",
                "update_load",
                "modulus_basis_temperature.value",
                "TBD",
                "{\"value\":400.0,\"unit\":\"K\"}",
                "K",
                "temperature",
            ),
            None,
        );
        assert!(codes(&outcome).contains(&"OP-MODULUS-BASIS-SELECTION-CONFLICT"));
        assert!(outcome.applied_model.is_none());
    }

    #[test]
    fn equivalent_static_generation_inputs_author_nested_user_entered_slots() {
        let model = sample_model();
        let gravity = apply_operation(
            &model,
            &modify_intent(
                "Load",
                "load:L-1",
                "update_load",
                "equivalent_static.seismic.gravity_acceleration.value",
                "TBD",
                "{\"value\":9.80665,\"unit\":\"m/s^2\"}",
                "m/s^2",
                "acceleration",
            ),
            None,
        );
        assert!(
            gravity.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            gravity.diagnostics
        );
        assert_eq!(
            gravity.applied_model.expect("applied model")["load_cases"][0]["equivalent_static"]
                ["seismic"]["gravity_acceleration"],
            json!({ "value": 9.80665, "unit": "m/s^2" })
        );

        // g-factors are finite user-entered scalars; sign is meaningful.
        let g_factor = apply_operation(
            &model,
            &modify_intent(
                "Load",
                "load:L-1",
                "update_load",
                "equivalent_static.seismic.g_factor_x.value",
                "TBD",
                "{\"value\":-0.3,\"unit\":\"none\"}",
                "none",
                "dimensionless",
            ),
            None,
        );
        assert!(
            g_factor.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            g_factor.diagnostics
        );

        let direction = apply_operation(
            &model,
            &modify_intent(
                "Load",
                "load:L-1",
                "update_load",
                "equivalent_static.wind.direction",
                "TBD",
                "global_x",
                "none",
                "dimensionless",
            ),
            None,
        );
        assert!(
            direction.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            direction.diagnostics
        );
        assert_eq!(
            direction.applied_model.expect("applied model")["load_cases"][0]["equivalent_static"]
                ["wind"]["direction"],
            json!("global_x")
        );

        let bad_direction = apply_operation(
            &model,
            &modify_intent(
                "Load",
                "load:L-1",
                "update_load",
                "equivalent_static.wind.direction",
                "TBD",
                "north",
                "none",
                "dimensionless",
            ),
            None,
        );
        assert!(codes(&bad_direction).contains(&"OP-ENUM-TOKEN-INVALID"));

        let exposed = apply_operation(
            &model,
            &modify_intent(
                "Load",
                "load:L-1",
                "update_load",
                "equivalent_static.wind.exposed_pipe_refs",
                "TBD",
                "pipe:P-1",
                "none",
                "dimensionless",
            ),
            None,
        );
        assert!(
            exposed.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            exposed.diagnostics
        );
        assert_eq!(
            exposed.applied_model.expect("applied model")["load_cases"][0]["equivalent_static"]
                ["wind"]["exposed_pipe_refs"],
            json!(["pipe:P-1"])
        );

        let dangling_exposed = apply_operation(
            &model,
            &modify_intent(
                "Load",
                "load:L-1",
                "update_load",
                "equivalent_static.wind.exposed_pipe_refs",
                "TBD",
                "pipe:P-1, pipe:P-404",
                "none",
                "dimensionless",
            ),
            None,
        );
        assert!(codes(&dangling_exposed).contains(&"OP-REFERENCE-NOT-FOUND"));

        let non_positive_gravity = apply_operation(
            &model,
            &modify_intent(
                "Load",
                "load:L-1",
                "update_load",
                "equivalent_static.seismic.gravity_acceleration.value",
                "TBD",
                "{\"value\":0,\"unit\":\"m/s^2\"}",
                "m/s^2",
                "acceleration",
            ),
            None,
        );
        assert!(codes(&non_positive_gravity).contains(&"OP-VALUE-NOT-POSITIVE"));
    }

    #[test]
    fn optional_slot_authoring_is_deterministic_and_never_mutates_input() {
        let model = sample_model();
        let snapshot = model.clone();
        let intent = modify_intent(
            "Load",
            "load:L-1",
            "update_load",
            "equivalent_static.wind.pressure.value",
            "TBD",
            "{\"value\":450,\"unit\":\"Pa\"}",
            "Pa",
            "pressure",
        );
        let first_outcome = apply_operation(&model, &intent, None);
        assert_eq!(
            first_outcome.validation.application_status, "applied_to_session_model",
            "determinism check must compare applied outcomes: {:?}",
            first_outcome.diagnostics
        );
        assert_eq!(model, snapshot, "apply must not mutate the input model");
        let first = serde_json::to_string(&first_outcome).unwrap();
        let second = serde_json::to_string(&apply_operation(&model, &intent, None)).unwrap();
        assert_eq!(first, second);
    }

    /// W-15 slice b: the sample model with a valve at node:N-2 mapping
    /// pipe:P-1, its weight and centre of gravity entered.
    fn valve_model() -> Value {
        let mut model = sample_model();
        model["components"].as_array_mut().unwrap().push(json!({
            "id": "component:V-1", "label": "Valve", "kind": "valve", "node": "node:N-2",
            "geometry": {
                "rigid_pipe_ref": "pipe:P-1",
                "weight": { "value": 420.0, "unit": "N" },
                "center_of_gravity": { "x": 0.12, "y": 0.02, "z": 0.0, "unit": "m" }
            },
            "provenance": "invented_example"
        }));
        model
    }

    /// W-15 slice c: the sample model with a reducer at node:N-2 mapping pipe:P-1.
    fn reducer_model() -> Value {
        let mut model = valve_model();
        model["components"][1]["kind"] = json!("reducer");
        model["components"][1]["id"] = json!("component:R-1");
        model
    }

    #[test]
    fn eccentric_offset_is_an_explicit_vector_edit_on_a_reducer_only() {
        let model = reducer_model();
        let edit = |model: &Value, target: &str, before: &str, after: &str, unit: &str| {
            apply_operation(model, &modify_intent("Component", target, "set_field", "geometry.eccentric_offset", before, after, unit, "length"), None)
        };
        let authored = edit(&model, "component:R-1", "TBD", r#"{"x":0,"y":-50,"z":0,"unit":"mm"}"#, "mm");
        assert!(authored.diagnostics.is_empty(), "{:?}", authored.diagnostics);
        let applied = authored.applied_model.unwrap();
        assert_eq!(applied["components"][1]["geometry"]["eccentric_offset"], json!({"x": 0.0, "y": -50.0, "z": 0.0, "unit": "mm"}));
        let edited = edit(&applied, "component:R-1", "0, -50, 0 mm", r#"{"x":0,"y":-0.05,"z":0,"unit":"m"}"#, "m");
        assert!(edited.diagnostics.is_empty(), "{:?}", edited.diagnostics);
        let stale = edit(&applied, "component:R-1", "0, -40, 0 mm", r#"{"x":0,"y":-0.05,"z":0,"unit":"m"}"#, "m");
        assert!(codes(&stale).contains(&"OP-STALE-BEFORE-VALUE"));
        let not_length = edit(&model, "component:R-1", "TBD", r#"{"x":0,"y":-50,"z":0,"unit":"N"}"#, "N");
        assert!(codes(&not_length).contains(&"OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE"), "{:?}", not_length.diagnostics);
        // A valve does not take the slot.
        let valve = edit(&valve_model(), "component:V-1", "TBD", r#"{"x":0,"y":-50,"z":0,"unit":"mm"}"#, "mm");
        assert!(codes(&valve).contains(&"OP-FIELD-PATH-UNSUPPORTED"), "{:?}", valve.diagnostics);
        assert!(valve.applied_model.is_none());
    }

    #[test]
    fn center_of_gravity_is_an_explicit_vector_edit_under_the_r10_convention() {
        // The owner's R10 ruling (2026-10-24) lifted the former refusal.
        let model = valve_model();
        let edit = |before: &str, after: &str, unit: &str, dimension: &str| {
            apply_operation(
                &model,
                &modify_intent("Component", "component:V-1", "set_field", "geometry.center_of_gravity", before, after, unit, dimension),
                None,
            )
        };
        let outcome = edit("0.12, 0.02, 0 m", r#"{"x":-120,"y":35.5,"z":-10,"unit":"mm"}"#, "mm", "length");
        assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
        let applied = outcome.applied_model.unwrap();
        assert_eq!(
            applied["components"][1]["geometry"]["center_of_gravity"],
            json!({"x": -120.0, "y": 35.5, "z": -10.0, "unit": "mm"})
        );
        assert_eq!(applied["components"][1]["geometry"]["weight"], model["components"][1]["geometry"]["weight"]);
        // A stale before value, by number or by unit, is refused.
        for before in ["0.12, 0.02, 0.1 m", "0.12, 0.02, 0 mm", "TBD", "0.12, 0.02 m"] {
            let stale = edit(before, r#"{"x":1,"y":2,"z":3,"unit":"m"}"#, "m", "length");
            assert!(codes(&stale).contains(&"OP-STALE-BEFORE-VALUE"), "{before}");
            assert!(stale.applied_model.is_none());
        }
        // Every component and the unit are explicit; nothing is assumed.
        for after in [
            r#"{"x":1,"y":2,"unit":"m"}"#,
            r#"{"x":1,"y":2,"z":"3","unit":"m"}"#,
            r#"{"x":1,"y":2,"z":3,"unit":"m","frame":"local"}"#,
            "x=1, y=2, z=3 m",
            "1, 2, 3",
        ] {
            let refused = edit("0.12, 0.02, 0 m", after, "m", "length");
            assert!(codes(&refused).contains(&"OP-VECTOR-PAYLOAD-INVALID"), "{after}: {:?}", refused.diagnostics);
        }
        let mismatch = edit("0.12, 0.02, 0 m", r#"{"x":1,"y":2,"z":3,"unit":"mm"}"#, "m", "length");
        assert!(codes(&mismatch).contains(&"OP-QUANTITY-PAYLOAD-INVALID"));
        let wrong_unit = edit("0.12, 0.02, 0 m", r#"{"x":1,"y":2,"z":3,"unit":"N"}"#, "N", "length");
        assert!(codes(&wrong_unit).contains(&"OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE"));
        let wrong_dimension = edit("0.12, 0.02, 0 m", r#"{"x":1,"y":2,"z":3,"unit":"m"}"#, "m", "force");
        assert!(codes(&wrong_dimension).contains(&"OP-UNIT-DIMENSION-MISMATCH"));
        // An absent vector is authored from the explicit entry.
        let mut absent = valve_model();
        absent["components"][1]["geometry"].as_object_mut().unwrap().remove("center_of_gravity");
        let authored = apply_operation(
            &absent,
            &modify_intent("Component", "component:V-1", "set_field", "geometry.center_of_gravity", "TBD", r#"{"x":0,"y":0,"z":0.25,"unit":"m"}"#, "m", "length"),
            None,
        );
        assert!(authored.diagnostics.is_empty(), "{:?}", authored.diagnostics);
        assert_eq!(
            authored.applied_model.unwrap()["components"][1]["geometry"]["center_of_gravity"],
            json!({"x": 0.0, "y": 0.0, "z": 0.25, "unit": "m"})
        );
    }

    #[test]
    fn component_weight_edits_require_a_positive_force() {
        let model = valve_model();
        for (after, ok) in [("500", true), ("0", false), ("-420", false)] {
            let outcome = apply_operation(
                &model,
                &modify_intent("Component", "component:V-1", "set_field", "geometry.weight.value", "420", after, "N", "force"),
                None,
            );
            assert_eq!(outcome.applied_model.is_some(), ok, "{after}: {:?}", outcome.diagnostics);
            if !ok {
                assert!(codes(&outcome).contains(&"OP-VALUE-NOT-POSITIVE"), "{after}");
            }
        }
    }

    #[test]
    fn rigid_consumption_and_modifier_source_are_editable() {
        let model = valve_model();
        let consumption = |model: &Value, target: &str, before: &str, after: &str| {
            apply_operation(
                model,
                &modify_intent("Component", target, "set_field", "mechanics_interface.solver_consumption", before, after, "none", "dimensionless"),
                None,
            )
        };
        let declared = consumption(&model, "component:V-1", "TBD", "mechanics_geometry_only");
        assert!(declared.diagnostics.is_empty(), "{:?}", declared.diagnostics);
        let declared = declared.applied_model.unwrap();
        assert_eq!(declared["components"][1]["mechanics_interface"], json!({"solver_consumption": "mechanics_geometry_only"}));
        let honoured = consumption(&declared, "component:V-1", "mechanics_geometry_only", "not_solver_consumed");
        assert!(honoured.applied_model.is_some(), "{:?}", honoured.diagnostics);
        let other = consumption(&model, "component:V-1", "TBD", "curved_bend_macro_element");
        assert!(codes(&other).contains(&"OP-ENUM-TOKEN-INVALID"));
        // A bend's consumption has its own authoring route.
        let bend = consumption(&model, "component:C-1", "TBD", "mechanics_geometry_only");
        assert!(codes(&bend).contains(&"OP-FIELD-PATH-UNSUPPORTED"));
        let source = apply_operation(
            &model,
            &modify_intent("Component", "component:V-1", "set_field", "modifiers.source_reference", "TBD", "invented user scale source", "none", "dimensionless"),
            None,
        );
        assert!(source.diagnostics.is_empty(), "{:?}", source.diagnostics);
        assert_eq!(source.applied_model.unwrap()["components"][1]["modifiers"]["source_reference"], json!("invented user scale source"));
        let scale = apply_operation(
            &model,
            &modify_intent("Component", "component:V-1", "set_field", "modifiers.stiffness_scaling_user_value.value", "TBD", r#"{"value":15,"unit":"none"}"#, "none", "dimensionless"),
            None,
        );
        assert!(scale.diagnostics.is_empty(), "{:?}", scale.diagnostics);
        assert_eq!(scale.applied_model.unwrap()["components"][1]["modifiers"]["stiffness_scaling_user_value"], json!({"value": 15.0, "unit": "none"}));
    }

    #[test]
    fn rigid_creation_carries_an_explicit_scale_and_consumption() {
        let model = sample_model();
        let payload = |extra: Value| {
            let mut payload = json!({
                "id": "component:C-valve", "label": "Valve", "kind": "valve", "node": "node:N-2",
                "geometry": {
                    "rigid_pipe_ref": "pipe:P-1",
                    "rigid_body_length": { "value": 0.32, "unit": "m" },
                    "end_a_size": { "value": 0.168, "unit": "m" },
                    "end_b_size": { "value": 0.168, "unit": "m" },
                    "weight": { "value": 420.0, "unit": "N" },
                    "center_of_gravity": { "x": 0.12, "y": 0.02, "z": 0.0, "unit": "m" },
                    "connection_end_a_reference": "user",
                    "connection_end_b_reference": "user",
                    "stiffness_behavior_reference": "user",
                    "rigid_component_source_reference": "user"
                },
                "provenance": "user"
            });
            for (key, value) in extra.as_object().unwrap() {
                payload[key] = value.clone();
            }
            payload
        };
        let create = |payload: &Value| {
            let mut intent = modify_intent("Component", "component:C-valve", "insert_component_symbol", "components", "not_present", &payload.to_string(), "none", "dimensionless");
            intent["operation_kind"] = json!("insert");
            apply_operation(&model, &intent, None)
        };
        let full = payload(json!({
            "modifiers": { "stiffness_scaling_user_value": { "value": 15.0, "unit": "none" }, "source_reference": "user scale" },
            "mechanics_interface": { "solver_consumption": "mechanics_geometry_only" }
        }));
        let outcome = create(&full);
        assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
        assert_eq!(outcome.applied_model.unwrap()["components"][1], full);
        for (extra, code) in [
            (json!({"modifiers": {"stiffness_scaling_user_value": {"value": 15.0, "unit": "none"}}}), "OP-CREATE-RIGID-COMPONENT-MODIFIERS-INVALID"),
            (json!({"modifiers": {"source_reference": "user"}}), "OP-CREATE-RIGID-COMPONENT-MODIFIERS-INVALID"),
            (json!({"modifiers": {"stiffness_scaling_user_value": {"value": 0.0, "unit": "none"}, "source_reference": "user"}}), "OP-CREATE-RIGID-COMPONENT-MODIFIERS-INVALID"),
            (json!({"modifiers": {"stiffness_scaling_user_value": {"value": 2.0, "unit": "N"}, "source_reference": "user"}}), "OP-CREATE-RIGID-COMPONENT-MODIFIERS-INVALID"),
            (json!({"modifiers": {"stiffness_scaling_user_value": {"value": 2.0, "unit": "none"}, "source_reference": "user", "sif_user_value": {"value": 1.0, "unit": "none"}}}), "OP-CREATE-RIGID-COMPONENT-MODIFIERS-INVALID"),
            (json!({"mechanics_interface": {"solver_consumption": "objective_connector"}}), "OP-CREATE-RIGID-COMPONENT-CONSUMPTION-INVALID"),
            (json!({"mechanics_interface": {}}), "OP-CREATE-RIGID-COMPONENT-CONSUMPTION-INVALID"),
        ] {
            let refused = create(&payload(extra.clone()));
            assert!(codes(&refused).contains(&code), "{extra}: {:?}", refused.diagnostics);
            assert!(refused.applied_model.is_none());
        }
        // The weight stays a finite positive force at creation.
        let mut zero = payload(json!({}));
        zero["geometry"]["weight"]["value"] = json!(0.0);
        assert!(codes(&create(&zero)).contains(&"OP-CREATE-RIGID-COMPONENT-GEOMETRY-INVALID"));
    }

    #[test]
    fn thermal_expansion_authoring_requires_existing_quantity() {
        let mut model = sample_model();
        model["materials"][0]
            .as_object_mut()
            .unwrap()
            .remove("thermal_expansion_coefficient");
        let intent = modify_intent(
            "Material",
            "material:steel",
            "set_field",
            "thermal_expansion_coefficient.value",
            "TBD",
            "0.000011",
            "TBD",
            "thermal_expansion_coefficient",
        );
        let outcome = apply_operation(&model, &intent, None);
        assert!(codes(&outcome).contains(&"OP-QUANTITY-OBJECT-MISSING"));
        assert!(outcome.applied_model.is_none());
    }

    /// Model document 0.9.0 S1 (DEL-02-01 Design `model-document-0.9.0.md` §2.1, §2.2,
    /// §2.4; absolute-sum-srss §2): a create payload that would author a member whose
    /// slice has not landed is refused by name, never dropped.
    #[test]
    fn s1_interim_members_are_refused_by_name_at_authoring() {
        let model = sample_model_with_second_load_case();
        let create = |object: &str, target: &str, change_kind: &str, path: &str, payload: Value| {
            let mut intent = modify_intent(object, target, change_kind, path, "not_present", &payload.to_string(), "none", "dimensionless");
            intent["operation_kind"] = json!("create");
            apply_operation(&model, &intent, None)
        };
        let combination = |extra: Value| {
            let mut payload = json!({"id": "combination:C-NEW", "label": "New", "basis": "result_state_subtraction",
                "minuend_id": "load:L-1", "subtrahend_id": "load:L-2", "provenance": "user"});
            for (key, value) in extra.as_object().unwrap() {
                payload[key] = value.clone();
            }
            create("Combination", "combination:C-NEW", "create_combination", "combinations", payload)
        };
        // Operating-case slice 1b and RT-A5: a declared difference is authored on the
        // pressure-free route, with or without `minuend_final`; `own` alone is misplaced.
        let declared = combination(json!({"difference_basis": "operating_minus_sustained"}));
        assert!(declared.applied_model.is_some(), "{:?}", codes(&declared));
        let held = combination(json!({"difference_basis": "operating_minus_sustained", "subtrahend_support_state": "minuend_final"}));
        let applied = held.applied_model.as_ref().unwrap_or_else(|| panic!("{:?}", codes(&held)));
        assert!(applied["combinations"].as_array().unwrap().iter().any(|c| c["subtrahend_support_state"] == "minuend_final"));
        for (outcome, code) in [
            (combination(json!({"subtrahend_support_state": "minuend_final"})), "LOAD_COMBINATION_SUBTRAHEND_SUPPORT_STATE_MISPLACED"),
            (combination(json!({"subtrahend_support_state": "own"})), "LOAD_COMBINATION_SUBTRAHEND_SUPPORT_STATE_MISPLACED"),
            // A term naming its own combination is a cycle, refused by the document validator.
            (create("Combination", "combination:C-OP", "create_combination_term", "terms", json!({"combination": "combination:C-OP", "factor": 1.0})),
             "LOAD_COMBINATION_OPERAND_CYCLE"),
            (create("Load", "load:L-3", "create_load_case", "load_cases", json!({"id": "load:L-3", "label": "Test", "kind": "hydrotest", "status": "draft",
                "provenance": "user", "primitive_loads": [], "test_condition": {"kind": "hydrostatic", "held_supports": "none"}})), "LOAD_CASE_TEST_CONDITION_PRESSURE_FREE"),
            (create("Load", "load:L-3", "create_load_case", "load_cases", json!({"id": "load:L-3", "label": "Operating", "kind": "operating", "status": "draft",
                "provenance": "user", "primitive_loads": [], "condition_use": {"contents_density": "OPE1"}})), "LOAD_CASE_CONDITION_CONTENTS_UNSUPPORTED"),
        ] {
            assert_eq!(outcome.validation.application_status, "blocked", "{code}");
            assert!(outcome.applied_model.is_none(), "{code}");
            assert!(codes(&outcome).contains(&code), "{code} not in {:?}", codes(&outcome));
        }
        // The same create without the member applies.
        let outcome = combination(json!({}));
        assert!(outcome.applied_model.is_some(), "{:?}", codes(&outcome));
        // R-6/R-7 S-K1 (DEL-04-03 Work `skew-restraints.md` §11): a skewed and an exactly
        // axis-aligned direction are authored on the pressure-free route, as entered.
        for direction in [json!({"x": 0.0, "y": 3.0, "z": 4.0}), json!({"x": 0.0, "y": 1.0, "z": 0.0})] {
            let outcome = create("Support", "support:S-2", "create_support", "supports", json!({"id": "support:S-2", "label": "Stop", "node": "node:N-2",
                "family": "line_stop", "restraints": ["UY"], "direction": direction, "provenance": "user"}));
            let applied = outcome.applied_model.as_ref().unwrap_or_else(|| panic!("{:?}", codes(&outcome)));
            let written = applied["supports"].as_array().unwrap().iter().find(|s| s["id"] == "support:S-2").unwrap();
            assert_eq!(written["direction"], direction);
        }
        // The RT-A4 wiring (absolute-sum-srss §2): the unsigned bases and combination
        // operands are authored.
        for (extra, stored) in [
            (json!({"basis": "absolute_sum", "terms": [{"load_case": "load:L-1", "factor": 1.0}]}), json!([{"load_case": "load:L-1", "factor": 1.0}])),
            (json!({"basis": "srss", "terms": [{"load_case": "load:L-1", "factor": 1.0}, {"combination": "combination:C-OP", "factor": -2.0}]}),
             json!([{"load_case": "load:L-1", "factor": 1.0}, {"combination": "combination:C-OP", "factor": -2.0}])),
            (json!({"basis": "mechanics", "terms": [{"combination": "combination:C-OP", "factor": 1.0}]}), json!([{"combination": "combination:C-OP", "factor": 1.0}])),
        ] {
            let mut record = json!({"id": "combination:C-NEW", "label": "New", "provenance": "user"});
            for (key, value) in extra.as_object().unwrap() {
                record[key] = value.clone();
            }
            let outcome = create("Combination", "combination:C-NEW", "create_combination", "combinations", record);
            let applied = outcome.applied_model.as_ref().unwrap_or_else(|| panic!("{extra}: {:?}", codes(&outcome)));
            let created = applied["combinations"].as_array().unwrap().iter().find(|c| c["id"] == "combination:C-NEW").unwrap();
            assert_eq!(created["terms"], stored, "{extra}");
        }
        let outcome = combination(json!({"minuend_id": "combination:C-OP"}));
        assert!(outcome.applied_model.is_some(), "{:?}", codes(&outcome));
        // A term naming a combination is added to an unsigned combination too.
        let mut with_srss = model.clone();
        with_srss["combinations"].as_array_mut().unwrap().push(json!({"id": "combination:C-S", "label": "S", "basis": "srss",
            "terms": [{"load_case": "load:L-1", "factor": 1.0}], "provenance": "user"}));
        let mut intent = modify_intent("Combination", "combination:C-S", "create_combination_term", "terms", "not_present",
            &json!({"combination": "combination:C-OP", "factor": 1.0}).to_string(), "none", "dimensionless");
        intent["operation_kind"] = json!("create");
        let outcome = apply_operation(&with_srss, &intent, None);
        assert!(outcome.applied_model.is_some(), "{:?}", codes(&outcome));
    }
}

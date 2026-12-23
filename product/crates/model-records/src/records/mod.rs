//! The solver-facing fields of an engineering model, including the historical
//! input vocabulary needed for comparison. Case preparation owns derived data.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub mod case_state {
    pub mod input;
    pub mod canonical_decimal;
}
pub mod document_members;
pub mod model_fields;
pub mod model_settings;
pub mod operating_conditions;
pub mod pressure_runtime;
pub mod spectra;

pub const LOAD_REFERENCE_SCHEMA: &str = include_str!("../../schemas/load_reference_state.schema.json");

pub use case_state::input::{AnalysisStateInput, Authored, ExpansionLawInput, ReferenceConfigurationInput};
pub use model_settings::ModelSettings;
pub use pressure_runtime::{PressureContractInput,PressureRegionInput,PressureTerminalInput};
#[derive(Debug, Clone)]
pub struct PreviewModel {
    pub pressure_contract: Option<PressureContractInput>,
    pub schema_version: String,
    pub document_kind: String,
    pub project: Project,
    pub analysis_status: StatusEnvelope,
    pub nodes: Vec<PreviewNode>,
    pub pipe_segments: Vec<PreviewPipe>,
    pub sections: Vec<PreviewSection>,
    pub supports: Vec<PreviewSupport>,
    pub components: Vec<PreviewComponent>,
    pub materials: Vec<MaterialInput>,
    pub load_cases: Vec<PreviewLoadCase>,
    pub combinations: Vec<PreviewCombination>,
    /// Optional connected load/reference-state group on the current exact document.
    pub reference_configurations: Authored<Vec<ReferenceConfigurationInput>>,
    /// Optional model-level settings (`model_settings`, W-13 Design §3.8); absent means the defaults.
    pub model_settings: Option<ModelSettings>,
    /// Material-owned `expansion_laws`, parallel to `materials` by index. The
    /// authored key lives on each material record; `MaterialInput` is unchanged.
    pub material_expansion_laws: Vec<Authored<Vec<ExpansionLawInput>>>,
    /// Indices of request-level material records that authored an
    /// `expansion_laws` key (any value, including null). Request materials
    /// never own expansion laws; the resolver blocks rather than ignores them.
    pub request_material_expansion_laws: Vec<usize>,
    /// Model document 0.9.0's `condition_sets` (`operating_conditions`); absent means none.
    /// The lowering removes them once their rules are judged.
    pub condition_sets: Vec<operating_conditions::ConditionSetInput>,
    /// Model document 0.9.0's `spectra` (`spectra`), read by no solve; the lowering removes them.
    pub spectra: Vec<spectra::SpectrumInput>,
}
// Why: Keep material fields typed so duplicate keys and error positions survive flattening.
#[derive(Deserialize)]
struct MaterialRecordWire<L> {
    #[serde(flatten)]
    material: MaterialInput,
    #[serde(default)]
    expansion_laws: Authored<L>,
    #[serde(flatten)]
    others: BTreeMap<String, serde::de::IgnoredAny>,
}
/// The material record's declared members the solve never reads (model
/// document 0.7.0), accepted unread as the flattened form always accepted them.
pub const MATERIAL_ANNOTATIONS: [&str; 4] = ["label", "tags", "notes", "provenance_record"];
/// Closed record (`model_fields`): a material record whose keys are
/// `MaterialInput`'s, `expansion_laws` and the annotations. It reads exactly as
/// the flattened `MaterialRecordWire` reads, and then refuses any other key.
pub struct ClosedMaterialRecord<L> {
    pub material: MaterialInput,
    pub expansion_laws: Authored<L>,
}
impl<'de, L: Deserialize<'de> + Default> Deserialize<'de> for ClosedMaterialRecord<L> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let MaterialRecordWire { material, expansion_laws, others } = MaterialRecordWire::deserialize(deserializer)?;
        if let Some(key) = others.keys().find(|key| !MATERIAL_ANNOTATIONS.contains(&key.as_str())) {
            return Err(serde::de::Error::unknown_field(key, model_fields::MATERIAL_FIELDS));
        }
        Ok(Self { material, expansion_laws })
    }
}
// Why: A closed solver input must distinguish annotations from unknown or misspelled properties.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewModelWire {
    #[serde(default, deserialize_with = "deserialize_present_object")]
    pressure_contract: Option<PressureContractInput>,
    // Why: A misplaced shear setting must be diagnosed even when its value is null.
    #[serde(default, deserialize_with = "deserialize_rejected_presence")]
    shear_model: bool,
    schema_version: String,
    document_kind: String,
    project: Project,
    analysis_status: StatusEnvelope,
    nodes: Vec<PreviewNode>,
    pipe_segments: Vec<PreviewPipe>,
    #[serde(default)]
    sections: Vec<PreviewSection>,
    supports: Vec<PreviewSupport>,
    #[serde(default)]
    components: Vec<PreviewComponent>,
    #[serde(default)]
    materials: Vec<ClosedMaterialRecord<Vec<ExpansionLawInput>>>,
    #[serde(default)]
    load_cases: Vec<PreviewLoadCase>,
    #[serde(default)]
    combinations: Vec<PreviewCombination>,
    #[serde(default)]
    reference_configurations: Authored<Vec<ReferenceConfigurationInput>>,
    #[serde(default, deserialize_with = "deserialize_present_object")]
    model_settings: Option<ModelSettings>,
    #[serde(default, deserialize_with = "deserialize_present_value")]
    condition_sets: Option<Vec<operating_conditions::ConditionSetInput>>,
    #[serde(default, deserialize_with = "deserialize_present_value")]
    spectra: Option<Vec<spectra::SpectrumInput>>,
    #[serde(default, rename = "data_boundary")]
    _data_boundary: serde::de::IgnoredAny,
    #[serde(default, rename = "diagnostics")]
    _diagnostics: serde::de::IgnoredAny,
    #[serde(default, rename = "lines")]
    _lines: serde::de::IgnoredAny,
    #[serde(default, rename = "unresolved_assumptions")]
    _unresolved_assumptions: serde::de::IgnoredAny,
    #[serde(default, rename = "constraints")]
    _constraints: serde::de::IgnoredAny,
    #[serde(default, rename = "equipment_interfaces")]
    _equipment_interfaces: serde::de::IgnoredAny,
    #[serde(default, rename = "rule_pack_refs")]
    _rule_pack_refs: serde::de::IgnoredAny,
}
impl<'de> Deserialize<'de> for PreviewModel {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = PreviewModelWire::deserialize(deserializer)?;
        if wire.shear_model {
            return Err(serde::de::Error::custom(if wire.pressure_contract.is_none() {
                "SHEAR_MODEL_WITHOUT_PRESSURE_CONTRACT: shear_model is accepted only inside pressure_contract"
            } else {
                "unknown field `shear_model`: shear_model is accepted only inside pressure_contract"
            }));
        }
        let (materials, material_expansion_laws) = wire
            .materials
            .into_iter()
            .map(|record| (record.material, record.expansion_laws))
            .unzip();
        Ok(Self {
            pressure_contract: wire.pressure_contract,
            schema_version: wire.schema_version,
            document_kind: wire.document_kind,
            project: wire.project,
            analysis_status: wire.analysis_status,
            nodes: wire.nodes,
            pipe_segments: wire.pipe_segments,
            sections: wire.sections,
            supports: wire.supports,
            components: wire.components,
            materials,
            load_cases: wire.load_cases,
            combinations: wire.combinations,
            reference_configurations: wire.reference_configurations,
            model_settings: wire.model_settings,
            material_expansion_laws,
            request_material_expansion_laws: Vec::new(),
            condition_sets: wire.condition_sets.unwrap_or_default(),
            spectra: wire.spectra.unwrap_or_default(),
        })
    }
}
/// Absence uses the field's default. A present optional object must be a map;
/// null and serde's positional struct form are never interpreted as absence.
pub fn deserialize_present_object<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct ObjectVisitor<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for ObjectVisitor<T> {
        type Value = Option<T>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an authored object")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
            T::deserialize(serde::de::value::MapAccessDeserializer::new(map)).map(Some)
        }
    }
    deserializer.deserialize_map(ObjectVisitor(std::marker::PhantomData))
}
pub fn deserialize_rejected_presence<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<bool, D::Error> {
    serde::de::IgnoredAny::deserialize(deserializer).map(|_| true)
}
/// Optional-as-a-whole typed value: only an absent key gets the default None.
pub fn deserialize_present_value<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}
#[derive(Debug, Clone, Deserialize)]
pub struct Project {
    pub id: String,
    // Why: The solver reports malformed or absent unit metadata with a specific diagnostic.
    #[serde(default)]
    pub units: serde_json::Value,
}
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct StatusEnvelope {
    pub mechanics: String,
    pub rule_check: String,
    pub professional_acceptance: String,
}
/// Closed record (`model_fields`). Model document 0.7.0's `label`, `tags` and
/// `notes` are declared document members the solve never reads (accepted and
/// ignored).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewNode {
    pub id: String,
    #[serde(deserialize_with = "model_fields::closed_vec3")]
    pub position: Vec3,
    #[serde(default)]
    pub provenance: Option<String>,
    #[serde(default)]
    pub label: serde::de::IgnoredAny,
    #[serde(default)]
    pub tags: serde::de::IgnoredAny,
    #[serde(default)]
    pub notes: serde::de::IgnoredAny,
}
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}
/// Closed record (`model_fields`), including its section and `y_reference`.
/// Model document 0.7.0's `label`, `tags` and `notes` are declared document
/// members the solve never reads (accepted and ignored).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewPipe {
    pub id: String,
    pub from: String,
    pub to: String,
    pub section: PipeSectionInput,
    #[serde(default)]
    pub section_ref: Option<String>,
    /// Model document 0.9.0 (§1.2, §1.4): the pipe's operating-condition set, stored
    /// explicitly. An authored `null` is refused; the lowering removes the member.
    #[serde(default, deserialize_with = "deserialize_present_value")]
    pub condition_set_ref: Option<String>,
    pub material: String,
    #[serde(default, deserialize_with = "model_fields::closed_optional_vec3")]
    pub y_reference: Option<Vec3>,
    #[serde(default)]
    pub provenance: Option<String>,
    #[serde(default)]
    pub label: serde::de::IgnoredAny,
    #[serde(default)]
    pub tags: serde::de::IgnoredAny,
    #[serde(default)]
    pub notes: serde::de::IgnoredAny,
}
/// Shared preview-section metadata. Only explicit pipe OD/wall are bindable.
///
/// Closed record (`model_fields`), including each property's quantity. Model
/// document 0.7.0's `tags`, `notes` and `provenance_record` are declared
/// document members the solve never reads (accepted and ignored).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewSection {
    pub id: String,
    pub name: String,
    pub section_type: String,
    #[serde(deserialize_with = "model_fields::closed_quantity_map")]
    pub properties: BTreeMap<String, Quantity>,
    pub provenance: serde_json::Value,
    #[serde(default)]
    pub tags: serde::de::IgnoredAny,
    #[serde(default)]
    pub notes: serde::de::IgnoredAny,
    #[serde(default)]
    pub provenance_record: serde::de::IgnoredAny,
}
/// The transient solve projection identifies the mechanical wall independently
/// of the optional corrosion allowance. Older requests lack this field.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum MechanicalWall {
    #[default]
    #[serde(skip)]
    Historical,
    #[serde(rename = "nominal")]
    Nominal,
}
impl PipeSectionInput {
    pub fn specifies_nominal_wall(&self) -> bool {
        self.mechanical_wall == MechanicalWall::Nominal
    }
}

/// A pipe segment's section. Closed record (`model_fields`), with closed
/// quantities; the self-weight evidence readers read it closed too.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipeSectionInput {
    #[serde(default)]
    pub mechanical_wall: MechanicalWall,
    #[serde(deserialize_with = "model_fields::closed_quantity")]
    pub outside_diameter: Quantity,
    #[serde(deserialize_with = "model_fields::closed_quantity")]
    pub wall_thickness: Quantity,
    /// User-entered absolute mill-tolerance thickness reduction (length).
    /// Absence means no reduction; absence is not a default value of zero.
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub mill_tolerance: Option<Quantity>,
    /// Explicit user-owned length. Exact pressure requires an authored value;
    /// neither omission nor a present null supplies zero.
    #[serde(default, deserialize_with = "model_fields::closed_present_quantity")]
    pub corrosion_allowance: Option<Quantity>,
    /// User-entered pipe material density for the model's own computed mass
    /// distribution. Optional; equivalent-static generation blocks when it
    /// needs mass and this is absent (absence is not a default of zero).
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub material_density: Option<Quantity>,
    /// User-entered contents density over the effective inside area.
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub contents_density: Option<Quantity>,
    /// User-entered insulation annulus thickness outside the pipe.
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub insulation_thickness: Option<Quantity>,
    /// User-entered insulation density over the insulation annulus.
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub insulation_density: Option<Quantity>,
}
#[derive(Debug, Clone, Deserialize)]
pub struct Quantity {
    pub value: f64,
    pub unit: String,
}
#[derive(Debug, Clone, Deserialize)]
pub struct VectorQuantity {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub unit: String,
}
/// Closed record (`model_fields`), including its geometry, modifiers,
/// mechanics interface and the objective connector's own members. Model
/// document 0.7.0's `completeness`, `tags`, `notes` and `provenance_record` are
/// declared document members the solve never reads (accepted and ignored).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewComponent {
    #[serde(default, deserialize_with = "model_fields::closed_connector")]
    pub objective_connector: Option<serde_json::Value>,
    pub id: String,
    #[serde(default)]
    pub label: Option<String>,
    pub kind: String,
    pub node: String,
    #[serde(default)]
    pub geometry: Option<ComponentGeometryInput>,
    #[serde(default)]
    pub modifiers: Option<ComponentModifierInput>,
    #[serde(default)]
    pub mechanics_interface: Option<ComponentMechanicsInterfaceInput>,
    #[serde(default)]
    pub provenance: Option<String>,
    #[serde(default)]
    pub completeness: serde::de::IgnoredAny,
    #[serde(default)]
    pub tags: serde::de::IgnoredAny,
    #[serde(default)]
    pub notes: serde::de::IgnoredAny,
    #[serde(default)]
    pub provenance_record: serde::de::IgnoredAny,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentGeometryInput {
    #[serde(default)]
    pub bend_pipe_ref: Option<String>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub bend_radius: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub bend_angle: Option<Quantity>,
    #[serde(default)]
    pub bend_plane_orientation: Option<String>,
    #[serde(default)]
    pub bend_geometry_source_reference: Option<String>,
    #[serde(default)]
    pub branch_header_pipe_ref: Option<String>,
    #[serde(default)]
    pub branch_branch_pipe_ref: Option<String>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub branch_run_size: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub branch_header_size: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub branch_connection_angle: Option<Quantity>,
    #[serde(default)]
    pub branch_connection_type: Option<String>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub branch_reinforcement_area: Option<Quantity>,
    #[serde(default)]
    pub branch_reinforcement_reference: Option<String>,
    #[serde(default)]
    pub branch_geometry_source_reference: Option<String>,
    #[serde(default)]
    pub rigid_pipe_ref: Option<String>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub rigid_body_length: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub end_a_size: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub end_b_size: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub weight: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_vector_quantity")]
    pub center_of_gravity: Option<VectorQuantity>,
    #[serde(default)]
    pub connection_end_a_reference: Option<String>,
    #[serde(default)]
    pub connection_end_b_reference: Option<String>,
    #[serde(default)]
    pub stiffness_behavior_reference: Option<String>,
    #[serde(default)]
    pub rigid_component_source_reference: Option<String>,
    #[serde(default)]
    pub expansion_joint_pipe_ref: Option<String>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub effective_area: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub movement_limit: Option<Quantity>,
    #[serde(default)]
    pub hardware_reference: Option<String>,
    #[serde(default)]
    pub manufacturer_reference: Option<String>,
    #[serde(default)]
    pub pressure_thrust_reference: Option<String>,
    #[serde(default)]
    pub expansion_joint_source_reference: Option<String>,
    /// Eccentric reducer offset in global axes, checked against the entered node geometry.
    #[serde(default, deserialize_with = "model_fields::closed_optional_vector_quantity")]
    pub eccentric_offset: Option<VectorQuantity>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentModifierInput {
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub sif_user_value: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub branch_header_sif_user_value: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub branch_branch_sif_user_value: Option<Quantity>,
    /// In-plane intensification factor at the tangent frame. It is paired with the out-of-plane factor.
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub sif_in_plane_user_value: Option<Quantity>,
    /// T4-U4b: the directional user SIF multiplying M_y of the tangent frame.
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub sif_out_of_plane_user_value: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub flexibility_factor_user_value: Option<Quantity>,
    /// A realized bend accepts either the single common factor above or both plane factors.
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub flexibility_in_plane: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub flexibility_out_of_plane: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub stiffness_scaling_user_value: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub linear_stiffness_user_value: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub rotational_stiffness_user_value: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub axial_stiffness_user_value: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub lateral_stiffness_user_value: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub angular_stiffness_user_value: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub torsional_stiffness_user_value: Option<Quantity>,
    #[serde(default)]
    pub source_reference: Option<String>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentMechanicsInterfaceInput {
    #[serde(default)]
    pub solver_consumption: Option<String>,
    #[serde(default)]
    pub rule_check_consumption: Option<String>,
}
/// Closed record (`model_fields`), including its stiffness, hanger and
/// nonlinear inputs. Model document 0.7.0's `label`, `boundary_association`,
/// `properties`, `tags`, `notes` and `provenance_record` are declared document
/// members the solve never reads (accepted and ignored).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewSupport {
    pub id: String,
    pub node: String,
    pub restraints: Vec<String>,
    #[serde(default)]
    pub family: Option<String>,
    #[serde(default)]
    pub stiffness: Option<SupportStiffnessInput>,
    #[serde(default)]
    pub hanger: Option<SpringHangerInput>,
    #[serde(default)]
    pub nonlinear: Option<NonlinearSupportInput>,
    /// Model document 0.9.0 (§2.1): the line of action of a single-DOF translational
    /// record. Any present value, `null` included, decodes for its named rules
    /// (`document_members`); an exactly axis-aligned one is lowered away.
    #[serde(default, deserialize_with = "document_members::deserialize_direction")]
    pub direction: Option<document_members::DirectionInput>,
    #[serde(default)]
    pub provenance: Option<String>,
    #[serde(default)]
    pub label: serde::de::IgnoredAny,
    #[serde(default)]
    pub boundary_association: serde::de::IgnoredAny,
    #[serde(default)]
    pub properties: serde::de::IgnoredAny,
    #[serde(default)]
    pub tags: serde::de::IgnoredAny,
    #[serde(default)]
    pub notes: serde::de::IgnoredAny,
    #[serde(default)]
    pub provenance_record: serde::de::IgnoredAny,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupportStiffnessInput {
    pub dof: String,
    #[serde(deserialize_with = "model_fields::closed_quantity")]
    pub value: Quantity,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpringHangerInput {
    #[serde(default)]
    pub hanger_type: Option<String>,
    #[serde(default)]
    pub stiffness: Option<SupportStiffnessInput>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub installed_load: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub cold_load: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub hot_load: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub constant_load: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub travel_range: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub movement_limit: Option<Quantity>,
    #[serde(default)]
    pub manufacturer_reference: Option<String>,
    #[serde(default)]
    pub source_reference: Option<String>,
    #[serde(default)]
    pub load_side_review_reference: Option<String>,
    #[serde(default)]
    pub mechanics_consumption: Option<String>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NonlinearSupportInput {
    pub behavior: String,
    pub dof: String,
    #[serde(default)]
    pub initial_state: Option<String>,
    #[serde(default)]
    pub active_when: Option<String>,
    #[serde(default)]
    pub contact_when: Option<String>,
    #[serde(default)]
    pub closes_when: Option<String>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub gap: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub friction_coefficient: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub normal_reaction: Option<Quantity>,
    #[serde(default)]
    pub normal_reaction_source: Option<FrictionNormalReactionSourceInput>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrictionNormalReactionSourceInput {
    pub support_ref: String,
    pub dof: String,
}
/// Closed record (`model_fields`). `kind`, `label` and `status`, and model
/// document 0.7.0's `tags` and `notes`, are declared document members the solve
/// never reads (accepted and ignored).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewLoadCase {
    #[serde(default)]
    pub pressure_regions: Option<Vec<PressureRegionInput>>,
    pub id: String,
    #[serde(default)]
    pub primitive_loads: Vec<PreviewPrimitiveLoad>,
    /// Optional user-entered static-equivalent generation inputs (DEC-068
    /// item 2). When present, the preview synthesizes seismic/wind
    /// distributed loads from these explicit inputs and the model's own
    /// computed mass distribution; missing inputs are blocking.
    #[serde(default)]
    pub equivalent_static: Option<EquivalentStaticGenerationInput>,
    /// Optional modulus basis (DEC-068 item 1): names the user-entered
    /// material temperature-point id whose E, G, and alpha (when supplied on
    /// the point) this load case solves with. Exact-id selection remains
    /// available under DEC-077 and DEC-092; an unresolved reference or a
    /// selected point without explicit E or G is blocking.
    #[serde(default)]
    pub modulus_basis_ref: Option<String>,
    /// Optional user-entered solve temperature (DEC-077). When supplied
    /// instead of `modulus_basis_ref`, E, G, and alpha are linearly
    /// interpolated between the two adjacent user-entered temperature points.
    /// Requests at or outside the stored range edges are blocking;
    /// extrapolation and base-property fallback are never performed.
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub modulus_basis_temperature: Option<Quantity>,
    #[serde(default)]
    pub provenance: Option<String>,
    /// Closed `openpipestress.load_reference_state/1.0.0` case state (model
    /// 0.4.0). It is the complete resolved-state and ordinary-source request.
    #[serde(default)]
    pub analysis_state: Authored<AnalysisStateInput>,
    /// Model document 0.9.0 (§1.2): the case's use of its pipes' condition sets.
    /// Refused at solve in S1 (`operating_conditions::lower`).
    #[serde(default, deserialize_with = "deserialize_present_object")]
    pub condition_use: Option<operating_conditions::ConditionUseInput>,
    /// Model document 0.9.0 (§2.4; RT-A6): the hydrostatic test condition, refused
    /// at solve until its slice.
    #[serde(default, deserialize_with = "deserialize_present_object")]
    pub test_condition: Option<operating_conditions::TestConditionInput>,
    #[serde(default)]
    pub kind: serde::de::IgnoredAny,
    #[serde(default)]
    pub label: serde::de::IgnoredAny,
    #[serde(default)]
    pub status: serde::de::IgnoredAny,
    #[serde(default)]
    pub tags: serde::de::IgnoredAny,
    #[serde(default)]
    pub notes: serde::de::IgnoredAny,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EquivalentStaticGenerationInput {
    #[serde(default)]
    pub seismic: Option<SeismicGenerationInput>,
    #[serde(default)]
    pub wind: Option<WindGenerationInput>,
    #[serde(default)]
    pub provenance: Option<String>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeismicGenerationInput {
    /// User-entered gravity acceleration; an explicit input, not an
    /// embedded physical-constant default.
    #[serde(default)]
    pub gravity_acceleration: Option<Quantity>,
    #[serde(default)]
    pub g_factor_x: Option<Quantity>,
    #[serde(default)]
    pub g_factor_y: Option<Quantity>,
    #[serde(default)]
    pub g_factor_z: Option<Quantity>,
}
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(from = "WindGenerationWire")]
pub struct WindGenerationInput {
    pub pressure: Option<Quantity>,
    pub shape_factor: Option<Quantity>,
    /// Global axis the projected wind intensity acts along
    /// (`global_x` | `global_y` | `global_z`).
    pub direction: Option<String>,
    /// User-marked exposed spans by pipe id; wind is generated on these
    /// spans only.
    pub exposed_pipe_refs: Vec<String>,
    /// User-marked partial-extent exposed spans. Each entry generates its
    /// own wind load over the marked fraction range of one pipe span only;
    /// multiple disjoint extents per pipe are allowed, overlapping extents
    /// block, and a pipe named here must not also appear in
    /// `exposed_pipe_refs`.
    pub exposed_spans: Vec<WindExposedSpanInput>,
    /// Records an explicit choice of exposed pipes, even when that choice is an empty list.
    pub exposed_pipe_refs_authored: bool,
    /// Whether the document authored `exposed_spans` (an empty list included).
    pub exposed_spans_authored: bool,
}
impl WindGenerationInput {
    /// Whether the case states its own exposed pipes: the member was authored,
    /// even as `[]`, or the list is non-empty.
    pub fn authors_exposed_pipe_refs(&self) -> bool {
        self.exposed_pipe_refs_authored || !self.exposed_pipe_refs.is_empty()
    }

    /// Whether the case states its own exposed spans, as above.
    pub fn authors_exposed_spans(&self) -> bool {
        self.exposed_spans_authored || !self.exposed_spans.is_empty()
    }
}
// Why: Explicitly empty wind exposure and absent exposure have different meanings.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WindGenerationWire {
    #[serde(default)]
    pressure: Option<Quantity>,
    #[serde(default)]
    shape_factor: Option<Quantity>,
    #[serde(default)]
    direction: Option<String>,
    #[serde(default, deserialize_with = "deserialize_present_value")]
    exposed_pipe_refs: Option<Vec<String>>,
    #[serde(default, deserialize_with = "deserialize_present_value")]
    exposed_spans: Option<Vec<WindExposedSpanInput>>,
}
impl From<WindGenerationWire> for WindGenerationInput {
    fn from(wire: WindGenerationWire) -> Self {
        WindGenerationInput {
            pressure: wire.pressure,
            shape_factor: wire.shape_factor,
            direction: wire.direction,
            exposed_pipe_refs_authored: wire.exposed_pipe_refs.is_some(),
            exposed_spans_authored: wire.exposed_spans.is_some(),
            exposed_pipe_refs: wire.exposed_pipe_refs.unwrap_or_default(),
            exposed_spans: wire.exposed_spans.unwrap_or_default(),
        }
    }
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindExposedSpanInput {
    /// User-marked pipe id the partial extent applies to.
    #[serde(default)]
    pub pipe_ref: Option<String>,
    /// User-entered dimensionless start fraction of the exposed extent.
    #[serde(default)]
    pub start_fraction: Option<Quantity>,
    /// User-entered dimensionless end fraction of the exposed extent.
    #[serde(default)]
    pub end_fraction: Option<Quantity>,
}
/// Closed record (`model_fields`). Model document 0.7.0's `tags` and `notes`
/// are declared document members the solve never reads (accepted and ignored).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewCombination {
    pub id: String,
    #[serde(default)]
    pub label: Option<String>,
    /// Closed basis set: `mechanics` (linear terms),
    /// `result_state_subtraction` (`minuend_id` − `subtrahend_id`), and
    /// `range_envelope` (`mode` over `operand_ids`); vocabulary mirrors
    /// `open_pipe_stress_load_case_algebra::AlgebraExpression`. Model document
    /// 0.9.0 adds `absolute_sum` and `srss` (terms), withheld at solve in S1.
    pub basis: String,
    #[serde(default)]
    pub terms: Vec<PreviewCombinationTerm>,
    #[serde(default)]
    pub minuend_id: Option<String>,
    #[serde(default)]
    pub subtrahend_id: Option<String>,
    #[serde(default)]
    pub operand_ids: Option<Vec<String>>,
    #[serde(default)]
    pub mode: Option<String>,
    /// Model document 0.9.0 (§2.2): any present value, `null` included, decodes for
    /// its named rules (`document_members`).
    #[serde(default, deserialize_with = "document_members::deserialize_difference_basis")]
    pub difference_basis: Option<document_members::DifferenceBasisSetting>,
    #[serde(default, deserialize_with = "document_members::deserialize_subtrahend_support_state")]
    pub subtrahend_support_state: Option<document_members::SubtrahendSupportStateSetting>,
    #[serde(default)]
    pub provenance: Option<String>,
    #[serde(default)]
    pub tags: serde::de::IgnoredAny,
    #[serde(default)]
    pub notes: serde::de::IgnoredAny,
}
/// Closed record (`model_fields`). Model document 0.9.0 (absolute-sum-srss §2): a
/// term carries exactly one of `load_case` and `combination`; the solve's validation
/// refuses any other shape by name (`LOAD_COMBINATION_SHAPE_INVALID`). An absent
/// `load_case` reads as the empty id, with `authored_load_case()` false.
#[derive(Debug, Clone)]
pub struct PreviewCombinationTerm {
    pub load_case: String,
    pub factor: f64,
    pub combination: Option<String>,
    pub load_case_absent: bool,
}
impl PreviewCombinationTerm {
    /// A term over one load case.
    pub fn of_load_case(load_case: impl Into<String>, factor: f64) -> Self {
        PreviewCombinationTerm { load_case: load_case.into(), factor, combination: None, load_case_absent: false }
    }

    /// Whether the term authors `load_case`.
    pub fn authored_load_case(&self) -> bool {
        !self.load_case_absent
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewCombinationTermWire {
    #[serde(default, deserialize_with = "deserialize_present_value")]
    load_case: Option<String>,
    #[serde(default, deserialize_with = "deserialize_present_value")]
    combination: Option<String>,
    factor: f64,
}
impl<'de> Deserialize<'de> for PreviewCombinationTerm {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let PreviewCombinationTermWire { load_case, combination, factor } = PreviewCombinationTermWire::deserialize(deserializer)?;
        Ok(PreviewCombinationTerm { load_case_absent: load_case.is_none(), load_case: load_case.unwrap_or_default(), factor, combination })
    }
}
/// Closed record (`model_fields`), including its target and magnitude.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewPrimitiveLoad {
    pub id: String,
    pub category: String,
    pub target: LoadTargetInput,
    pub direction: String,
    #[serde(deserialize_with = "model_fields::closed_quantity")]
    pub magnitude: Quantity,
    pub dimension: String,
    #[serde(default)]
    pub provenance: Option<String>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum LoadTargetInput {
    Node { node: String },
    Element { pipe: String },
    /// An `imposed_displacement` of one DOF of a rigid support (W-16 slice a;
    /// `imposed_motion`). The pressure-free route maps it into the prescribed
    /// boundary; the exact route refuses it by name.
    Support { support: String, dof: String },
}
/// A material's solve members, read through its record (`ClosedMaterialRecord`),
/// with closed quantities.
#[derive(Debug, Clone, Deserialize)]
pub struct MaterialInput {
    #[serde(default)]
    pub constitutive_basis: Option<String>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub poisson_ratio: Option<Quantity>,
    pub id: String,
    #[serde(deserialize_with = "model_fields::closed_quantity")]
    pub elastic_modulus: Quantity,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub shear_modulus: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub thermal_expansion_coefficient: Option<Quantity>,
    /// User-entered temperature-indexed property points (DEC-068 item 1).
    /// A load case may name one point id as its exact modulus basis or supply
    /// a solve temperature for DEC-077 linear interpolation between adjacent
    /// points. All values remain user-entered; selected bases require explicit
    /// point G values, and extrapolation or base-G fallback is blocked.
    #[serde(default)]
    pub temperature_points: Vec<MaterialTemperaturePointInput>,
    #[serde(default)]
    pub provenance: Option<String>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialTemperaturePointInput {
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub poisson_ratio: Option<Quantity>,
    /// Stable user-assigned basis id (e.g. a temperature-case label).
    pub id: String,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub temperature: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub elastic_modulus: Option<Quantity>,
    /// Optional explicit user-entered shear modulus at this temperature point
    /// (DEC-092). It is required when this point participates in an exact or
    /// interpolated selected basis; no base-material G is substituted.
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub shear_modulus: Option<Quantity>,
    #[serde(default, deserialize_with = "model_fields::closed_optional_quantity")]
    pub thermal_expansion_coefficient: Option<Quantity>,
    #[serde(default)]
    pub provenance: Option<String>,
}

pub fn support_stiffness_input(support: &PreviewSupport) -> Option<&SupportStiffnessInput> {
    support.stiffness.as_ref().or_else(|| {
        support
            .hanger
            .as_ref()
            .and_then(|hanger| hanger.stiffness.as_ref())
    })
}

/// Read a stored historical request for the comparison entry. Its combination
/// factors are binary64 values, even when their shortest spelling is integral.
/// Preserve the token kinds of opaque data that the old diagnostics display.
pub fn replay_request(saved: &crate::binary64::engineering::Canonical) -> Result<serde_json::Value, serde_json::Error> {
    let mut request: serde_json::Value = serde_json::from_str(saved.text())?;
    if let Some(combinations) = request.pointer_mut("/model/combinations").and_then(serde_json::Value::as_array_mut) {
        for combination in combinations {
            if let Some(terms) = combination.get_mut("terms").and_then(serde_json::Value::as_array_mut) {
                for term in terms {
                    if let Some(factor) = term.get_mut("factor") {
                        if let Some(value) = factor.as_f64() {
                            *factor = serde_json::Value::from(value);
                        }
                    }
                }
            }
        }
    }
    Ok(request)
}

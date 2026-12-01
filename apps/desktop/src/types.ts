export type Vec3 = { x: number; y: number; z: number };

export type QuantityValue = { value: number; unit: string };

/** free-form tags (unique, trimmed, at most 64 characters) and
 * notes (one non-empty string). Absent means none; clearing removes them. */
export type ModelAnnotations = {
  tags?: string[];
  notes?: string;
};

/** structured provenance on materials, sections, components and
 * supports (the library import's field names and enums). `review_status`
 * describes source-data review only ("Source review" in the UI). */
export type ProvenanceRecord = {
  source_name: string;
  source_location?: string;
  source_license?: string;
  contributor?: string;
  contributor_certification?: string;
  redistribution_status?: "public_permissive" | "private_only" | "unknown" | "protected_suspected";
  review_status?: "pending" | "accepted" | "rejected" | "quarantined";
  reviewed_by?: string;
  reviewed_on?: string;
  verification_note?: string;
  library_ref?: { library_kind: "material" | "section" | "component" | "hanger"; library_id: string; library_version?: string; record_id?: string };
};

/** a typed line groups existing pipes (grouping only; the solve does not read it). */
export type ModelLine = ModelAnnotations & { id: string; label?: string; pipe_refs: string[]; provenance?: string };

/** `model_state.schema.json` AssumptionRecord vocabulary. */
export type ModelAssumption = ModelAnnotations & {
  assumption_id: string;
  kind: "assumption" | "open_issue";
  statement: string;
  status: "unresolved" | "resolved" | "rejected";
  affected_refs?: string[];
  resolution_note?: string;
};

/** a constraint record with no evaluation (ConstraintRecord subset). */
export type ModelConstraint = ModelAnnotations & {
  constraint_id: string;
  name: string;
  constraint_kind: string;
  state: string;
  target_refs?: string[];
  statement?: string;
  provenance?: string;
};

/** an equipment interface record with no evaluation. */
export type EquipmentInterfaceRecord = ModelAnnotations & {
  id: string;
  label?: string;
  node_ref: string;
  equipment_label?: string;
  provenance?: string;
};

/** a rule-pack reference: identity and the pack's stamped checksum only. */
export type RulePackReference = {
  rule_pack_id: string;
  name: string;
  rule_pack_version: string;
  checksum: { algorithm: "sha256"; canonicalization: "JCS"; payload_scope: "rule_pack_payload"; payload_excludes: ["checksums"]; value: string };
  redistribution_status: "private_only" | "public_permissive" | "unknown" | "protected_suspected" | "invented_non_engineering_example";
  source_notice?: string;
};

export type PreviewComponent = ModelAnnotations & {
  id: string;
  label: string;
  kind: string;
  node: string;
  provenance: string;
  provenance_record?: ProvenanceRecord;
  geometry?: {
    bend_radius?: QuantityValue;
    bend_angle?: QuantityValue;
    /** Not authored or consumed (T4-I11 D-B): the arc's plane and side come
     * from its span's y_reference. A value in an existing document is kept. */
    bend_plane_orientation?: string;
    /** User-entered pipe reference naming the realized curved-bend span
     * (DEC-070). Starts absent; never defaulted or inferred. */
    bend_pipe_ref?: string;
    bend_geometry_source_reference?: string;
    branch_header_pipe_ref?: string;
    branch_branch_pipe_ref?: string;
    branch_run_size?: QuantityValue;
    branch_header_size?: QuantityValue;
    branch_connection_angle?: QuantityValue;
    branch_connection_type?: string;
    branch_reinforcement_area?: QuantityValue;
    branch_reinforcement_reference?: string;
    branch_geometry_source_reference?: string;
    rigid_pipe_ref?: string;
    rigid_body_length?: QuantityValue;
    end_a_size?: QuantityValue;
    end_b_size?: QuantityValue;
    weight?: QuantityValue;
    center_of_gravity?: { x: number; y: number; z: number; unit: string };
    /** W-15 slice c: a reducer's declared eccentric offset (R-c1 convention). */
    eccentric_offset?: { x: number; y: number; z: number; unit: string };
    connection_end_a_reference?: string;
    connection_end_b_reference?: string;
    stiffness_behavior_reference?: string;
    rigid_component_source_reference?: string;
    expansion_joint_pipe_ref?: string;
    effective_area?: QuantityValue;
    movement_limit?: QuantityValue;
    hardware_reference?: string;
    manufacturer_reference?: string;
    pressure_thrust_reference?: string;
    expansion_joint_source_reference?: string;
  };
  modifiers?: {
    sif_user_value?: QuantityValue;
    branch_header_sif_user_value?: QuantityValue;
    branch_branch_sif_user_value?: QuantityValue;
    flexibility_factor_user_value?: QuantityValue;
    /** T4-U4b: a realized bend's directional SIF pair (both or neither, with source_reference). */
    sif_in_plane_user_value?: QuantityValue;
    sif_out_of_plane_user_value?: QuantityValue;
    stiffness_scaling_user_value?: QuantityValue;
    linear_stiffness_user_value?: QuantityValue;
    rotational_stiffness_user_value?: QuantityValue;
    axial_stiffness_user_value?: QuantityValue;
    lateral_stiffness_user_value?: QuantityValue;
    angular_stiffness_user_value?: QuantityValue;
    torsional_stiffness_user_value?: QuantityValue;
    source_reference?: string;
  };
  mechanics_interface?: {
    solver_consumption?: string;
    rule_check_consumption?: string;
  };
  completeness?: Array<{
    finding_id?: string;
    status: string;
    diagnostic_code: string;
    missing_field_kinds?: string[];
  }>;
};

/** User-entered seismic static-equivalent generation inputs, mirroring the
 * preview-engine input surface (`core/product_physics`
 * `SeismicGenerationInput`). All slots optional and user-entered; absence is
 * absence, not zero. */
export type SeismicEquivalentStaticGenerationInput = {
  gravity_acceleration?: QuantityValue;
  g_factor_x?: QuantityValue;
  g_factor_y?: QuantityValue;
  g_factor_z?: QuantityValue;
};

/** User-entered wind static-equivalent generation inputs, mirroring the
 * preview-engine input surface (`core/product_physics`
 * `WindGenerationInput`). `direction` is a global axis token
 * (`global_x` | `global_y` | `global_z`); `exposed_pipe_refs` are
 * user-marked exposed spans by pipe id. */
export type WindEquivalentStaticGenerationInput = {
  pressure?: QuantityValue;
  shape_factor?: QuantityValue;
  direction?: string;
  exposed_pipe_refs?: string[];
  exposed_spans?: Array<{ pipe_ref: string; start_fraction: QuantityValue; end_fraction: QuantityValue }>;
};

/** User-entered static-equivalent occasional-load generation inputs
 * (DEC-068 item 2), mirroring `core/product_physics`
 * `EquivalentStaticGenerationInput`. */
export type EquivalentStaticGenerationInput = {
  seismic?: SeismicEquivalentStaticGenerationInput;
  wind?: WindEquivalentStaticGenerationInput;
  provenance?: string;
};

export type PressureRegionInput = {
  id: string;
  member_pipe_ids: string[];
  /** Defined only in model 0.9.0; old documents never author this member. */
  member_connector_ids?: string[];
  pressure_basis: string;
  pressure: QuantityValue;
  terminals: Array<{
    node_ref: string;
    closure_transfer: "transfers_to_wall" | "separately_supported_or_compensated";
    provenance: string;
  }>;
  provenance: string;
};

/* ---------------------------------------------------------------------------
 * Load/reference-state namespace, model 0.4.0 (T1). Shapes of record:
 * core/product_physics/src/case_state/input.rs (closed, tagged DTOs) and
 * schemas/load_reference_state.schema.json. Every union is tagged by its
 * `kind` (or `definition`) discriminant. A key that Rust reads as
 * `Authored<T>` or `Option<T>` is `?: T | null` here: absent and explicit null
 * are different authored facts and both are carried unchanged. The desktop
 * never projects these records: models and results pass through session state,
 * persistence, IPC and the browser-fixture path as whole JSON values.
 * ------------------------------------------------------------------------ */
/** Closed quantity: exactly `value` and `unit` in this namespace. */
export type LoadStateQuantity = { value: number; unit: string };
export type GeometryRefInput = { kind: "authored_model_geometry" };
export type ReferenceBasisInput =
  | { kind: "temperature_reference"; installation_temperature: LoadStateQuantity }
  | { kind: "direct_strain_reference" };
/** Absence of fit is the explicit `none` selection, never an inferred default. */
export type FitReferenceInput =
  | { kind: "none" }
  | { kind: "natural_length_change"; length_change: LoadStateQuantity }
  | { kind: "fit_strain"; strain: LoadStateQuantity };
export type MemberReferenceInput = {
  pipe_ref: string;
  basis: ReferenceBasisInput;
  fit: FitReferenceInput;
  provenance: string;
};
/** Model-level reference configuration: the stress-free installed state. */
export type ReferenceConfigurationInput = {
  id: string;
  label?: string | null;
  geometry_ref: GeometryRefInput;
  member_references: MemberReferenceInput[];
  provenance: string;
};
export type CoefficientPointInput = { temperature: LoadStateQuantity; coefficient: LoadStateQuantity };
export type DilationPointInput = { temperature: LoadStateQuantity; dilation: LoadStateQuantity };
export type SecantDataInput =
  | { kind: "constant"; coefficient: LoadStateQuantity }
  | { kind: "table"; interpolation: "linear_coefficient"; points: CoefficientPointInput[] };
export type DilationDataInput = { kind: "table"; interpolation: "linear_dilation"; points: DilationPointInput[] };
export type CoefficientTableInput = { kind: "table"; interpolation: "linear_coefficient"; points: CoefficientPointInput[] };
/** User-owned expansion definition carried by its material record. */
export type ExpansionLawInput =
  | { definition: "engineering_secant"; id: string; datum_temperature: LoadStateQuantity; data: SecantDataInput; provenance: string }
  | { definition: "engineering_dilation"; id: string; datum_temperature: LoadStateQuantity; data: DilationDataInput; provenance: string }
  | { definition: "differential_per_datum_length"; id: string; datum_temperature: LoadStateQuantity; data: CoefficientTableInput; provenance: string }
  | { definition: "logarithmic_per_current_length"; id: string; datum_temperature: LoadStateQuantity; data: CoefficientTableInput; provenance: string };
export type MaterialSelectionInput =
  | { kind: "explicit_base_properties"; material_ref: string; applicability_reference: string }
  | { kind: "exact_point"; material_ref: string; point_ref: string }
  | { kind: "temperature_interpolation"; material_ref: string; temperature: LoadStateQuantity; interpolation: "piecewise_linear"; extrapolation: "forbidden" };
export type ThermalStateInput =
  | { kind: "unchanged_reference"; provenance: string }
  | { kind: "explicit_interval_strain"; strain: LoadStateQuantity; interval_reference: string; provenance: string }
  | { kind: "constant_alpha_interval"; coefficient: LoadStateQuantity; temperature_change: LoadStateQuantity; coefficient_meaning: "engineering_interval"; provenance: string }
  | { kind: "free_length_state"; expansion_law_ref: string };
export type AnalysisBasisOverrideInput = { reason: string; provenance: string };
export type ElementStateInput = {
  pipe_ref: string;
  /** Actual physical temperature; never inferred from a property point. */
  operating_temperature?: LoadStateQuantity | null;
  material_selection: MaterialSelectionInput;
  thermal_state: ThermalStateInput;
  analysis_basis_override?: AnalysisBasisOverrideInput | null;
  /** Reviewed M21 mass-state seam; parsed so it can be refused explicitly. */
  mass_state_ref?: string | null;
};
export type PositionSourceInput =
  | { kind: "entered"; value: LoadStateQuantity }
  | { kind: "predecessor_value"; case_ref: string; state_hash: string; support_ref: string; dof: string };
export type LockedComponentInput = { dof: string; position_source: PositionSourceInput };
export type ParticipationInput =
  | { kind: "active_model_device" }
  | { kind: "inactive" }
  | { kind: "locked_equivalent_support"; components: LockedComponentInput[] };
export type MotionInput = { dof: string; value: LoadStateQuantity; meaning: "absolute_reference_displacement" };
export type DeviceReferenceInput =
  | { kind: "force_at_reference"; reference_position: LoadStateQuantity; force: LoadStateQuantity }
  | { kind: "unloaded_reference"; reference_position: LoadStateQuantity };
export type SupportStateInput = {
  support_ref: string;
  participation: ParticipationInput;
  boundary_motion?: MotionInput[] | null;
  base_motion?: MotionInput[] | null;
  device_reference?: DeviceReferenceInput | null;
};
/** Complete inclusion entry for one stored ordinary primitive. */
export type LoadSourceInput = { source_ref: string; factor: number };
export type HistoryInput = { kind: "independent_equilibrium" };
/** Case-owned resolved-state request (`openpipestress.load_reference_state/1.0.0`). */
export type AnalysisStateInput = {
  contract: string;
  reference_configuration_ref: string;
  element_states: ElementStateInput[];
  support_states: SupportStateInput[];
  load_sources: LoadSourceInput[];
  history: HistoryInput;
  provenance: string;
};

/* Published result evidence: the `load_reference_states` records of a pressure-2 or
 * pressure-source-1 statement whose model carries the load/reference-state group
 * (schemas/load_reference_state.schema.json LoadReferenceStateRecord). Readers: the
 * Rust pressure-2 and pressure-source-1 readers, through
 * features/results/resultReader.ts. */
export type LoadReferenceConsumedMaterialPoint = { point_id: string; temperature_k: number | null; E_pa: number; nu: number; retained_G_ignored: boolean };
export type LoadReferenceLawSegment = { use: "interpolation_sample" | "integration_interval"; lower_index: number; upper_index: number; start_k: number; end_k: number };
export type LoadReferenceMember = {
  pipe_id: string;
  material_id: string;
  material_selection_kind: "explicit_base_properties" | "exact_point" | "temperature_interpolation";
  consumed_material_points: LoadReferenceConsumedMaterialPoint[];
  interpolation_fraction: number | null;
  applicability_reference: string | null;
  analysis_basis_override: AnalysisBasisOverrideInput | null;
  selected_E_pa: number;
  selected_nu: number;
  derived_G_pa: number;
  G_basis: string;
  retained_G_ignored: boolean;
  operating_temperature_k: number | null;
  material_selection_temperature_k: number | null;
  reference_basis: "temperature_reference" | "direct_strain_reference";
  installation_temperature_k: number | null;
  thermal_definition: string;
  expansion_law_id: string | null;
  coefficient_datum_k: number | null;
  consumed_law_point_indices: number[];
  consumed_law_segments: LoadReferenceLawSegment[];
  consulted_law_point_indices: number[];
  consulted_law_segments: LoadReferenceLawSegment[];
  installation_datum_stretch: number | null;
  operating_datum_stretch: number | null;
  thermal_strain: number;
  thermal_stretch: number;
  fit_strain: number;
  fit_stretch: number;
  total_eigenstrain: number;
  eigenstrain_composition: string;
  fit_kind: "none" | "natural_length_change" | "fit_strain";
  fit_input: { length_change_m: number } | { strain: number } | null;
  reference_length_m: number;
};
export type LoadReferenceSupportComponent = {
  support_id: string; node_id: string; dof: "UX" | "UY" | "UZ" | "RX" | "RY" | "RZ"; global_dof: number;
  prescribed_value: number; unit: "m" | "rad"; meaning: "absolute_reference_displacement";
} & (
  // each law with its required source (schemas/load_reference_state.schema.json).
  | { law_kind: "rigid_prescribed" | "nonlinear_ground"; physical_state_source: "support_state.boundary_motion" }
  | { law_kind: "spring_base"; physical_state_source: "support_state.base_motion" }
);
export type LoadReferenceContribution =
  | { source_id: string; owner_kind: "stored_primitive"; classification: "ordinary_applied"; factor: number; category: string; dimension: string; authored_normalized_magnitude: number; applied_magnitude: number }
  | { source_id: string; owner_kind: "resolved_member_state"; classification: "eigenstrain"; consumed_input_refs: string[]; value: number }
  | { source_id: string; owner_kind: "support_state"; classification: "prescribed_boundary" | "nonlinear_ground_motion" | "spring_base_motion"; value: number }
  | { source_id: string; owner_kind: "pressure_region"; classification: "pressure_eigen_and_closure"; factor: null }
  | { source_id: string; owner_kind: "generated_equivalent_static"; classification: "generated_applied"; factor: 1; generation_kind: "seismic" | "wind" };
export type LoadReferenceExcludedSource = { source_id: string; owner_kind: "stored_primitive"; classification: "excluded"; category: string; reason: string };
export type LoadReferenceStateRecord = {
  load_case_id: string;
  contract: "openpipestress.load_reference_state/1.0.0";
  profile: "resolved_straight_load_state_v1";
  reference_configuration_id: string;
  provenance: string;
  reference_geometry: { kind: "authored_model_geometry"; projection_sha256: string };
  history: { kind: "independent_equilibrium" };
  solve: { requested_mode: "sparse_interactive" | "dense_scrutiny"; recovery_method: string; boundary: string; eigenload: string };
  source_recovery: { status: "not_joined"; code: "LOAD_STATE_SOURCE_RECOVERY_NOT_JOINED" } | { status: "selected"; method: "retained_source_blocks_exact_v1" };
  members: LoadReferenceMember[];
  support_components: LoadReferenceSupportComponent[];
  contributions: LoadReferenceContribution[];
  excluded_sources: LoadReferenceExcludedSource[];
};
/** The exact evidence namespace of a load/reference-state statement: pressure-2's
 * (schemas/results_pressure_3.v0.3.schema.json PressureContractEvidence) or
 * pressure-source-1's (schemas/physics_source_recovery.schema.json
 * pressure_source_resolved_evidence), each with its `load_reference_states`. */
export type LoadStateContractEvidence = {
  pressure: Array<Record<string, unknown>>;
  connector: Array<Record<string, unknown>>;
  exact_cases: Array<Record<string, unknown>>;
  load_reference_states: LoadReferenceStateRecord[];
};

/** R-6/R-7 S-K1: a support's global direction (x, y, z), stored exactly as authored. The one
 * type for the record member, the creation form's entry and the support load summary. */
export type SupportDirection = { x: number; y: number; z: number };

export type PreviewModel = {
  pressure_contract?: { version: string; mode: string; shear_model?: "euler_bernoulli" | "timoshenko_annulus_energy_v1" };
  schema_version: string;
  document_kind: string;
  data_boundary: Record<string, string>;
  project: ModelAnnotations & {
    id: string;
    name: string;
    description: string;
    units: Record<string, string>;
  };
  analysis_status: {
    mechanics: string;
    rule_check: string;
    professional_acceptance: string;
  };
  materials?: Array<ModelAnnotations & {
    provenance_record?: ProvenanceRecord;
    id: string;
    label: string;
    elastic_modulus: { value: number; unit: string };
    shear_modulus?: { value: number; unit: string };
    constitutive_basis?: string;
    poisson_ratio?: QuantityValue;
    thermal_expansion_coefficient?: { value: number; unit: string };
    temperature_points?: Array<{
      id: string;
      temperature?: QuantityValue;
      elastic_modulus?: QuantityValue;
      shear_modulus?: QuantityValue;
      poisson_ratio?: QuantityValue;
      thermal_expansion_coefficient?: QuantityValue;
      provenance?: string;
    }>;
    /** Model 0.4.0: user-owned expansion laws of this material. */
    expansion_laws?: ExpansionLawInput[] | null;
    provenance: string;
  }>;
  sections?: Array<ModelAnnotations & {
    provenance_record?: ProvenanceRecord;
    id: string;
    name: string;
    section_type: "pipe" | "rigid" | "custom" | "TBD" | string;
    properties: {
      outside_diameter?: { value: number; unit: string };
      wall_thickness?: { value: number; unit: string };
      [key: string]: { value: number; unit: string } | undefined;
    };
    provenance: string | Record<string, unknown>;
  }>;
  nodes: Array<ModelAnnotations & {
    id: string;
    label: string;
    position: Vec3;
    provenance: string;
  }>;
  pipe_segments: Array<ModelAnnotations & {
    id: string;
    label: string;
    from: string;
    to: string;
    /** Per-span section quantities. Besides `outside_diameter` and
     * `wall_thickness`, the record carries optional user-entered slots from
     * the preview-engine input surface (`core/product_physics`
     * `PipeSectionInput`), including `corrosion_allowance` (required explicitly
     * for an exact pressure solve, with no zero default) and `mill_tolerance` — the user-entered
     * absolute mill-tolerance thickness reduction (length). Absence means no
     * reduction; absence is not a default value of zero. */
    section: Record<string, { value: number; unit: string }>;
    section_ref?: string;
    material: string;
    y_reference?: Vec3;
    /** Model document 0.9.0: the one operating-condition set this pipe carries, by id.
     * Absent means none; it is written only by `assign_condition_set`. */
    condition_set_ref?: string;
    provenance: string;
  }>;
  supports: Array<ModelAnnotations & {
    provenance_record?: ProvenanceRecord;
    boundary_association?: {
      boundary_id: string;
      kind: "equipment" | "equipment_nozzle";
      equipment_reference: string;
      nozzle_reference?: string;
      coordinate_system: "global";
    };
    nonlinear?: {
      behavior: string;
      dof: string;
      initial_state?: string;
      active_when?: string;
      contact_when?: string;
      closes_when?: string;
      gap?: QuantityValue;
      friction_coefficient?: QuantityValue;
      normal_reaction?: QuantityValue;
      normal_reaction_source?: { support_ref: string; dof: string };
    };
    id: string;
    label: string;
    node: string;
    family?: string;
    restraints: string[];
    /** R-6/R-7 S-K1: a global direction, stored exactly as authored (never normalized).
     * Written only by `create_support`; no edit/remove path exists yet. */
    direction?: SupportDirection;
    stiffness?: {
      dof: string;
      value: QuantityValue;
    };
    hanger?: {
      hanger_type?: string;
      stiffness?: {
        dof: string;
        value: QuantityValue;
      };
      installed_load?: QuantityValue;
      cold_load?: QuantityValue;
      hot_load?: QuantityValue;
      constant_load?: QuantityValue;
      travel_range?: QuantityValue;
      movement_limit?: QuantityValue;
      manufacturer_reference?: string;
      source_reference?: string;
      load_side_review_reference?: string;
      mechanics_consumption?: string;
    };
    properties?: {
      linear_stiffness?: { value: number; unit: string };
      [key: string]: { value: number; unit: string } | undefined;
    };
    provenance: string;
  }>;
  components: PreviewComponent[];
  load_cases: Array<ModelAnnotations & {
    id: string;
    label: string;
    kind: string;
    status: string;
    provenance: string;
    primitive_loads?: Array<Record<string, unknown>>;
    pressure_regions?: PressureRegionInput[];
    /** Optional exact user-entered modulus basis (DEC-068 item 1). */
    modulus_basis_ref?: string;
    /** Optional DEC-077 solve temperature for bounded E/alpha interpolation. */
    modulus_basis_temperature?: QuantityValue;
    /** Optional user-entered static-equivalent occasional-load generation
     * inputs (DEC-068 item 2). Starts absent; every value is user-entered;
     * no code coefficient, catalog value, or physical-constant default. */
    equivalent_static?: EquivalentStaticGenerationInput;
    /** Model 0.4.0: the case-owned resolved-state request. */
    analysis_state?: AnalysisStateInput | null;
    /** Model document 0.9.0: the case's use of its pipes' condition sets. */
    condition_use?: ConditionUse;
    /** DEL-05-01 REQ-014: the case is a hydrostatic test, on a document with a pressure
     * contract only. Absent means an ordinary case. */
    test_condition?: TestCondition;
  }>;
  combinations?: Array<ModelAnnotations & {
    id: string;
    label: string;
    /** Closed basis set mirroring core/loads/load_case_algebra vocabulary:
     * "mechanics" | "result_state_subtraction" | "range_envelope", and (model
     * document 0.9.0) "absolute_sum" | "srss". */
    basis: string;
    /** Model document 0.9.0: optional; a term names exactly one operand,
     * a load case or a combination. A subtraction or range envelope may omit
     * `terms`, and the desktop keeps it absent. */
    terms?: Array<{ load_case: string; combination?: never; factor: number } | { combination: string; load_case?: never; factor: number }>;
    /** A load case or (model document 0.9.0) a combination. */
    minuend_id?: string;
    subtrahend_id?: string;
    operand_ids?: string[];
    mode?: string;
    /** Model document 0.9.0, carried as stored. */
    difference_basis?: string;
    subtrahend_support_state?: string;
    provenance: string;
  }>;
  diagnostics: Diagnostic[];
  /** Model 0.4.0: reference configurations (stress-free installed states). */
  reference_configurations?: ReferenceConfigurationInput[] | null;
  /** Model 0.7.0: model-data slots the solve does not read. Absent means none. */
  lines?: ModelLine[];
  unresolved_assumptions?: ModelAssumption[];
  constraints?: ModelConstraint[];
  equipment_interfaces?: EquipmentInterfaceRecord[];
  rule_pack_refs?: RulePackReference[];
  /** Model 0.7.0: model-level settings; absent members take their defaults. */
  model_settings?: ModelSettings;
  /** Model document 0.9.0: operating-condition sets. Absent means none. */
  condition_sets?: ConditionSet[];
};

/** Model document 0.9.0: a keyed operating
 * condition of a set. Every member but `key` is optional; nothing is defaulted. */
export type OperatingCondition = {
  key: string;
  label?: string;
  /** Absolute temperature. */
  temperature?: QuantityValue;
  /** Internal differential pressure; no pressure-free solve reads it. */
  pressure?: QuantityValue;
  /** Read only as a hydrostatic test case's contents, on the exact route (DEL-05-01 REQ-014). */
  contents_density?: QuantityValue;
};
/** Design and peak values; read by no solve in 0.9.0. */
export type ConditionValues = { temperature?: QuantityValue; pressure?: QuantityValue };
export type ConditionDirection = "global_x" | "global_y" | "global_z";
export type AddedWeight = { magnitude: QuantityValue; direction: ConditionDirection };
export type ConditionExposure = { wind?: boolean; snow_ice?: boolean; wave?: boolean };
export type ConditionSet = ModelAnnotations & {
  id: string;
  label?: string;
  conditions?: OperatingCondition[];
  installation_temperature?: QuantityValue;
  design?: ConditionValues;
  peak?: ConditionValues;
  added_weight?: AddedWeight;
  exposure?: ConditionExposure;
  provenance: string;
};
/** DEL-05-01 REQ-014: a load case's hydrostatic test condition. Both members are the
 * person's entry; neither is defaulted. */
export type TestCondition = {
  kind: "hydrostatic";
  held_supports: "springs_and_constant_effort" | "none";
};

/** A case's condition use: at least one member; `true`-only members are absent when unused. */
export type ConditionUse = {
  temperature?: string;
  pressure?: string;
  contents_density?: string;
  added_weight?: true;
  wind_exposure?: true;
};

/** `model_settings`: a closed record. `node_proximity_tolerance` is the near-duplicate node
 * tolerance, a length quantity; absent means 5 mm. `shear_model` (model document 0.8.0) is the
 * pressure-free document's beam theory, absent meaning Euler–Bernoulli, or
 * `timoshenko_annulus_energy_v1`; it is refused beside a
 * pressure contract. `pressure_elongation` (model document 0.9.0; DEL-04-07)
 * names the operating load cases of a pressure document in
 * which pressure elongation applies; absent means off in every case, and the desktop never
 * writes an empty record.
 * The desktop never writes a default. */
export type ModelSettings = {
  node_proximity_tolerance?: QuantityValue;
  shear_model?: string;
  pressure_elongation?: PressureElongationSetting;
};

/** `model_settings.pressure_elongation`: a closed record; `operating_load_cases` is required,
 * non-empty, and holds unique ids of the document's own load cases. */
export type PressureElongationSetting = {
  operating_load_cases: string[];
};

export type Diagnostic = {
  id?: string;
  code: string;
  diagnostic_class?: string;
  class?: string;
  severity: "info" | "warning" | "error" | "blocking";
  message: string;
  remediation?: string;
  source?: string;
  affected_refs?: string[];
  provenance?: string | Record<string, unknown>;
};

export type KnowledgeRecord = {
  id: string;
  kind: string;
  title: string;
  summary: string;
  affected_refs: string[];
  provenance: string;
  status: string;
};

export type DesignKnowledge = {
  schema_version: string;
  document_kind: string;
  knowledge_set_id: string;
  model_ref: string;
  records: KnowledgeRecord[];
  diagnostics: Diagnostic[];
};

export type NumericalQualityStatus = "not_assessed" | "checks_passed" | "sensitive" | "unresolved" | "failed";
export type NumericalQuality = {
  value_representation: "finite_binary64";
  publication_quantization: "none";
  integrity_policy: "M03-INTEGRITY-v1";
  status: NumericalQualityStatus;
  cases: Array<{
    basis_ref: ResultBasisRef;
    structural_status: "passive_model_basis" | "physical_mechanism_witnessed" | "negative_energy_witnessed" | "numerically_unresolved";
    solve_quality: NumericalQualityStatus;
    model_matrix_fidelity: "represented_equations_retained" | "assembly_loss_detected" | "assembly_uncertainty" | "not_assessed";
    accuracy_evidence: "not_claimed" | "reference_verified" | "unresolved";
    evidence_refs: string[];
  }>;
};
/** A per-basis stress headline (`LocatedQuantity`). */
export type SectionBasisHeadline = {
  value: number;
  unit: string;
  location_ref: string;
  result_ref: string;
};
export type MechanicsResult = {
  contract_evidence?: Record<string, unknown>;
  /** Preserved producer receipt; eligibility requires independently captured invocation. */
  source_block_recovery?: unknown;
  /** U6d: the F2a successor's retained-precision receipt (retained_precision_mp_v2),
   * carried whole and checked only by the accepted reader; never present on another identity. */
  retained_precision?: unknown;
  producer?: { component_name: string; component_version: string; semantic_contract_id: string };
  numerical_quality?: NumericalQuality;
  formulation_basis?: { profile_id: string; limitations: string[] };
  schema_version: string;
  document_kind: string;
  run_id: string;
  model_ref: string;
  status: {
    mechanics: string;
    rule_check: string;
    professional_acceptance: string;
  };
  summary: Record<string, unknown> & {
    max_displacement?: {
      value: number;
      unit: string;
      location_ref: string;
      result_ref: string;
    } | null;
    max_open_formula_stress?: {
      value: number;
      unit: string;
      location_ref: string;
      result_ref: string;
    } | null;
    /** T4-U6 (D-5): on an exact-contract result each section basis has its own headline,
     * bound to a maximum row of that basis, or null when its coverage is incomplete
     * (`max_open_formula_stress` is then null: no governing basis is chosen). Both keys
     * are absent on pressure-free results. Shown in the session view only. */
    max_open_formula_stress_nominal_section?: SectionBasisHeadline | null;
    max_open_formula_stress_reduced_section?: SectionBasisHeadline | null;
  };
  results: Array<{
    id: string;
    kind: string;
    value: number;
    unit: string;
    dimension?: CanonicalResultDimension;
    entity_ref: string;
    basis_ref?: ResultBasisRef;
    source_result_refs?: string[];
    /** U6d: the W1 method token on each row of a selected successor case (C1 G6). */
    recovery_method?: string;
    metadata?: {
      component: string;
      coordinate_system: string;
      location: string;
      basis: string;
      sign_convention: string;
    };
    /** W-15 slice d: present only on a component body's stress
     * row; the row is a stress of the mapped pipe section, a reference section, not of
     * the body. */
    component_body?: ComponentBodyRecord;
  }>;
  diagnostics: Diagnostic[];
};

/** W-15 slice d: the closed reference-section record of a component body's row. */
export type ComponentBodyRecord = {
  component_ref: string;
  stiffness_scale: number;
  section_role: "reference_pipe_section";
};

export type CanonicalResultDimension =
  | "dimensionless"
  | "length"
  | "angle"
  | "force"
  | "moment"
  | "stress"
  | "area"
  | "section_modulus"
  | "second_moment_area"
  | "ratio"
  | "time"
  | "temperature"
  | "pressure"
  | "linear_stiffness"
  | "rotational_stiffness";

export type ResultBasisRef = {
  ref_type: "load_case" | "combination" | string;
  ref_id: string;
};

export type SelectedReviewTarget =
  | { target_type: "result"; id: string }
  | { target_type: "diagnostic"; id: string }
  | { target_type: "model_entity"; id: string };

export type ResultInterpretation = {
  result_id: string;
  family: string;
  entity_ref: string;
  value_label: string;
  component: string;
  coordinate_system: string;
  location: string;
  recovery_basis: string;
  sign_convention: string;
  source_result_refs: string[];
  linked_diagnostics: Diagnostic[];
  linked_knowledge: KnowledgeRecord[];
  source_run: {
    run_id: string;
    model_ref: string;
    audit_ref: string;
    result_hash_count: number;
    envelope_hash_available: boolean;
  };
  endpoint_pair?: {
    entity_ref: string;
    component: string;
    coordinate_system: string;
    recovery_basis: string;
    values: Array<{
      result_id: string;
      location: string;
      value_label: string;
      sign_convention: string;
    }>;
  };
  professional_boundary: string;
};

export type DiagnosticInterpretation = {
  diagnostic_id: string;
  code: string;
  diagnostic_class: string;
  severity: Diagnostic["severity"];
  source: string;
  message: string;
  remediation: string;
  provenance: string;
  affected_refs: string[];
  linked_results: Array<{
    id: string;
    kind: string;
    entity_ref: string;
    value_label: string;
    unit: string;
    unit_source: "result_envelope";
  }>;
  linked_knowledge: KnowledgeRecord[];
  review_explanation: string;
  professional_boundary: string;
};

export type MechanicsGap = {
  id: string;
  capability: string;
  status: "implemented" | "deferred" | "not_implemented" | "requires_private_inputs";
  review_note: string;
};

export type ObjectRef = {
  object_type: string;
  ref: string;
};

export type AnalysisRunEnvelope = {
  schema_version: string;
  deliverable_id: "DEL-14-02";
  package_id: "PKG-14";
  scope_item: string;
  objectives: string[];
  run_contract_status: Record<string, string>;
  analysis_run: {
    /** Retained method evidence, never a live invocation credential. */
    source_block_recovery?: unknown;
    /** U6d: the successor's complete receipt, copied whole and checked for equality (C1:162). */
    retained_precision?: unknown;
    contract_evidence?: Record<string, unknown>;
    run_id: string;
    run_name: string;
    run_kind: string;
    created_at?: string | null;
    model_state_ref: ObjectRef;
    solver_version?: { solver_name: string; solver_version: string; build_ref: ObjectRef };
    settings_ref?: ObjectRef;
    unit_system_ref?: ObjectRef;
    load_basis_refs: ObjectRef[];
    diagnostics?: Array<{ source_annotation: Record<string, unknown> }>;
    rule_pack_refs?: ObjectRef[];
    library_refs?: ObjectRef[];
    result_refs: Array<{
      result_ref: ObjectRef;
      result_family: string | null;
      source_dimension: CanonicalResultDimension | null;
      source_row_index?: number;
      category?: string;
      semantic_contract?: { id: string; sha256: string; signature_id: string | null };
      interpretation?: { status: string; findings: string[] };
      source_annotation?: Record<string, unknown>;
      provenance?: Record<string, unknown>;
      hash_refs: Array<{
        algorithm: "sha256";
        canonicalization: string;
        payload_ref: ObjectRef;
        payload_scope: string;
        value: string;
      }>;
      privacy_classification: string;
    }>;
    hashes: Array<{
      algorithm: "sha256";
      canonicalization: string;
      payload_ref: ObjectRef;
      payload_scope: string;
      value: string;
    }>;
    analysis_status: string[];
    reproducibility: {
      input_manifest_refs: ObjectRef[];
      input_manifest_hashes: Array<{
        algorithm: "sha256";
        canonicalization: "rfc8785_jcs";
        payload_ref: ObjectRef;
        payload_scope: "input_manifest";
        value: string;
      }>;
      determinism_notes: string[];
      unresolved_tbd: string[];
      semantic_contract?: { id: string; sha256: string };
    };
    immutability_policy: {
      run_record_is_read_only: boolean;
      mutation_policy: string;
      new_run_required_for_change?: boolean;
      new_mechanics_run_required_for_record_revision?: boolean;
      record_revision_identity?: "analysis_run_record_sha256";
      hash_invalidates_external_acceptance: boolean;
    };
    professional_boundary: Record<string, boolean>;
    provenance?: Record<string, unknown>;
  };
};

export type SolveJobEvent = {
  event_id: string;
  state: "not_started" | "queued" | "running" | "cancelling" | "cancelled" | "completed" | "failed" | "refused";
  message: string;
  result_available: boolean;
  diagnostic_count: number;
  result_row_count: number;
  analysis_status: string[];
};

export type SolveJobAuditState = {
  job_id: string;
  state: SolveJobEvent["state"];
  progress_basis: string;
  percentages_synthesized: false;
  backend_percent_stream_available: false;
  cancellation_requested: boolean;
  cancellation_status: string;
  backend_job_seam: SolveJobBackendSeam;
  backend_job_id: string | null;
  backend_cancellation_token: string;
  /** The cancellation scope the native host reported for this job; null without a backend job. */
  backend_cancellation_scope: string | null;
  events: SolveJobEvent[];
  error_message: string | null;
  /** The native memory ledger's grant and verdicts for this job (DEL-04-07). */
  resource: SolveJobResourceRecord;
};

/** A typed native resource refusal (DEL-04-07 memory-budget decision). */
export type ResourceRefusal =
  | { kind: "capacity_unknown" }
  | { kind: "headroom_unknown" }
  | { kind: "headroom_stale"; age_ms: number }
  | { kind: "headroom_insufficient"; required_bytes: number; available_bytes: number }
  | { kind: "pressure_unknown" }
  | { kind: "pressure_elevated"; level: "warning" | "critical" }
  | { kind: "pool_exhausted"; requested_bytes: number; reserved_bytes: number; pool_bytes: number }
  | { kind: "budget_exceeds_pool"; budget_bytes: number; pool_bytes: number }
  | { kind: "pool_above_capacity"; pool_bytes: number; capacity_bytes: number }
  | { kind: "pool_above_recommended_unacknowledged"; pool_bytes: number; recommended_bytes: number }
  | { kind: "ingress_exceeds_budget"; required_bytes: number; budget_bytes: number }
  | { kind: "ingress_invalid"; reason: string }
  | { kind: "queue_full"; queued: number; limit: number }
  | { kind: "retention_full"; retained: number; limit: number }
  | { kind: "custody_full"; delivered: number; limit: number }
  /** The ordinary solve worker needed more than the per-invocation budget caps it at. */
  | { kind: "worker_cap_exceeded"; cap_bytes: number; requested_bytes: number }
  /** The worker's grant could not grow while it ran; `cause` is the pool's verdict on that growth. */
  | { kind: "worker_growth_refused"; granted_bytes: number; requested_bytes: number; cause: ResourceRefusal }
  /** The solve's measured footprint does not fit the per-invocation budget (at a growth or at the result). */
  | { kind: "worker_footprint_exceeded"; grant_bytes: number; footprint_bytes: number }
  /** A queue reason: the bound on concurrently running solve worker processes is reached. */
  | { kind: "worker_limit_reached"; running: number; limit: number };

/** The resources the native host granted one solve job, recorded in its
 * solve-job audit record (never in the model document or the analysis run).
 * The per-invocation budget bounds the request intake and each ordinary solve's
 * worker process: the worker's grant grows on demand in pool admissions, up to
 * the budget, and a solve needing more is refused. `worker_grant_bytes` is the
 * current grant and `worker_peak_grant_bytes` the largest it reached (null
 * before the worker holds one). */
export type SolveResourceGrant = {
  invocation_budget_bytes: number;
  pool_bytes: number;
  route_pricing: "ordinary_worker_capped";
  ingress_reserved_bytes: number;
  worker_grant_bytes: number | null;
  worker_peak_grant_bytes: number | null;
  /** The largest footprint measured for the worker (null before one is measured).
   * It can briefly exceed the peak grant between growth exchanges. */
  worker_peak_footprint_bytes: number | null;
};

export type MemoryPressureLevel = "normal" | "warning" | "critical" | "unknown";

/** The native memory pool as reported by `get_memory_pool_status`. */
export type PoolStatus = {
  capacity_bytes: number | null;
  recommended_pool_bytes: number | null;
  pool_bytes: number;
  pool_above_recommended: boolean;
  invocation_budget_bytes: number;
  /** The default per-invocation budget (12 GiB). */
  default_invocation_budget_bytes: number;
  /** The largest per-invocation budget that can be selected (the pool size). */
  max_invocation_budget_bytes: number;
  reserved_bytes: number;
  reserved_by_purpose: { ingress: number; worker: number; result: number; custody: number };
  /** Ordinary solve worker processes currently running. */
  running_workers: number;
  /** Bounds the native host reports; `max_running_workers` bounds concurrent solve worker processes. */
  limits: { max_running_workers: number };
  queued_jobs: number;
  running_jobs: number;
  retained_results: number;
  webview_custody_results: number;
  headroom: { available_bytes: number | null; pressure: MemoryPressureLevel; sample_age_ms: number | null };
  ordinary_route_pricing: "worker_capped";
  last_refusal: ResourceRefusal | null;
};

/** The solve job's resource record: the budget and pool the native host
 * granted (or reported with a refusal), the route pricing, the worker's current
 * and peak grant, the latest queue reason and any typed refusal. Budget policy
 * is never part of the model. */
export type SolveJobResourceRecord = {
  source: "not_reported" | "native_job_receipt" | "native_refusal_pool_status";
  invocation_budget_bytes: number | null;
  pool_bytes: number | null;
  route_pricing: "ordinary_worker_capped" | null;
  ingress_reserved_bytes: number | null;
  /** The worker's current grant, as last reported; null when none was reported. */
  worker_grant_bytes: number | null;
  /** The largest grant the worker reached, as last reported; null when none was reported. */
  worker_peak_grant_bytes: number | null;
  /** The largest footprint measured for the worker, as last reported; null when none was reported. */
  worker_peak_footprint_bytes: number | null;
  queue_reason: ResourceRefusal | null;
  refusal: ResourceRefusal | null;
};

export type SolveJobBackendSeam =
  | "tauri_backend_job"
  | "browser_fixture_no_backend_job"
  | "no_job_started"
  | "restored_persisted_run_no_new_solve";

export type PreviewComparison = {
  schema_version: string;
  document_kind: "openpipestress.technical_preview.comparison";
  deliverable_id: "DEL-14-04";
  package_id: "PKG-14";
  scope_items: string[];
  objectives: string[];
  comparison_id: string;
  comparison_kind: "single_run_load_basis_review";
  left: ComparisonParticipant;
  right: ComparisonParticipant;
  summary: {
    comparable_result_pairs: number;
    unmatched_left_results: number;
    unmatched_right_results: number;
    mapping_basis: string;
    tolerance_status: "not_tolerance_checked";
    tolerance_profile_ref: "TBD";
  };
  unit_policy_evidence: ComparisonUnitPolicyEvidence;
  result_deltas: ComparisonDelta[];
  diagnostics: Diagnostic[];
  professional_boundary: Record<string, boolean>;
};

export type ComparisonUnitPolicyEvidence = {
  evidence_id: string;
  unit_system_ref: ObjectRef;
  storage_convention: "entered_units_preserved";
  comparison_unit_policy: string;
  matching_policy: string;
  matched_result_units: string[];
  unmatched_left_result_count: number;
  unmatched_right_result_count: number;
  conversion_policy: string;
  conversion_performed: false;
  tolerance_profile_ref: "TBD";
  tolerance_status: "not_tolerance_checked";
  decision_basis_refs: ObjectRef[];
  protected_content_included: false;
  private_payload_included: false;
};

export type ComparisonParticipant = {
  label: string;
  basis_ref: ObjectRef;
  model_state_ref: ObjectRef;
  analysis_run_ref: ObjectRef;
  result_count: number;
};

export type ComparisonDelta = {
  mapping_id: string;
  left_result_id: string;
  right_result_id: string;
  entity_ref: string;
  result_family: string;
  component: string;
  location: string;
  unit: string;
  left_value: number;
  right_value: number;
  raw_delta: number;
  absolute_delta: number;
  classification: "not_tolerance_checked";
  classification_basis: string;
};

export type AgentProposal = {
  schema_version: string;
  document_kind: string;
  proposal_id: string;
  prompt: string;
  operation: {
    operation_id: string;
    operation_kind: string;
    operation_status: string;
    affected_entity_ids: string[];
    changes: Array<{
      change_id: string;
      change_kind: string;
      target_ref: string;
      before: string;
      after: string;
    }>;
  };
  rationale: string;
  assumptions: string[];
  validation: Record<string, string>;
  audit_boundary: {
    requires_user_acceptance: boolean;
    mutates_accepted_model_state: boolean;
    acceptance_recorded_as_review_only: boolean;
  };
  professional_boundary: Record<string, boolean>;
};

export type EditorOperationObjectType =
  | "Model"
  | "Material"
  | "Section"
  | "Node"
  | "Element"
  | "Component"
  | "Support"
  | "Load"
  | "Combination"
  // the project singleton (tags, notes) and the model-data record families.
  | "Project"
  | "Line"
  | "Assumption"
  | "Constraint"
  | "EquipmentInterface"
  | "RulePackRef"
  // Model document 0.9.0 §11: operating-condition sets.
  | "ConditionSet";

export type EditorOperationSource = {
  source_ref: string;
  source_channel: "local_desktop_preview" | string;
  source_role: "gui_editor" | "viewport_editor" | string;
};

export type EditorOperationIntent = {
  queue_id?: string;
  operation_id: string;
  operation_kind: "create" | "connect" | "delete" | "insert" | "modify";
  operation_status: "proposed";
  author_type: "user" | "agent";
  source?: EditorOperationSource;
  target: {
    object_type: EditorOperationObjectType;
    ref: string;
  };
  change: {
    change_id: string;
    change_kind:
      | "set_field"
      | "update_load"
      | "update_support"
      | "create_node"
      | "delete_node"
      | "connect_pipe_run"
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
      | "delete_material"
      | "delete_section"
      | "delete_component"
      | "assign_section"
      | "detach_section"
      | "split_pipe_run"
      | "transform_pipe_run"
      | "reconnect_pipe_run"
      | "insert_bend_at_corner"
      | "delete_combination_term"
      | "insert_component_symbol"
      // model-data record operations.
      | "create_line"
      | "update_line"
      | "delete_line"
      | "create_assumption"
      | "update_assumption"
      | "delete_assumption"
      | "create_constraint"
      | "update_constraint"
      | "delete_constraint"
      | "create_equipment_interface"
      | "update_equipment_interface"
      | "delete_equipment_interface"
      | "add_rule_pack_ref"
      | "remove_rule_pack_ref"
      // W-17.
      | "apply_library_record"
      // Model settings.
      | "set_model_setting"
      | "clear_model_setting"
      // Project units.
      | "set_project_unit"
      // Model document 0.9.0 §11 (S3a): condition sets, pipe assignment and case use.
      | "create_condition_set"
      | "update_condition_set"
      | "delete_condition_set"
      | "assign_condition_set"
      | "set_load_case_condition_use"
      | "clear_load_case_condition_use"
      // DEL-05-01 REQ-014: a case's hydrostatic test condition.
      | "set_load_case_test_condition"
      | "clear_load_case_test_condition";
    field_label: string;
    field_path: string;
    before: string;
    after: string;
    unit: string;
    dimension: string;
    source_note: string;
  };
  validation: {
    schema_validation: string;
    constraint_validation: string;
    unit_validation: string;
    diff_preview_status: string;
    application_status: string;
  };
  audit_boundary: {
    mutation_route: "structured_operations_only";
    direct_model_mutation_allowed: false;
    requires_user_acceptance: true;
    mutates_accepted_model_state: false;
  };
  professional_boundary: {
    human_review_required: true;
    software_makes_compliance_claim: false;
    software_makes_certification_claim: false;
    software_makes_sealing_claim: false;
    software_makes_approval_claim: false;
    software_makes_authentication_claim: false;
  };
  rationale: string;
};

export type OperationOutcomeDiagnostic = {
  id: string;
  code: string;
  severity: "blocking" | "warning" | "info" | string;
  message: string;
  remediation: string;
  affected_refs: string[];
  source: string;
};

export type OperationDiffPreviewRow = {
  entity_ref: string;
  object_type: string;
  field_path: string;
  before: string;
  after: string;
  unit: string;
  dimension: string;
  change_kind: string;
};

export type OperationValidationStates = {
  schema_validation: string;
  reference_validation: string;
  unit_validation: string;
  before_state_validation: string;
  diff_preview_status: string;
  application_status: string;
};

export type OperationModelBasisEvidence = {
  claimed_model_hash: string;
  claimed_hash_canonicalization: string;
  backend_model_hash: string;
  backend_canonicalization: string;
  binding_status: string;
};

export type OperationAcceptanceRecord = {
  acceptance_basis: string;
  acceptance_is_professional_approval: boolean;
  persistence_status: string;
};

export type OperationOutcome = {
  schema_version: string;
  document_kind: string;
  deliverable_refs: string[];
  mode: "validate_only" | "apply";
  application_route: "tauri_backend_apply" | "local_wasm_engine";
  operation_id: string;
  change_id: string;
  operation_kind: string;
  change_kind: string;
  target_object_type: string;
  target_ref: string;
  validation: OperationValidationStates;
  diff_preview: OperationDiffPreviewRow[];
  diagnostics: OperationOutcomeDiagnostic[];
  model_basis: OperationModelBasisEvidence;
  input_model_unchanged: boolean;
  applied_model: PreviewModel | null;
  applied_model_backend_hash: string | null;
  acceptance: OperationAcceptanceRecord;
  audit_boundary: Record<string, unknown>;
  professional_boundary: Record<string, boolean>;
};

export type AppliedOperationReceipt = {
  receipt_id: string;
  sequence: number;
  operation_id: string;
  change_id: string;
  target_object_type: string;
  target_ref: string;
  field_path: string;
  before: string;
  after: string;
  application_route: OperationOutcome["application_route"];
  applied_model_hash: string;
  acceptance: OperationAcceptanceRecord;
  diagnostics: OperationOutcomeDiagnostic[];
  professional_boundary: Record<string, boolean>;
};

export type EntityRef = {
  id: string;
  type:
    | "project"
    | "material"
    | "section"
    | "node"
    | "pipe"
    | "support"
    | "component"
    | "load"
    | "combination"
    | "diagnostic";
};

export type LocalStorageCapability = {
  engine: "SQLite" | string;
  bundled: boolean;
  fts5_available: boolean;
  network_required: boolean;
  daemon_required: boolean;
  telemetry_enabled: boolean;
  path_policy: string;
  large_file_policy: string;
  database_path: string;
  compile_options: string[];
  migration_framework: string;
  migration_status: string;
  store_schema_version: number;
  store_schema_target_version: number;
  migrations_applied_on_open: string[];
};

export type LocalProjectSummary = {
  project_id: string;
  project_name: string;
  database_path: string;
  storage_mode: "local_sqlite" | string;
  migration_status: string;
  migration_framework: string;
  store_schema_version: number;
  store_schema_target_version: number;
  migrations_applied_on_open: string[];
  fts_indexed: boolean;
  copied_external_files: boolean;
  editor_intent_count: number;
  proposal_count: number;
  selected_review_target_count: number;
  selected_review_target_ref: string;
  persisted_mechanics_result_count: number;
  persisted_analysis_run_count: number;
  persisted_analysis_run_ref: string;
  persisted_model_hash_count: number;
  persisted_model_hash_ref: string;
  persisted_project_envelope_hash_count: number;
  persisted_project_envelope_hash_ref: string;
  unit_round_trip_status: string;
  unit_round_trip_checked_ref_count: number;
  unit_round_trip_signature: string;
  message: string;
};

export type LocalProjectIndexEntry = {
  project_id: string;
  project_name: string;
  storage_mode: "local_sqlite" | "browser_memory_preview" | string;
  created_at_unix: number;
  updated_at_unix: number;
};

export type ModelHashEvidence = {
  algorithm: "sha256";
  canonicalization: "rfc8785_jcs";
  payload_scope: "model_payload";
  payload_ref: string;
  value: string;
  hash_status: "computed_local_preview";
};

export type ModelHashIntegrityEvidence = {
  integrity_status: "verified_match" | "mismatch_review_required" | "not_persisted" | "hash_recompute_unavailable";
  persisted_value: string;
  recomputed_value: string;
  payload_ref: string;
  verification_basis: "recomputed_on_open_from_restored_model" | "recomputed_at_save_from_returned_model" | "recomputed_at_create_from_returned_model";
  verification_source?: "open" | "save" | "create";
  observed_at?: string;
  observation_scope?: "persisted_snapshot_not_current_local_model";
  claim_standing?: "canonical_payload" | "retained_historical_carrier";
};

export type ProjectEnvelopeHashEvidence = {
  algorithm: "sha256";
  canonicalization: "rfc8785_jcs";
  payload_scope: "project_envelope_payload";
  payload_excludes: "storage_summary_and_envelope_hash_carrier_fields";
  payload_ref: string;
  value: string;
  hash_status: "computed_local_preview";
};

export type ProjectEnvelopeHashIntegrityEvidence = {
  integrity_status: "verified_match" | "mismatch_review_required" | "not_persisted" | "hash_recompute_unavailable";
  persisted_value: string;
  recomputed_value: string;
  payload_ref: string;
  verification_basis: "recomputed_on_open_from_restored_envelope_payload" | "recomputed_at_save_from_returned_envelope_payload" | "recomputed_at_create_from_returned_envelope_payload";
  verification_source?: "open" | "save" | "create";
  observed_at?: string;
  observation_scope?: "persisted_snapshot_not_current_local_model";
};

export type PackageHashEvidence = {
  algorithm: "sha256";
  canonicalization: "rfc8785_jcs";
  payload_scope: "package_review_payload";
  payload_excludes:
    | "validation_report_package_hash_fields"
    | "manifest_and_validation_report_package_hash_carrier_fields";
  payload_ref: string;
  value: string;
  hash_status: "computed_local_preview";
};

// The model document's version status (DEL-02-05 CLM-003). There is no
// migration: every version other than the current one is refused by name.
export type ModelDocumentVersionStatus = {
  status: "current" | "retired_schema" | "newer_than_supported" | "unsupported_schema";
  source_schema_version: string;
  target_schema_version: string;
  detail: string;
};

export type LocalProjectEnvelope = {
  summary: LocalProjectSummary;
  model: PreviewModel;
  editor_intents: EditorOperationIntent[];
  proposal: AgentProposal | null;
  selected_review_target: SelectedReviewTarget | null;
  mechanics_result: MechanicsResult | null;
  analysis_run: AnalysisRunEnvelope | null;
  model_hash: ModelHashEvidence | null;
  project_envelope_hash: ProjectEnvelopeHashEvidence | null;
  model_document_version: ModelDocumentVersionStatus | null;
  /** Set at open when the stored run (result and analysis-run record) was
   * withheld for its size (RT-U4); `mechanics_result` and `analysis_run` are then null. */
  stored_result_withheld?: StoredResultWithheld | null;
  /** A save's or a create's reply on the desktop: the name of the run the store holds for the project
   * after the write, from the stored texts; absent when it holds none. */
  stored_run_name?: StoredRunName;
};

/** A project's stored run by name (DEL-02-05 REQ-028): the SHA-256 (lowercase hex) of its stored result
 * text and of its stored record text, as a restore reports its source. A save of another model with no
 * result replaces a stored run only when its request names it. */
export type StoredRunName = { result_sha256: string; record_sha256: string };

/** A project's stored run withheld at open because a stored column exceeds the
 * desktop's display limit, judged by its stored byte length; the stored run is unchanged. */
export type StoredResultWithheld = { code: "STORED-RESULT-TOO-LARGE"; result_bytes: number; analysis_run_bytes: number; limit_bytes: number };

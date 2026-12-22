import type {TableRow} from "@swbpipe/tables";
import type {Change} from "../entry/types.js";
import {numeric} from "../entry/encoding.js";
import {isPressureV3} from "../pressure-authoring/pressureContract.js";

export const creatableComponentKinds = ["bend", "tee", "branch", "reducer", "valve", "flange", "rigid", "expansion_joint"] as const;
export type CreatableComponentKind = (typeof creatableComponentKinds)[number];

export type ComponentDraft = {
  id: string;
  label: string;
  kind: CreatableComponentKind;
  node: string;
  primaryPipeRef: string;
  endNode: string;
  branchNode: string;
  inPlane: string;
  outOfPlane: string;
  bendSource: string;
  eccentricOffset: string;
  offsetLengthUnit: string;
  lengthUnit: string;
  endASizeUnit: string;
  endBSizeUnit: string;
  centerOfGravityUnit: string;
  angleUnit: string;
  forceUnit: string;
  bendRadius: string;
  bendAngle: string;
  branchRunSize: string;
  branchHeaderSize: string;
  branchConnectionAngle: string;
  branchConnectionType: string;

  rigidBodyLength: string;
  endASize: string;
  endBSize: string;
  weight: string;
  centerOfGravityX: string;
  centerOfGravityY: string;
  centerOfGravityZ: string;
  stiffnessBehaviorReference: string;
  /** W-15: the optional DEC-045 stiffness scale (dimensionless) with its
   * source reference. Empty means
   * not entered; nothing is defaulted. */
  rigidStiffnessScale: string;
  rigidScaleSourceReference: string;

  geometrySourceReference: string;
  provenance: string;
} & ConnectorDraft;

/** The owner's R10 ruling (DEL-03-05, 2026-10-24) on the centre of gravity. */
export const CENTER_OF_GRAVITY_CONVENTION =
  "Centre of gravity: global X/Y/Z from the component's node, in its entered length unit. Self-weight applies the weight at the node with the moment r × F.";

/** T4-U3/T4-U2: an expansion joint is authored as an objective connector
 * (objective_connector 1.0.0) on a exact_pressure_v3 document, replacing
 * the selected span (the primary pipe), whose end nodes are its ends. Every
 * value is the user's; nothing is inferred from the pipe or defaulted. Matrices
 * are three rows of three numbers ("1 0 0; 0 1 0; 0 0 1"), vectors three
 * numbers, and the work matrix the 21 upper-triangle coefficients (N*m) in the
 * order tx, ty, tz, rx, ry, rz. */
export type ConnectorDraft = {
  connectorBasis: string;
  connectorAxes: string;
  endINodeAxes: string;
  endJNodeAxes: string;
  endIOffset: string;
  endJOffset: string;
  offsetUnit: string;
  qRefTranslation: string;
  qRefTranslationUnit: string;
  qRefRotation: string;
  qRefRotationUnit: string;
  referenceState: string;
  installedTemperature: string;
  installedTemperatureUnit: string;
  translationScale: string;
  translationScaleUnit: string;
  workMatrixUpperTriangle: string;
  stiffnessSourceReference: string;
  measurementRestraints: string;
  basisTransformReference: string;
  validityStatement: string;
  installedGeometry: string;
  hardwareKind: string;
  /** T4-U5b: the explicit tie rods of `explicit_axial_rods_v1`, one
   * `TieRodDraft` per row, held as the JSON text of that row list ("" when
   * none) so the draft stays a record of strings. */
  tieRods: string;
  pressureModel: string;
  effectiveArea: string;
  effectiveAreaUnit: string;
  pressureBasis: string;
  pressureSourceReference: string;
};
export const CONNECTOR_REFERENCE_STATES = ["stress_free", "prestressed"] as const;
/** The hardware a connector admits: untied, and on the current model version (T4-U5b,
 * DEL-04-07 Design u4b-u5b-implementation.md §3.1) explicit bilateral linear
 * elastic tie rods. Ideal, tension-only and gapped rods, nuts, stops and
 * collective constraints are not offered. */
export const CURRENT_CONNECTOR_HARDWARE_KINDS = ["untied", "explicit_axial_rods_v1"] as const;
/** One tie rod of the table. Offsets are in the connector axes from the
 * connector's end nodes i and j; every value is the user's. */
export type TieRodDraft = {
  id: string;
  offsetI: string;
  offsetJ: string;
  offsetUnit: string;
  stiffness: string;
  stiffnessUnit: string;
  referenceExtension: string;
  referenceExtensionUnit: string;
  sourceReference: string;
};
export const TIE_ROD_LAW = "bilateral_linear";
export function emptyTieRodDraft(): TieRodDraft {
  return { id: "", offsetI: "", offsetJ: "", offsetUnit: "", stiffness: "", stiffnessUnit: "", referenceExtension: "", referenceExtensionUnit: "", sourceReference: "" };
}
/** The rows of a draft's tie-rod table (none when absent or unreadable). */
export function tieRodDrafts(text: string): TieRodDraft[] {
  if (!text.trim()) return [];
  try {
    const rows = JSON.parse(text);
    return Array.isArray(rows) ? rows.map((row) => ({ ...emptyTieRodDraft(), ...(row as Partial<TieRodDraft>) })) : [];
  } catch {
    return [];
  }
}
/**
 * Rod ids are distinct as the producer compares them: each trimmed id and its
 * encoded form (':' replaced by '-', the producer's stable suffix, which its
 * row ids carry) must be unique, so "rod:a" and "rod-a" collide.
 */
export function tieRodIdsDistinct(ids: readonly string[]): boolean {
  const trimmed = ids.map((id) => id.trim());
  const encoded = trimmed.map((id) => id.replaceAll(":", "-"));
  return new Set(trimmed).size === trimmed.length && new Set(encoded).size === encoded.length;
}
function tieRodsValid(text: string): boolean {
  const rows = tieRodDrafts(text);
  const ids = rows.map((row) => row.id.trim());
  return rows.length > 0 && tieRodIdsDistinct(ids) && rows.every((row) =>
    row.id.trim() && vector3(row.offsetI) && vector3(row.offsetJ) && validUnit(row.offsetUnit) &&
    positiveFinite(row.stiffness) && validUnit(row.stiffnessUnit) &&
    finiteNumber(row.referenceExtension) && validUnit(row.referenceExtensionUnit) && row.sourceReference.trim());
}
export const CURRENT_CONNECTOR_PRESSURE_MODELS = ["unpressurized", "constant_effective_area_reference_v1"] as const;
export function emptyConnectorDraft(): ConnectorDraft {
  return {
    connectorBasis:"", connectorAxes: "", endINodeAxes: "", endJNodeAxes: "", endIOffset: "", endJOffset: "", offsetUnit: "",
    qRefTranslation: "", qRefTranslationUnit: "", qRefRotation: "", qRefRotationUnit: "", referenceState: "",
    installedTemperature: "", installedTemperatureUnit: "", translationScale: "", translationScaleUnit: "",
    workMatrixUpperTriangle: "", stiffnessSourceReference: "", measurementRestraints: "", basisTransformReference: "",
    validityStatement: "", installedGeometry: "", hardwareKind: "", tieRods: "", pressureModel: "",
    effectiveArea: "", effectiveAreaUnit: "", pressureBasis: "", pressureSourceReference: ""
  };
}
/** Expansion joints are created only on a exact_pressure_v3 document. */
export function connectorCreationAvailable(project: TableRow): boolean {
  return isPressureV3(project);
}
export const CONNECTOR_CONTRACT_NOTICE = "An expansion joint is created as an objective connector, which needs a exact_pressure_v3 document: select that pressure profile first. It replaces the selected span; its hardware is untied or explicit bilateral linear elastic tie rods.";
function numbers(text: string): string[] | null {
  const parts = text.split(/[\s,]+/).filter(Boolean);
  return parts.length && parts.every(finiteNumber) ? parts : null;
}
function vector3(text: string): string[] | null {
  const values = numbers(text);
  return values && values.length === 3 ? values : null;
}
function matrix3(text: string): string[][] | null {
  const rows = text.split(";").map(row => vector3(row));
  return rows.length === 3 && rows.every(Boolean) ? rows as string[][] : null;
}
function upperTriangle(text: string): string[] | null {
  const values = numbers(text);
  return values && values.length === 21 ? values : null;
}
function connectorDraftValid(draft: ConnectorDraft): boolean {
  return Boolean(
    draft.connectorBasis === CONNECTOR_BASIS && matrix3(draft.connectorAxes) && matrix3(draft.endINodeAxes) && matrix3(draft.endJNodeAxes) &&
    vector3(draft.endIOffset) && vector3(draft.endJOffset) && validUnit(draft.offsetUnit) &&
    vector3(draft.qRefTranslation) && validUnit(draft.qRefTranslationUnit) &&
    vector3(draft.qRefRotation) && validUnit(draft.qRefRotationUnit) &&
    (CONNECTOR_REFERENCE_STATES as readonly string[]).includes(draft.referenceState) &&
    finiteNumber(draft.installedTemperature) && validUnit(draft.installedTemperatureUnit) &&
    positiveFinite(draft.translationScale) && validUnit(draft.translationScaleUnit) &&
    upperTriangle(draft.workMatrixUpperTriangle) &&
    [draft.stiffnessSourceReference, draft.measurementRestraints, draft.basisTransformReference, draft.validityStatement, draft.installedGeometry].every(text => text.trim()) &&
    CURRENT_CONNECTOR_HARDWARE_KINDS.some(kind => draft.hardwareKind === kind) &&
    (draft.hardwareKind !== "explicit_axial_rods_v1" || tieRodsValid(draft.tieRods)) &&
    CURRENT_CONNECTOR_PRESSURE_MODELS.some(kind => draft.pressureModel === kind) &&
    (draft.pressureModel !== "constant_effective_area_reference_v1" ||
      (positiveFinite(draft.effectiveArea) && validUnit(draft.effectiveAreaUnit) && draft.pressureBasis === "internal_differential_zero_external_v1" && draft.pressureSourceReference.trim()))
  );
}
export const CONNECTOR_BASIS = "Symmetric midpoint, small rotation · fixed installed parameters · constant structural elasticity · no pressure-dependent tangent · scaled work coefficients · rotation scale 1 rad";

const q = (value:string, unit:string) => ({value:numeric(value),unit:unit.trim()});
const xyz = ["x","y","z"];
const coordinateOrder = ["tx","ty","tz","rx","ry","rz"];

function components(prefix:string, text:string, unit:string) {
  const parts = vector3(text);
  if (!parts || !validUnit(unit)) throw Error("Enter three components and their unit.");
  return Object.fromEntries(xyz.map((axis,index) => [prefix+"_"+axis,q(parts[index],unit)]));
}

/** The frames and any rods must exist before the joint references them.
 * They are created together with the connector in one native edit. */
function objectiveConnector(draft: ComponentDraft, records: readonly TableRow[], changes:Change[]) {
  const span = records.find(row => row.kind === "pipe" && row.id === draft.primaryPipeRef);
  if (!span) throw new Error("Choose a pipe to replace.");
  const input = (record:string, target:string, values:Record<string,unknown>) => {
    changes.push({operation:"create_joint_input",arguments:{target,record,position:records.length+changes.length,values}});
    return target;
  };
  const frame = (name:string, text:string) => {
    const rows = matrix3(text)!;
    const values:Record<string,unknown> = {};
    xyz.forEach((axis,i) => xyz.forEach((other,j) => { values[axis+other] = q(rows[i][j],"1"); }));
    return input("joint_axes",draft.id+":"+name,values);
  };
  const work:Record<string,unknown> = {};
  const triangle = upperTriangle(draft.workMatrixUpperTriangle)!;
  let next = 0;
  for (const [index,axis] of coordinateOrder.entries()) {
    for (const other of coordinateOrder.slice(index)) work["work_"+axis+"_"+other] = q(triangle[next++],"N*m");
  }
  const provenance = {
    source_reference: draft.stiffnessSourceReference,
    measurement_restraints: draft.measurementRestraints,
    basis_transform_reference: draft.basisTransformReference,
  };
  return {
    from_node:span.fields.from_node?.entered?.value, to_node:span.fields.to_node?.entered?.value, replaces_span:span.id,
    motion_basis:"symmetric_midpoint_small_rotation_v1",
    end_i_axes:frame("end-i",draft.endINodeAxes), end_j_axes:frame("end-j",draft.endJNodeAxes),
    joint_axes:frame("joint",draft.connectorAxes),
    ...components("end_i_offset",draft.endIOffset,draft.offsetUnit),
    ...components("end_j_offset",draft.endJOffset,draft.offsetUnit),
    installed_reference_temperature:q(draft.installedTemperature,draft.installedTemperatureUnit),
    temperature_applicability:"fixed_installed_parameters_v1",
    reference_state:draft.referenceState,
    ...components("reference_translation",draft.qRefTranslation,draft.qRefTranslationUnit),
    ...components("reference_rotation",draft.qRefRotation,draft.qRefRotationUnit),
    stiffness_representation:"scaled_work_coefficients_v1",
    translation_scale:q(draft.translationScale,draft.translationScaleUnit),
    rotation_scale:q("1","rad"), ...work, ...provenance,
    stiffness_source_reference:provenance.source_reference,
    stiffness_measurement_restraints:provenance.measurement_restraints,
    stiffness_basis_transform_reference:provenance.basis_transform_reference,
    calibration:"constant_structural_elasticity_v1",
    includes_pressure_dependent_tangent:false, installed_geometry:draft.installedGeometry,
    hardware:draft.hardwareKind,
    ...(draft.hardwareKind === "explicit_axial_rods_v1" ? {
      rods:tieRodDrafts(draft.tieRods).map(row => input("tie_rod",row.id,{
        law:TIE_ROD_LAW,
        ...components("offset_i",row.offsetI,row.offsetUnit),
        ...components("offset_j",row.offsetJ,row.offsetUnit),
        stiffness:q(row.stiffness,row.stiffnessUnit),
        reference_extension:q(row.referenceExtension,row.referenceExtensionUnit),
        source_reference:row.sourceReference,
      })),
    } : {}),
    pressure_model:draft.pressureModel,
    ...(draft.pressureModel === "constant_effective_area_reference_v1" ? {
      effective_area:q(draft.effectiveArea,draft.effectiveAreaUnit),
      thrust_basis:draft.pressureBasis, pressure_thrust_reference:draft.pressureSourceReference,
    } : {}),
    validity_statement:draft.validityStatement,
  };
}

export function defaultComponentDraft(kind: CreatableComponentKind): ComponentDraft {
  return {
    id:"", label:"", kind, node:"", endNode:"", branchNode:"", primaryPipeRef:"",
    inPlane:"", outOfPlane:"", bendSource:"", eccentricOffset:"", offsetLengthUnit:"",
    lengthUnit:"", endASizeUnit:"", endBSizeUnit:"", centerOfGravityUnit:"", angleUnit:"", forceUnit:"",
    bendRadius: "",
    bendAngle: "",
    branchRunSize: "",
    branchHeaderSize: "",
    branchConnectionAngle: "",
    branchConnectionType: "",
    rigidBodyLength: "",
    endASize: "",
    endBSize: "",
    weight: "",
    centerOfGravityX: "",
    centerOfGravityY: "",
    centerOfGravityZ: "",
    stiffnessBehaviorReference: "",
    rigidStiffnessScale: "",
    rigidScaleSourceReference: "",
    ...emptyConnectorDraft(),
    geometrySourceReference:"", provenance:"",
  };
}

export function isComponentDraftValid(project:TableRow, records:readonly TableRow[], draft: ComponentDraft): boolean {
  if (!draft.id.trim() || records.some(row => row.id === draft.id)) return false;
  if (draft.kind === "expansion_joint") {
    return connectorCreationAvailable(project) && records.some(row => row.kind === "pipe" && row.id === draft.primaryPipeRef)
      && connectorDraftValid(draft);
  }
  const node = (id:string) => records.some(row => row.kind === "node" && row.id === id);
  if (!node(draft.node) || !node(draft.endNode) || draft.node === draft.endNode || !draft.geometrySourceReference.trim()) return false;
  if (draft.kind === "bend") {
    return Boolean(positiveFinite(draft.bendRadius) && validUnit(draft.lengthUnit) &&
      positiveFinite(draft.bendAngle) && validUnit(draft.angleUnit) && positiveFinite(draft.inPlane)
      && positiveFinite(draft.outOfPlane) && draft.bendSource.trim());
  }
  if (draft.kind === "tee" || draft.kind === "branch") {
    return Boolean(node(draft.branchNode) && draft.branchNode !== draft.node && draft.branchNode !== draft.endNode &&
      positiveFinite(draft.branchRunSize) && positiveFinite(draft.branchHeaderSize) && validUnit(draft.lengthUnit) &&
      positiveFinite(draft.branchConnectionAngle) && validUnit(draft.angleUnit) && draft.branchConnectionType.trim());
  }
  return rigidGeometryIssues(draft).length === 0;
}

/** The rigid forms and run-sheet component rows share these completeness rules.
 * Unit dimensions, references and persisted shape remain the operation engine's. */
export function rigidGeometryIssues(draft: ComponentDraft): Array<{ field: keyof ComponentDraft; message: string }> {
  const issues: Array<{ field: keyof ComponentDraft; message: string }> = [];
  for (const field of ["rigidBodyLength", "endASize", "endBSize", "weight"] as const) {
    if (!positiveFinite(draft[field])) issues.push({ field, message: "Enter a finite positive value." });
  }
  for (const field of ["lengthUnit", "endASizeUnit", "endBSizeUnit", "centerOfGravityUnit", "forceUnit"] as const) {
    if (!validUnit(draft[field])) issues.push({ field, message: "Choose a unit." });
  }
  for (const field of ["centerOfGravityX", "centerOfGravityY", "centerOfGravityZ"] as const) {
    if (!finiteNumber(draft[field])) issues.push({ field, message: "Enter a finite value." });
  }
  for (const field of ["stiffnessBehaviorReference"] as const) {
    if (!draft[field].trim()) issues.push({ field, message: "Enter the reference." });
  }
  if (!rigidInterfacesValid(draft)) {
    const scale = draft.rigidStiffnessScale.trim();
    const source = draft.rigidScaleSourceReference.trim();
    if (scale && !positiveFinite(scale)) issues.push({ field: "rigidStiffnessScale", message: "Enter a finite positive stiffness scale." });
    if (Boolean(scale) !== Boolean(source)) issues.push({ field: scale ? "rigidScaleSourceReference" : "rigidStiffnessScale", message: "Enter the stiffness scale and its source together." });
  }
  if (draft.kind === "reducer" && (draft.eccentricOffset || draft.offsetLengthUnit)
    && (!vector3(draft.eccentricOffset) || !validUnit(draft.offsetLengthUnit))) {
    issues.push({field:"eccentricOffset",message:"Enter the three eccentric offset components and their length unit."});
  }
  return issues;
}

export function rigidInterfacesValid(draft: ComponentDraft): boolean {
  const scale = draft.rigidStiffnessScale.trim();
  const source = draft.rigidScaleSourceReference.trim();
  return scale === "" ? source === "" : positiveFinite(scale) && source !== "";
}

export function buildCreateComponentIntent(project:TableRow, records:readonly TableRow[], draft:ComponentDraft): Change[] {
  if (!isComponentDraftValid(project,records,draft)) {
    throw Error("Enter a unique component ID, the connections, each required quantity with its unit and the sources.");
  }
  const changes:Change[] = [];
  const values = {
    ...(draft.label.trim() ? {name:draft.label} : {}),
    ...(draft.provenance.trim() ? {notes:draft.provenance} : {}),
    ...(draft.kind === "expansion_joint" ? objectiveConnector(draft,records,changes) : {
      from_node:draft.node, to_node:draft.endNode, geometry_source:draft.geometrySourceReference,
      ...componentGeometry(draft),
    }),
  };
  changes.push({operation:"insert_component_symbol", arguments:{
    target:draft.id,record:draft.kind,position:records.length+changes.length,values,
  }});
  return changes;
}

function componentGeometry(draft:ComponentDraft) {
  if (draft.kind === "bend") return {
    radius:q(draft.bendRadius,draft.lengthUnit), angle:q(draft.bendAngle,draft.angleUnit),
    flexibility_in_plane:q(draft.inPlane,"1"), flexibility_out_of_plane:q(draft.outOfPlane,"1"),
    modifier_source:draft.bendSource,
  };
  if (draft.kind === "tee" || draft.kind === "branch") return {
    branch_node:draft.branchNode, run_size:q(draft.branchRunSize,draft.lengthUnit),
    header_size:q(draft.branchHeaderSize,draft.lengthUnit), connection_angle:q(draft.branchConnectionAngle,draft.angleUnit),
    connection_type:draft.branchConnectionType,
  };
  return {
    rigid_body_length:q(draft.rigidBodyLength,draft.lengthUnit),
    end_a_size:q(draft.endASize,draft.endASizeUnit),
    end_b_size:q(draft.endBSize,draft.endBSizeUnit),
    component_weight:q(draft.weight,draft.forceUnit),
    centre_of_gravity_x:q(draft.centerOfGravityX,draft.centerOfGravityUnit),
    centre_of_gravity_y:q(draft.centerOfGravityY,draft.centerOfGravityUnit),
    centre_of_gravity_z:q(draft.centerOfGravityZ,draft.centerOfGravityUnit),
    stiffness_behaviour_reference:draft.stiffnessBehaviorReference,
    ...(draft.rigidStiffnessScale.trim() ? {stiffness_scale:q(draft.rigidStiffnessScale,"1"),modifier_source:draft.rigidScaleSourceReference} : {}),
    ...(draft.kind === "reducer" && draft.eccentricOffset ? components("eccentric_offset",draft.eccentricOffset,draft.offsetLengthUnit) : {}),
  };
}

function positiveFinite(value: string): boolean {
  return finiteNumber(value) && Number(value) > 0;
}

function finiteNumber(value: string): boolean {
  try { numeric(value); return true; } catch { return false; }
}

function validUnit(value: string): boolean {
  const unit = value.trim();
  return Boolean(unit && unit !== "TBD");
}

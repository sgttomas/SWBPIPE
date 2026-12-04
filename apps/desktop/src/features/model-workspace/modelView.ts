import type { EntityRef, PreviewComponent, PreviewModel } from "../../types";
import { combinationTermsText } from "../load-cases/combinationOperands";
import { STORED_DIRECTION_NOTE, storedDirectionText } from "../support-configuration/supportDirection";
import { isExactPressureContract } from "../pressure-authoring/pressureContract";
import { derivedShearModulus, poissonRatioAdmitted, shownNumber } from "../pressure-authoring/exactMaterialEntry";
import { DERIVED_SHEAR_MODULUS_LABEL, DERIVED_SHEAR_MODULUS_PENDING, POISSON_RATIO_LABEL } from "../../services/exactModelWords";

export function defaultSelection(model: PreviewModel): EntityRef {
  return { type: "project", id: model.project.id };
}

export function entityLabel(model: PreviewModel, selection: EntityRef): string {
  if (selection.type === "project") return model.project.name || model.project.id;
  let entity: { label?: string; name?: string } | undefined;
  if (selection.type === "material") entity = model.materials?.find((item) => item.id === selection.id);
  else if (selection.type === "section") entity = model.sections?.find((item) => item.id === selection.id);
  else if (selection.type === "node") entity = model.nodes.find((item) => item.id === selection.id);
  else if (selection.type === "pipe") entity = model.pipe_segments.find((item) => item.id === selection.id);
  else if (selection.type === "support") entity = model.supports.find((item) => item.id === selection.id);
  else if (selection.type === "component") entity = model.components.find((item) => item.id === selection.id);
  else if (selection.type === "load") entity = model.load_cases.find((item) => item.id === selection.id);
  else if (selection.type === "combination") entity = model.combinations?.find((item) => item.id === selection.id);
  return entityDisplayLabel(entity) ?? selection.id;
}

export type PropertyQuantity = { value: number | string; unit: string; dimension_id: string; label?: string };
export type PropertyReadout = { text: string; quantities?: PropertyQuantity[] };
type PropertyValue = string | PropertyReadout;

/** Typed readout values keep source quantities intact; the legacy text API remains exact. */
export function selectedPropertyRows(model: PreviewModel, selection: EntityRef): Array<[string, PropertyReadout]> {
  return selectedPropertyValues(model, selection).map(([label, value]) => [label, typeof value === "string" ? { text: value } : value]);
}

export function selectedProperties(model: PreviewModel, selection: EntityRef): Array<[string, string]> {
  return selectedPropertyRows(model, selection).map(([label, value]) => [label, value.text]);
}

function selectedPropertyValues(model: PreviewModel, selection: EntityRef): Array<[string, PropertyValue]> {
  if (selection.type === "project") {
    return [
      ["Project ID", model.project.id],
      ["Schema", model.schema_version],
      ["Mechanics", model.analysis_status.mechanics],
      ["Rule check", model.analysis_status.rule_check],
      ["Professional acceptance", model.analysis_status.professional_acceptance]
    ];
  }
  const material = selection.type === "material" ? model.materials?.find((item) => item.id === selection.id) : null;
  if (material) {
    return [
      ["ID", material.id],
      ["Elastic modulus", quantityDisplay(material.elastic_modulus, "stress")],
      // Cleanup C1: on an exact-route document a material is read by E and ν, and G is shown as derived.
      ...(isExactPressureContract(model)
        ? ([
            [POISSON_RATIO_LABEL, material.poisson_ratio ? String(material.poisson_ratio.value) : "TBD"],
            [DERIVED_SHEAR_MODULUS_LABEL, derivedShearModulusReadout(material)]
          ] as Array<[string, PropertyValue]>)
        : ([["Shear modulus", quantityDisplay(material.shear_modulus, "stress")]] as Array<[string, PropertyValue]>)),
      [
        "Thermal expansion",
        material.thermal_expansion_coefficient
          ? quantityDisplay(material.thermal_expansion_coefficient, "thermal_expansion_coefficient")
          : "TBD"
      ],
      ["Provenance", material.provenance]
    ];
  }
  const section = selection.type === "section" ? model.sections?.find((item) => item.id === selection.id) : null;
  if (section) {
    return [
      ["ID", section.id],
      ["Name", section.name],
      ["Type", section.section_type],
      ["OD", quantityDisplay(section.properties.outside_diameter, "length")],
      ["Wall", quantityDisplay(section.properties.wall_thickness, "length")],
      ["Provenance", provenanceDisplay(section.provenance)]
    ];
  }
  const node = selection.type === "node" ? model.nodes.find((item) => item.id === selection.id) : null;
  if (node) {
    // positions are in project.units.length; without it they have no stated unit.
    const lengthUnit = (model.project.units as PreviewModel["project"]["units"] | undefined)?.length;
    const coordinates = `${node.position.x}, ${node.position.y}, ${node.position.z}`;
    return [
      ["ID", node.id],
      ["Label", node.label],
      ["Position", typeof lengthUnit === "string" && lengthUnit.trim()
        ? vectorQuantityDisplay({ ...node.position, unit: lengthUnit }, `${coordinates} ${lengthUnit}`)
        : `${coordinates} (Missing project unit: length)`],
      ["Provenance", node.provenance]
    ];
  }
  const pipe = selection.type === "pipe" ? model.pipe_segments.find((item) => item.id === selection.id) : null;
  if (pipe) {
    return [
      ["ID", pipe.id],
      ["From", pipe.from],
      ["To", pipe.to],
      ["OD", quantityDisplay(pipe.section.outside_diameter, "length")],
      ["Wall", quantityDisplay(pipe.section.wall_thickness, "length")],
      // Optional user-entered mill-tolerance reduction: absence means no
      // reduction (not a zero default), so the row appears only when the
      // user entered a value.
      ...(pipe.section.mill_tolerance
        ? ([["Mill tolerance", quantityDisplay(pipe.section.mill_tolerance, "length")]] as Array<[string, PropertyValue]>)
        : []),
      ...(Object.hasOwn(pipe.section, "corrosion_allowance")
        ? ([["Corrosion allowance", quantityDisplay(pipe.section.corrosion_allowance, "length")]] as Array<[string, PropertyValue]>)
        : []),
      ["Material", pipe.material],
      // Model document 0.9.0 (§4.2): the pipe's condition set, or "not stated".
      ["Condition set", pipe.condition_set_ref ?? "not stated"],
      ["Provenance", pipe.provenance]
    ];
  }
  const support = selection.type === "support" ? model.supports.find((item) => item.id === selection.id) : null;
  if (support) {
    const rows: Array<[string, PropertyValue]> = [
      ["ID", support.id],
      ["Node", support.node],
      ["Family", support.family ?? "TBD"],
      ["Restraints", support.restraints.join(", ")]
    ];
    // R-6/R-7 S-K1: a stored direction, exactly as stored and read-only.
    const direction = storedDirectionText(support);
    if (direction !== null) rows.push([`Direction (x, y, z) — ${STORED_DIRECTION_NOTE}`, direction]);
    // Keep the selected record's DOF with its quantity; the unit alone does
    // not establish whether the entered stiffness is linear or rotational.
    const stiffness = support.stiffness?.value ? support.stiffness : support.hanger?.stiffness;
    if (stiffness?.value) {
      const linear = ["UX", "Ux", "ux", "UY", "Uy", "uy", "UZ", "Uz", "uz"].includes(stiffness.dof);
      const rotational = ["RX", "Rx", "rx", "RY", "Ry", "ry", "RZ", "Rz", "rz"].includes(stiffness.dof);
      const label = linear ? "Linear stiffness" : rotational ? "Rotational stiffness" : "Stiffness";
      const dimension = linear ? "linear_stiffness" : rotational ? "rotational_stiffness" : "unknown";
      rows.push([label, quantityDisplay(stiffness.value, dimension)]);
    } else if (support.properties?.linear_stiffness) {
      rows.push(["Linear stiffness", quantityDisplay(support.properties.linear_stiffness, "linear_stiffness")]);
    }
    if (support.hanger) {
      rows.push(
        ["Hanger type", support.hanger.hanger_type ?? "TBD"],
        ["Installed load", quantityDisplay(support.hanger.installed_load, "force")],
        ["Cold load", quantityDisplay(support.hanger.cold_load, "force")],
        ["Hot load", quantityDisplay(support.hanger.hot_load, "force")],
        ["Constant load", quantityDisplay(support.hanger.constant_load, "force")],
        ["Travel range", quantityDisplay(support.hanger.travel_range, "length")],
        ["Movement limit", quantityDisplay(support.hanger.movement_limit, "length")],
        ["Source", support.hanger.source_reference ?? "TBD"],
        ["Manufacturer", support.hanger.manufacturer_reference ?? "TBD"],
        ["Load-side review", support.hanger.load_side_review_reference ?? "TBD"],
        ["Mechanics consumption", support.hanger.mechanics_consumption ?? "TBD"]
      );
    }
    rows.push(["Provenance", support.provenance]);
    return rows;
  }
  const component = selection.type === "component" ? model.components.find((item) => item.id === selection.id) : null;
  if (component) {
    const rows: Array<[string, PropertyValue]> = [
      ["ID", component.id],
      ["Kind", component.kind],
      ["Node", component.node]
    ];
    if (isBendComponent(component)) {
      rows.push(
        ["Bend radius", quantityDisplay(component.geometry?.bend_radius, "length")],
        ["Bend angle", quantityDisplay(component.geometry?.bend_angle, "angle")]
      );
      // User-entered curved-bend span mapping (DEC-070). The slot is
      // optional for the straight-chord modes, so an absent value is shown
      // (and flagged) only when the component requests the assembled
      // curved-bend realization, where its absence is engine-blocking.
      if (
        component.geometry?.bend_pipe_ref ||
        component.mechanics_interface?.solver_consumption === "curved_bend_macro_element"
      ) {
        rows.push(["Bend pipe", component.geometry?.bend_pipe_ref ?? "TBD"]);
      }
      rows.push(
        ["Geometry source", component.geometry?.bend_geometry_source_reference ?? "TBD"],
        ["Solver consumption", component.mechanics_interface?.solver_consumption ?? "TBD"],
        ["Rule input consumption", component.mechanics_interface?.rule_check_consumption ?? "TBD"],
        ["SIF user value", quantityDisplay(component.modifiers?.sif_user_value, "dimensionless")],
        ["Flexibility user value", quantityDisplay(component.modifiers?.flexibility_factor_user_value, "dimensionless")],
        ["Modifier source", component.modifiers?.source_reference ?? "TBD"],
        ["Completeness", componentCompletenessDisplay(component)]
      );
    }
    if (isBranchComponent(component)) {
      rows.push(
        ["Header pipe", component.geometry?.branch_header_pipe_ref ?? "TBD"],
        ["Branch pipe", component.geometry?.branch_branch_pipe_ref ?? "TBD"],
        ["Run size", quantityDisplay(component.geometry?.branch_run_size, "length")],
        ["Header size", quantityDisplay(component.geometry?.branch_header_size, "length")],
        ["Branch angle", quantityDisplay(component.geometry?.branch_connection_angle, "angle")],
        ["Connection type", component.geometry?.branch_connection_type ?? "TBD"],
        ["Reinforcement", component.geometry?.branch_reinforcement_reference ?? "TBD"],
        ["Geometry source", component.geometry?.branch_geometry_source_reference ?? "TBD"],
        ["Solver consumption", component.mechanics_interface?.solver_consumption ?? "TBD"],
        ["Rule input consumption", component.mechanics_interface?.rule_check_consumption ?? "TBD"],
        ["Header SIF user value", quantityDisplay(component.modifiers?.branch_header_sif_user_value, "dimensionless")],
        ["Branch SIF user value", quantityDisplay(component.modifiers?.branch_branch_sif_user_value, "dimensionless")],
        ["Flexibility user value", quantityDisplay(component.modifiers?.flexibility_factor_user_value, "dimensionless")],
        ["Modifier source", component.modifiers?.source_reference ?? "TBD"],
        ["Completeness", componentCompletenessDisplay(component)]
      );
    }
    if (isRigidComponent(component)) {
      rows.push(
        ["Mapped pipe", component.geometry?.rigid_pipe_ref ?? "TBD"],
        ["Rigid body length", quantityDisplay(component.geometry?.rigid_body_length, "length")],
        ["End A size", quantityDisplay(component.geometry?.end_a_size, "length")],
        ["End B size", quantityDisplay(component.geometry?.end_b_size, "length")],
        ["Weight", quantityDisplay(component.geometry?.weight, "force")],
        ["Center of gravity", vectorQuantityDisplay(component.geometry?.center_of_gravity)],
        ["End A reference", component.geometry?.connection_end_a_reference ?? "TBD"],
        ["End B reference", component.geometry?.connection_end_b_reference ?? "TBD"],
        ["Stiffness behavior", component.geometry?.stiffness_behavior_reference ?? "TBD"],
        ["Geometry source", component.geometry?.rigid_component_source_reference ?? "TBD"],
        ["Solver consumption", component.mechanics_interface?.solver_consumption ?? "TBD"],
        ["Rule input consumption", component.mechanics_interface?.rule_check_consumption ?? "TBD"],
        ["Stiffness scale", quantityDisplay(component.modifiers?.stiffness_scaling_user_value, "dimensionless")],
        ["Linear stiffness", quantityDisplay(component.modifiers?.linear_stiffness_user_value, "linear_stiffness")],
        ["Rotational stiffness", quantityDisplay(component.modifiers?.rotational_stiffness_user_value, "rotational_stiffness")],
        ["Modifier source", component.modifiers?.source_reference ?? "TBD"],
        ["Completeness", componentCompletenessDisplay(component)]
      );
    }
    if (isExpansionJointComponent(component)) {
      rows.push(
        ["Mapped pipe", component.geometry?.expansion_joint_pipe_ref ?? "TBD"],
        ["Effective area", quantityDisplay(component.geometry?.effective_area, "area")],
        ["Movement limit", quantityDisplay(component.geometry?.movement_limit, "length")],
        ["Hardware reference", component.geometry?.hardware_reference ?? "TBD"],
        ["Manufacturer reference", component.geometry?.manufacturer_reference ?? "TBD"],
        ["Pressure thrust", component.geometry?.pressure_thrust_reference ?? "TBD"],
        ["Geometry source", component.geometry?.expansion_joint_source_reference ?? "TBD"],
        ["Solver consumption", component.mechanics_interface?.solver_consumption ?? "TBD"],
        ["Rule input consumption", component.mechanics_interface?.rule_check_consumption ?? "TBD"],
        ["Axial stiffness", quantityDisplay(component.modifiers?.axial_stiffness_user_value, "linear_stiffness")],
        ["Lateral stiffness", quantityDisplay(component.modifiers?.lateral_stiffness_user_value, "linear_stiffness")],
        ["Angular stiffness", quantityDisplay(component.modifiers?.angular_stiffness_user_value, "rotational_stiffness")],
        ["Torsional stiffness", quantityDisplay(component.modifiers?.torsional_stiffness_user_value, "rotational_stiffness")],
        ["Modifier source", component.modifiers?.source_reference ?? "TBD"],
        ["Completeness", componentCompletenessDisplay(component)]
      );
    }
    rows.push(["Provenance", component.provenance]);
    return rows;
  }
  const loadCase = model.load_cases.find((item) => item.id === selection.id);
  if (loadCase) {
    const primitiveLoads = loadCase.primitive_loads ?? [];
    const rows: Array<[string, PropertyValue]> = [
      ["ID", loadCase.id],
      ["Kind", loadCase.kind],
      ["Status", loadCase.status],
      ["Load records", primitiveLoads.length.toString()],
      ["Categories", primitiveLoadCategories(primitiveLoads)],
      ["Targets", primitiveLoadTargets(primitiveLoads)]
    ];
    // Mutually exclusive user-entered modulus basis selectors (DEC-068 /
    // DEC-077). Absence of both means material base values.
    if (loadCase.modulus_basis_ref) {
      rows.push(["Modulus basis", loadCase.modulus_basis_ref]);
    }
    // Model document 0.9.0 (§1.2): the case's condition use, as stored.
    if (loadCase.condition_use) {
      rows.push(["Condition use", Object.entries(loadCase.condition_use).map(([key, value]) => `${key} ${typeof value === "string" ? value : JSON.stringify(value)}`).join(", ")]);
    }
    if (loadCase.modulus_basis_temperature) {
      rows.push([
        "Modulus basis solve temperature",
        quantityDisplay(loadCase.modulus_basis_temperature, "temperature")
      ]);
    }
    if (loadCase.equivalent_static?.seismic) {
      const seismic = loadCase.equivalent_static.seismic;
      rows.push(
        ["Seismic gravity", quantityDisplay(seismic.gravity_acceleration, "acceleration")],
        ["Seismic g-factor X", quantityDisplay(seismic.g_factor_x, "dimensionless")],
        ["Seismic g-factor Y", quantityDisplay(seismic.g_factor_y, "dimensionless")],
        ["Seismic g-factor Z", quantityDisplay(seismic.g_factor_z, "dimensionless")]
      );
    }
    if (loadCase.equivalent_static?.wind) {
      const wind = loadCase.equivalent_static.wind;
      rows.push(
        ["Wind pressure", quantityDisplay(wind.pressure, "pressure")],
        ["Wind shape factor", quantityDisplay(wind.shape_factor, "dimensionless")],
        ["Wind direction", wind.direction ?? "TBD"],
        ["Wind exposed spans", (wind.exposed_pipe_refs ?? []).join(", ") || "TBD"]
      );
    }
    if (loadCase.equivalent_static?.provenance) {
      rows.push(["Generation provenance", loadCase.equivalent_static.provenance]);
    }
    rows.push(["Provenance", loadCase.provenance]);
    return rows;
  }
  const combination = model.combinations?.find((item) => item.id === selection.id);
  if (combination) {
    // Each operand member as stored: an absent
    // `terms` has no row, never an empty sum.
    const terms = combinationTermsText(combination);
    const rows: Array<[string, PropertyValue]> = [["ID", combination.id], ["Basis", combination.basis]];
    if (terms !== null) rows.push(["Terms", terms]);
    if (combination.minuend_id !== undefined) rows.push(["Minuend", combination.minuend_id]);
    if (combination.subtrahend_id !== undefined) rows.push(["Subtrahend", combination.subtrahend_id]);
    if (combination.operand_ids !== undefined) rows.push(["Operands", combination.operand_ids.join(", ")]);
    if (combination.mode !== undefined) rows.push(["Mode", combination.mode]);
    if (combination.difference_basis !== undefined) rows.push(["Difference basis", combination.difference_basis]);
    if (combination.subtrahend_support_state !== undefined) rows.push(["Subtrahend support state", combination.subtrahend_support_state]);
    rows.push(["Provenance", combination.provenance]);
    return rows;
  }
  return [["Selection", selection.id]];
}

/** An exact-route material's G, derived from its E and ν in E's unit, as read; not stored (cleanup C1). */
function derivedShearModulusReadout(material: NonNullable<PreviewModel["materials"]>[number]): PropertyValue {
  const e = material.elastic_modulus?.value;
  const nu = material.poisson_ratio?.value;
  if (typeof e !== "number" || typeof nu !== "number" || e <= 0 || !poissonRatioAdmitted(nu)) return DERIVED_SHEAR_MODULUS_PENDING;
  const g = Number(shownNumber(derivedShearModulus(e, nu)));
  return { text: `${g} ${material.elastic_modulus.unit}`, quantities: [{ value: g, unit: material.elastic_modulus.unit, dimension_id: "stress" }] };
}

function quantityDisplay(quantity: { value: number | string; unit: string } | undefined, dimension: string): PropertyValue {
  return quantity ? { text: `${quantity.value} ${quantity.unit}`, quantities: [{ ...quantity, dimension_id: dimension }] } : "TBD";
}

function vectorQuantityDisplay(quantity: { x: number; y: number; z: number; unit: string } | undefined, text?: string): PropertyValue {
  return quantity ? {
    text: text ?? `x=${quantity.x}, y=${quantity.y}, z=${quantity.z} ${quantity.unit}`,
    quantities: (["x", "y", "z"] as const).map((axis) => ({ value: quantity[axis], unit: quantity.unit, dimension_id: "length", label: axis }))
  } : "TBD";
}

function isBendComponent(component: PreviewComponent): boolean {
  return component.kind === "bend" || component.kind === "elbow";
}

function isBranchComponent(component: PreviewComponent): boolean {
  return component.kind === "branch" || component.kind === "tee" || component.kind === "branch_connection";
}

function isRigidComponent(component: PreviewComponent): boolean {
  return ["valve", "flange", "reducer", "rigid", "specialty"].includes(component.kind);
}

function isExpansionJointComponent(component: PreviewComponent): boolean {
  return component.kind === "expansion_joint";
}

function componentCompletenessDisplay(component: PreviewComponent): string {
  const findings = component.completeness ?? [];
  if (findings.length === 0) return "TBD";
  return findings
    .map((finding) => {
      const missing = finding.missing_field_kinds?.length ? `; missing=${finding.missing_field_kinds.join(",")}` : "";
      return `${finding.diagnostic_code}:${finding.status}${missing}`;
    })
    .join("; ");
}

function provenanceDisplay(provenance: string | Record<string, unknown>): string {
  return typeof provenance === "string" ? provenance : JSON.stringify(provenance);
}

function entityDisplayLabel(entity: { label?: string; name?: string } | undefined): string | undefined {
  return entity?.label ?? entity?.name;
}

function primitiveLoadCategories(loads: Array<Record<string, unknown>>): string {
  if (loads.length === 0) return "none";
  return loads.map((load) => stringField(load, "category")).join(", ");
}

function primitiveLoadTargets(loads: Array<Record<string, unknown>>): string {
  if (loads.length === 0) return "none";
  return loads.map(formatPrimitiveLoadTarget).join(", ");
}

function formatPrimitiveLoadTarget(load: Record<string, unknown>): string {
  const target = load.target;
  if (!target || typeof target !== "object" || Array.isArray(target)) return "target:TBD";
  const record = target as Record<string, unknown>;
  const targetType = stringField(record, "type");
  const node = optionalStringField(record, "node");
  if (node) return `${targetType}:${node}`;
  const pipe = optionalStringField(record, "pipe");
  if (pipe) return `${targetType}:${pipe}`;
  return `${targetType}:TBD`;
}

function stringField(record: Record<string, unknown>, key: string): string {
  return optionalStringField(record, key) ?? "TBD";
}

function optionalStringField(record: Record<string, unknown>, key: string): string | null {
  const value = record[key];
  return typeof value === "string" && value.trim() ? value : null;
}

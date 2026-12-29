import {identityValue} from "../entry/recordOptions.js";
import { decimal, type TableRow } from "@swbpipe/tables";
import type { Change } from "../entry/types.js";
import { numeric } from "../entry/controls.js";

function text(value:string, name:string) {
  if (!value.trim()) throw Error("Enter " + name + ".");
  return value.trim();
}

export const DOFS = ["UX", "UY", "UZ", "RX", "RY", "RZ"] as const;
export type Dof = typeof DOFS[number];
export type BoundaryAssociation = {
  boundary_id: string;
  kind: "equipment" | "equipment_nozzle";
  equipment_reference: string;
  nozzle_reference?: string;
  coordinate_system: "global";
};
export type BoundaryDraft = {
  boundaryId: string; label: string; kind: "" | "equipment" | "equipment_nozzle";
  equipmentReference: string; nozzleReference: string; node: string; provenance: string; coordinateSystem: string;
  dofs: Record<Dof, { mode: "" | "free" | "rigid" | "spring"; value: string; unit: string }>;
};
export function emptyBoundaryDraft(): BoundaryDraft {
  return { boundaryId: "", label: "", kind: "", equipmentReference: "", nozzleReference: "", node: "", provenance: "", coordinateSystem: "",
    dofs: Object.fromEntries(DOFS.map(dof => [dof, { mode: "", value: "", unit: "" }])) as BoundaryDraft["dofs"] };
}
export type BoundaryMember = {
  id: string; label: string; node: string; provenance: string; family: "anchor" | "spring";
  restraints: Dof[]; stiffness?: { dof: Dof; value: { value: string; unit: string } };
  boundary_association: BoundaryAssociation;
};
export function boundaryMembers(records: readonly TableRow[], draft: BoundaryDraft): BoundaryMember[] {
  const boundaryId = text(draft.boundaryId, "Boundary ID");
  const label = text(draft.label, "Boundary label");
  if (draft.kind !== "equipment" && draft.kind !== "equipment_nozzle") throw new Error("Choose a boundary kind.");
  if (draft.coordinateSystem !== "global") throw new Error("Confirm the global coordinate system.");
  const association: BoundaryAssociation = { boundary_id: boundaryId, kind: draft.kind,
    equipment_reference: text(draft.equipmentReference, "Equipment reference"), coordinate_system: "global" };
  if (draft.kind === "equipment_nozzle") association.nozzle_reference = text(draft.nozzleReference, "Nozzle reference");
  const node = identityValue(draft.node);
  if (records.filter(n => n.kind === "node" && n.id === node).length !== 1) throw new Error("Choose an existing unique boundary node.");
  const provenance = text(draft.provenance, "Boundary provenance");
  const supports = records.filter(row => row.kind === "support");
  if (supports.some(s => s.id === boundaryId+":rigid" || s.id.startsWith(boundaryId+":spring:"))) {
    throw Error("Boundary ID already exists. Inspect the remaining members before creating another boundary.");
  }
  for (const dof of DOFS) if (!["free", "rigid", "spring"].includes(draft.dofs[dof].mode)) throw new Error(`Choose an explicit mode for ${dof}.`);
  const rigid = DOFS.filter(dof => draft.dofs[dof].mode === "rigid");
  const members: BoundaryMember[] = [];
  if (rigid.length) members.push({ id: `${boundaryId}:rigid`, label: `${label} / rigid ${rigid.join(",")}`, node, provenance,
    family: "anchor", restraints: rigid, boundary_association: association });
  for (const dof of DOFS) {
    const row = draft.dofs[dof];
    if (row.mode !== "spring") continue;
    const value = decimal(row.value);
    if (Number(value) <= 0) throw new Error(`${dof} stiffness must be positive.`);
    members.push({ id: `${boundaryId}:spring:${dof}`, label: `${label} / spring ${dof}`, node, provenance,
      family: "spring", restraints: [dof], stiffness: { dof, value: { value, unit: text(row.unit, `${dof} stiffness unit`) } }, boundary_association: association });
  }
  if (!members.length) throw new Error("All DOFs are free. Choose at least one rigid or spring DOF to create a boundary.");
  if (members.some(m => records.some(s => s.id === m.id))) throw new Error("A generated support ID already exists. Choose a new boundary ID.");
  return members;
}
export function memberNotes(member: BoundaryMember) {
  const association = member.boundary_association;
  const nozzle = association.nozzle_reference ? " / nozzle " + association.nozzle_reference : "";
  return [association.kind, association.equipment_reference + nozzle, association.coordinate_system,
    member.provenance].join(" · ");
}

export function buildBoundaryBatch(records: readonly TableRow[], draft: BoundaryDraft): Change[] {
  return boundaryMembers(records,draft).map((member,index) => {
    const values: Record<string,unknown> = {
      name: member.label, node: member.node, restraints: member.restraints,
      family: member.family === "spring" ? "linear_spring" : "anchor", notes:memberNotes(member),
    };
    if (member.stiffness) {
      const {dof,value:{value,unit}} = member.stiffness;
      const linear = dof.startsWith("U");
      if (linear) values.stiffness_axis = dof;
      values[linear ? "spring_stiffness" : "rotational_stiffness"] = {value:numeric(value),unit};
    }
    return {operation:"create_support",arguments:{target:member.id,position:records.length+index,values}};
  });
}

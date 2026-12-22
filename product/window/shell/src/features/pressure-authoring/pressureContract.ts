import type { TableRow } from "@swbpipe/tables";
import type { Change } from "../entry/types.js";

/** The two admitted straight-member shear models of the exact contract (T4-U8, D-6/O3). */
export type ShearModel = "euler_bernoulli" | "timoshenko_annulus_energy_v1";
/** The label and choices of shear deformation in straight members, in the order offered. The
 * Model settings control, this panel's selector and its status line all read these. */
export const SHEAR_MODEL_LABEL = "Shear deformation in straight members";
export const SHEAR_MODEL_CHOICES: readonly { value: ShearModel; label: string }[] = Object.freeze([
  { value: "timoshenko_annulus_energy_v1", label: "Included (Timoshenko)" },
  { value: "euler_bernoulli", label: "Not included (Euler–Bernoulli)" },
]);
const lowerFirst = (text: string) => text.charAt(0).toLowerCase() + text.slice(1);
/** A status line's clause for a selection, in the control's own words: "shear deformation in
 * straight members is included (Timoshenko)" or "... is not included (Euler–Bernoulli)". */
export function shearModelClause(model: ShearModel): string {
  return `${lowerFirst(SHEAR_MODEL_LABEL)} is ${lowerFirst(SHEAR_MODEL_CHOICES.find(choice => choice.value === model)!.label)}`;
}

export const PRESSURE_V3 = "exact_pressure_v3";

export function isShearModel(value: unknown): value is ShearModel {
  return value === "euler_bernoulli" || value === "timoshenko_annulus_energy_v1";
}

export function isPressureV3(project: TableRow): boolean {
  return project.fields.pressure_treatment?.entered?.value === PRESSURE_V3;
}

export function documentShearModel(project: TableRow): ShearModel | null {
  const selected = project.fields.shear_model?.entered?.value;
  return isShearModel(selected) ? selected : null;
}

export function isExactPressureContract(project: TableRow): boolean {
  return isPressureV3(project) && documentShearModel(project) !== null;
}

/** Do not re-enter an unchanged value or overwrite its author and origin. */
export function shearChangeAndActivationBatch(project:TableRow, treatment:string, pick:string): Change[] {
  if (treatment !== PRESSURE_V3 || !isShearModel(pick)) throw Error("Choose a pressure treatment and shear model.");
  const changes:Change[] = [];
  const setting = (values:Record<string,string>) => changes.push({operation:"set_model_setting",arguments:{target:project.id,values}});
  if (documentShearModel(project) !== pick) setting({shear_model:pick});
  if (!isPressureV3(project)) setting({pressure_treatment:treatment});
  if (!changes.length) throw Error("The selected pressure profile is already in use.");
  return changes;
}

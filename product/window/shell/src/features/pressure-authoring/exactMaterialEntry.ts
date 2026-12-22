// What a material form asks for on an exact-route document (cleanup C1; DEL-07-03 material editor): the
// elastic modulus and Poisson's ratio, with the shear modulus shown as derived from them, never entered.
import { numeric } from "../entry/encoding.js";
import type { EntryProps } from "../entry/types.js";
import { shown } from "@swbpipe/tables";

/** The constitutive basis an exact-route material states. */
export const EXACT_MATERIAL_BASIS = "homogeneous_isotropic_E_nu_v1";

/** The range the engine admits: −1 < ν < 0.5, finite, in unit 1 (operation_applier
 * pressure_authoring.rs `validate_nu`; product_physics pressure_material.rs). */
export function poissonRatioAdmitted(value: number): boolean {
  return Number.isFinite(value) && value > -1 && value < 0.5;
}

/** The entered text as an admitted ν, or null (blank, not a number, or outside the range). */
export function enteredPoissonRatio(text: string): number | null {
  const trimmed = text.trim();
  if (!trimmed) return null;
  try { numeric(trimmed); } catch { return null; }
  const value = Number(trimmed);
  return poissonRatioAdmitted(value) ? value : null;
}

export const DERIVED_SHEAR_MODULUS_PENDING = "Enter E and its unit, and Poisson ratio in unit 1, to see the derived shear modulus.";
export const POISSON_RATIO_REFUSAL = "Poisson ratio requires explicit unit 1 and −1 < ν < 0.5.";

/** A derived value is returned in Pa by the native reader. Keep the original
 * decimal tokens on both the read and the subsequent edit. */
export async function derivedShearModulusText(read:EntryProps["read"], elasticModulusText:string,
  poissonRatioText:string, unit:string, poissonRatioUnit:string):Promise<string> {
  const e = Number(elasticModulusText);
  const nu = enteredPoissonRatio(poissonRatioText);
  if (!Number.isFinite(e) || e <= 0 || nu === null || poissonRatioUnit !== "1" || !unit) {
    return DERIVED_SHEAR_MODULUS_PENDING;
  }
  const answer = await read("derive_shear_modulus", {
    elastic_modulus:numeric(elasticModulusText),unit,poisson_ratio:numeric(poissonRatioText),
  }) as {value:number;unit:string};
  if (answer.unit !== "Pa" || !Number.isFinite(answer.value)) throw Error("Invalid native shear modulus.");
  return "Derived shear modulus · " + shown(answer);
}

// What a material form asks for on an exact-route document (cleanup C1; DEL-07-03 material editor): the
// elastic modulus and Poisson's ratio, with the shear modulus shown as derived from them, never entered.
import { DERIVED_SHEAR_MODULUS_PENDING, derivedShearModulusLine } from "../../services/exactModelWords";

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
  const value = Number(trimmed);
  return poissonRatioAdmitted(value) ? value : null;
}

/** G = E / (2(1 + ν)), in E's unit: the exact route's own derivation (DEL-05-03), shown, not stored. */
export function derivedShearModulus(elasticModulus: number, poissonRatio: number): number {
  return elasticModulus / (2 * (1 + poissonRatio));
}

/** The line a form shows under E and ν: the derived G with E's unit once E (a value and its unit) and ν are entered,
 * else that it will be. A form whose ν has its own unit field passes that unit: ν is a pure number, so G is derived
 * only while it is "1" (PR 703 round three); a form whose ν unit is fixed at 1 passes none. */
export function derivedShearModulusText(elasticModulusText: string, poissonRatioText: string, unit: string, poissonRatioUnit?: string): string {
  const e = Number(elasticModulusText.trim());
  const nu = enteredPoissonRatio(poissonRatioText);
  const nuUnitAdmitted = poissonRatioUnit === undefined || poissonRatioUnit.trim() === "1";
  if (!elasticModulusText.trim() || !Number.isFinite(e) || e <= 0 || nu === null || !nuUnitAdmitted || !unit.trim()) return DERIVED_SHEAR_MODULUS_PENDING;
  return derivedShearModulusLine(`${shownNumber(derivedShearModulus(e, nu))} ${unit.trim()}`);
}

/** A derived value as a person reads it: twelve significant figures, without binary64 noise. */
export function shownNumber(value: number): string {
  return String(Number(value.toPrecision(12)));
}

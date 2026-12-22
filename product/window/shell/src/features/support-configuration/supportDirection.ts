import { decimal, type TableRow } from "@swbpipe/tables";
import { numeric } from "../entry/controls.js";

export const DIRECTION_AXES = ["x", "y", "z"] as const;
export type DirectionAxis = (typeof DIRECTION_AXES)[number];
/** The three inputs' text, kept exactly as typed. */
export type DirectionText = Record<DirectionAxis, string>;
export const EMPTY_DIRECTION_TEXT: DirectionText = Object.freeze({ x: "", y: "", z: "" });

export const DIRECTION_REFUSAL = {
  partial: (missing: readonly DirectionAxis[]) =>
    `Direction needs all three components (x, y, z), or none. Enter ${missing.join(", ")}, or clear the direction. A blank component is not taken as zero.`,
  notNumber: (axis: DirectionAxis) => `Direction ${axis} is not a number. Enter a plain decimal number (no unit).`,
} as const;

/** A direction is a vector of dimensionless quantities. Never normalize, round
 * or fill a missing component. Native validation checks whether it can act. */
export function parseDirectionEntry(text: DirectionText) {
  const blank = DIRECTION_AXES.filter((axis) => text[axis].trim() === "");
  if (blank.length === DIRECTION_AXES.length) return null;
  if (blank.length > 0) throw new Error(DIRECTION_REFUSAL.partial(blank));
  return Object.fromEntries(DIRECTION_AXES.map(axis => {
    try {
      return ["direction_" + axis, {value: numeric(decimal(text[axis])), unit: "1"}];
    } catch {
      throw new Error(DIRECTION_REFUSAL.notNumber(axis));
    }
  }));
}

/** Each component's shortest round-trip text, including signed zero. */
export function storedDirectionText(support: TableRow): string | null {
  const entries = DIRECTION_AXES.map(axis => support.fields["direction_" + axis]?.entered?.value);
  if (entries.every(value => value === undefined)) return null;
  return "(" + entries.map(entry => entry && typeof entry === "object" && "unit" in entry
    ? (Object.is(entry.value, -0) ? "-0" : String(entry.value)) : "absent").join(", ") + ")";
}

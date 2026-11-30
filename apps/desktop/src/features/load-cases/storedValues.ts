// DEL-07-03: one reading of a load case's stored test condition and condition use, shared by the Hydrostatic
// test section, the Conditions control and their summaries. A stored value is absent, in the form the control
// edits, or not in it. A value not in the form is shown as stored, its JSON quoted; the form does not read it,
// offers no control to edit it, and offers Clear. Nothing here judges the value: the engine does that.
import type { ConditionUse, TestCondition } from "../../types";

export type Stored<T> =
  | Readonly<{ state: "absent" }>
  | Readonly<{ state: "form"; value: T }>
  | Readonly<{ state: "not-form"; json: string }>;

/** A stored value's JSON as stored. */
export function storedJson(value: unknown): string {
  const text = JSON.stringify(value);
  return text === undefined ? String(value) : text;
}

const isRecord = (value: unknown): value is Record<string, unknown> => Boolean(value) && typeof value === "object" && !Array.isArray(value);
const notForm = (value: unknown) => Object.freeze({ state: "not-form" as const, json: storedJson(value) });

/** The form the Hydrostatic test section edits: `{ kind: "hydrostatic", held_supports }`, the held choice
 * one of the two the section offers, and nothing else. */
export function readTestCondition(value: unknown): Stored<TestCondition> {
  if (value === undefined) return Object.freeze({ state: "absent" as const });
  if (!isRecord(value)) return notForm(value);
  const keys = Object.keys(value).sort();
  if (keys.join(",") !== "held_supports,kind" || value.kind !== "hydrostatic" || (value.held_supports !== "springs_and_constant_effort" && value.held_supports !== "none")) return notForm(value);
  return Object.freeze({ state: "form" as const, value: value as TestCondition });
}

const KEY_MEMBERS = new Set(["temperature", "pressure", "contents_density"]);
const MARK_MEMBERS = new Set(["added_weight", "wind_exposure"]);

/** The form the Conditions control reads: a record whose members are the five a condition use has, each key
 * member a non-empty string and each mark a boolean. */
export function readConditionUse(value: unknown): Stored<ConditionUse> {
  if (value === undefined) return Object.freeze({ state: "absent" as const });
  if (!isRecord(value)) return notForm(value);
  for (const [member, item] of Object.entries(value)) {
    if (KEY_MEMBERS.has(member) ? !(typeof item === "string" && item.trim() !== "") : MARK_MEMBERS.has(member) ? typeof item !== "boolean" : true) return notForm(value);
  }
  return Object.freeze({ state: "form" as const, value: value as ConditionUse });
}

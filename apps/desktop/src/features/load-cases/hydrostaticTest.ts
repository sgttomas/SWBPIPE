// DEL-05-01 REQ-014, owned for the desktop by DEL-07-03: the hydrostatic test case as a person
// sets it up in the Loads stage's case editor.
// - The intent: `set_load_case_test_condition` / `clear_load_case_test_condition` (target `Load`,
//   field path `test_condition`; core/model_operations/operation_applier/src/condition_set_authoring.rs),
//   the whole TestCondition as JSON text or `not_present`. The operation engine checks it before it
//   is queued, as every other case edit; nothing here writes the model.
// - The model checks' findings for the case: their own findings that name the case at their code's case
//   position (`findingRoles.ts`, read from the engine's source), each shown with the engine's code and
//   its own message, as returned. The desktop composes no advice about what a finding means.
import type { Diagnostic, EditorOperationIntent, PreviewModel, TestCondition } from "../../types";
import { modelDataIntent, type Canonicalize } from "../model-data/modelDataIntents";
import { NOT_PRESENT } from "../condition-sets/conditionSetIntents";
import { findingFor } from "./findingRoles";

type LoadCase = PreviewModel["load_cases"][number];
export type HeldSupportsChoice = TestCondition["held_supports"];

export const HELD_SUPPORTS_TEXT: Readonly<Record<HeldSupportsChoice, string>> = Object.freeze({
  springs_and_constant_effort: "Springs and constant-effort supports held",
  none: "No supports held"
});

/** What each held choice does in the solve, as the engine's own statement of the test says it. */
export const HELD_SUPPORTS_EXPLANATION: Readonly<Record<HeldSupportsChoice, string>> = Object.freeze({
  springs_and_constant_effort:
    "Each spring, variable spring and constant-effort support is held: on the degree of freedom it acts on it becomes a rigid restraint at zero displacement from the entered geometry, with neither its stiffness nor its force acting. Its reaction is reported under its own name.",
  none: "Every support acts as it does in any other case."
});

const SOURCE = { source_ref: "apps/desktop/src/features/load-cases", source_channel: "local_desktop_preview", source_role: "gui_editor" } as const;

/** Set (`next` the whole test condition) or clear (`next` null) a load case's test condition. */
export async function testConditionIntent(canonicalize: Canonicalize, loadCase: LoadCase, next: TestCondition | null): Promise<EditorOperationIntent> {
  const before = loadCase.test_condition === undefined ? NOT_PRESENT : await canonicalize(loadCase.test_condition);
  const intent = modelDataIntent({
    objectType: "Load",
    ref: loadCase.id,
    changeKind: next === null ? "clear_load_case_test_condition" : "set_load_case_test_condition",
    fieldPath: "test_condition",
    before,
    after: next === null ? NOT_PRESENT : JSON.stringify(next),
    label: next === null ? "Clear hydrostatic test" : "Mark as hydrostatic test"
  });
  return {
    ...intent,
    source: { ...SOURCE },
    change: { ...intent.change, source_note: "User-chosen hydrostatic test condition of this load case: the test and the held supports are each the person's choice; nothing is defaulted." }
  };
}

/** The model checks' findings for `caseId`, as the checks return them, in the report's order: `named`,
 * those whose references give the case at their code's case position (`findingRoles.ts`, the engine's
 * roles); and `unread`, those whose code the table does not read for roles but whose references include the
 * case's id. Nothing is grouped, worded or inferred: each finding is shown with its own code and message. */
export function caseFindings(findings: readonly Diagnostic[], caseId: string, model: PreviewModel): { named: Diagnostic[]; unread: Diagnostic[] } {
  const named: Diagnostic[] = [];
  const unread: Diagnostic[] = [];
  for (const finding of findings) {
    const found = findingFor(finding, caseId, model);
    if (found.kind === "belongs") named.push(finding);
    else if (found.kind === "unread") unread.push(finding);
  }
  return { named, unread };
}

/** One condition set's statement of a key's contents density, as the set holds it. */
export type SetDensity = Readonly<{ set: string; density: string | null; pipes: number }>;

const quantityText = (value: unknown): string | null => {
  if (!value || typeof value !== "object" || Array.isArray(value)) return null;
  const { value: number, unit } = value as { value?: unknown; unit?: unknown };
  return typeof number === "number" && Number.isFinite(number) && typeof unit === "string" && unit ? `${number} ${unit}` : null;
};

/** The condition keys whose condition states a contents density, each with every condition set
 * that holds the key with a density: that set's own density, as the set states it, and how many
 * pipes name the set. The engine takes each weighted pipe's contents from that pipe's own set, so
 * no density is joined to another set's name. First-appearance order. */
export function contentsConditionKeys(model: PreviewModel): Array<{ key: string; sets: SetDensity[] }> {
  const found: Array<{ key: string; sets: SetDensity[] }> = [];
  for (const set of model.condition_sets ?? []) for (const condition of set.conditions ?? []) {
    if (typeof condition.key !== "string" || !condition.key || condition.contents_density === undefined || condition.contents_density === null) continue;
    const pipes = model.pipe_segments.filter((pipe) => pipe.condition_set_ref === set.id).length;
    const entry = found.find((item) => item.key === condition.key) ?? (found.push({ key: condition.key, sets: [] }), found[found.length - 1]);
    if (!entry.sets.some((item) => item.set === set.id)) entry.sets.push({ set: set.id, density: quantityText(condition.contents_density), pipes });
  }
  return found;
}

/** An option's words: the key, then each set's own density. Where the sets state different
 * densities the option says that each pipe takes its own set's; a set no pipe names is said so. */
export function contentsOptionText(item: { key: string; sets: readonly SetDensity[] }): string {
  const named = (entry: SetDensity) => `${entry.set}${entry.pipes === 0 ? " (named by no pipe)" : ""}`;
  const shown = (entry: SetDensity) => entry.density ?? "a density not stated as a quantity";
  const densities = new Set(item.sets.map(shown));
  if (item.sets.length === 1) return `${item.key}: ${shown(item.sets[0])} (${named(item.sets[0])})`;
  if (densities.size === 1) return `${item.key}: ${shown(item.sets[0])} in each of ${item.sets.map(named).join(", ")}`;
  return `${item.key}: differs by condition set, each pipe takes its own set's: ${item.sets.map((entry) => `${shown(entry)} in ${named(entry)}`).join("; ")}`;
}

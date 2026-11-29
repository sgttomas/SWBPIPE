// DEL-05-01 REQ-014, owned for the desktop by DEL-07-03: the hydrostatic test case as a person
// sets it up in the Loads stage's case editor.
// - The intent: `set_load_case_test_condition` / `clear_load_case_test_condition` (target `Load`,
//   field path `test_condition`; core/model_operations/operation_applier/src/condition_set_authoring.rs),
//   the whole TestCondition as JSON text or `not_present`. The operation engine checks it before it
//   is queued, as every other case edit; nothing here writes the model.
// - What the case still needs: the model checks' own findings for the case (the solve's judgement,
//   `core/product_physics/src/hydrostatic.rs` `judge`, run by the checks before stiffness
//   formation), said in an engineer's words with the code and the engine's message kept for Details.
//   No rule of the engine is restated here: a finding is grouped and worded by its code and the
//   identity the engine gave it, never inferred from the model.
import type { Diagnostic, EditorOperationIntent, PreviewModel, TestCondition } from "../../types";
import { modelDataIntent, type Canonicalize } from "../model-data/modelDataIntents";
import { NOT_PRESENT } from "../condition-sets/conditionSetIntents";

type LoadCase = PreviewModel["load_cases"][number];
export type HeldSupportsChoice = TestCondition["held_supports"];

export const HELD_SUPPORTS_TEXT: Readonly<Record<HeldSupportsChoice, string>> = Object.freeze({
  springs_and_constant_effort: "Springs and constant-effort supports held",
  none: "No supports held"
});

/** What each held choice does in the solve, as the engine's own statement of the test says it. */
export const HELD_SUPPORTS_EXPLANATION: Readonly<Record<HeldSupportsChoice, string>> = Object.freeze({
  springs_and_constant_effort:
    "Each spring, variable spring and constant-effort support is held: on the degree of freedom it acts on it becomes a rigid restraint at zero displacement from the drawn geometry, with neither its stiffness nor its force acting. Its reaction is reported under its own name.",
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

/** The codes of the solve's judgement of a hydrostatic test case and of the condition lookup its
 * contents go through. Everything else the checks say of the case is listed as it is. */
const TEST_CODE = /^(LOAD_CASE_TEST_|OPERATING_CONDITION_|COMBINATION_HYDROSTATIC_TEST_WITHHELD$|LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED$)/;

export type CaseNeed = Readonly<{
  /** A stable key for the group. */
  key: string;
  /** What is missing or wrong, in an engineer's words. */
  what: string;
  /** What to do about it, and where. */
  todo: string;
  /** The entities the findings name besides the case (pipes, supports, loads, sets). */
  named: readonly string[];
  /** The findings behind the line: code and the engine's message, for Details. */
  findings: readonly Diagnostic[];
}>;

/** Where a test case has no generated weight of its own. The self-weight plan makes a new case and
 * adds weight to no existing case, so the way to a test case's own weight is to start the case there. */
export const NEW_WEIGHT_CASE = "The self-weight plan cannot add weight to a case that already exists. Start the test case from Plan self-weight loads (Model stage, Self weight) under a new case ID; give that case its pressure regions, the test mark and the test contents; then delete this case.";

const others = (finding: Diagnostic, caseId: string) =>
  (finding.affected_refs ?? []).filter((ref) => ref !== caseId && ref !== "contents_density" && ref !== "pressure_regions");

/** Short names for a list of references: the first few and how many more. */
export function namedList(refs: readonly string[], shown = 6): string {
  const unique = [...new Set(refs)];
  const head = unique.slice(0, shown).map((ref) => ref.replace(/^[A-Za-z_]+:/, ""));
  return unique.length > shown ? `${head.join(", ")} and ${unique.length - shown} more` : head.join(", ");
}

/** One group of findings: its words by code (and, for the self-weight code, by the identity
 * the engine gave the finding). */
function wordsFor(code: string, id: string, named: readonly string[]): { group: string; what: string; todo: string } {
  const list = namedList(named);
  switch (code) {
    case "LOAD_CASE_TEST_CONDITION_PRESSURE_FREE":
      return { group: code, what: "This document is not set up for internal pressure, so a hydrostatic test case cannot be solved on it.", todo: "Clear the test from this case, or work on a document set up for internal pressure." };
    case "LOAD_CASE_TEST_PRESSURE_REGION_REQUIRED":
      return { group: code, what: "The test pressure is not stated: this case has no pressure region.", todo: "In Pressure, add the case's pressure regions at the test pressure (a region at zero counts)." };
    case "LOAD_CASE_TEST_CONTENTS_UNSELECTED":
      return { group: code, what: "The test contents are not chosen.", todo: "In Conditions, choose the condition whose contents density the test uses." };
    case "LOAD_CASE_TEST_SELF_WEIGHT_MISSING":
      return { group: code, what: "The case has no generated weight of its own for the test contents to enter.", todo: NEW_WEIGHT_CASE };
    case "LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID":
      if (id.includes(":test:contents-unlisted:")) return { group: `${code}:unlisted`, what: `The case's generated weight is not among its load sources (${list}), so the case would apply none of it.`, todo: "In Reference state, add each of these weight loads to the case's load sources at factor 1." };
      if (/:test:contents:[^:]+:mass$/.test(id)) return { group: `${code}:mass`, what: `The weight with the test contents cannot be formed for ${list}.`, todo: "Read Details for what the self-weight calculation lacks, and supply it on the pipe or its section." };
      return { group: `${code}:load`, what: `Weight load ${list} cannot take the test contents: it is a manual or older weight, or it was generated for another case.`, todo: `Remove that load from the case. If that leaves the case without generated weight of its own: ${NEW_WEIGHT_CASE}` };
    case "LOAD_CASE_TEST_HELD_SUPPORT_DUPLICATE":
      return { group: code, what: `Supports ${list} would be held on the same degree of freedom of one node, so the split of the reaction between them is not determined.`, todo: "Keep one support on that degree of freedom, or choose No supports held." };
    case "LOAD_CASE_TEST_HELD_SUPPORT_RESTRAINED":
      return { group: code, what: `A held support acts where another support already restrains (${list}).`, todo: "Remove the overlapping restraint, or choose No supports held." };
    case "LOAD_CASE_TEST_HELD_SUPPORT_UNFORMED":
      return { group: code, what: `A support to be held cannot be made rigid (${list}).`, todo: "Read Details for the reason; correct the support, or choose No supports held." };
    case "LOAD_CASE_TEST_HELD_SUPPORT_MOTION":
      return { group: code, what: `A movement is prescribed at a held support (${list}); a held support stays at zero displacement.`, todo: "Remove the movement from this case, or choose No supports held." };
    case "OPERATING_CONDITION_SET_MISSING":
      return { group: code, what: `Pipes name no condition set (${list}); the test contents are taken from each pipe's condition set.`, todo: "Name the condition set on each of these pipes (Model, run sheet, condition-set column, or the pipe's properties)." };
    case "OPERATING_CONDITION_KEY_MISSING":
      return { group: code, what: `The chosen condition is not in the condition set of some pipes (${list}).`, todo: "Add the condition to that set, or name a set that has it on these pipes." };
    case "OPERATING_CONDITION_VALUE_MISSING":
      return { group: code, what: `The chosen condition states no contents density (${list}).`, todo: "Enter the test contents density on that condition (Condition sets)." };
    case "LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED":
      return { group: code, what: "The case takes values from the condition sets that a document set up for internal pressure does not take.", todo: "In Conditions, clear the condition use; only a hydrostatic test case's contents density is taken from a condition." };
    case "COMBINATION_HYDROSTATIC_TEST_WITHHELD":
      return { group: code, what: `A combination includes this test case (${list}); a test case is solved and reported on its own, and no combination includes it.`, todo: "Remove this case from that combination." };
    default:
      return { group: `${code}:other`, what: "The model checks state a finding for this case.", todo: "Read Details for the finding as the checks state it." };
  }
}

/** The model checks' findings for `caseId` that concern its test, in groups, each in words. A
 * finding of another code that names the case is listed under `other`, with the checks' message. */
export function caseNeeds(findings: readonly Diagnostic[], caseId: string): { needs: CaseNeed[]; other: Diagnostic[] } {
  const groups = new Map<string, { what: string; todo: string; named: string[]; findings: Diagnostic[]; code: string; id: string }>();
  const other: Diagnostic[] = [];
  for (const finding of findings) {
    if (!(finding.affected_refs ?? []).includes(caseId)) continue;
    if (!TEST_CODE.test(finding.code)) { other.push(finding); continue; }
    const named = others(finding, caseId);
    const { group } = wordsFor(finding.code, finding.id ?? "", named);
    const entry = groups.get(group) ?? { what: "", todo: "", named: [], findings: [], code: finding.code, id: finding.id ?? "" };
    entry.named.push(...named);
    entry.findings.push(finding);
    groups.set(group, entry);
  }
  const needs = [...groups.entries()].map(([key, entry]) => {
    const words = wordsFor(entry.code, entry.id, entry.named);
    return Object.freeze({ key, what: words.what, todo: words.todo, named: [...new Set(entry.named)], findings: entry.findings });
  });
  return { needs, other };
}

/** The condition keys whose condition states a contents density, with the sets that have each,
 * in first-appearance order. A key named in a set without a density is not offered for it. */
export function contentsConditionKeys(model: PreviewModel): Array<{ key: string; sets: string[] }> {
  const found: Array<{ key: string; sets: string[] }> = [];
  for (const set of model.condition_sets ?? []) for (const condition of set.conditions ?? []) {
    if (typeof condition.key !== "string" || !condition.key || condition.contents_density === undefined || condition.contents_density === null) continue;
    const entry = found.find((item) => item.key === condition.key);
    if (entry) { if (!entry.sets.includes(set.id)) entry.sets.push(set.id); }
    else found.push({ key: condition.key, sets: [set.id] });
  }
  return found;
}

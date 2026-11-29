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

/** The self-weight plan's methods (`core/product_physics/src/self_weight.rs`: `GENERATED_METHOD`, a pipe's
 * weight; `COMPONENT_WEIGHT_METHOD`, a component's). */
export const PLAN_WEIGHT_METHODS: ReadonlySet<string> = new Set(["pipe_mass_per_length_times_explicit_axis_acceleration/v2", "component_weight_at_center_of_gravity_global_offset/v1"]);

/** Whether a load is the case's own generated weight, as the engine tells one: the method its provenance
 * states is one of the plan's, and its id is the one the plan forms for this case
 * (`load:self-weight:<length>:<case>:…`, `hydrostatic.rs` `generated_id`). A manual override, a legacy
 * weight, a weight generated for another case, or any load given such an id by hand is not. */
export function isOwnGeneratedWeight(load: unknown, caseId: string): boolean {
  if (!load || typeof load !== "object") return false;
  const record = load as { id?: unknown; provenance?: unknown };
  if (typeof record.id !== "string" || !record.id.startsWith(`load:self-weight:${caseId.length}:${caseId}:`) || typeof record.provenance !== "string") return false;
  try {
    const method = (JSON.parse(record.provenance) as { method?: unknown }).method;
    return typeof method === "string" && PLAN_WEIGHT_METHODS.has(method);
  } catch {
    return false;
  }
}

const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
const ids = (refs: readonly string[]) => namedList(refs);

/** For every member of a load case (the model schema's LoadCase): what a new case started in the
 * self-weight plan needs of it and how it is carried across, or null where the new case gets it from the
 * plan or the case does not hold it. Typed over every key of the load case, so a member added to the type
 * is a compile error here; the test holds the list to the schema's members. */
export const HOLDING_MEMBERS: { readonly [K in keyof Required<LoadCase>]: (loadCase: LoadCase) => string | null } = {
  id: () => null, // the new case has its own, entered in the plan
  label: () => null, // entered in the plan
  provenance: () => null, // entered in the plan
  kind: (loadCase) => `its kind, ${loadCase.kind}, and status, ${loadCase.status}, set again in Case`,
  status: () => null, // said with the kind
  tags: (loadCase) => (loadCase.tags?.length ? `its tags (${loadCase.tags.join(", ")}), entered again in its properties` : null),
  notes: (loadCase) => (loadCase.notes ? "its notes, entered again in its properties" : null),
  primitive_loads: (loadCase) => {
    const other = (loadCase.primitive_loads ?? []).filter((load) => !isOwnGeneratedWeight(load, loadCase.id)).map((load) => String((load as { id?: unknown }).id ?? "an unnamed load"));
    return other.length ? `its ${count(other.length, "load", "loads")} other than its own generated weight (${ids(other)}), each entered again on the new case with Add load, since no command copies loads between cases` : null;
  },
  pressure_regions: (loadCase) => (loadCase.pressure_regions === undefined ? null : loadCase.pressure_regions.length
    ? `its ${count(loadCase.pressure_regions.length, "pressure region", "pressure regions")}, which Pressure on the new case can copy from ${loadCase.id}`
    : "its pressure regions, stated as an empty list, stated again in Pressure"),
  modulus_basis_ref: (loadCase) => (loadCase.modulus_basis_ref ? `its modulus basis, ${loadCase.modulus_basis_ref}, entered again in its properties` : null),
  modulus_basis_temperature: (loadCase) => (loadCase.modulus_basis_temperature ? `its modulus basis temperature, ${loadCase.modulus_basis_temperature.value} ${loadCase.modulus_basis_temperature.unit}, entered again in its properties` : null),
  equivalent_static: (loadCase) => (loadCase.equivalent_static ? "its wind or seismic generation inputs, entered again in its properties" : null),
  analysis_state: (loadCase) => {
    const state = loadCase.analysis_state as { load_sources?: unknown[] } | null | undefined;
    if (state === undefined || state === null) return null;
    const sources = Array.isArray(state.load_sources) ? state.load_sources.length : 0;
    return `its analysis state with ${count(sources, "load source", "load sources")}, which Reference state on the new case can copy from ${loadCase.id}; the copy names ${loadCase.id}'s loads, so the new case's load sources are then made to name its own loads`;
  },
  condition_use: (loadCase) => {
    const use = loadCase.condition_use;
    if (!use) return null;
    const parts: string[] = [];
    if (typeof use.contents_density === "string") parts.push(`its test contents, condition ${use.contents_density}, chosen again in Conditions`);
    const others = Object.entries(use).filter(([key]) => key !== "contents_density" || typeof use.contents_density !== "string").map(([key, value]) => `${key} ${typeof value === "string" ? value : JSON.stringify(value)}`);
    if (others.length) parts.push(`its condition use (${others.join(", ")}), entered again in Conditions`);
    return parts.join("; ");
  },
  test_condition: (loadCase) => (loadCase.test_condition ? `its test mark, ${loadCase.test_condition.held_supports === "none" ? "no supports held" : "springs and constant-effort supports held"}, set again in Hydrostatic test` : null)
};

/** The combinations that name `caseId`, by the members a combination names a case with. */
export function combinationsNaming(model: PreviewModel, caseId: string): string[] {
  const names = (value: unknown) => value === caseId;
  return (model.combinations ?? []).filter((combination) => {
    const record = combination as unknown as Record<string, unknown>;
    return (Array.isArray(record.terms) && record.terms.some((term) => term && typeof term === "object" && names((term as Record<string, unknown>).load_case)))
      || names(record.minuend_id) || names(record.subtrahend_id)
      || (Array.isArray(record.operand_ids) && record.operand_ids.some(names));
  }).map((combination) => combination.id);
}

/** What a new case would need of `caseId` before that case is deleted, member by member, with how each
 * is carried across, what else names the case, and what the deletion removes. Ids are shown as the model
 * holds them. A stored member this list does not describe is named, so the list never claims more than it covers. */
export function replacementText(model: PreviewModel, caseId: string): string {
  const loadCase = model.load_cases.find((item) => item.id === caseId);
  if (!loadCase) return `${caseId} is not in the model.`;
  const handlers = HOLDING_MEMBERS as Record<string, (loadCase: LoadCase) => string | null>;
  const parts = Object.keys(handlers).map((key) => handlers[key](loadCase)).filter((part): part is string => Boolean(part));
  const undescribed = Object.keys(loadCase).filter((key) => !Object.hasOwn(handlers, key));
  if (undescribed.length) parts.push(`members this list does not describe (${undescribed.join(", ")}), entered again on the new case`);
  const naming: string[] = [];
  const combinations = combinationsNaming(model, caseId);
  if (combinations.length) naming.push(`${combinations.length === 1 ? "combination" : "combinations"} ${ids(combinations)}`);
  const elongation = (model.model_settings as { pressure_elongation?: { operating_load_cases?: unknown[] } } | undefined)?.pressure_elongation;
  if (Array.isArray(elongation?.operating_load_cases) && elongation!.operating_load_cases!.includes(caseId)) naming.push("the pressure-elongation setting");
  const needs = parts.length ? ` Before ${caseId} is deleted, the new case needs what ${caseId} holds: ${parts.join("; ")}.` : "";
  const named = naming.length ? ` ${caseId} is named by ${naming.join(" and ")}: change each to name the new case first; the engine refuses the deletion while any names it.` : "";
  return `${needs}${named} Deleting ${caseId} removes everything it holds.`.trim();
}

/** Where a test case has no generated weight of its own. The self-weight plan makes a new case and adds
 * weight to no existing case, so the way to a test case's own weight is a new case started there, which
 * then needs what this case holds before this one is deleted. */
export function newWeightCaseText(model: PreviewModel | undefined, caseId: string): string {
  const lead = "The self-weight plan cannot add weight to a case that already exists, so the test case's own weight comes from a new case started in Plan self-weight loads (Model stage, Self weight) under a new case ID.";
  return model ? `${lead} ${replacementText(model, caseId)}` : `${lead} Before this case is deleted, the new case needs everything this one holds, entered or copied on it; deleting this case removes everything it holds.`;
}

/** A list of references as given: the first few and how many more. */
export function namedList(refs: readonly string[], shown = 6): string {
  const unique = [...new Set(refs)];
  // Ids are shown as the engine or the model gives them: stripping a prefix can make distinct ids look alike.
  const head = unique.slice(0, shown);
  return unique.length > shown ? `${head.join(", ")} and ${unique.length - shown} more` : head.join(", ");
}

/** One finding's words: the group it joins and what it says, reading its references in the roles the
 * engine gives them (`core/product_physics/src/hydrostatic.rs`): for a case's finding the case first,
 * then, by code, pipes, supports, a node, loads, a condition set and key; for a combination's, the
 * combination first. A finding of a code this form does not know is said to exist, with its words
 * left to Details. */
type Words = { group: string; what: (all: Roles[]) => string; todo: string };
type Roles = { refs: string[] };

const at = (finding: Diagnostic) => finding.affected_refs ?? [];
const pipesOf = (all: Roles[]) => all.map((item) => item.refs[1]).filter(Boolean);
const loadsOf = (all: Roles[]) => all.map((item) => item.refs[item.refs.length - 1]).filter(Boolean);

function wordsFor(finding: Diagnostic, context: { model?: PreviewModel; caseId: string }): Words {
  const code = finding.code;
  const id = finding.id ?? "";
  const refs = at(finding);
  switch (code) {
    case "LOAD_CASE_TEST_CONDITION_PRESSURE_FREE":
      return { group: code, what: () => "This document is not set up for internal pressure, so a hydrostatic test case cannot be solved on it.", todo: "Clear the test from this case (clearing removes the test mark only), or work on a document set up for internal pressure." };
    case "LOAD_CASE_TEST_PRESSURE_REGION_REQUIRED":
      return { group: code, what: () => "The test pressure is not stated: this case's pressure regions are an empty list.", todo: "In Pressure, add the case's pressure regions at the test pressure (a region at zero counts)." };
    case "LOAD_CASE_TEST_CONTENTS_UNSELECTED":
      return { group: code, what: () => "The test contents are not chosen.", todo: "In Conditions, choose the condition whose contents density the test uses." };
    case "LOAD_CASE_TEST_SELF_WEIGHT_MISSING":
      return { group: code, what: () => "The case has no generated weight of its own for the test contents to enter.", todo: newWeightCaseText(context.model, context.caseId) };
    case "LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID":
      // References: [case, load] for an unlisted or unusable load; [case, pipe, load] where the weight cannot be formed.
      if (id.includes(":test:contents-unlisted:")) return { group: `${code}:unlisted`, what: (all) => { const loads = [...new Set(loadsOf(all))]; return loads.length === 1 ? `The case's generated weight load ${namedList(loads)} is not among its load sources, so the case would apply none of that weight.` : `The case's generated weight loads ${namedList(loads)} are not among its load sources, so the case would apply none of that weight.`; }, todo: "In Reference state, add each of these weight loads to the case's load sources at factor 1." };
      if (/:test:contents:[^:]+:mass$/.test(id)) return { group: `${code}:mass`, what: (all) => { const pipes = [...new Set(pipesOf(all))]; return `The weight with the test contents cannot be formed for ${pipes.length === 1 ? "pipe" : "pipes"} ${namedList(pipes)}.`; }, todo: "Read Details for what the self-weight calculation lacks, and supply it on the pipe or its section." };
      return { group: `${code}:load`, what: (all) => { const loads = [...new Set(loadsOf(all))]; return loads.length === 1 ? `Weight load ${namedList(loads)} cannot take the test contents: it is a manual or older weight, or was generated for another case or target.` : `Weight loads ${namedList(loads)} cannot take the test contents: each is a manual or older weight, or was generated for another case or target.`; }, todo: `Remove such a load from the case; removing a load removes it and its magnitude from this case. If that leaves the case without generated weight of its own: ${newWeightCaseText(context.model, context.caseId)}` };
    case "LOAD_CASE_TEST_HELD_SUPPORT_DUPLICATE":
      // References: [case, the supports…, the node]. One finding per node.
      return { group: `${code}:${id}`, what: () => `Held supports ${namedList(refs.slice(1, -1))} act on one degree of freedom at node ${namedList(refs.slice(-1))}, so the split of the reaction between them is not determined.`, todo: "Keep one support on that degree of freedom (a support removed is removed from every case), or choose No supports held." };
    case "LOAD_CASE_TEST_HELD_SUPPORT_RESTRAINED":
      // References: [case, the held support, the support that already restrains].
      return { group: `${code}:${id}`, what: () => `Held support ${namedList(refs.slice(1, 2))} acts on a degree of freedom that support ${namedList(refs.slice(2, 3))} already restrains.`, todo: "Remove the overlapping restraint (it is removed from that support in every case), or choose No supports held." };
    case "LOAD_CASE_TEST_HELD_SUPPORT_UNFORMED":
      // References: [case, the support] or [case, the support, the node it names].
      return { group: `${code}:${id}`, what: () => `Support ${namedList(refs.slice(1, 2))} cannot be made a rigid restraint for the test.`, todo: "Read Details for the reason; correct the support, or choose No supports held." };
    case "LOAD_CASE_TEST_HELD_SUPPORT_MOTION":
      // References: [case, the support, the load] or [case, the support].
      return { group: `${code}:${id}`, what: () => `A movement is prescribed at held support ${namedList(refs.slice(1, 2))}${refs.length > 2 ? ` (load ${namedList(refs.slice(2, 3))})` : ""}; a held support stays at zero displacement.`, todo: "Remove the movement from this case (that removes it from this case only), or choose No supports held." };
    case "OPERATING_CONDITION_SET_MISSING":
      // References: [case, pipe, "contents_density"].
      return { group: code, what: (all) => { const pipes = [...new Set(pipesOf(all))]; return `${pipes.length === 1 ? "Pipe" : "Pipes"} ${namedList(pipes)} ${pipes.length === 1 ? "names" : "name"} no condition set; the test contents are taken from each pipe's own condition set.`; }, todo: "Name the condition set on each of these pipes (the pipe's Condition set field)." };
    case "OPERATING_CONDITION_KEY_MISSING":
      // References: [case, pipe, set, key, "contents_density"]. One group per set and key.
      return { group: `${code}:${refs[2]}:${refs[3]}`, what: (all) => { const pipes = [...new Set(pipesOf(all))]; return `Condition set ${namedList(refs.slice(2, 3))} has no condition ${refs[3] ?? ""}, which ${pipes.length === 1 ? `pipe ${namedList(pipes)} takes its` : `pipes ${namedList(pipes)} take their`} test contents from.`; }, todo: "Add the condition to that set, or name a set that has it on these pipes." };
    case "OPERATING_CONDITION_VALUE_MISSING":
      return { group: `${code}:${refs[2]}:${refs[3]}`, what: (all) => { const pipes = [...new Set(pipesOf(all))]; return `Condition ${refs[3] ?? ""} of set ${namedList(refs.slice(2, 3))} states no contents density (${pipes.length === 1 ? "pipe" : "pipes"} ${namedList(pipes)}).`; }, todo: "Enter the test contents density on that condition (Condition sets)." };
    case "LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED":
      return { group: code, what: () => "The case takes values from the condition sets that a document set up for internal pressure does not take.", todo: "In Conditions, clear the condition use (clearing removes the whole use, every member of it); only a hydrostatic test case's contents density is taken from a condition, stated alone." };
    case "COMBINATION_HYDROSTATIC_TEST_WITHHELD":
      // References: [the combination, the test cases it reaches…].
      return { group: code, what: (all) => { const combinations = [...new Set(all.map((item) => item.refs[0]))]; return combinations.length === 1 ? `Combination ${namedList(combinations)} has this test case among its operands and is withheld; a combination that includes a test case is not defined.` : `Combinations ${namedList(combinations)} have this test case among their operands and are withheld; a combination that includes a test case is not defined.`; }, todo: "Report the test case on its own. Removing it from a combination changes what that combination forms." };
    default:
      return { group: `${code}:other`, what: () => "The model checks state a finding for this case that this form does not explain.", todo: "Read Details for the finding as the checks state it." };
  }
}

/** The model checks' findings for `caseId` that concern its test, in groups, each in words. A
 * finding of another code that names the case is listed under `other`, with the checks' message. */
export function caseNeeds(findings: readonly Diagnostic[], caseId: string, model?: PreviewModel): { needs: CaseNeed[]; other: Diagnostic[] } {
  const groups = new Map<string, { words: Words; roles: Roles[]; findings: Diagnostic[] }>();
  const other: Diagnostic[] = [];
  for (const finding of findings) {
    if (!at(finding).includes(caseId)) continue;
    if (!TEST_CODE.test(finding.code)) { other.push(finding); continue; }
    const words = wordsFor(finding, { model, caseId });
    const entry = groups.get(words.group) ?? { words, roles: [], findings: [] };
    entry.roles.push({ refs: at(finding) });
    entry.findings.push(finding);
    groups.set(words.group, entry);
  }
  const needs = [...groups.entries()].map(([key, entry]) => Object.freeze({
    key,
    what: entry.words.what(entry.roles),
    todo: entry.words.todo,
    named: [...new Set(entry.roles.flatMap((item) => item.refs.filter((ref) => ref !== caseId && ref !== "contents_density" && ref !== "pressure_regions")))],
    findings: entry.findings
  }));
  return { needs, other };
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

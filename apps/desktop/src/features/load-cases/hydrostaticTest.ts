// DEL-05-01 REQ-014, owned for the desktop by DEL-07-03: the hydrostatic test case as a person
// sets it up in the Loads stage's case editor.
// - The intent: `set_load_case_test_condition` / `clear_load_case_test_condition` (target `Load`,
//   field path `test_condition`; core/model_operations/operation_applier/src/condition_set_authoring.rs),
//   the whole TestCondition as JSON text or `not_present`. The operation engine checks it before it
//   is queued, as every other case edit; nothing here writes the model.
// - What the case still needs: the model checks' own findings for the case (the solve's judgement,
//   `core/product_physics/src/hydrostatic.rs` `judge`, run by the checks before stiffness
//   formation), said in an engineer's words with the code and the engine's message kept for Details.
//   No rule of the engine is restated here: a finding is attributed and worded by the roles of its
//   references, read from one table of the engine's own (`findingRoles.ts`), never inferred from the model.
import type { Diagnostic, EditorOperationIntent, PreviewModel, TestCondition } from "../../types";
import { modelDataIntent, type Canonicalize } from "../model-data/modelDataIntents";
import { NOT_PRESENT } from "../condition-sets/conditionSetIntents";
import { findingFor, type ReadFinding } from "./findingRoles";
import { inputFor, newCaseKind, type NewCaseKind } from "./caseInputs";
import { copyAnalysisState } from "./bulkFill";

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

const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
const list = (refs: readonly string[]) => [...new Set(refs)].join(", ");
const uniq = <T,>(items: readonly T[]) => [...new Set(items)];

/** What a condition member is, in words, where a finding names it. */
const MEMBER_WORDS: Readonly<Record<string, { use: string; value: string }>> = {
  contents_density: { use: "test contents", value: "contents density" },
  temperature: { use: "temperature", value: "temperature" },
  added_weight: { use: "added weight", value: "added weight" },
  wind_exposure: { use: "wind exposure", value: "wind exposure" },
  installation_temperature: { use: "installation temperature", value: "installation temperature" }
};

type Words = { group: string; what: (all: readonly ReadFinding[]) => string; todo: string };
type WordsContext = { model: PreviewModel; caseId: string; findings: readonly Diagnostic[] };

/** The words of a finding that belongs to the case, chosen from all its roles; null where its code is read
 * for roles but given no advice here (it is listed with the engine's own message). */
function wordsFor(read: ReadFinding, context: WordsContext): Words | null {
  const code = read.finding.code;
  const id = read.finding.id ?? "";
  const member = read.member ? MEMBER_WORDS[read.member] : undefined;
  switch (code) {
    case "LOAD_CASE_TEST_CONDITION_PRESSURE_FREE":
      return { group: code, what: () => "This document is not set up for internal pressure, so a hydrostatic test case cannot be solved on it.", todo: "Clear the test from this case (clearing removes the test mark only), or work on a document set up for internal pressure." };
    case "LOAD_CASE_TEST_PRESSURE_REGION_REQUIRED":
      return { group: code, what: () => "The test pressure is not stated: this case's pressure regions are an empty list.", todo: "In Pressure, add the case's pressure regions at the test pressure (a region at zero counts)." };
    case "LOAD_CASE_TEST_CONTENTS_UNSELECTED":
      return { group: code, what: () => "The test contents are not chosen.", todo: "In Conditions, choose the condition whose contents density the test uses." };
    case "LOAD_CASE_TEST_SELF_WEIGHT_MISSING":
      return { group: code, what: () => `The case has no generated weight of its own for the test contents, condition ${read.key}, to enter.`, todo: newWeightCaseText(context.model, context.caseId, context.findings) };
    case "LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID":
      if (read.pipe !== undefined) return { group: `${code}:mass`, what: (all) => { const pipes = uniq(all.map((item) => item.pipe!)); return `The weight with the test contents cannot be formed for ${pipes.length === 1 ? "pipe" : "pipes"} ${list(pipes)}.`; }, todo: "Read Details for what the self-weight calculation lacks, and supply it on the pipe or its section." };
      if (id.includes(":test:contents-unlisted:")) return { group: `${code}:unlisted`, what: (all) => { const loads = uniq(all.map((item) => item.load!)); return loads.length === 1 ? `The case's generated weight load ${list(loads)} is not among its load sources, so the case would apply none of that weight.` : `The case's generated weight loads ${list(loads)} are not among its load sources, so the case would apply none of that weight.`; }, todo: "In Reference state, add each of these weight loads to the case's load sources at factor 1." };
      return { group: `${code}:load`, what: (all) => { const loads = uniq(all.map((item) => item.load!)); return loads.length === 1 ? `Weight load ${list(loads)} cannot take the test contents: the model checks say it is a manual or older weight, or was generated for another case or target.` : `Weight loads ${list(loads)} cannot take the test contents: the model checks say each is a manual or older weight, or was generated for another case or target.`; }, todo: `Remove such a load from the case; removing a load removes it and its magnitude from this case. If that leaves the case without generated weight of its own: ${newWeightCaseText(context.model, context.caseId, context.findings)}` };
    case "LOAD_CASE_TEST_HELD_SUPPORT_DUPLICATE":
      return { group: `${code}:${id}`, what: () => `Held supports ${list(read.supports)} act on one degree of freedom at node ${read.node}, so the split of the reaction between them is not determined.`, todo: "Keep one support on that degree of freedom (a support removed is removed from every case), or choose No supports held." };
    case "LOAD_CASE_TEST_HELD_SUPPORT_RESTRAINED":
      return { group: `${code}:${id}`, what: () => `Held support ${read.supports[0]} acts on a degree of freedom that support ${read.supports[1]} already restrains.`, todo: "Remove the overlapping restraint (it is removed from that support in every case), or choose No supports held." };
    case "LOAD_CASE_TEST_HELD_SUPPORT_UNFORMED":
      return { group: `${code}:${id}`, what: () => read.node !== undefined ? `Support ${read.supports[0]} names node ${read.node}, which the model does not have, so it cannot be made a rigid restraint for the test.` : `Support ${read.supports[0]} cannot be made a rigid restraint for the test.`, todo: "Read Details for the reason; correct the support, or choose No supports held." };
    case "LOAD_CASE_TEST_HELD_SUPPORT_MOTION":
      return { group: `${code}:${id}`, what: () => `A movement is prescribed at held support ${read.supports[0]}${read.load !== undefined ? ` (load ${read.load})` : ""}; a held support stays at zero displacement.`, todo: "Remove the movement from this case (that removes it from this case only), or choose No supports held." };
    case "OPERATING_CONDITION_SET_MISSING":
      if (!member) return null;
      return { group: `${code}:${read.member}`, what: (all) => { const pipes = uniq(all.map((item) => item.pipe!)); return `${pipes.length === 1 ? "Pipe" : "Pipes"} ${list(pipes)} ${pipes.length === 1 ? "names" : "name"} no condition set; the case takes its ${member.use} from each pipe's own condition set.`; }, todo: "Name the condition set on each of these pipes (the pipe's Condition set field)." };
    case "OPERATING_CONDITION_KEY_MISSING":
      if (!member) return null;
      return { group: `${code}:${read.set}:${read.key}:${read.member}`, what: (all) => { const pipes = uniq(all.map((item) => item.pipe!)); return `Condition set ${read.set} has no condition ${read.key}, which ${pipes.length === 1 ? `pipe ${list(pipes)} takes its` : `pipes ${list(pipes)} take their`} ${member.use} from.`; }, todo: "Add the condition to that set, or name a set that has it on these pipes." };
    case "OPERATING_CONDITION_VALUE_MISSING":
      if (!member) return null;
      return { group: `${code}:${read.set}:${read.key}:${read.member}`, what: (all) => { const pipes = uniq(all.map((item) => item.pipe!)); return `Condition ${read.key} of set ${read.set} states no ${member.value} (${pipes.length === 1 ? "pipe" : "pipes"} ${list(pipes)}).`; }, todo: `Enter the ${member.value} on that condition (Condition sets).` };
    case "OPERATING_CONDITION_INSTALLATION_TEMPERATURE_MISSING":
      return { group: `${code}:${read.set}`, what: (all) => { const pipes = uniq(all.map((item) => item.pipe!)); return `Condition set ${read.set} states no installation temperature, which ${pipes.length === 1 ? `pipe ${list(pipes)} needs` : `pipes ${list(pipes)} need`} for the temperature of condition ${read.key}.`; }, todo: "Enter the set's installation temperature (Condition sets)." };
    case "LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED":
      return { group: code, what: () => "The case takes values from the condition sets that a document set up for internal pressure does not take.", todo: "In Conditions, clear the condition use (clearing removes the whole use, every member of it)." };
    case "COMBINATION_HYDROSTATIC_TEST_WITHHELD":
      return { group: code, what: (all) => { const combinations = uniq(all.map((item) => item.combination!)); return combinations.length === 1 ? `Combination ${list(combinations)} has this test case among its operands and is withheld; a combination that includes a test case is not defined.` : `Combinations ${list(combinations)} have this test case among their operands and are withheld; a combination that includes a test case is not defined.`; }, todo: "Report the test case on its own. Removing it from a combination changes what that combination forms." };
    default:
      return null;
  }
}

/** The model checks' findings for `caseId`, read in the engine's roles: those that belong to the case and
 * concern its test, in groups, each in words; those that belong to it without advice here, and those that
 * name it among references this desktop does not read, under `other`, with the engine's own message. A
 * finding of another case is never read as this case's, whatever its references name. */
export function caseNeeds(findings: readonly Diagnostic[], caseId: string, model: PreviewModel): { needs: CaseNeed[]; other: Diagnostic[] } {
  const groups = new Map<string, { words: Words; reads: ReadFinding[]; findings: Diagnostic[] }>();
  const other: Diagnostic[] = [];
  for (const finding of findings) {
    const found = findingFor(finding, caseId, model);
    if (found.kind === "other") continue;
    if (found.kind === "unread") { other.push(finding); continue; }
    const words = wordsFor(found.read, { model, caseId, findings });
    if (!words) { other.push(finding); continue; }
    const entry = groups.get(words.group) ?? { words, reads: [], findings: [] };
    entry.reads.push(found.read);
    entry.findings.push(finding);
    groups.set(words.group, entry);
  }
  const needs = [...groups.entries()].map(([key, entry]) => Object.freeze({
    key,
    what: entry.words.what(entry.reads),
    todo: entry.words.todo,
    named: uniq(entry.findings.flatMap((item) => (item.affected_refs ?? []).filter((ref) => ref !== caseId))),
    findings: entry.findings
  }));
  return { needs, other };
}

// ------------------------------------------------------------------ what a case holds

/** The self-weight plan's methods (`core/product_physics/src/self_weight.rs`: `GENERATED_METHOD`, a pipe's
 * weight; `COMPONENT_WEIGHT_METHOD`, a component's). A load whose provenance names one of them exactly carries
 * the plan's provenance; whether it is a case's own generated weight is the model checks' to say. */
export const PLAN_WEIGHT_METHODS: ReadonlySet<string> = new Set(["pipe_mass_per_length_times_explicit_axis_acceleration/v2", "component_weight_at_center_of_gravity_global_offset/v1"]);

/** The method a load's provenance states, read as stored, or null. */
function provenanceMethod(load: unknown): string | null {
  const provenance = (load as { provenance?: unknown } | null)?.provenance;
  if (typeof provenance !== "string") return null;
  try {
    const method = (JSON.parse(provenance) as { method?: unknown } | null)?.method;
    return typeof method === "string" ? method : null;
  } catch {
    return null;
  }
}

/** A stored value as stored, for a value the form does not know. */
function asStored(value: unknown): string {
  if (value === undefined) return "absent";
  if (value === null) return "an explicit empty value";
  const text = JSON.stringify(value);
  return text === undefined ? String(value) : text;
}
const isText = (value: unknown): value is string => typeof value === "string" && value.trim() !== "";

/** One member's words: what it holds, and where it is entered again on a new case, or that no control
 * offers it there and deleting the case loses it. */
type HoldingContext = { model: PreviewModel; caseId: string; kind: NewCaseKind; findings: readonly Diagnostic[] };
function again(what: string, member: string, context: HoldingContext, verb = "entered again in"): string {
  const control = inputFor(member, context.model, context.kind);
  return control ? `${what}, ${verb} ${control}` : `${what}, which no control on this document offers on a new case, so deleting ${context.caseId} loses it`;
}
function unknown(what: string, value: unknown, context: HoldingContext): string {
  return `${what}, stored as ${asStored(value)}, which is not a value this form knows, so no control enters it again and deleting ${context.caseId} loses it`;
}

/** For every member of a load case (the model schema's LoadCase): what a new case started in the
 * self-weight plan needs of it and where it is entered again, or null where the case does not store it.
 * Typed over every key of the load case, so a member added to the type is a compile error here; a test holds
 * the list to the schema's members. Every sentence is total over what can be stored: a known value is
 * worded, any other is shown as stored and said not to be one the form knows. */
export const HOLDING_MEMBERS: { readonly [K in keyof Required<LoadCase>]: (loadCase: LoadCase, context: HoldingContext) => string | null } = {
  id: () => null, // the new case has its own, entered in the plan
  label: (loadCase, context) => loadCase.label === undefined ? null : isText(loadCase.label) ? again(`its label, ${loadCase.label}`, "label", context, "entered for the new case in") : unknown("its label", loadCase.label, context),
  provenance: (loadCase, context) => loadCase.provenance === undefined ? null : isText(loadCase.provenance) ? again(`its provenance, ${loadCase.provenance}`, "provenance", context, "entered for the new case in") : unknown("its provenance", loadCase.provenance, context),
  kind: (loadCase, context) => loadCase.kind === undefined ? null : isText(loadCase.kind) ? again(`its kind, ${loadCase.kind}`, "kind", context, "set again in") : unknown("its kind", loadCase.kind, context),
  status: (loadCase, context) => loadCase.status === undefined ? null : isText(loadCase.status) ? again(`its status, ${loadCase.status}`, "status", context, "set again in") : unknown("its status", loadCase.status, context),
  tags: (loadCase, context) => {
    const tags: unknown = loadCase.tags;
    if (tags === undefined) return null;
    if (Array.isArray(tags) && tags.every(isText)) return again(tags.length ? `its tags (${tags.join(", ")})` : "its tags, stated as an empty list", "tags", context);
    return unknown("its tags", tags, context);
  },
  notes: (loadCase, context) => loadCase.notes === undefined ? null : typeof loadCase.notes === "string" ? again(`its notes (${JSON.stringify(loadCase.notes)})`, "notes", context) : unknown("its notes", loadCase.notes, context),
  primitive_loads: (loadCase, context) => {
    const loads: unknown = loadCase.primitive_loads;
    if (loads === undefined) return null;
    if (!Array.isArray(loads)) return unknown("its loads", loads, context);
    if (loads.length === 0) return "its loads, stated as an empty list";
    const idOf = (load: unknown) => { const id = (load as { id?: unknown } | null)?.id; return typeof id === "string" ? id : `a load with no id (${asStored(load)})`; };
    const plan = loads.filter((load) => { const method = provenanceMethod(load); return method !== null && PLAN_WEIGHT_METHODS.has(method); });
    const others = loads.filter((load) => !plan.includes(load));
    const named = (load: unknown) => {
      const id = idOf(load);
      const codes = uniq(context.findings.flatMap((finding) => {
        const found = findingFor(finding, context.caseId, context.model);
        return found.kind === "belongs" && found.read.load === id ? [finding.code] : [];
      }));
      return codes.length ? `${id} (the model checks name it: ${codes.join(", ")})` : id;
    };
    const parts: string[] = [];
    if (others.length) parts.push(again(`its ${count(others.length, "load", "loads")} ${others.map(named).join(", ")}`, "primitive_loads", context, "each entered again on the new case with") + ", since no command copies loads between cases");
    if (plan.length) parts.push(`its ${count(plan.length, "load", "loads")} ${plan.map(named).join(", ")}, which ${plan.length === 1 ? "carries" : "carry"} the self-weight plan's provenance: the plan generates the new case's own weight, and ${plan.length === 1 ? "this is" : "these are"} not copied`);
    return parts.join("; ");
  },
  pressure_regions: (loadCase, context) => {
    const regions: unknown = loadCase.pressure_regions;
    if (regions === undefined) return null;
    if (!Array.isArray(regions)) return unknown("its pressure regions", regions, context);
    if (regions.length === 0) return again("its pressure regions, stated as an empty list", "pressure_regions", context, "stated again in");
    const names = regions.map((region) => { const id = (region as { id?: unknown } | null)?.id; return typeof id === "string" ? id : asStored(region); });
    const control = inputFor("pressure_regions", context.model, context.kind);
    return control ? `its ${count(regions.length, "pressure region", "pressure regions")} (${names.join(", ")}), which ${control} on the new case can copy from ${context.caseId}` : again(`its ${count(regions.length, "pressure region", "pressure regions")} (${names.join(", ")})`, "pressure_regions", context);
  },
  modulus_basis_ref: (loadCase, context) => loadCase.modulus_basis_ref === undefined ? null : isText(loadCase.modulus_basis_ref) ? again(`its modulus basis, ${loadCase.modulus_basis_ref}`, "modulus_basis_ref", context) : unknown("its modulus basis", loadCase.modulus_basis_ref, context),
  modulus_basis_temperature: (loadCase, context) => {
    const value: unknown = loadCase.modulus_basis_temperature;
    if (value === undefined) return null;
    const quantity = value as { value?: unknown; unit?: unknown } | null;
    return quantity && typeof quantity.value === "number" && isText(quantity.unit)
      ? again(`its modulus basis temperature, ${quantity.value} ${quantity.unit}`, "modulus_basis_temperature", context)
      : unknown("its modulus basis temperature", value, context);
  },
  equivalent_static: (loadCase, context) => {
    const value: unknown = loadCase.equivalent_static;
    if (value === undefined) return null;
    if (!value || typeof value !== "object" || Array.isArray(value)) return unknown("its wind or seismic generation inputs", value, context);
    const parts = Object.keys(value);
    return again(`its wind or seismic generation inputs (${parts.length ? parts.join(", ") : "an empty record"})`, "equivalent_static", context);
  },
  analysis_state: (loadCase, context) => {
    const state: unknown = loadCase.analysis_state;
    if (state === undefined) return null;
    if (state === null) return `its analysis state, stated as an explicit none, which no control on this document offers on a new case, so deleting ${context.caseId} loses it`;
    if (!state || typeof state !== "object" || Array.isArray(state)) return unknown("its analysis state", state, context);
    const sources = (state as { load_sources?: unknown }).load_sources;
    const count_ = Array.isArray(sources) ? sources.length : 0;
    const what = `its analysis state with ${count(count_, "load source", "load sources")}`;
    const control = inputFor("analysis_state", context.model, context.kind);
    if (!control) return again(what, "analysis_state", context);
    // What the control's own copy leaves out (the copy the Reference state section makes).
    const { omitted, supportsLeftOut } = copyAnalysisState(state, []);
    return `${what}, which ${control} on the new case can copy from ${context.caseId}: the copy keeps only the load sources that name loads the new case holds, and adds none of ${context.caseId}'s`
      + (omitted.length ? `; it leaves out ${omitted.join(", ")}` : "")
      + (supportsLeftOut.length ? `; it leaves out the support states of ${supportsLeftOut.join(", ")}` : "");
  },
  condition_use: (loadCase, context) => {
    const use: unknown = loadCase.condition_use;
    if (use === undefined) return null;
    if (!use || typeof use !== "object" || Array.isArray(use)) return unknown("its condition use", use, context);
    const entries = Object.entries(use);
    if (entries.length === 0) return `its condition use, stored as an empty use ({}), which is not a value this form knows, so no control enters it again and deleting ${context.caseId} loses it`;
    const test = loadCase.test_condition !== undefined;
    return entries.map(([member, value]) => {
      const known = member === "added_weight" || member === "wind_exposure" ? value === true : isText(value);
      const name = member === "contents_density"
        ? (test ? `its test contents, condition ${known ? value : asStored(value)}` : `its condition use's contents density, condition ${known ? value : asStored(value)}, which a case that is not a test takes from no condition`)
        : member === "added_weight" || member === "wind_exposure" ? `its condition use's ${MEMBER_WORDS[member].use}${known ? "" : ` (stored as ${asStored(value)})`}`
          : `its condition use's ${MEMBER_WORDS[member]?.use ?? member}, condition ${known ? value : asStored(value)}`;
      if (!known) return `${name}, which is not a value this form knows, so no control enters it again and deleting ${context.caseId} loses it`;
      return again(name, `condition_use.${member}`, context);
    }).join("; ");
  },
  test_condition: (loadCase, context) => {
    const test: unknown = loadCase.test_condition;
    if (test === undefined) return null;
    const record = test as { kind?: unknown; held_supports?: unknown } | null;
    if (!record || record.kind !== "hydrostatic" || (record.held_supports !== "springs_and_constant_effort" && record.held_supports !== "none")) return unknown("its test mark", test, context);
    return again(`its test mark, ${record.held_supports === "none" ? "no supports held" : "springs and constant-effort supports held"}`, "test_condition", context, "set again in");
  }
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

/** What a new case would need of `caseId` before that case is deleted, member by member, with where each is
 * entered again (or that nothing enters it again on this document), what else names the case, and what the
 * deletion removes. Ids are shown whole, as the model holds them; every load of the case is named. `findings`
 * are the model checks' findings for the model as it stands, read for what they say of the case's loads. */
export function replacementText(model: PreviewModel, caseId: string, findings: readonly Diagnostic[] = []): string {
  const loadCase = model.load_cases.find((item) => item.id === caseId);
  if (!loadCase) return `${caseId} is not in the model.`;
  const context: HoldingContext = { model, caseId, kind: newCaseKind(model, loadCase), findings };
  const handlers = HOLDING_MEMBERS as Record<string, (loadCase: LoadCase, context: HoldingContext) => string | null>;
  const parts = Object.keys(handlers).map((key) => handlers[key](loadCase, context)).filter((part): part is string => Boolean(part));
  const undescribed = Object.keys(loadCase).filter((key) => !Object.hasOwn(handlers, key));
  if (undescribed.length) parts.push(`members this list does not describe (${undescribed.map((key) => `${key}: ${asStored((loadCase as Record<string, unknown>)[key])}`).join(", ")}), which no control on this document enters again, so deleting ${caseId} loses them`);
  const naming: string[] = [];
  const combinations = combinationsNaming(model, caseId);
  if (combinations.length) naming.push(`${combinations.length === 1 ? "combination" : "combinations"} ${list(combinations)}`);
  const elongation = (model.model_settings as { pressure_elongation?: { operating_load_cases?: unknown[] } } | undefined)?.pressure_elongation;
  if (Array.isArray(elongation?.operating_load_cases) && elongation!.operating_load_cases!.includes(caseId)) naming.push("the pressure-elongation setting");
  const needs = parts.length ? ` Before ${caseId} is deleted, the new case needs what ${caseId} holds: ${parts.join("; ")}.` : "";
  const named = naming.length ? ` ${caseId} is named by ${naming.join(" and ")}: change each to name the new case first; the engine refuses the deletion while any names it.` : "";
  return `${needs}${named} Deleting ${caseId} removes everything it holds.`.trim();
}

/** Where a test case has no generated weight of its own. The self-weight plan makes a new case and adds
 * weight to no existing case, so the way to a test case's own weight is a new case started there, which
 * then needs what this case holds before this one is deleted. */
export function newWeightCaseText(model: PreviewModel, caseId: string, findings: readonly Diagnostic[] = []): string {
  const lead = "The self-weight plan cannot add weight to a case that already exists, so the test case's own weight comes from a new case started in Plan self-weight loads (Model stage, Self weight) under a new case ID.";
  return `${lead} ${replacementText(model, caseId, findings)}`;
}

/** A list of references as given: the first few and how many more. */
export function namedList(refs: readonly string[], shown = 6): string {
  const unique = [...new Set(refs)];
  // Ids are shown as the engine or the model gives them: stripping a prefix can make distinct ids look alike.
  const head = unique.slice(0, shown);
  return unique.length > shown ? `${head.join(", ")} and ${unique.length - shown} more` : head.join(", ");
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

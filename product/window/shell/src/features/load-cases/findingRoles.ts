// DEL-05-01 REQ-014, DEL-07-03 REQ-017: the roles of the references of each finding the engine's operating
// conditions and hydrostatic test judgements emit, read from the engine's own source. One table, keyed by
// code: for each code the role of each position of its `affected_refs`, with the source line that builds
// them. A finding belongs to a case only when that case stands at its code's case position (for a
// combination's finding, in its list of cases); a code not in the table, or a finding whose references do not
// fit its row, is never read for a role and is said only to exist, with the engine's own message.
//
// Sources, at the lines cited: `core/product_physics/src/hydrostatic.rs` (H), `core/product_physics/src/
// operating_conditions.rs` (O) and `core/product_physics/src/operating_conditions/resolution.rs` (R). The
// codes the two modules emit and this table does not read are listed in SAID_ONLY_TO_EXIST; a maintained test
// reads the engine's source and fails on a code in neither.
import type { Diagnostic, PreviewModel } from "../../types";

/** A position's role. `supports` and `cases` take one or more references; every other role takes one.
 * `absentNode` is a node a support names that the model does not have; `absentSet` a condition set a pipe
 * names that the model does not have. */
export type Role =
  | "case" | "cases" | "combination" | "support" | "supports" | "node" | "absentNode" | "pipe" | "set" | "absentSet" | "key" | "load"
  | { member: readonly string[] };

export type Shape = Readonly<{ roles: readonly Role[]; source: string }>;
export type RoleRow = Readonly<{ code: string; shapes: readonly Shape[] }>;

const CONDITION_MEMBERS = ["contents_density", "temperature", "added_weight", "wind_exposure"] as const;

/** Every code whose references this desktop reads, with each shape the engine builds. */
export const FINDING_ROLES: Readonly<Record<string, RoleRow>> = Object.freeze(Object.fromEntries(([
  ["LOAD_CASE_TEST_CONDITION_PRESSURE_FREE", [{ roles: ["case"], source: "H:321-323" }]],
  ["LOAD_CASE_TEST_PRESSURE_REGION_REQUIRED", [{ roles: ["case", { member: ["pressure_regions"] }], source: "H:342-344" }]],
  ["LOAD_CASE_TEST_HELD_SUPPORT_UNFORMED", [
    { roles: ["case", "support", "absentNode"], source: "H:146-148" },
    { roles: ["case", "support"], source: "H:152-170" }
  ]],
  ["LOAD_CASE_TEST_HELD_SUPPORT_DUPLICATE", [{ roles: ["case", "supports", "node"], source: "H:180-183" }]],
  ["LOAD_CASE_TEST_HELD_SUPPORT_RESTRAINED", [{ roles: ["case", "support", "support"], source: "H:192-195" }]],
  ["LOAD_CASE_TEST_HELD_SUPPORT_MOTION", [
    { roles: ["case", "support", "load"], source: "H:353-355" },
    { roles: ["case", "support"], source: "H:364-366" }
  ]],
  ["LOAD_CASE_TEST_CONTENTS_UNSELECTED", [{ roles: ["case"], source: "H:373-375" }]],
  ["LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID", [
    { roles: ["case", "load"], source: "H:392-416" },
    { roles: ["case", "pipe", "load"], source: "H:476-478" }
  ]],
  ["LOAD_CASE_TEST_SELF_WEIGHT_MISSING", [{ roles: ["case", "key"], source: "H:422-424" }]],
  ["OPERATING_CONDITION_SET_MISSING", [
    { roles: ["case", "pipe", { member: CONDITION_MEMBERS }], source: "H:435-437; R:252-255" }
  ]],
  ["OPERATING_CONDITION_KEY_MISSING", [
    { roles: ["case", "pipe", "set", "key", { member: ["contents_density", "temperature"] }], source: "H:442-444; R:272-274" }
  ]],
  ["OPERATING_CONDITION_VALUE_MISSING", [
    { roles: ["case", "pipe", "set", "key", { member: ["contents_density", "temperature"] }], source: "H:448-450; R:276-278" }
  ]],
  ["OPERATING_CONDITION_INSTALLATION_TEMPERATURE_MISSING", [
    { roles: ["case", "pipe", "set", "key", { member: ["installation_temperature"] }], source: "R:284-286" }
  ]],
  ["OPERATING_CONDITION_SET_UNRESOLVED", [{ roles: ["pipe", "absentSet"], source: "O:325-327" }]],
  ["COMBINATION_HYDROSTATIC_TEST_WITHHELD", [{ roles: ["combination", "cases"], source: "H:526-532" }]],
  ["LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED", [{ roles: ["case"], source: "O:401-405" }]],
  ["LOAD_CASE_CONDITION_USE_EMPTY", [{ roles: ["case"], source: "O:333-348" }]],
  ["LOAD_CASE_CONDITION_PRESSURE_WITHOUT_PRESSURE_CONTRACT", [{ roles: ["case", "key"], source: "R:196-198" }]],
  ["LOAD_CASE_CONDITION_CONTENTS_UNSUPPORTED", [{ roles: ["case", "key"], source: "R:201-203" }]],
  ["LOAD_CASE_CONDITION_TEMPERATURE_CONFLICT", [{ roles: ["case", "load"], source: "R:207-210" }]],
  ["LOAD_CASE_CONDITION_WIND_INPUT_MISSING", [{ roles: ["case"], source: "R:216-218" }]],
  ["LOAD_CASE_CONDITION_WIND_EXPOSURE_CONFLICT", [{ roles: ["case", { member: ["exposed_pipe_refs", "exposed_spans"] }], source: "R:222-224" }]]
] as const).map(([code, shapes]) => [code, Object.freeze({ code, shapes })])));

/** Codes the two modules emit that this desktop does not read for roles: a finding of one is said only to
 * exist, with the engine's message. Each with why. */
export const SAID_ONLY_TO_EXIST: Readonly<Record<string, string>> = Object.freeze({
  SUPPORT_INPUT_INVALID: "H:715-716, during a held case's solve; names a support, not a case",
  OPERATING_CONDITION_KEY_DUPLICATE: "O:293-295, a condition set's own finding",
  OPERATING_CONDITION_PROVENANCE_MISSING: "O:286-287, a condition set's own finding",
  OPERATING_CONDITION_QUANTITY_INVALID: "O:229; R:300-306, a set's value, or a temperature difference the lowering cannot form",
  OPERATING_CONDITION_TEMPERATURE_RANGE_UNSUPPORTED: "O:242-247; R:300-306, as OPERATING_CONDITION_QUANTITY_INVALID",
  LOAD_CASE_CONDITION_USE_UNSUPPORTED: "O:45, defined and not emitted",
  PREVIEW_DOCUMENT_KIND_INVALID: "O:496-498, the preview request's own refusal",
  PREVIEW_SCHEMA_VERSION_MISSING: "O:503-504, the preview request's own refusal",
  EMPTY_ID: "O:280 through document_members.rs Finding::empty_id, a condition set's own finding",
  DUPLICATE_ID: "O:282 through document_members.rs Finding::duplicate_id, a condition set's own finding"
});

/** A finding read in its roles. */
export type ReadFinding = Readonly<{
  finding: Diagnostic;
  row: RoleRow;
  shape: Shape;
  /** The cases the finding belongs to: the case position, or a combination's list of cases. */
  cases: readonly string[];
  case?: string;
  combination?: string;
  supports: readonly string[];
  node?: string;
  pipe?: string;
  set?: string;
  key?: string;
  load?: string;
  member?: string;
}>;

const ids = (items: ReadonlyArray<{ id: string }> | undefined) => new Set((items ?? []).map((item) => item.id));

/** Whether `refs` fits `shape` on `model`: the right number of references, each naming a thing of its role
 * the model has (a case, a support, a node, a pipe, a set, a load of the case, a combination), and each
 * member name one the engine writes there. */
function fit(shape: Shape, refs: readonly string[], model: PreviewModel): ReadFinding | null {
  const cases = ids(model.load_cases), supports = ids(model.supports), nodes = ids(model.nodes), pipes = ids(model.pipe_segments);
  const sets = ids(model.condition_sets), combinations = ids(model.combinations as ReadonlyArray<{ id: string }> | undefined);
  const roles = shape.roles;
  const many = roles.findIndex((role) => role === "supports" || role === "cases");
  const fixed = roles.length - (many >= 0 ? 1 : 0);
  if (many < 0 ? refs.length !== roles.length : refs.length < fixed + (roles[many] === "supports" ? 2 : 1)) return null;
  const read: { cases: string[]; supports: string[]; case?: string; combination?: string; node?: string; pipe?: string; set?: string; key?: string; load?: string; member?: string } = { cases: [], supports: [] };
  const span = refs.length - fixed;
  let at = 0;
  for (let index = 0; index < roles.length; index++) {
    const role = roles[index];
    if (role === "supports" || role === "cases") {
      const taken = refs.slice(at, at + span);
      at += span;
      if (role === "supports" ? !taken.every((ref) => supports.has(ref)) : !taken.every((ref) => cases.has(ref))) return null;
      if (role === "supports") read.supports.push(...taken); else read.cases.push(...taken);
      continue;
    }
    const ref = refs[at++];
    if (typeof ref !== "string") return null;
    if (typeof role === "object") { if (!role.member.includes(ref)) return null; read.member = ref; continue; }
    switch (role) {
      case "case": if (!cases.has(ref)) return null; read.case = ref; read.cases.push(ref); break;
      case "combination": if (!combinations.has(ref)) return null; read.combination = ref; break;
      case "support": if (!supports.has(ref)) return null; read.supports.push(ref); break;
      case "node": if (!nodes.has(ref)) return null; read.node = ref; break;
      case "absentNode": if (nodes.has(ref)) return null; read.node = ref; break;
      case "pipe": if (!pipes.has(ref)) return null; read.pipe = ref; break;
      case "set": if (!sets.has(ref)) return null; read.set = ref; break;
      case "absentSet": if (sets.has(ref)) return null; read.set = ref; break;
      case "key": read.key = ref; break;
      case "load": read.load = ref; break;
    }
  }
  // A load stands in its case's own loads.
  if (read.load !== undefined && read.case !== undefined) {
    const owner = model.load_cases.find((item) => item.id === read.case);
    if (!(owner?.primitive_loads ?? []).some((load) => (load as { id?: unknown }).id === read.load)) return null;
  }
  return { ...read, shape } as unknown as ReadFinding;
}

/** The finding read in its roles on `model`, or null where its code is not in the table or its references
 * fit none of its row's shapes. */
export function readFinding(finding: Diagnostic, model: PreviewModel): ReadFinding | null {
  const row = FINDING_ROLES[finding.code];
  if (!row) return null;
  for (const shape of row.shapes) {
    const read = fit(shape, finding.affected_refs ?? [], model);
    if (read) return { ...read, finding, row } as ReadFinding;
  }
  return null;
}

/** How a finding stands to a case: it belongs to the case (read in its roles); it names the case somewhere
 * among references this desktop does not read ("unread"); or it does not concern the case. */
export function findingFor(finding: Diagnostic, caseId: string, model: PreviewModel): { kind: "belongs"; read: ReadFinding } | { kind: "unread" } | { kind: "other" } {
  const read = readFinding(finding, model);
  if (read) return read.cases.includes(caseId) ? { kind: "belongs", read } : { kind: "other" };
  return (finding.affected_refs ?? []).includes(caseId) ? { kind: "unread" } : { kind: "other" };
}

/** The cases a finding belongs to, read in its roles; empty for a finding of no case or one not read. */
export function casesOfFinding(finding: Diagnostic, model: PreviewModel): readonly string[] {
  return readFinding(finding, model)?.cases ?? [];
}

/** DEL-05-01 REQ-014 (KR-07): the result's own mark of a hydrostatic test case, as the Results stage
 * shows it. A solve publishes one record per exact-route load case
 * (`contract_evidence.exact_cases[]`), and a test case's record carries `test_condition`: the test,
 * the held choice, the supports held and the contents condition with each pipe's resolved weight
 * (`core/product_physics/src/hydrostatic.rs` `mark`). Pure presentation of that record: a case
 * whose record does not state a well-formed hydrostatic mark is not called a test case, and nothing
 * here says anything of the test's acceptance. The results are the mechanics of the case under the
 * test condition. */

import type { ResultBasisRef } from "../../types";

export const TEST_CASE_LABEL = "hydrostatic test case";

/** What the record states of one member: its value in the engine's form, or that it is not stated
 * (absent, or not of the form the engine writes). A member not stated is never given a value. */
export type Stated<T> = Readonly<{ stated: true; value: T }> | Readonly<{ stated: false }>;

export type TestCaseMark = Readonly<{
  caseId: string;
  heldSupports: "springs_and_constant_effort" | "none";
  /** `held_support_refs`: the supports held, as the record lists them (the engine writes an array of
   * support ids, empty when it holds none). */
  heldSupportRefs: Stated<readonly string[]>;
  /** `contents_condition`: the condition key the contents came from, or null where the engine states none. */
  contentsCondition: Stated<string | null>;
  /** `contents_resolution`: each distinct (condition set, key, density) the pipes' weight took, with
   * the distinct pipes that took it, from the entries in the engine's form; and how many entries were not. */
  contents: Stated<Readonly<{ groups: ReadonlyArray<Readonly<{ conditionSet: string; key: string; density: string; pipes: readonly string[] }>>; pipes: number; unreadable: number }>>;
}>;

type Json = Record<string, unknown>;
const isObject = (value: unknown): value is Json => Boolean(value) && typeof value === "object" && !Array.isArray(value);
const notStated = Object.freeze({ stated: false as const });
const stated = <T,>(value: T) => Object.freeze({ stated: true as const, value });
const nonEmpty = (value: unknown): value is string => typeof value === "string" && value.length > 0;
/** A quantity in the engine's form: a finite number and a non-empty unit. */
function densityText(value: unknown): string | null {
  return isObject(value) && typeof value.value === "number" && Number.isFinite(value.value) && nonEmpty(value.unit) ? `${value.value} ${value.unit}` : null;
}

/** One contents entry in the engine's form (`hydrostatic.rs` `contents_record`): its pipe, set, key and density. */
function entryOf(item: unknown): { pipe: string; conditionSet: string; key: string; density: string } | null {
  if (!isObject(item) || !nonEmpty(item.pipe_id) || !nonEmpty(item.condition_set_ref) || !nonEmpty(item.condition_key)) return null;
  const density = densityText(item.contents_density);
  return density === null ? null : { pipe: item.pipe_id, conditionSet: item.condition_set_ref, key: item.condition_key, density };
}

/** Every test-case mark the result's contract evidence states, by load case id. The mark is read in
 * the engine's own form (`core/product_physics/src/hydrostatic.rs` `mark`): `kind` `hydrostatic` and a
 * held choice make the case a test case; each other member is read as stated or not stated. */
export function testCaseMarks(contractEvidence: unknown): ReadonlyMap<string, TestCaseMark> {
  const marks = new Map<string, TestCaseMark>();
  const cases = isObject(contractEvidence) ? contractEvidence.exact_cases : undefined;
  if (!Array.isArray(cases)) return marks;
  for (const record of cases) {
    if (!isObject(record) || typeof record.load_case_id !== "string" || !isObject(record.test_condition)) continue;
    const mark = record.test_condition;
    if (mark.kind !== "hydrostatic" || (mark.held_supports !== "springs_and_constant_effort" && mark.held_supports !== "none")) continue;
    const refs = mark.held_support_refs;
    const heldSupportRefs: Stated<readonly string[]> = Array.isArray(refs) && refs.every(nonEmpty) ? stated(Object.freeze([...refs])) : notStated;
    const condition = mark.contents_condition;
    const contentsCondition: Stated<string | null> = condition === null || nonEmpty(condition) ? stated(condition) : notStated;
    let contents: TestCaseMark["contents"] = notStated;
    if (Array.isArray(mark.contents_resolution)) {
      const grouped = new Map<string, { conditionSet: string; key: string; density: string; pipes: Set<string> }>();
      const pipes = new Set<string>();
      let unreadable = 0;
      for (const item of mark.contents_resolution) {
        const entry = entryOf(item);
        if (!entry) { unreadable += 1; continue; }
        const group = `${entry.conditionSet}\u0000${entry.key}\u0000${entry.density}`;
        const found = grouped.get(group) ?? { conditionSet: entry.conditionSet, key: entry.key, density: entry.density, pipes: new Set<string>() };
        found.pipes.add(entry.pipe);
        pipes.add(entry.pipe);
        grouped.set(group, found);
      }
      contents = stated(Object.freeze({
        groups: Object.freeze([...grouped.values()].map((group) => Object.freeze({ ...group, pipes: Object.freeze([...group.pipes]) }))),
        pipes: pipes.size,
        unreadable
      }));
    }
    marks.set(record.load_case_id, Object.freeze({ caseId: record.load_case_id, heldSupports: mark.held_supports, heldSupportRefs, contentsCondition, contents }));
  }
  return marks;
}

/** The mark of the load case `basis` names, or null (a combination, or a case that is not a test). */
export function testCaseMarkFor(contractEvidence: unknown, basis: ResultBasisRef | null): TestCaseMark | null {
  if (!basis || basis.ref_type !== "load_case") return null;
  return testCaseMarks(contractEvidence).get(basis.ref_id) ?? null;
}

// Ids are shown as the result record gives them: stripping a prefix can make distinct ids look alike.
const NOT_STATED = "is not stated in the result record";

function heldText(mark: TestCaseMark): string {
  const refs = mark.heldSupportRefs;
  if (mark.heldSupports === "none") {
    if (!refs.stated) return `The result record states that no support is held; its list of held supports ${NOT_STATED}.`;
    return refs.value.length === 0
      ? "No supports held: every support acts as in any other case."
      : `The result record states that no support is held, yet lists ${refs.value.join(", ")} as held; the record does not state its held supports consistently.`;
  }
  if (!refs.stated) return `Springs and constant-effort supports are to be held; which supports were held ${NOT_STATED}.`;
  return refs.value.length === 0
    ? "Springs and constant-effort supports are to be held; the result record lists no support held."
    : `Held during the test: ${refs.value.join(", ")} (springs and constant-effort supports), each a rigid restraint at zero displacement on the degree of freedom it acts on, with neither its stiffness nor its force acting.`;
}

function contentsText(mark: TestCaseMark): string {
  const condition = mark.contentsCondition.stated && mark.contentsCondition.value !== null ? `condition ${mark.contentsCondition.value}` : null;
  if (!mark.contents.stated) {
    return condition ? `Test contents: ${condition}; which pipes took them and at what density ${NOT_STATED}.` : `The test contents are not stated in the result record.`;
  }
  const { groups, pipes, unreadable } = mark.contents.value;
  const further = unreadable ? ` ${unreadable === 1 ? "One further entry" : `${unreadable} further entries`} of the record ${unreadable === 1 ? "is" : "are"} not in the form the engine writes, and ${unreadable === 1 ? "its" : "their"} contents are not stated here.` : "";
  if (groups.length) {
    return `Test contents: ${groups.map((group) => `condition ${group.key} of set ${group.conditionSet} at ${group.density}`).join("; ")}, in the case's own generated weight, over its ${pipes} ${pipes === 1 ? "pipe" : "pipes"}.${further}`;
  }
  if (unreadable) return `Test contents: ${condition ?? "the condition is not stated in the result record"}; the record's per-pipe ${unreadable === 1 ? "entry is" : "entries are"} not in the form the engine writes, so which pipes took them and at what density is not stated here.`;
  return condition ? `Test contents: ${condition}; the result record lists no pipe that took them.` : "The result record states no test contents.";
}

/** The mark's content in words: the held supports and which, and the test contents, saying only what
 * the record states; a member it does not state is said not to be stated. */
export function testCaseMarkText(mark: TestCaseMark): string {
  return `${heldText(mark)} ${contentsText(mark)}`;
}

/** A case's name with its mark where the result marks it as a test case: "Load case RS-HYD
 * (hydrostatic test case)". Anything else is named as it was. */
export function withTestCaseMark(label: string, marks: ReadonlyMap<string, TestCaseMark>, basis: ResultBasisRef | null | undefined): string {
  return basis && basis.ref_type === "load_case" && marks.has(basis.ref_id) ? `${label} (${TEST_CASE_LABEL})` : label;
}

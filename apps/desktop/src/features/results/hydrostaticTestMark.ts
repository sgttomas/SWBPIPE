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

export type TestCaseMark = Readonly<{
  caseId: string;
  heldSupports: "springs_and_constant_effort" | "none";
  /** The supports held, as the record lists them (sorted by the producer); empty when none is held. */
  heldSupportRefs: readonly string[];
  /** The condition key the contents came from, or null when the record states none. */
  contentsCondition: string | null;
  /** Each distinct (condition set, key, density) the pipes' weight took, with how many pipes. */
  contents: ReadonlyArray<Readonly<{ conditionSet: string; key: string; density: string; pipes: number }>>;
}>;

type Json = Record<string, unknown>;
const isObject = (value: unknown): value is Json => Boolean(value) && typeof value === "object" && !Array.isArray(value);

/** Every test-case mark the result's contract evidence states, by load case id. */
export function testCaseMarks(contractEvidence: unknown): ReadonlyMap<string, TestCaseMark> {
  const marks = new Map<string, TestCaseMark>();
  const cases = isObject(contractEvidence) ? contractEvidence.exact_cases : undefined;
  if (!Array.isArray(cases)) return marks;
  for (const record of cases) {
    if (!isObject(record) || typeof record.load_case_id !== "string" || !isObject(record.test_condition)) continue;
    const mark = record.test_condition;
    if (mark.kind !== "hydrostatic" || (mark.held_supports !== "springs_and_constant_effort" && mark.held_supports !== "none")) continue;
    const refs = Array.isArray(mark.held_support_refs) ? mark.held_support_refs.filter((ref): ref is string => typeof ref === "string") : [];
    const grouped = new Map<string, { conditionSet: string; key: string; density: string; pipes: number }>();
    for (const item of Array.isArray(mark.contents_resolution) ? mark.contents_resolution : []) {
      if (!isObject(item) || !isObject(item.contents_density)) continue;
      const density = `${item.contents_density.value} ${item.contents_density.unit}`;
      const conditionSet = typeof item.condition_set_ref === "string" ? item.condition_set_ref : "";
      const key = typeof item.condition_key === "string" ? item.condition_key : "";
      const group = `${conditionSet}\u0000${key}\u0000${density}`;
      const entry = grouped.get(group) ?? { conditionSet, key, density, pipes: 0 };
      entry.pipes += 1;
      grouped.set(group, entry);
    }
    marks.set(record.load_case_id, Object.freeze({
      caseId: record.load_case_id,
      heldSupports: mark.held_supports,
      heldSupportRefs: Object.freeze(refs),
      contentsCondition: typeof mark.contents_condition === "string" ? mark.contents_condition : null,
      contents: Object.freeze([...grouped.values()].map((entry) => Object.freeze(entry)))
    }));
  }
  return marks;
}

/** The mark of the load case `basis` names, or null (a combination, or a case that is not a test). */
export function testCaseMarkFor(contractEvidence: unknown, basis: ResultBasisRef | null): TestCaseMark | null {
  if (!basis || basis.ref_type !== "load_case") return null;
  return testCaseMarks(contractEvidence).get(basis.ref_id) ?? null;
}

const short = (ref: string) => ref.replace(/^[A-Za-z_]+:/, "") || ref;

/** The mark's content in words: the held supports and which, and the contents condition used. */
export function testCaseMarkText(mark: TestCaseMark): string {
  const held = mark.heldSupports === "none"
    ? "No supports held: every support acts as in any other case."
    : mark.heldSupportRefs.length
      ? `Held during the test: ${mark.heldSupportRefs.map(short).join(", ")} (springs and constant-effort supports), each a rigid restraint at zero displacement on the degree of freedom it acts on, with neither its stiffness nor its force acting.`
      : "Springs and constant-effort supports held; the model has none to hold.";
  const contents = mark.contents.length
    ? `Test contents: ${mark.contents.map((item) => `condition ${item.key} of ${short(item.conditionSet)}, ${item.density}`).join("; ")}, in the case's own generated weight (${mark.contents.reduce((sum, item) => sum + item.pipes, 0)} pipes).`
    : mark.contentsCondition ? `Test contents: condition ${mark.contentsCondition}.` : "The result states no test contents.";
  return `${held} ${contents}`;
}

/** A case's name with its mark where the result marks it as a test case: "Load case RS-HYD
 * (hydrostatic test case)". Anything else is named as it was. */
export function withTestCaseMark(label: string, marks: ReadonlyMap<string, TestCaseMark>, basis: ResultBasisRef | null | undefined): string {
  return basis && basis.ref_type === "load_case" && marks.has(basis.ref_id) ? `${label} (${TEST_CASE_LABEL})` : label;
}

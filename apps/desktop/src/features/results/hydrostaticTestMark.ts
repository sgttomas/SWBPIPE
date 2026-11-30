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

/** What the record states of one member the engine writes, in one of four states: absent; an explicit
 * null; a value in the engine's form; a value not in that form (kept as stored). Each state is said
 * differently, and a member not stated is never given a value. */
export type Member<T> =
  | Readonly<{ state: "absent" }>
  | Readonly<{ state: "null" }>
  | Readonly<{ state: "value"; value: T }>
  | Readonly<{ state: "invalid"; raw: string }>;

/** One contents row in the engine's form (`hydrostatic.rs` `contents_record`). */
export type ContentsRow = Readonly<{ pipe: string; conditionSet: string; key: string; density: string }>;

export type TestCaseMark = Readonly<{
  caseId: string;
  /** `held_supports`: the held choice. */
  heldSupports: Member<"springs_and_constant_effort" | "none">;
  /** `held_support_refs`: the supports held, as the record lists them (the engine writes an array of
   * support ids, sorted, empty when it holds none). */
  heldSupportRefs: Member<readonly string[]>;
  /** `contents_condition`: the condition key the contents came from (the engine writes null where it
   * resolved none). */
  contentsCondition: Member<string>;
  /** `contents_resolution`: its rows in the engine's form, and how many entries were not. */
  contents: Member<Readonly<{ rows: readonly ContentsRow[]; unreadable: number }>>;
}>;

type Json = Record<string, unknown>;
const isObject = (value: unknown): value is Json => Boolean(value) && typeof value === "object" && !Array.isArray(value);
const nonEmpty = (value: unknown): value is string => typeof value === "string" && value.length > 0;
const raw = (value: unknown) => JSON.stringify(value) ?? String(value);
function member<T>(record: Json, key: string, read: (value: unknown) => T | null): Member<T> {
  if (!Object.hasOwn(record, key) || record[key] === undefined) return Object.freeze({ state: "absent" as const });
  const value = record[key];
  if (value === null) return Object.freeze({ state: "null" as const });
  const found = read(value);
  return found === null ? Object.freeze({ state: "invalid" as const, raw: raw(value) }) : Object.freeze({ state: "value" as const, value: found });
}
/** A density as the record gives it: a number and a unit read as "<value> <unit>", any other stated value
 * as its JSON. The note does not validate it. */
function densityText(value: unknown): string {
  return isObject(value) && typeof value.value === "number" && typeof value.unit === "string" && Object.keys(value).length === 2 ? `${value.value} ${value.unit}` : raw(value);
}
/** One contents entry: its pipe, set and key as strings, and a stated density. */
function entryOf(item: unknown): ContentsRow | null {
  if (!isObject(item) || !nonEmpty(item.pipe_id) || !nonEmpty(item.condition_set_ref) || !nonEmpty(item.condition_key) || item.contents_density === undefined) return null;
  return Object.freeze({ pipe: item.pipe_id, conditionSet: item.condition_set_ref, key: item.condition_key, density: densityText(item.contents_density) });
}

/** Every test-case mark the result's contract evidence states, by load case id. A record whose
 * `test_condition` states `kind` `hydrostatic` is a test case's (`core/product_physics/src/hydrostatic.rs`
 * `mark`); each of its other members is read in its state. */
export function testCaseMarks(contractEvidence: unknown): ReadonlyMap<string, TestCaseMark> {
  const marks = new Map<string, TestCaseMark>();
  const cases = isObject(contractEvidence) ? contractEvidence.exact_cases : undefined;
  if (!Array.isArray(cases)) return marks;
  for (const record of cases) {
    if (!isObject(record) || typeof record.load_case_id !== "string" || !isObject(record.test_condition)) continue;
    const mark = record.test_condition;
    if (mark.kind !== "hydrostatic") continue;
    marks.set(record.load_case_id, Object.freeze({
      caseId: record.load_case_id,
      heldSupports: member(mark, "held_supports", (value) => value === "springs_and_constant_effort" || value === "none" ? value : null),
      heldSupportRefs: member(mark, "held_support_refs", (value) => Array.isArray(value) && value.every(nonEmpty) ? Object.freeze([...value]) : null),
      contentsCondition: member(mark, "contents_condition", (value) => nonEmpty(value) ? value : null),
      contents: member(mark, "contents_resolution", (value) => {
        if (!Array.isArray(value)) return null;
        const rows: ContentsRow[] = [];
        let unreadable = 0;
        for (const item of value) { const entry = entryOf(item); if (entry) rows.push(entry); else unreadable += 1; }
        return Object.freeze({ rows: Object.freeze(rows), unreadable });
      })
    }));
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
const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
const HELD_EXPLAINED = "each a rigid restraint at zero displacement on the degree of freedom it acts on, with neither its stiffness nor its force acting";

/** The ids a list names more than once, said as the record lists them. */
function repeatedText(ids: readonly string[]): string {
  const seen = new Set<string>(), repeated = new Set<string>();
  for (const id of ids) (seen.has(id) ? repeated : seen).add(id);
  return repeated.size ? ` The result record lists ${[...repeated].join(", ")} more than once.` : "";
}

function heldText(mark: TestCaseMark): string {
  const held = mark.heldSupports, refs = mark.heldSupportRefs;
  const refsSaid = refs.state === "absent" ? `its list of held supports ${NOT_STATED}.`
    : refs.state === "null" ? "the result record states its list of held supports as null."
      : refs.state === "invalid" ? `its list of held supports, ${refs.raw}, is not in the form the engine writes.`
        : refs.value.length === 0 ? "the result record lists no support held." : `the result record lists ${[...new Set(refs.value)].join(", ")} as held.${repeatedText(refs.value)}`;
  if (held.state !== "value") {
    const choice = held.state === "absent" ? `Which supports the test holds ${NOT_STATED}: it states no held choice`
      : held.state === "null" ? "The result record states the held choice as null"
        : `The result record states the held choice as ${held.raw}, which is not one the engine writes`;
    return `${choice}; ${refsSaid}`;
  }
  if (held.value === "none") {
    if (refs.state === "value" && refs.value.length === 0) return "No supports held: every support acts as in any other case.";
    if (refs.state === "value") return `The result record states that no support is held, yet lists ${[...new Set(refs.value)].join(", ")} as held; the record does not state its held supports consistently.${repeatedText(refs.value)}`;
    return `The result record states that no support is held; ${refsSaid}`;
  }
  if (refs.state === "value") {
    return refs.value.length === 0
      ? "Springs and constant-effort supports are to be held; the result record lists no support held."
      : `Held during the test: ${[...new Set(refs.value)].join(", ")} (springs and constant-effort supports), ${HELD_EXPLAINED}.${repeatedText(refs.value)}`;
  }
  return refs.state === "absent"
    ? `Springs and constant-effort supports are to be held; which supports were held ${NOT_STATED}.`
    : `Springs and constant-effort supports are to be held; ${refsSaid}`;
}

/** The rows grouped by condition, set and density, each with its distinct pipes, in record order. */
function groupsOf(rows: readonly ContentsRow[]) {
  const groups = new Map<string, { key: string; conditionSet: string; density: string; pipes: Set<string> }>();
  for (const row of rows) {
    const id = `${row.conditionSet}\u0000${row.key}\u0000${row.density}`;
    const group = groups.get(id) ?? { key: row.key, conditionSet: row.conditionSet, density: row.density, pipes: new Set<string>() };
    group.pipes.add(row.pipe);
    groups.set(id, group);
  }
  return [...groups.values()];
}

function contentsText(mark: TestCaseMark): string {
  const condition = mark.contentsCondition, contents = mark.contents;
  const conditionSaid = condition.state === "absent" ? `its contents condition ${NOT_STATED}`
    : condition.state === "null" ? "it states no contents condition (null)"
      : condition.state === "invalid" ? `its contents condition, ${condition.raw}, is not in the form the engine writes`
        : `it names condition ${condition.value}`;
  if (contents.state !== "value") {
    const rowsSaid = contents.state === "absent" ? `which pipes took the contents and at what density ${NOT_STATED}`
      : contents.state === "null" ? "it states its contents resolution as null"
        : `its contents resolution, ${contents.raw}, is not in the form the engine writes`;
    if (condition.state === "value") return `Test contents: condition ${condition.value}; ${rowsSaid}.`;
    return `Test contents: ${conditionSaid}; ${rowsSaid}.`;
  }
  const { rows, unreadable } = contents.value;
  const further = unreadable ? ` ${unreadable === 1 ? "One further entry" : `${unreadable} further entries`} of the record ${unreadable === 1 ? "is" : "are"} not in the form the engine writes, and ${unreadable === 1 ? "its" : "their"} contents are not stated here.` : "";
  if (rows.length === 0) {
    if (unreadable) return `Test contents: ${condition.state === "value" ? `condition ${condition.value}` : conditionSaid}; the record's per-pipe ${unreadable === 1 ? "entry is" : "entries are"} not in the form the engine writes, so which pipes took them and at what density is not stated here.`;
    if (condition.state === "null") return "The result record states no test contents: no contents condition (null), and no pipe that took any.";
    if (condition.state === "value") return `Test contents: condition ${condition.value}; the result record lists no pipe that took them, so the record does not state its test contents consistently.`;
    return `Test contents: ${conditionSaid}; the result record lists no pipe that took any.`;
  }
  const groups = groupsOf(rows);
  const pipes = new Set(rows.map((row) => row.pipe));
  const stated = groups.length === 1
    ? `condition ${groups[0].key} of set ${groups[0].conditionSet} at ${groups[0].density}, over its ${plural(pipes.size, "pipe", "pipes")}`
    : `${groups.map((group) => `condition ${group.key} of set ${group.conditionSet} at ${group.density} over ${plural(group.pipes.size, "pipe", "pipes")}`).join("; ")}; ${plural(pipes.size, "pipe", "pipes")} in all`;
  // Where the members disagree, each is stated and the disagreement said.
  const disagreements: string[] = [];
  const keys = [...new Set(rows.map((row) => row.key))];
  if (condition.state === "value" && keys.some((key) => key !== condition.value)) disagreements.push(`it names condition ${condition.value}, and its rows name ${keys.join(", ")}`);
  if (condition.state === "null") disagreements.push("it states no contents condition (null), yet lists pipes that took contents");
  // One pass: each pipe's rows, as density statements, in record order.
  const byPipe = new Map<string, string[]>();
  for (const row of rows) {
    const list = byPipe.get(row.pipe);
    const said = `${row.density} (condition ${row.key} of set ${row.conditionSet})`;
    if (list) list.push(said); else byPipe.set(row.pipe, [said]);
  }
  const repeated = [...byPipe].filter(([, list]) => list.length > 1).map(([pipe]) => pipe);
  for (const pipe of repeated) {
    const densities = [...new Set(byPipe.get(pipe))];
    disagreements.push(densities.length > 1 ? `pipe ${pipe} is listed in more than one row, at ${densities.join(" and at ")}` : `pipe ${pipe} is listed in more than one row`);
  }
  if (repeated.length) disagreements.push(`it lists ${plural(rows.length, "row", "rows")} for ${plural(pipes.size, "pipe", "pipes")}`);
  const conditionNote = condition.state === "absent" ? ` Its contents condition ${NOT_STATED}.`
    : condition.state === "invalid" ? ` Its contents condition, ${condition.raw}, is not in the form the engine writes.` : "";
  const consistency = disagreements.length ? ` The record does not state its test contents consistently: ${disagreements.join("; ")}.` : "";
  return `Test contents: ${stated}.${conditionNote}${consistency}${further}`;
}

/** The mark's content in words: the held supports and which, and the test contents, saying only what
 * the record states; a member in each of its states is said differently, and members that disagree are
 * each stated and said to disagree. */
export function testCaseMarkText(mark: TestCaseMark): string {
  return `${heldText(mark)} ${contentsText(mark)}`;
}

/** A case's name with its mark where the result marks it as a test case: "Load case RS-HYD
 * (hydrostatic test case)". Anything else is named as it was. */
export function withTestCaseMark(label: string, marks: ReadonlyMap<string, TestCaseMark>, basis: ResultBasisRef | null | undefined): string {
  return basis && basis.ref_type === "load_case" && marks.has(basis.ref_id) ? `${label} (${TEST_CASE_LABEL})` : label;
}

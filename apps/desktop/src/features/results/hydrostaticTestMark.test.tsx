/** DEL-05-01 REQ-014 (KR-07): the Results stage names a hydrostatic test case as one wherever it
 * names the case, and reads the mark's content, from the result's own record
 * (`contract_evidence.exact_cases[].test_condition`). The record is the four-span journey's raw
 * producer bytes (`fixtures/results/hydrostatic_test_journey-sparse_interactive.raw.json`), invented data. */
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { ResultsNavigator } from "./ResultsPanel";
import { ALL_CASES, type NavigatorCase } from "./resultsNavigator";
import { testCaseMarkFor, testCaseMarkText, testCaseMarks, withTestCaseMark } from "./hydrostaticTestMark";

afterEach(cleanup);

const root = resolve(__dirname, "../../../../../");
const RAW = JSON.parse(readFileSync(resolve(root, "fixtures/results/hydrostatic_test_journey-sparse_interactive.raw.json"), "utf8"));
const EVIDENCE = RAW.contract_evidence;

describe("the result's test-case mark", () => {
  it("reads the held supports and the contents condition the result states, and nothing for another case", () => {
    const marks = testCaseMarks(EVIDENCE);
    expect([...marks.keys()]).toEqual(["HT-4S-TEST"]);
    const mark = marks.get("HT-4S-TEST")!;
    expect(mark).toMatchObject({ heldSupports: { state: "value", value: "springs_and_constant_effort" }, heldSupportRefs: { state: "value", value: ["support:b", "support:c", "support:d"] }, contentsCondition: { state: "value", value: "HYDRO" } });
    expect(mark.contents).toEqual({ state: "value", value: { rows: ["pipe:a-b", "pipe:b-c", "pipe:c-d", "pipe:d-e"].map((pipe) => ({ pipe, conditionSet: "cs:test", key: "HYDRO", density: "1015 kg/m^3" })), unreadable: 0 } });
    expect(testCaseMarkText(mark)).toBe(
      "Held during the test: support:b, support:c, support:d (springs and constant-effort supports), each a rigid restraint at zero displacement on the degree of freedom it acts on, with neither its stiffness nor its force acting. Test contents: condition HYDRO of set cs:test at 1015 kg/m^3, over its 4 pipes."
    );
    expect(testCaseMarkFor(EVIDENCE, { ref_type: "combination", ref_id: "HT-4S-TEST" })).toBeNull();
    expect(withTestCaseMark("Load case HT-4S-TEST", marks, { ref_type: "load_case", ref_id: "HT-4S-TEST" })).toBe("Load case HT-4S-TEST (hydrostatic test case)");
    expect(withTestCaseMark("Load case OTHER", marks, { ref_type: "load_case", ref_id: "OTHER" })).toBe("Load case OTHER");
  });

  it("calls no case a test case where the record's mark is absent or not a hydrostatic one", () => {
    expect(testCaseMarks(null).size).toBe(0);
    expect(testCaseMarks({ exact_cases: [{ load_case_id: "A" }, { load_case_id: "B", test_condition: { kind: "pneumatic", held_supports: "none" } }, { load_case_id: "C", test_condition: { held_supports: "none" } }] }).size).toBe(0);
    const none = testCaseMarks({ exact_cases: [{ load_case_id: "C", test_condition: { kind: "hydrostatic", held_supports: "none", held_support_refs: [], contents_condition: null, contents_resolution: [] } }] }).get("C")!;
    expect(testCaseMarkText(none)).toBe("No supports held: every support acts as in any other case. The result record states no test contents: no contents condition (null), and no pipe that took any.");
  });
});

describe("the results navigator", () => {
  const cases: NavigatorCase[] = [
    { key: "load_case:HT-4S-TEST", label: "Load case HT-4S-TEST", basis: { ref_type: "load_case", ref_id: "HT-4S-TEST" }, envelope: false },
    { key: "load_case:OTHER", label: "Load case OTHER", basis: { ref_type: "load_case", ref_id: "OTHER" }, envelope: false }
  ];
  const navigator = (caseKey: string, onChooseCase = (_key: string) => undefined) => (
    <ResultsNavigator kinds={["all"]} kind="all" cases={cases} caseKey={caseKey} entities={[]} entity={null} currentRowId={null} rowCount={0}
      selectionOnlyWithoutEntity={false} health={null} endNotice={null} canStep={() => false} onStep={() => undefined} onChooseCase={onChooseCase} contractEvidence={EVIDENCE} />
  );

  it("marks the test case in the case selector and, with every case shown, says which case is the test", () => {
    render(navigator(ALL_CASES));
    const options = [...(screen.getByTestId("results-navigator-case-select") as HTMLSelectElement).options].map((option) => option.textContent);
    expect(options).toEqual(["All cases", "Load case HT-4S-TEST (hydrostatic test case)", "Load case OTHER"]);
    expect(screen.getByTestId("results-navigator-case-test")).toHaveTextContent("HT-4S-TEST is a hydrostatic test case; choose it to read its test condition.");
  });

  it("states the chosen test case's mark in words, and nothing for an ordinary case", () => {
    const view = render(navigator("load_case:HT-4S-TEST"));
    const note = screen.getByTestId("results-navigator-case-test");
    expect(note).toHaveTextContent("Hydrostatic test case. Held during the test: support:b, support:c, support:d");
    expect(note).toHaveTextContent("These results are the mechanics of the case under the test condition.");
    expect(note.textContent).not.toMatch(/pass|verified|approved|complian|accept/i);
    expect(screen.getByTestId("results-navigator-case-position")).toHaveTextContent("Load case HT-4S-TEST (hydrostatic test case)");
    view.rerender(navigator("load_case:OTHER"));
    expect(screen.queryByTestId("results-navigator-case-test")).toBeNull();
    fireEvent.change(screen.getByTestId("results-navigator-case-select"), { target: { value: ALL_CASES } });
  });
});

// Rule R6 of the second round of pull request 639: the note distinguishes every state of every member the
// engine writes (`core/product_physics/src/hydrostatic.rs` `mark`): absent, an explicit null (the engine's
// statement of none), a value in the engine's form and a value not in that form are four statements, never
// one; and where members disagree (the named condition against the rows' keys, a pipe in more than one row,
// differing densities for one pipe, the rows against the pipes), the note states each and says so.
describe("rule R6: the mark's members in each of their states", () => {
  const base = () => JSON.parse(JSON.stringify(EVIDENCE));
  const textOf = (evidence: unknown) => { const mark = testCaseMarks(evidence).get("HT-4S-TEST"); return mark ? testCaseMarkText(mark) : "unmarked"; };
  const edit = (change: (mark: any) => void) => { const evidence = base(); change(evidence.exact_cases[0].test_condition); return evidence; }; // eslint-disable-line @typescript-eslint/no-explicit-any
  const HELD = "Held during the test: support:b, support:c, support:d (springs and constant-effort supports), each a rigid restraint at zero displacement on the degree of freedom it acts on, with neither its stiffness nor its force acting.";
  const CONTENTS = "Test contents: condition HYDRO of set cs:test at 1015 kg/m^3, over its 4 pipes.";
  const LISTED = "the result record lists support:b, support:c, support:d as held.";
  // [what is changed, the change, the expected note]
  const TABLE: Array<[string, (mark: any) => void, string]> = [ // eslint-disable-line @typescript-eslint/no-explicit-any
    ["nothing", () => undefined, `${HELD} ${CONTENTS}`],
    ["held_supports absent", (m) => { delete m.held_supports; }, `Which supports the test holds is not stated in the result record: it states no held choice; ${LISTED} ${CONTENTS}`],
    ["held_supports null", (m) => { m.held_supports = null; }, `The result record states the held choice as null; ${LISTED} ${CONTENTS}`],
    ["held_supports not of the engine's form", (m) => { m.held_supports = "all"; }, `The result record states the held choice as "all", which is not one the engine writes; ${LISTED} ${CONTENTS}`],
    ["held_supports none, empty list", (m) => { m.held_supports = "none"; m.held_support_refs = []; }, `No supports held: every support acts as in any other case. ${CONTENTS}`],
    ["held_supports none, supports listed", (m) => { m.held_supports = "none"; }, `The result record states that no support is held, yet lists support:b, support:c, support:d as held; the record does not state its held supports consistently. ${CONTENTS}`],
    ["held_support_refs absent", (m) => { delete m.held_support_refs; }, `Springs and constant-effort supports are to be held; which supports were held is not stated in the result record. ${CONTENTS}`],
    ["held_support_refs null", (m) => { m.held_support_refs = null; }, `Springs and constant-effort supports are to be held; the result record states its list of held supports as null. ${CONTENTS}`],
    ["held_support_refs empty", (m) => { m.held_support_refs = []; }, `Springs and constant-effort supports are to be held; the result record lists no support held. ${CONTENTS}`],
    ["held_support_refs not of the engine's form", (m) => { m.held_support_refs = "support:b"; }, `Springs and constant-effort supports are to be held; its list of held supports, "support:b", is not in the form the engine writes. ${CONTENTS}`],
    ["contents_condition absent", (m) => { delete m.contents_condition; }, `${HELD} ${CONTENTS} Its contents condition is not stated in the result record.`],
    ["contents_condition null beside rows", (m) => { m.contents_condition = null; }, `${HELD} ${CONTENTS} The record does not state its test contents consistently: it states no contents condition (null), yet lists pipes that took contents.`],
    ["contents_condition not of the engine's form", (m) => { m.contents_condition = 123; }, `${HELD} ${CONTENTS} Its contents condition, 123, is not in the form the engine writes.`],
    ["contents_condition against the rows' keys", (m) => { m.contents_condition = "OTHER_KEY"; }, `${HELD} ${CONTENTS} The record does not state its test contents consistently: it names condition OTHER_KEY, and its rows name HYDRO.`],
    ["contents_resolution absent", (m) => { delete m.contents_resolution; }, `${HELD} Test contents: condition HYDRO; which pipes took the contents and at what density is not stated in the result record.`],
    ["contents_resolution null", (m) => { m.contents_resolution = null; }, `${HELD} Test contents: condition HYDRO; it states its contents resolution as null.`],
    ["contents_resolution not of the engine's form", (m) => { m.contents_resolution = "rows"; }, `${HELD} Test contents: condition HYDRO; its contents resolution, "rows", is not in the form the engine writes.`],
    ["contents_resolution empty beside a condition", (m) => { m.contents_resolution = []; }, `${HELD} Test contents: condition HYDRO; the result record lists no pipe that took them, so the record does not state its test contents consistently.`],
    ["the engine's statement of none", (m) => { m.contents_resolution = []; m.contents_condition = null; }, `${HELD} The result record states no test contents: no contents condition (null), and no pipe that took any.`],
    ["empty rows, condition absent", (m) => { m.contents_resolution = []; delete m.contents_condition; }, `${HELD} Test contents: its contents condition is not stated in the result record; the result record lists no pipe that took any.`],
    ["every row unreadable", (m) => { m.contents_resolution = [{}]; }, `${HELD} Test contents: condition HYDRO; the record's per-pipe entry is not in the form the engine writes, so which pipes took them and at what density is not stated here.`],
    ["every row unreadable, condition null", (m) => { m.contents_resolution = [{}]; m.contents_condition = null; }, `${HELD} Test contents: it states no contents condition (null); the record's per-pipe entry is not in the form the engine writes, so which pipes took them and at what density is not stated here.`],
    ["one row unreadable", (m) => { delete m.contents_resolution[0].pipe_id; }, `${HELD} Test contents: condition HYDRO of set cs:test at 1015 kg/m^3, over its 3 pipes. One further entry of the record is not in the form the engine writes, and its contents are not stated here.`],
    ["one row's density an empty record, as its JSON", (m) => { m.contents_resolution[0].contents_density = {}; }, `${HELD} Test contents: condition HYDRO of set cs:test at {} over 1 pipe; condition HYDRO of set cs:test at 1015 kg/m^3 over 3 pipes; 4 pipes in all.`],
    ["a pipe in two rows", (m) => { m.contents_resolution.push(m.contents_resolution[0]); }, `${HELD} ${CONTENTS} The record does not state its test contents consistently: pipe pipe:a-b is listed in more than one row; it lists 5 rows for 4 pipes.`],
    ["a pipe at two densities", (m) => { m.contents_resolution.push({ ...m.contents_resolution[0], contents_density: { value: 7, unit: "kg/m^3" } }); }, `${HELD} Test contents: condition HYDRO of set cs:test at 1015 kg/m^3 over 4 pipes; condition HYDRO of set cs:test at 7 kg/m^3 over 1 pipe; 4 pipes in all. The record does not state its test contents consistently: pipe pipe:a-b is listed in more than one row, at 1015 kg/m^3 (condition HYDRO of set cs:test) and at 7 kg/m^3 (condition HYDRO of set cs:test); it lists 5 rows for 4 pipes.`],
    ["two sets", (m) => { m.contents_resolution[3] = { ...m.contents_resolution[3], condition_set_ref: "cs:other", contents_density: { value: 1000, unit: "kg/m^3" } }; }, `${HELD} Test contents: condition HYDRO of set cs:test at 1015 kg/m^3 over 3 pipes; condition HYDRO of set cs:other at 1000 kg/m^3 over 1 pipe; 4 pipes in all.`],
    ["a held support listed twice", (m) => { m.held_support_refs = ["support:b", "support:c", "support:b", "support:d"]; }, `Held during the test: support:b, support:c, support:d (springs and constant-effort supports), each a rigid restraint at zero displacement on the degree of freedom it acts on, with neither its stiffness nor its force acting. The result record lists support:b more than once. ${CONTENTS}`],
    ["a negative density, as the record gives it", (m) => { for (const row of m.contents_resolution) row.contents_density = { value: -1000, unit: "kg/m^3" }; }, `${HELD} Test contents: condition HYDRO of set cs:test at -1000 kg/m^3, over its 4 pipes.`],
    ["a density not a number and a unit, as its JSON", (m) => { for (const row of m.contents_resolution) row.contents_density = "1015"; }, `${HELD} Test contents: condition HYDRO of set cs:test at "1015", over its 4 pipes.`]
  ];
  it.each(TABLE)("%s", (_what, change, expected) => expect(textOf(edit(change))).toBe(expected));

  it("never says the same of two records that differ in a member the engine writes", () => {
    const states: Record<string, unknown[]> = {
      held_supports: [undefined, null, "springs_and_constant_effort", "none", "all"],
      held_support_refs: [undefined, null, ["support:b", "support:c", "support:d"], ["support:b", "support:b"], [], "support:b"],
      contents_condition: [undefined, null, "HYDRO", "OTHER_KEY", 123],
      contents_resolution: [undefined, null, "rows", [], [{}], "fixture", "duplicate", "two densities", "negative"]
    };
    const rowsFor = (state: unknown, fixture: unknown[]) => state === "fixture" ? fixture : state === "duplicate" ? [...fixture, fixture[0]] : state === "two densities" ? [...fixture, { ...(fixture[0] as object), contents_density: { value: 7, unit: "kg/m^3" } }]
      : state === "negative" ? fixture.map((row) => ({ ...(row as object), contents_density: { value: -1000, unit: "kg/m^3" } })) : state;
    const seen = new Map<string, string>();
    let records = 0;
    for (const held of states.held_supports) for (const refs of states.held_support_refs) for (const condition of states.contents_condition) for (const rows of states.contents_resolution) {
      const evidence = base();
      const mark = evidence.exact_cases[0].test_condition;
      const fixture = mark.contents_resolution as unknown[];
      for (const [key, value] of [["held_supports", held], ["held_support_refs", refs], ["contents_condition", condition], ["contents_resolution", rowsFor(rows, fixture)]] as const) {
        if (value === undefined) delete mark[key]; else mark[key] = value;
      }
      const record = JSON.stringify([held, refs, condition, rows]);
      const note = textOf(evidence);
      expect(note).not.toMatch(/undefined|\[object/);
      expect(seen.get(note), `${record} and ${seen.get(note)} say the same: ${note}`).toBeUndefined();
      seen.set(note, record);
      records += 1;
    }
    expect(records).toBe(5 * 6 * 5 * 9);
  });

  it("calls a record a test case's only where its kind is hydrostatic, and none on a combination", () => {
    for (const kind of [undefined, null, "pneumatic", 3]) expect(textOf(edit((mark) => { if (kind === undefined) delete mark.kind; else mark.kind = kind; }))).toBe("unmarked");
    const absent = base(); delete absent.exact_cases[0].test_condition;
    expect(textOf(absent)).toBe("unmarked");
    expect(testCaseMarkFor(base(), { ref_type: "combination", ref_id: "HT-4S-TEST" })).toBeNull();
  });
});

// Second review of pull request 639, item 3: ids as the record gives them, each set named as a set,
// as DEL-07-05 AC-012 states the mark.
describe("the mark's ids", () => {
  it("shows each id as the record gives it, so ids that differ only in their prefix stay apart", () => {
    const evidence = JSON.parse(JSON.stringify(EVIDENCE));
    const mark = evidence.exact_cases[0].test_condition;
    mark.held_support_refs = ["support:b", "hanger:b"];
    mark.contents_resolution[3] = { ...mark.contents_resolution[3], condition_set_ref: "set:test" };
    const text = testCaseMarkText(testCaseMarks(evidence).get("HT-4S-TEST")!);
    expect(text).toContain("Held during the test: support:b, hanger:b (springs and constant-effort supports)");
    expect(text).toContain("condition HYDRO of set cs:test at 1015 kg/m^3 over 3 pipes; condition HYDRO of set set:test at 1015 kg/m^3 over 1 pipe");
  });
  it("states the unchanged record's mark as DEL-07-05 AC-012 does", () => {
    const text = testCaseMarkText(testCaseMarks(EVIDENCE).get("HT-4S-TEST")!);
    expect(text).toContain("support:b, support:c, support:d");
    expect(text).toContain("condition HYDRO of set cs:test at 1015 kg/m^3");
    expect(text).toContain("over its 4 pipes");
  });
});

// The note under the case selector names each test case by its id as the record gives it, as the
// selector beside it does.
describe("the note naming the test cases with every case shown", () => {
  const mark = EVIDENCE.exact_cases.find((item: { load_case_id: string }) => item.load_case_id === "HT-4S-TEST").test_condition;
  const noteFor = (ids: string[]) => {
    const evidence = { ...EVIDENCE, exact_cases: ids.map((id) => ({ load_case_id: id, test_condition: mark })) };
    const cases: NavigatorCase[] = ids.map((id) => ({ key: `load_case:${id}`, label: `Load case ${id}`, basis: { ref_type: "load_case", ref_id: id }, envelope: false }));
    render(<ResultsNavigator kinds={["all"]} kind="all" cases={cases} caseKey={ALL_CASES} entities={[]} entity={null} currentRowId={null} rowCount={0}
      selectionOnlyWithoutEntity={false} health={null} endNotice={null} canStep={() => false} onStep={() => undefined} onChooseCase={() => undefined} contractEvidence={evidence} />);
    const text = screen.getByTestId("results-navigator-case-test").textContent;
    cleanup();
    return text;
  };
  it("keeps two cases whose ids differ only in their prefix apart, each as the record gives it", () => {
    expect(noteFor(["load:RS-HYD", "case:RS-HYD"])).toBe("load:RS-HYD, case:RS-HYD are hydrostatic test cases; choose one to read its test condition.");
    expect(noteFor(["load:RS-HYD"])).toBe("load:RS-HYD is a hydrostatic test case; choose it to read its test condition.");
  });
});

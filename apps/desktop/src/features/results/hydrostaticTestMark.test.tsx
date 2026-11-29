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
    expect(mark).toMatchObject({ heldSupports: "springs_and_constant_effort", heldSupportRefs: { stated: true, value: ["support:b", "support:c", "support:d"] }, contentsCondition: { stated: true, value: "HYDRO" } });
    expect(mark.contents).toEqual({ stated: true, value: { groups: [{ conditionSet: "cs:test", key: "HYDRO", density: "1015 kg/m^3", pipes: ["pipe:a-b", "pipe:b-c", "pipe:c-d", "pipe:d-e"] }], pipes: 4, unreadable: 0 } });
    expect(testCaseMarkText(mark)).toBe(
      "Held during the test: support:b, support:c, support:d (springs and constant-effort supports), each a rigid restraint at zero displacement on the degree of freedom it acts on, with neither its stiffness nor its force acting. Test contents: condition HYDRO of set cs:test at 1015 kg/m^3, in the case's own generated weight, over its 4 pipes."
    );
    expect(testCaseMarkFor(EVIDENCE, { ref_type: "combination", ref_id: "HT-4S-TEST" })).toBeNull();
    expect(withTestCaseMark("Load case HT-4S-TEST", marks, { ref_type: "load_case", ref_id: "HT-4S-TEST" })).toBe("Load case HT-4S-TEST (hydrostatic test case)");
    expect(withTestCaseMark("Load case OTHER", marks, { ref_type: "load_case", ref_id: "OTHER" })).toBe("Load case OTHER");
  });

  it("calls no case a test case where the record's mark is absent or not a hydrostatic one", () => {
    expect(testCaseMarks(null).size).toBe(0);
    expect(testCaseMarks({ exact_cases: [{ load_case_id: "A" }, { load_case_id: "B", test_condition: { kind: "pneumatic", held_supports: "none" } }] }).size).toBe(0);
    const none = testCaseMarks({ exact_cases: [{ load_case_id: "C", test_condition: { kind: "hydrostatic", held_supports: "none", held_support_refs: [], contents_condition: null, contents_resolution: [] } }] }).get("C")!;
    expect(testCaseMarkText(none)).toBe("No supports held: every support acts as in any other case. The result record states no test contents.");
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

// Item 3 of the first review of pull request 639: the reader states only what the record states,
// member by member in the engine's form (`core/product_physics/src/hydrostatic.rs` `mark`). The first
// nine are the reviewer's probes (mark-probe.log); the rest follow from the engine's form.
describe("the mark read member by member", () => {
  const base = () => JSON.parse(JSON.stringify(EVIDENCE));
  const markOf = (evidence: unknown) => testCaseMarks(evidence).get("HT-4S-TEST") ?? null;
  const textOf = (evidence: unknown) => { const mark = markOf(evidence); return mark ? testCaseMarkText(mark) : "unmarked"; };
  const edit = (change: (mark: any) => void) => { const evidence = base(); change(evidence.exact_cases[0].test_condition); return evidence; }; // eslint-disable-line @typescript-eslint/no-explicit-any
  const HELD = "Held during the test: support:b, support:c, support:d (springs and constant-effort supports), each a rigid restraint at zero displacement on the degree of freedom it acts on, with neither its stiffness nor its force acting.";
  const CONTENTS = "Test contents: condition HYDRO of set cs:test at 1015 kg/m^3, in the case's own generated weight, over its 4 pipes.";

  it("reads the unchanged record as it stands", () => expect(textOf(base())).toBe(`${HELD} ${CONTENTS}`));
  it("marks nothing where the mark is absent, of another kind or with an unknown held choice, or on a combination", () => {
    expect(textOf(edit((mark) => { for (const key of Object.keys(mark)) delete mark[key]; }))).toBe("unmarked");
    const absent = base(); delete absent.exact_cases[0].test_condition;
    expect(textOf(absent)).toBe("unmarked");
    expect(textOf(edit((mark) => { mark.kind = "pneumatic"; }))).toBe("unmarked");
    expect(textOf(edit((mark) => { mark.held_supports = "all"; }))).toBe("unmarked");
    expect(testCaseMarkFor(base(), { ref_type: "combination", ref_id: "HT-4S-TEST" })).toBeNull();
  });
  it("says the held supports are not stated where their list is absent or not a list of ids, never that the model has none", () => {
    for (const change of [(mark: any) => { delete mark.held_support_refs; }, (mark: any) => { mark.held_support_refs = "support:b"; }, (mark: any) => { mark.held_support_refs = ["support:b", 7]; }]) { // eslint-disable-line @typescript-eslint/no-explicit-any
      const text = textOf(edit(change));
      expect(text).toBe(`Springs and constant-effort supports are to be held; which supports were held is not stated in the result record. ${CONTENTS}`);
      expect(text).not.toContain("has none");
    }
  });
  it("says the record lists no support held only where it writes an empty list", () => {
    expect(textOf(edit((mark) => { mark.held_support_refs = []; }))).toBe(`Springs and constant-effort supports are to be held; the result record lists no support held. ${CONTENTS}`);
  });
  it("says none held only where the record says none, in the engine's form", () => {
    expect(textOf(edit((mark) => { mark.held_supports = "none"; mark.held_support_refs = []; }))).toBe(`No supports held: every support acts as in any other case. ${CONTENTS}`);
    expect(textOf(edit((mark) => { mark.held_supports = "none"; }))).toBe(`The result record states that no support is held, yet lists support:b, support:c, support:d as held; the record does not state its held supports consistently. ${CONTENTS}`);
    expect(textOf(edit((mark) => { mark.held_supports = "none"; delete mark.held_support_refs; }))).toBe(`The result record states that no support is held; its list of held supports is not stated in the result record. ${CONTENTS}`);
  });
  it("never gives a density the record does not state", () => {
    for (const density of [{}, { value: 1015 }, { unit: "kg/m^3" }, { value: "1015", unit: "kg/m^3" }, null]) {
      const text = textOf(edit((mark) => { mark.contents_resolution[0].contents_density = density; }));
      expect(text).not.toContain("undefined");
      expect(text).toBe(`${HELD} Test contents: condition HYDRO of set cs:test at 1015 kg/m^3, in the case's own generated weight, over its 3 pipes. One further entry of the record is not in the form the engine writes, and its contents are not stated here.`);
    }
  });
  it("says which pipes took the contents is not stated where the resolution is absent, or every entry is unreadable", () => {
    expect(textOf(edit((mark) => { delete mark.contents_resolution; }))).toBe(`${HELD} Test contents: condition HYDRO; which pipes took them and at what density is not stated in the result record.`);
    expect(textOf(edit((mark) => { mark.contents_resolution = [{}]; }))).toBe(`${HELD} Test contents: condition HYDRO; the record's per-pipe entry is not in the form the engine writes, so which pipes took them and at what density is not stated here.`);
    expect(textOf(edit((mark) => { delete mark.contents_resolution; delete mark.contents_condition; }))).toBe(`${HELD} The test contents are not stated in the result record.`);
  });
  it("counts distinct pipes, so a repeated entry counts once", () => {
    expect(textOf(edit((mark) => { mark.contents_resolution.push(mark.contents_resolution[0]); }))).toBe(`${HELD} ${CONTENTS}`);
  });
  it("keeps each set's own density apart where the pipes took different ones", () => {
    const text = textOf(edit((mark) => { mark.contents_resolution[3] = { ...mark.contents_resolution[3], condition_set_ref: "cs:other", contents_density: { value: 1000, unit: "kg/m^3" } }; }));
    expect(text).toBe(`${HELD} Test contents: condition HYDRO of set cs:test at 1015 kg/m^3; condition HYDRO of set cs:other at 1000 kg/m^3, in the case's own generated weight, over its 4 pipes.`);
  });
  it("says the record lists no pipe where it writes an empty resolution beside its condition", () => {
    expect(textOf(edit((mark) => { mark.contents_resolution = []; }))).toBe(`${HELD} Test contents: condition HYDRO; the result record lists no pipe that took them.`);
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
    expect(text).toContain("condition HYDRO of set cs:test at 1015 kg/m^3; condition HYDRO of set set:test at 1015 kg/m^3");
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

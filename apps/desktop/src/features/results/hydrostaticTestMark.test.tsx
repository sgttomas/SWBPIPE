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
    expect(mark).toMatchObject({ heldSupports: "springs_and_constant_effort", heldSupportRefs: ["support:b", "support:c", "support:d"], contentsCondition: "HYDRO" });
    expect(mark.contents).toEqual([{ conditionSet: "cs:test", key: "HYDRO", density: "1015 kg/m^3", pipes: 4 }]);
    expect(testCaseMarkText(mark)).toBe(
      "Held during the test: b, c, d (springs and constant-effort supports), each a rigid restraint at zero displacement on the degree of freedom it acts on, with neither its stiffness nor its force acting. Test contents: condition HYDRO of test, 1015 kg/m^3, in the case's own generated weight (4 pipes)."
    );
    expect(testCaseMarkFor(EVIDENCE, { ref_type: "combination", ref_id: "HT-4S-TEST" })).toBeNull();
    expect(withTestCaseMark("Load case HT-4S-TEST", marks, { ref_type: "load_case", ref_id: "HT-4S-TEST" })).toBe("Load case HT-4S-TEST (hydrostatic test case)");
    expect(withTestCaseMark("Load case OTHER", marks, { ref_type: "load_case", ref_id: "OTHER" })).toBe("Load case OTHER");
  });

  it("calls no case a test case where the record's mark is absent or not a hydrostatic one", () => {
    expect(testCaseMarks(null).size).toBe(0);
    expect(testCaseMarks({ exact_cases: [{ load_case_id: "A" }, { load_case_id: "B", test_condition: { kind: "pneumatic", held_supports: "none" } }] }).size).toBe(0);
    const none = testCaseMarks({ exact_cases: [{ load_case_id: "C", test_condition: { kind: "hydrostatic", held_supports: "none", held_support_refs: [], contents_condition: null, contents_resolution: [] } }] }).get("C")!;
    expect(testCaseMarkText(none)).toBe("No supports held: every support acts as in any other case. The result states no test contents.");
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
    expect(note).toHaveTextContent("Hydrostatic test case. Held during the test: b, c, d");
    expect(note).toHaveTextContent("These results are the mechanics of the case under the test condition.");
    expect(note.textContent).not.toMatch(/pass|verified|approved|complian|accept/i);
    expect(screen.getByTestId("results-navigator-case-position")).toHaveTextContent("Load case HT-4S-TEST (hydrostatic test case)");
    view.rerender(navigator("load_case:OTHER"));
    expect(screen.queryByTestId("results-navigator-case-test")).toBeNull();
    fireEvent.change(screen.getByTestId("results-navigator-case-select"), { target: { value: ALL_CASES } });
  });
});

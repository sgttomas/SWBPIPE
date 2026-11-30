/** DEL-07-05 REQ-025, VER-010: the results table's rendered Case cell names a case its result marks
 * as a hydrostatic test, in the web view's panel and in the native panel.
 * - Web view: the committed four-span result (`fixtures/results/hydrostatic_test_journey-sparse_interactive.raw.json`,
 *   invented), mounted in ResultsPanel; every shown row of its test case reads "Load case HT-4S-TEST
 *   (hydrostatic test case)", and with the mark removed from the record, "Load case HT-4S-TEST".
 * - Native: native replies are recorded only for the replay fixtures' bytes, not for the four-span
 *   result's, so the native panel is mounted on the recorded exact-route replay fixture, whose
 *   envelope's first exact case is given the four-span result's own mark. Its rows' Case cells for
 *   that case carry the mark, and those of its other cases do not; in the native panel's navigator, the
 *   case's option carries the mark and, with that case chosen, its statement is the mark's own words.
 * Unit transport replay of committed producer bytes; NOT native UI qualification. */
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { awaitPreviewMechanicsJob, readNativeFreshResult, resetSessionResultCustodyForTests, startPreviewMechanicsJob } from "../../services/previewService";
import { createNativeResult, nativeCustody, resetNativeResultsForTests } from "../../services/nativeResult";
import { createSolveJobTransport, nativeMechanicsReplayPair, REPLAY_COMMANDS } from "../../test/nativeMechanicsReplay";
import { rememberReceivedText } from "./resultReader";
import { ResultsPanel } from "./ResultsPanel";
import { ResultsHeadline } from "./ResultsHeadline";
import { numericalResultStanding } from "./resultStanding";
import { testCaseMarkText, testCaseMarks } from "./hydrostaticTestMark";
import { numericalHealthView, readNumericalHealth, type ResultOverlayStanding } from "./numericalHealth";
import type { MechanicsResult } from "../../types";
import { healthStanding, overlayModel, overlayResult, row } from "../../test-support/resultOverlayFixtures";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const root = resolve(__dirname, "../../../../../");
const RAW = readFileSync(resolve(root, "fixtures/results/hydrostatic_test_journey-sparse_interactive.raw.json"), "utf8");
const MARK = JSON.parse(RAW).contract_evidence.exact_cases.find((item: Json) => item.load_case_id === "HT-4S-TEST").test_condition;
const MARKED = "Load case HT-4S-TEST (hydrostatic test case)";
/** The four-span journey's model, whose solve the raw result is (`fixtures/hydrostatic_test/four_span_reader_models.json`). */
const JOURNEY_MODEL = JSON.parse(readFileSync(resolve(root, "fixtures/hydrostatic_test/four_span_reader_models.json"), "utf8")).models.journey;

const caseCells = () => [...document.querySelectorAll<HTMLElement>("[data-testid^='result-row-case-']")];

beforeEach(() => {
  resetSessionResultCustodyForTests();
  resetNativeResultsForTests();
});
afterEach(() => {
  cleanup();
  invokeMock.mockReset();
  delete (window as Json).__TAURI_INTERNALS__;
});

function mountFull(text: string) {
  const full = JSON.parse(text) as MechanicsResult;
  rememberReceivedText(full, text);
  render(<ResultsPanel result={full} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => {}} />);
  return full;
}

describe("the web view's results table", () => {
  it("names every shown row of the test case as a hydrostatic test case in its Case cell", () => {
    const full = mountFull(RAW);
    const byId = new Map(full.results.map((row) => [row.id, row] as const));
    const cells = caseCells();
    expect(cells.length).toBeGreaterThan(0);
    for (const cell of cells) {
      const row = byId.get(cell.dataset.testid!.slice("result-row-case-".length))!;
      expect(cell.textContent).toBe(row.basis_ref?.ref_id === "HT-4S-TEST" ? MARKED : "No case stated");
    }
    expect(cells.some((cell) => cell.textContent === MARKED)).toBe(true);
  });

  it("does not name it so where the record carries no mark", () => {
    const unmarked = JSON.parse(RAW);
    for (const item of unmarked.contract_evidence.exact_cases) delete item.test_condition;
    mountFull(JSON.stringify(unmarked));
    const cells = caseCells().filter((cell) => cell.textContent!.startsWith("Load case HT-4S-TEST"));
    expect(cells.length).toBeGreaterThan(0);
    for (const cell of cells) expect(cell.textContent).toBe("Load case HT-4S-TEST");
  });
});

// DEL-07-05 REQ-025: the headline values and the section basis's stress headline name a marked case as a
// hydrostatic test case, in the web view's panel, and an unmarked record's case without the mark.
describe("the web view's headlines", () => {
  // The standing and numerical health view the session gives the panels for a web-view result
  // (resultsSessionState.ts: the health read with the reader's findings, presented by numericalHealthView).
  const standingOf = (full: MechanicsResult): ResultOverlayStanding => {
    const standing = numericalResultStanding(full, JOURNEY_MODEL);
    const health = numericalHealthView(readNumericalHealth(full, standing.findings), { eligible: standing.eligible, verdictHold: false, findings: standing.findings });
    return { eligible: standing.eligible, health };
  };
  const mountWithHeadline = (text: string) => {
    const full = JSON.parse(text) as MechanicsResult;
    rememberReceivedText(full, text);
    render(<ResultsPanel result={full} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => {}}
      headline={<ResultsHeadline model={JOURNEY_MODEL} result={full} standing={standingOf(full)} />} />);
  };
  it("names the test case as one in each headline value and each section basis's stress headline", () => {
    mountWithHeadline(RAW);
    const marks = [...document.querySelectorAll<HTMLElement>("[data-testid^='results-headline-'][data-testid$='-test-case']")];
    expect(marks.map((item) => item.dataset.testid).sort()).toEqual(["results-headline-displacement-test-case", "results-headline-support-force-test-case", "results-headline-support-moment-test-case"]);
    for (const item of marks) expect(item).toHaveTextContent("(hydrostatic test case)");
    for (const basis of ["nominal_section", "reduced_section"]) expect(screen.getByTestId(`section-basis-headline-case-${basis}`)).toHaveTextContent(MARKED);
  });
  it("names no headline's case as a test case where the record carries no mark", () => {
    const unmarked = JSON.parse(RAW);
    for (const item of unmarked.contract_evidence.exact_cases) delete item.test_condition;
    mountWithHeadline(JSON.stringify(unmarked));
    expect(document.querySelectorAll("[data-testid^='results-headline-'][data-testid$='-test-case']")).toHaveLength(0);
    for (const basis of ["nominal_section", "reduced_section"]) {
      expect(screen.getByTestId(`section-basis-headline-case-${basis}`)).toHaveTextContent("Load case HT-4S-TEST");
      expect(screen.getByTestId(`section-basis-headline-case-${basis}`)).not.toHaveTextContent("hydrostatic test case");
    }
  });
});

describe("the headline's value among the checks-passed cases (DEL-07-05 REQ-019, REQ-025)", () => {
  it("names that value's case as a hydrostatic test case where its record carries the mark, beside a governing value of a case without it", () => {
    // Invented: node A moves 4 mm in L-2 (sensitive, unmarked) and 1 mm in L-1 (checks passed), and
    // L-1's record carries the four-span result's own hydrostatic mark. The largest displacement is
    // L-2's 4 mm; beside it, the largest among the checks-passed cases is L-1's 1 mm, a test case.
    const L1 = { ref_type: "load_case", ref_id: "load:L-1" } as const;
    const L2 = { ref_type: "load_case", ref_id: "load:L-2" } as const;
    const ux = (id: string, value: number, basis: Json) => row(id, "global_nodal_displacement_x", "node:A", value, "mm", { basis_ref: basis });
    const mount = (marked: boolean) => {
      const result = overlayResult([ux("ux:1", 1, L1), ux("ux:2", 4, L2)], marked ? { exact_cases: [{ load_case_id: "load:L-1", test_condition: MARK }] } : undefined);
      render(<ResultsHeadline model={overlayModel()} result={result} standing={healthStanding({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive" } })} />);
    };
    mount(true);
    expect(screen.getByTestId("results-headline-displacement-case")).toHaveTextContent("load:L-2");
    expect(screen.queryByTestId("results-headline-displacement-test-case")).toBeNull();
    expect(screen.getByTestId("results-headline-displacement-checks-passed")).toHaveTextContent('Largest among cases with "solver checks found no problem": 1 mm, ux at node node:A, Invented one (load:L-1) (hydrostatic test case)');
    cleanup();
    mount(false);
    expect(screen.getByTestId("results-headline-displacement-checks-passed")).toHaveTextContent('Largest among cases with "solver checks found no problem": 1 mm, ux at node node:A, Invented one (load:L-1)');
    expect(screen.getByTestId("results-headline-displacement-checks-passed")).not.toHaveTextContent("hydrostatic test case");
  });
});

describe("the native results table", () => {
  it("names the marked case's rows as a hydrostatic test case in their Case cells, and no other case's, and states its mark in the navigator", async () => {
    const pair = nativeMechanicsReplayPair("sparse_interactive", { profile: "pressure" });
    const transport = createSolveJobTransport(() => pair.bytes, { jobIdPrefix: "hydrostatic-case-cell" });
    invokeMock.mockImplementation(async (command: string, args?: unknown, options?: unknown) => {
      if (REPLAY_COMMANDS.includes(command)) return transport.invoke(command, args, options);
      throw new Error(`UNEXPECTED_COMMAND: ${command}`);
    });
    (window as Json).__TAURI_INTERNALS__ = {};
    const started = await startPreviewMechanicsJob(pair.model, "sparse_interactive", { custody: "native" });
    if (started.mode !== "backend_job") throw new Error("not a backend job");
    const terminal = await awaitPreviewMechanicsJob(started.job_id);
    const reading = await readNativeFreshResult(started.job_id, terminal.result_bytes ?? 0, { standingModel: pair.model, summaryModel: pair.model });
    const custody = nativeCustody(reading.result);
    const envelope = custody.summary.header.envelope as Json;
    const exact = envelope.contract_evidence.exact_cases as Json[];
    expect(exact.length).toBeGreaterThan(0);
    const marked = exact[0].load_case_id as string;
    const contract_evidence = { ...envelope.contract_evidence, exact_cases: exact.map((item, index) => (index === 0 ? { ...item, test_condition: MARK } : item)) };
    const result = createNativeResult({ ...custody, summary: { ...custody.summary, header: { ...custody.summary.header, envelope: { ...envelope, contract_evidence } } } } as Json);
    render(<ResultsPanel result={result as never} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => {}} model={pair.model} />);
    await waitFor(() => expect(caseCells().length).toBeGreaterThan(0));
    const cells = caseCells();
    const ofMarked = cells.filter((cell) => cell.textContent!.startsWith(`Load case ${marked}`));
    expect(ofMarked.length).toBeGreaterThan(0);
    for (const cell of ofMarked) expect(cell.textContent).toBe(`Load case ${marked} (hydrostatic test case)`);
    for (const cell of cells.filter((item) => !item.textContent!.startsWith(`Load case ${marked}`))) expect(cell.textContent).not.toContain("hydrostatic test case");
    // The native navigator: the marked case's option carries the mark, and with it chosen the statement is the
    // supplied mark's own words (DEL-07-05 VER-010).
    const select = screen.getByTestId("results-navigator-case-select") as HTMLSelectElement;
    const option = [...select.options].find((item) => item.value === `load_case:${marked}`);
    expect(option?.textContent).toBe(`Load case ${marked} (hydrostatic test case)`);
    for (const other of [...select.options].filter((item) => item !== option)) expect(other.textContent).not.toContain("hydrostatic test case");
    fireEvent.change(select, { target: { value: `load_case:${marked}` } });
    const supplied = testCaseMarks({ exact_cases: [{ load_case_id: marked, test_condition: MARK }] }).get(marked)!;
    await waitFor(() => expect(screen.getByTestId("results-navigator-case-test").textContent).toBe(
      `Hydrostatic test case. ${testCaseMarkText(supplied)} These results are the mechanics of the case under the test condition.`
    ));
  });
});

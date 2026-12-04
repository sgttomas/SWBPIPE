// DEL-07-05 REQ-023, one rule for a case's stated state: a case reads "solver checks found no problem"
// on the indicator, the row tables and the summaries, on the screen and in every CSV export, only where
// the result reader (the actual one, the wasm build of the Rust reader) finds nothing against the result
// but what its cases' own states and records account for. Each row is a given document, read through
// the actual reader and health projection, with its model and reopened (read without a model,
// `standaloneNumericalHealth`), on every surface. The native store's tables are
// `src-tauri/src/result_summary_tests.rs` `health_one_rule`.
import { act, cleanup, fireEvent, render, waitFor, within } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MechanicsResult, PreviewModel } from "../../types";
import { readCsv, textField, type ReadCsv } from "../../test/csvRead";
import { DisplacementExtremesPanel } from "./DisplacementExtremesPanel";
import { KeyResultsPanel } from "./KeyResultsPanel";
import { SUPPORT_STATE_ROW_KIND, supportStateRowStandings } from "./keyResults";
import { numericalHealthView, readNumericalHealth, rowStatedCase, type NumericalHealthView, type ResultOverlayStanding } from "./numericalHealth";
import { rowHealthCell, rowStandingCell } from "./summaryStanding";
import { ResultsHeadline } from "./ResultsHeadline";
import { ResultsPanel, resultViewIdentity, standaloneNumericalHealth } from "./ResultsPanel";
import { rememberReceivedText } from "./resultReader";
import { numericalResultStanding } from "./resultStanding";
import { SupportLoadSummaryPanel } from "./SupportLoadSummaryPanel";

// The native store's reopen (`nativeResultsLead.test.tsx`'s route): the actual commands' replies
// (`nativeReplayStore.ts`), the saved project opened by `openLocalProjectNative`.
type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));
import { computeModelHash, computeProjectEnvelopeHash } from "../../services/hashService";
import { openLocalProjectNative } from "../../services/nativeReopen";
import { resetNativeResultsForTests } from "../../services/nativeResult";
import { resetSessionResultCustodyForTests } from "../../services/previewService";
import { resetNativeReopenEmulation } from "../../test/nativeReopenEmulation";
import { buildNativeHistoricalRunContext, HistoricalRunPanel } from "./HistoricalRunContext";

const saved: string[] = [];
vi.mock("../result-export/csvSave", () => ({
  saveCsvTable: vi.fn(async (input: { text: string; fileName: string }) => {
    saved.push(input.text);
    return { mode: "browser", file_name: input.fileName, byte_count: new TextEncoder().encode(input.text).length };
  })
}));
afterEach(() => { cleanup(); saved.length = 0; });

const ROOT = resolve(__dirname, "../../../../..");
const PASSED = "solver checks found no problem";
/** The indicator header's count words for the same state. */
const PASSED_COUNT = "no problem found";
const NQ = "NUMERICAL_INTEGRITY_NOT_QUALIFIED";
const CONTRADICTION = "NUMERICAL_AGGREGATE_CONTRADICTION";
const CASES = ["load:L-100", "load:L-200"] as const;
/** A case's sentence where the reader's finding is of the whole result (its records accepted). */
const WHOLE_RESULT_SENTENCE = (caseId: string) => `The result reader does not find this result numerically eligible (${NQ}, ${CONTRADICTION}): the finding is of the whole result, so no case of it reads as checked. The values of ${caseId} are kept for inspection.`;
/** The sentence that says a case's own record is not eligible: never C1's, whose records the reader accepts. */
const RECORD_SENTENCE_LEAD = "does not find the numerical record of";
/** Reader C's four support-state rows: state codes 3 and 1 at NL-130-FRIC and NL-140, in L-100 and L-200. */
const CONTACT_ROWS = [
  "result:nonlinear-support:support-NL-130-FRIC:state-code",
  "result:nonlinear-support:support-NL-140:state-code",
  "result:loadcase:load-L-200:nonlinear-support:support-NL-130-FRIC:state-code",
  "result:loadcase:load-L-200:nonlinear-support:support-NL-140:state-code"
];

const demoModel = () => JSON.parse(readFileSync(resolve(ROOT, "fixtures/product_preview/invented_demo_model.json"), "utf8")) as PreviewModel;
/** The committed demo result, as the reader reads it from its text, after `alter`. */
function demo(alter: (source: MechanicsResult) => void = () => undefined): MechanicsResult {
  const source = JSON.parse(readFileSync(resolve(ROOT, "fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json"), "utf8")) as MechanicsResult;
  alter(source);
  const text = JSON.stringify(source);
  const result = JSON.parse(text) as MechanicsResult;
  rememberReceivedText(result, text);
  return result;
}
/** Reader E's given case (reader C's document): only the aggregate status changed, to sensitive. */
const readerE = () => demo((source) => { source.numerical_quality!.status = "sensitive"; });

/** The session's reading: the actual reader with the model, and the health projection with its findings. */
function read(result: MechanicsResult, model: PreviewModel): { standing: ResultOverlayStanding; findings: readonly string[]; health: NumericalHealthView } {
  const verdict = numericalResultStanding(result, model);
  const health = numericalHealthView(readNumericalHealth(result, verdict.findings), {
    eligible: verdict.eligible, verdictHold: false, documentStatus: result.numerical_quality?.status, findings: verdict.findings
  })!;
  return { standing: { eligible: verdict.eligible, health }, findings: verdict.findings, health };
}

async function exported(button: HTMLElement): Promise<ReadCsv> {
  const before = saved.length;
  await act(async () => { fireEvent.click(button); });
  await waitFor(() => expect(saved.length).toBe(before + 1));
  return readCsv(saved[saved.length - 1]);
}
const groupButtons = (container: HTMLElement) => [...container.querySelectorAll<HTMLElement>("[data-testid^='result-group-'][data-testid$='-export-csv']")];

/** Every surface the Results stage shows for one reading, rendered together: the indicator and the
 * row tables (the Results panel, with Key results' contact filter), the three summaries and Key results. */
/** The label of a reading without a model rendered with `renderAll`: its indicator and row tables are what
 * a reopened run shows; its headline, summaries and Key results are the functions given that reading,
 * which no screen reaches (a reopened run is offered no summaries, no headline values and no Key results
 * view: the historical panel renders only the results panel, and Key results says so). */
const READ_WITHOUT_MODEL = "read without a model: its indicator and rows as a reopened run shows them; its summaries, headline and Key results as the functions given that reading, which no screen reaches";
/** Every surface that states a case: the headline, the summaries, Key results and the results panel. A
 * session shows them all for its own solve; for a reading without a model, see READ_WITHOUT_MODEL. */
function renderAll(result: MechanicsResult, model: PreviewModel, standing: ResultOverlayStanding) {
  return render(<>
    <ResultsHeadline model={model} result={result} standing={standing} />
    <SupportLoadSummaryPanel model={model} result={result} standing={standing} />
    <DisplacementExtremesPanel model={model} result={result} standing={standing} />
    <KeyResultsPanel model={model} result={result} standing={standing} everySolve={false} onEverySolveChange={() => undefined}
      onShowRatioContour={() => undefined} onShowDeflectedShape={() => undefined} onShowSupport={() => undefined} onShowContactStatus={() => undefined}
      onOpenTable={() => undefined} onBackToEditing={() => undefined} onOpenRuleChecks={() => undefined} onClose={() => undefined} />
    <ResultsPanel result={result} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => undefined} numericalHealth={standing.health}
      viewRequest={{ viewKey: resultViewIdentity(result)!, serial: 1, runId: result.run_id, kind: SUPPORT_STATE_ROW_KIND, standings: supportStateRowStandings(result, standing) }} />
  </>);
}

/** No word on the screen (titles and folded statements included) and no cell of any CSV export says
 * a case passed: neither the state's words nor the header's count words for it. */
async function statesNoPass(container: HTMLElement): Promise<{ rows: Map<string, [string, string]> }> {
  const titles = [...container.querySelectorAll("[title]")].map((element) => element.getAttribute("title")).join("\n");
  for (const words of [PASSED, PASSED_COUNT]) {
    expect(container.textContent).not.toContain(words);
    expect(titles).not.toContain(words);
  }
  const buttons = [...container.querySelectorAll<HTMLElement>("button[data-testid$='export-csv'], button[data-testid$='export-csv-all']")];
  expect(buttons.some((button) => button.getAttribute("data-testid")?.startsWith("result-group-"))).toBe(true);
  // Names that say which cases a second value is taken over, never a value's standing.
  const naming = /^(Largest|Smallest) among cases with |^(ux|uy|uz|rx|ry|rz) (max|min), (largest|smallest) among cases with /u;
  const rows = new Map<string, [string, string]>();
  for (const button of buttons) {
    const csv = await exported(button);
    expect(csv.rows.flatMap((cells) => cells.filter((cell) => !naming.test(cell))).join("\n"), button.getAttribute("data-testid") ?? "").not.toContain(PASSED);
    if (!button.getAttribute("data-testid")?.startsWith("result-group-")) continue;
    for (const cells of csv.rows) rows.set(textField(csv, cells, "Result id"), [textField(csv, cells, "Numerical health"), textField(csv, cells, "Standing")]);
  }
  return { rows };
}

describe("REQ-023: a finding of the whole result", () => {
  it("reader E's document: the actual reader's findings are of the whole result, and no surface or export states a case's pass", async () => {
    const result = readerE();
    const { standing, findings, health } = read(result, demoModel());
    expect(findings).toEqual([NQ, CONTRADICTION]);
    expect(health.wholeResult).toBe(true);
    const words = `Result standing: not numerically eligible (${NQ}, ${CONTRADICTION}).`;
    const view = renderAll(result, demoModel(), standing);
    const ui = within(view.container);
    // The indicator: the header keeps the document's own worse status; each case states the result's findings.
    expect(ui.getByTestId("numerical-health-header")).toHaveTextContent("Numerical health: sensitive");
    expect((ui.getByTestId("numerical-health-detail") as HTMLDetailsElement).open).toBe(true);
    for (const caseId of CASES) {
      expect(ui.getByTestId(`numerical-health-case-badge-${caseId}`)).toHaveTextContent(`Numerical health: not numerically eligible (${NQ}, ${CONTRADICTION})`);
      expect(ui.getByTestId(`numerical-health-case-badge-${caseId}`)).toHaveAttribute("data-badge", "grey");
      expect(ui.getByTestId(`numerical-health-case-text-${caseId}`)).toHaveTextContent(WHOLE_RESULT_SENTENCE(caseId));
    }
    expect(ui.getByTestId("numerical-result-standing")).toHaveTextContent("Numerical health: sensitive.");
    // The row tables, under the contact filter: each row's badge, and both cells in the export.
    for (const id of CONTACT_ROWS) {
      expect(ui.getByTestId(`result-row-health-${id}`)).toHaveTextContent("not numerically eligible");
      expect(ui.getByTestId(`result-row-health-${id}`)).toHaveAttribute("data-badge", "grey");
    }
    const filtered = await statesNoPass(view.container);
    for (const id of CONTACT_ROWS) expect(filtered.rows.get(id), id).toEqual(["", words]);
    // "Show all kinds": the same rows, and every other row of a case, say the same in both cells.
    fireEvent.click(ui.getByTestId("results-kind-filter-clear"));
    const basisOf = new Map(result.results.map((row) => [row.id, row.basis_ref]));
    let ofCases = 0;
    const caseRowIds: string[] = [];
    for (const button of groupButtons(view.container)) {
      const csv = await exported(button);
      for (const cells of csv.rows) {
        expect(cells.join("\n")).not.toContain(PASSED);
        const id = textField(csv, cells, "Result id");
        if (basisOf.get(id)?.ref_type !== "load_case") continue;
        expect([textField(csv, cells, "Numerical health"), textField(csv, cells, "Standing")], id).toEqual(["", words]);
        ofCases += 1;
        caseRowIds.push(id);
      }
    }
    // Reader E counted 202 such rows in the row groups shown; and every row of the result, by the same cells.
    // DEL-04-11 REQ-014: 202 -> 204, the spring preload law's applied cold load of SH-140 in each load case, both
    // among the rows the export gives, named here.
    const PRELOAD_APPLIED_ROWS = ["result:spring-hanger:support-SH-140:applied-load", "result:loadcase:load-L-200:spring-hanger:support-SH-140:applied-load"];
    for (const id of PRELOAD_APPLIED_ROWS) expect(caseRowIds, id).toContain(id);
    expect(ofCases).toBe(202 + PRELOAD_APPLIED_ROWS.length);
    for (const row of result.results) {
      const stated = rowStatedCase(health, row);
      expect([rowHealthCell(stated, undefined), rowStandingCell(stated, undefined)], row.id).toEqual(row.basis_ref?.ref_type === "load_case" ? ["", words] : ["", ""]);
    }
    expect(view.container.textContent).not.toContain(PASSED);
  });

  it("reader E's document reopened (read without a model): the same, with the result's findings only", async () => {
    const result = readerE();
    expect(numericalResultStanding(result).findings).toEqual([NQ, "REQUESTED_NUMERICAL_BASIS_UNAVAILABLE", "NUMERICAL_CASE_COVERAGE_INCOMPLETE", CONTRADICTION]);
    const health = standaloneNumericalHealth(result, null)!;
    expect(health.wholeResult).toBe(true);
    expect(health.resultFindings).toEqual([NQ, CONTRADICTION]);
    const view = render(<ResultsPanel result={result} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => undefined} />);
    const ui = within(view.container);
    for (const caseId of CASES) expect(ui.getByTestId(`numerical-health-case-badge-${caseId}`)).toHaveTextContent(`Numerical health: not numerically eligible (${NQ}, ${CONTRADICTION})`);
    const { rows } = await statesNoPass(view.container);
    for (const id of CONTACT_ROWS) expect(rows.get(id), id).toEqual(["", `Result standing: not numerically eligible (${NQ}, ${CONTRADICTION}).`]);
  });

  it("a reading without a model is the call's, never the code's: reopened, the unaltered demo keeps its pass; read with a model naming one more case, it does not", async () => {
    const reopened = standaloneNumericalHealth(demo(), null)!;
    expect(reopened.findings).toEqual(["REQUESTED_NUMERICAL_BASIS_UNAVAILABLE", "NUMERICAL_CASE_COVERAGE_INCOMPLETE"]);
    expect(reopened.wholeResult).toBe(false);
    expect(reopened.cases.map((c) => c.headline)).toEqual([`Numerical health: ${PASSED}`, `Numerical health: ${PASSED}`]);
    const model = demoModel();
    const more = { ...model, load_cases: [...model.load_cases, { ...model.load_cases[0], id: "load:L-999" }] } as PreviewModel;
    const { standing, findings, health } = read(demo(), more);
    expect(findings).toEqual(["NUMERICAL_CASE_COVERAGE_INCOMPLETE"]);
    expect(health.wholeResult).toBe(true);
    const view = renderAll(demo(), more, standing);
    const { rows } = await statesNoPass(view.container);
    for (const id of CONTACT_ROWS) expect(rows.get(id), id).toEqual(["", "Result standing: not numerically eligible (NUMERICAL_CASE_COVERAGE_INCOMPLETE)."]);
  });

  it("the unaltered demo, read with its model: every case reads as a pass, on the indicator, the rows and the summaries", async () => {
    const { standing, findings, health } = read(demo(), demoModel());
    expect(findings).toEqual([]);
    expect(health.wholeResult).toBe(false);
    expect(health.headline).toBe(`Numerical health: ${PASSED}`);
    expect(health.cases.map((c) => [c.caseId, c.stated, c.headline])).toEqual(CASES.map((id) => [id, "checks_passed", `Numerical health: ${PASSED}`]));
    expect(supportStateRowStandings(demo(), standing)).toEqual({});
  });
});

/** C2: every case's evidence refs replaced by an id the document does not emit (reader C's second
 * document); M: the first case's only. */
const c2 = () => demo((source) => { for (const c of source.numerical_quality!.cases) (c as { evidence_refs: string[] }).evidence_refs = ["diagnostic:absent"]; });
const m = () => demo((source) => { (source.numerical_quality!.cases[0] as { evidence_refs: string[] }).evidence_refs = ["diagnostic:absent"]; });
const EI = "NUMERICAL_CASE_EVIDENCE_INCOMPLETE";
const RECORD_WORDS = `Numerical standing: this case's record is not numerically eligible (${EI}).`;
const RECORD_HEADLINE = `Numerical health: not numerically eligible (${EI})`;
/** The words naming the state (a summary's line, a second value's name), never a value's standing. */
const QUOTED = `"${PASSED}"`;

/** Each row's two CSV cells, by its case, through the one function (the browser export and the native
 * stream both write them), and the exported cells of every row group shown after "Show all kinds". */
async function rowCellsByCase(result: MechanicsResult, health: NumericalHealthView, container: HTMLElement): Promise<Map<string, Set<string>>> {
  const byCase = new Map<string, Set<string>>();
  for (const row of result.results) {
    if (row.basis_ref?.ref_type !== "load_case") continue;
    const stated = rowStatedCase(health, row);
    const cells = JSON.stringify([rowHealthCell(stated, undefined), rowStandingCell(stated, undefined)]);
    byCase.set(row.basis_ref.ref_id, (byCase.get(row.basis_ref.ref_id) ?? new Set()).add(cells));
  }
  fireEvent.click(within(container).getByTestId("results-kind-filter-clear"));
  const basisOf = new Map(result.results.map((row) => [row.id, row.basis_ref]));
  for (const button of groupButtons(container)) {
    const csv = await exported(button);
    for (const cells of csv.rows) {
      const basis = basisOf.get(textField(csv, cells, "Result id"));
      if (basis?.ref_type !== "load_case") continue;
      const pair = JSON.stringify([textField(csv, cells, "Numerical health"), textField(csv, cells, "Standing")]);
      expect(byCase.get(basis.ref_id)!.has(pair), `${basis.ref_id} ${pair}`).toBe(true);
    }
  }
  return byCase;
}

describe("REQ-023: C1's cases state the whole result's finding, never their own record's, on both stores", () => {
  const caseTexts = (root: HTMLElement) => CASES.map((caseId) => within(root).getByTestId(`numerical-health-case-text-${caseId}`).textContent ?? "");
  it.each([["with its model", false], ["reopened (read without a model)", true]] as const)("the browser's view, %s", (_, reopened) => {
    const result = readerE();
    const health = reopened ? standaloneNumericalHealth(result, null)! : read(result, demoModel()).health;
    const view = render(<ResultsPanel result={result} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => undefined} numericalHealth={health} />);
    expect(caseTexts(view.container)).toEqual(CASES.map(WHOLE_RESULT_SENTENCE));
    expect(view.container.textContent).not.toContain(RECORD_SENTENCE_LEAD);
  });
  describe("the native store: the saved project reopened natively", () => {
    let envelope: Json = null;
    beforeEach(() => {
      resetSessionResultCustodyForTests();
      resetNativeResultsForTests();
      resetNativeReopenEmulation();
      invokeMock.mockImplementation(async (command: string) => {
        if (command === "open_local_project") return structuredClone(envelope);
        throw new Error(`UNEXPECTED_COMMAND: ${command}`);
      });
    });
    afterEach(() => { invokeMock.mockReset(); delete (window as Json).__TAURI_INTERNALS__; });
    it("states the whole result's sentence, and not the record's", async () => {
      const model = demoModel();
      const source = JSON.parse(readFileSync(resolve(ROOT, "fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json"), "utf8")) as MechanicsResult;
      source.numerical_quality = { ...source.numerical_quality!, status: "sensitive" };
      const payload = { model, mechanics_result: source, analysis_run: null, model_hash: await computeModelHash(model), editor_intents: [], proposal: null, selected_review_target: null };
      envelope = { ...payload, project_envelope_hash: await computeProjectEnvelopeHash(payload as never), summary: { project_id: (model as Json).project?.id ?? "", message: "Opened the invented stored project." } };
      (window as Json).__TAURI_INTERNALS__ = {};
      const context = (await buildNativeHistoricalRunContext((await openLocalProjectNative(null))!))!;
      const view = render(<HistoricalRunPanel context={context} />);
      await within(view.container).findByTestId("numerical-result-standing");
      await waitFor(() => expect(within(view.container).getByTestId("historical-run-context").textContent).not.toContain("Reading"));
      expect(caseTexts(view.container)).toEqual(CASES.map(WHOLE_RESULT_SENTENCE));
      expect(view.container.textContent).not.toContain(RECORD_SENTENCE_LEAD);
    });
  });
});

describe("REQ-023: a case whose own record the reader does not find eligible", () => {
  it.each([["with its model", false], [READ_WITHOUT_MODEL, true]] as const)("C2, every case's record rejected, %s: each case states the record's finding, on every surface and export", async (_, reopened) => {
    const result = c2();
    const { standing, findings, health } = reopened
      ? (() => { const h = standaloneNumericalHealth(result, null)!; return { standing: { eligible: false, health: h }, findings: h.findings, health: h }; })()
      : read(result, demoModel());
    expect(findings).toEqual(reopened ? ["REQUESTED_NUMERICAL_BASIS_UNAVAILABLE", "NUMERICAL_CASE_COVERAGE_INCOMPLETE", EI] : [EI]);
    expect(health.wholeResult).toBe(false);
    expect(health.cases.map((c) => [c.caseId, c.state, c.stated, c.headline])).toEqual(CASES.map((id) => [id, "checks_passed", "not_eligible", RECORD_HEADLINE]));
    expect(health.headline).toBe("Numerical health: 2 not numerically eligible");
    const view = renderAll(result, demoModel(), standing);
    const ui = within(view.container);
    expect(ui.getByTestId("numerical-health-header")).toHaveTextContent("Numerical health: 2 not numerically eligible");
    expect((ui.getByTestId("numerical-health-detail") as HTMLDetailsElement).open).toBe(true);
    for (const caseId of CASES) {
      expect(ui.getByTestId(`numerical-health-case-badge-${caseId}`)).toHaveTextContent(RECORD_HEADLINE);
      expect(ui.getByTestId(`numerical-health-case-badge-${caseId}`)).toHaveAttribute("data-badge", "grey");
      expect(ui.getByTestId(`numerical-health-case-text-${caseId}`)).toHaveTextContent(`The result reader does not find the numerical record of ${caseId} eligible (${EI}). Its values are kept for inspection.`);
    }
    expect(ui.getByTestId("numerical-result-standing")).toHaveTextContent("Numerical health: not numerically eligible.");
    for (const id of CONTACT_ROWS) expect(ui.getByTestId(`result-row-health-${id}`)).toHaveTextContent("not numerically eligible");
    // No word on the screen and no cell of any export states a pass; the state is named only in quotes.
    const unquoted = (text: string) => text.split(QUOTED).join("");
    expect(unquoted(view.container.textContent ?? "")).not.toContain(PASSED);
    expect(unquoted(view.container.textContent ?? "")).not.toContain(PASSED_COUNT);
    const buttons = [...view.container.querySelectorAll<HTMLElement>("button[data-testid$='export-csv'], button[data-testid$='export-csv-all']")];
    const contact = new Map<string, [string, string]>();
    for (const button of buttons) {
      const csv = await exported(button);
      expect(unquoted(csv.rows.flat().join("\n")), button.getAttribute("data-testid") ?? "").not.toContain(PASSED);
      if (!button.getAttribute("data-testid")?.startsWith("result-group-")) continue;
      for (const cells of csv.rows) contact.set(textField(csv, cells, "Result id"), [textField(csv, cells, "Numerical health"), textField(csv, cells, "Standing")]);
    }
    for (const id of CONTACT_ROWS) expect(contact.get(id), id).toEqual(["", RECORD_WORDS]);
    const cells = await rowCellsByCase(result, health, view.container);
    for (const caseId of CASES) expect([...cells.get(caseId)!]).toEqual([JSON.stringify(["", RECORD_WORDS])]);
  });

  it.each([["with its model", false], [READ_WITHOUT_MODEL, true]] as const)("M, the first case's record rejected, %s: L-100 states the record's finding; L-200 keeps its pass", async (_, reopened) => {
    const result = m();
    const { standing, health } = reopened
      ? (() => { const h = standaloneNumericalHealth(result, null)!; return { standing: { eligible: false, health: h }, health: h }; })()
      : read(result, demoModel());
    expect(health.wholeResult).toBe(false);
    expect(health.resultFindings).toEqual([EI]);
    expect(health.cases.map((c) => [c.caseId, c.stated, c.headline])).toEqual([["load:L-100", "not_eligible", RECORD_HEADLINE], ["load:L-200", "checks_passed", `Numerical health: ${PASSED}`]]);
    expect(health.headline).toBe("Numerical health: 1 not numerically eligible, 1 no problem found");
    const view = renderAll(result, demoModel(), standing);
    const ui = within(view.container);
    expect(ui.getByTestId("numerical-health-case-badge-load:L-100")).toHaveTextContent(RECORD_HEADLINE);
    expect(ui.getByTestId("numerical-health-case-badge-load:L-200")).toHaveTextContent(`Numerical health: ${PASSED}`);
    expect(ui.getByTestId("numerical-result-standing")).toHaveTextContent("Numerical health: not numerically eligible.");
    expect(ui.getByTestId(`result-row-health-${CONTACT_ROWS[0]}`)).toHaveTextContent("not numerically eligible");
    expect(ui.queryByTestId(`result-row-health-${CONTACT_ROWS[2]}`)).toBeNull();
    const support = supportStateRowStandings(result, standing);
    expect(support).toEqual({ [CONTACT_ROWS[0]]: RECORD_WORDS, [CONTACT_ROWS[1]]: RECORD_WORDS });
    const cells = await rowCellsByCase(result, health, view.container);
    expect([...cells.get("load:L-100")!]).toEqual([JSON.stringify(["", RECORD_WORDS])]);
    expect([...cells.get("load:L-200")!]).toEqual([JSON.stringify([PASSED, ""])]);
  });
});

// DEL-07-05 REQ-019, REQ-023: the second values, BY POSITION. A summary gives, beside a value whose case is
// not stated as a pass, the value among the cases that are ("Largest/Smallest among cases with "solver
// checks found no problem""). Where the reader rejects a case's record, that case is no longer among them,
// so the number given changes; where no case is stated as a pass, none is given, with the product's reason.
// The expected values are written from the document's own rows (invented_demo_result_preview_physics_1_sparse.json,
// load:L-100 and load:L-200; the support's node from invented_demo_model.json), not from this code: for M,
// load:L-200's own value where load:L-100 governs the extreme (a tie goes to load:L-100, the first case), and
// "not needed" where load:L-200 governs it. At main 53040ed755 every one of these cells read "not needed".
const NOT_NEEDED = "not needed";
/** The rows each M expectation is derived from: per node, the displacement and rotation components; per
 * support, its reaction components and magnitudes, and its node's components. */
const NODE_COMPONENT_KINDS: Record<string, string> = {
  global_nodal_displacement_x: "ux", global_nodal_displacement_y: "uy", global_nodal_displacement_z: "uz",
  global_nodal_rotation_x: "rx", global_nodal_rotation_y: "ry", global_nodal_rotation_z: "rz",
};
/** M's second values, derived from the document's own rows by the rule above (since the spring preload law,
 * DEL-04-11 REQ-014, moved the demo's numbers, none is a written literal): per position, load:L-200's own value
 * where load:L-100 governs the extreme (a tie to load:L-100), "not needed" where load:L-200 governs. Nodes: ux max,
 * ux min, ... rz min; support:S-100's rows: Fx Fy Fz |F| Mx My Mz |M| ux uy uz rx ry rz. */
function mSecond(result: MechanicsResult, model: PreviewModel) {
  const of = (basis: string, entity: string, take: (row: MechanicsResult["results"][number]) => boolean) =>
    result.results.find((row) => row.basis_ref?.ref_id === basis && row.entity_ref === entity && take(row))!.value;
  const second = (pick: (basis: string) => number, which: "max" | "min") => {
    const [a, b] = [pick("load:L-100"), pick("load:L-200")];
    return (which === "max" ? a >= b : a <= b) ? b : NOT_NEEDED;
  };
  const nodeComponent = (node: string, component: string) => (basis: string) => of(basis, node, (row) => NODE_COMPONENT_KINDS[row.kind] === component);
  const nodeIds = [...new Set(result.results.filter((row) => row.kind in NODE_COMPONENT_KINDS).map((row) => row.entity_ref))];
  const nodes = Object.fromEntries(nodeIds.map((node) => [node, COMPONENTS.flatMap((c) => (["max", "min"] as const).map((w) => second(nodeComponent(node, c), w)))]));
  const support = "support:S-100", supportNode = model.supports.find((item) => item.id === support)!.node;
  const supportColumn = (column: string) => (basis: string) => {
    if (column === "|F|") return of(basis, support, (row) => row.kind === "support_reaction_force_magnitude_v2");
    if (column === "|M|") return of(basis, support, (row) => row.kind === "support_reaction_moment_magnitude_v2");
    if (COMPONENTS.includes(column)) return nodeComponent(supportNode, column)(basis);
    return of(basis, support, (row) => row.kind === "support_reaction_component_v2" && row.metadata?.component === column);
  };
  const columns = SUPPORT_COLUMNS.map((column) => column.replace(/ \[.*\]$/u, ""));
  // The headline's quantities given a second value: those whose governing value (the largest magnitude among the
  // two cases' rows, a tie to load:L-100) is load:L-100's.
  const governedByL100 = (take: (row: MechanicsResult["results"][number]) => boolean) => {
    const rows = result.results.filter((row) => ["load:L-100", "load:L-200"].includes(row.basis_ref?.ref_id ?? "") && take(row));
    return rows.reduce((best, row) => (Math.abs(row.value) > Math.abs(best.value) ? row : best)).basis_ref?.ref_id === "load:L-100";
  };
  const reaction = (components: string[]) => (row: MechanicsResult["results"][number]) => row.kind === "support_reaction_component_v2" && components.includes(row.metadata?.component ?? "");
  const headline = ([
    ["displacement", (row: MechanicsResult["results"][number]) => ["global_nodal_displacement_x", "global_nodal_displacement_y", "global_nodal_displacement_z"].includes(row.kind)],
    ["support-force", reaction(["Fx", "Fy", "Fz"])],
    ["support-moment", reaction(["Mx", "My", "Mz"])],
  ] as const).filter(([, take]) => governedByL100(take)).map(([id]) => id);
  return { nodes, supportMax: columns.map((c) => second(supportColumn(c), "max")), supportMin: columns.map((c) => second(supportColumn(c), "min")), headline };
}
/** The product's reasons for no second value (summaryStanding.ts): no case is stated as a pass; or every
 * value carries the result's standing (a finding of the whole result). */
const NOT_GIVEN = `not given: no case here has "${PASSED}"`;
const NOT_GIVEN_RESULT = "not given: each value here carries the result's standing";
const SUPPORT_COLUMNS = ["Fx [N]", "Fy [N]", "Fz [N]", "|F| [N]", "Mx [N*m]", "My [N*m]", "Mz [N*m]", "|M| [N*m]", "ux [mm]", "uy [mm]", "uz [mm]", "rx [rad]", "ry [rad]", "rz [rad]"];
const COMPONENTS = ["ux", "uy", "uz", "rx", "ry", "rz"];
type Cell = number | string;
const cellOf = (text: string): Cell => (text.startsWith("not needed") ? NOT_NEEDED : text !== "" && Number.isFinite(Number(text)) ? Number(text) : text);
/** The summaries' second values, by position, as exported: support:S-100's two "checks passed" rows (each
 * column's value, and its case key where it has one), every node's twelve second value columns, and the
 * headline's second values on the screen; and the governing (first) rows and columns, for "nothing withheld". */
async function secondValuesByPosition(container: HTMLElement) {
  const support = await exported(within(container).getByTestId("support-load-export-csv"));
  const rowOf = (label: string) => support.rows.find((cells) => textField(support, cells, "Row") === label)!;
  const supportRow = (label: string) => SUPPORT_COLUMNS.map((column) => cellOf(textField(support, rowOf(label), column)));
  const supportKeys = (label: string) => SUPPORT_COLUMNS.map((column) => textField(support, rowOf(label), column.replace(/ \[.*\]$/u, " case key")));
  const displacement = await exported(within(container).getByTestId("displacement-extremes-export-csv"));
  const column = (component: string, which: "max" | "min", suffix: string) => `${component} ${which}, ${which === "max" ? "largest" : "smallest"} among cases with "${PASSED}"${suffix}`;
  const unitOf = (component: string) => (component.startsWith("u") ? " [mm]" : " [rad]");
  const nodes = Object.fromEntries(displacement.rows.map((cells) => [textField(displacement, cells, "Node id"), COMPONENTS.flatMap((c) => (["max", "min"] as const).map((w) => {
    const header = displacement.header.includes(column(c, w, unitOf(c))) ? column(c, w, unitOf(c)) : column(c, w, "");
    return cellOf(textField(displacement, cells, header));
  }))]));
  const nodeKeys = displacement.rows.flatMap((cells) => COMPONENTS.flatMap((c) => (["max", "min"] as const).map((w) => (displacement.header.includes(column(c, w, " case key")) ? textField(displacement, cells, column(c, w, " case key")) : ""))));
  const governing = { support: ["maximum", "minimum"].map((label) => SUPPORT_COLUMNS.map((c) => textField(support, rowOf(label), c))), nodes: displacement.rows.map((cells) => COMPONENTS.flatMap((c) => [`${c} max [${c.startsWith("u") ? "mm" : "rad"}]`, `${c} min [${c.startsWith("u") ? "mm" : "rad"}]`].map((h) => textField(displacement, cells, h)))) };
  const headline = [...container.querySelectorAll('[data-testid^="results-headline-"][data-testid$="-checks-passed"]')].map((item) => [item.getAttribute("data-testid")!.replace(/^results-headline-|-checks-passed$/gu, ""), item.textContent?.replace(/\s+/gu, " ").trim() ?? ""]);
  return { supportMax: supportRow("maximum, checks passed"), supportMin: supportRow("minimum, checks passed"), supportKeys: [...supportKeys("maximum, checks passed"), ...supportKeys("minimum, checks passed")], nodes, nodeKeys, governing, headline };
}
const demoWithModel = async () => { const { standing } = read(demo(), demoModel()); const view = renderAll(demo(), demoModel(), standing); const cells = await secondValuesByPosition(view.container); cleanup(); return cells; };

describe("REQ-019, REQ-023: the second values by position, read with the model (the summaries a session shows)", () => {
  it("M: each second value is load:L-200's own where load:L-100 governs, and not needed where load:L-200 does; every one names load:L-200", async () => {
    const result = demo((source) => { (source.numerical_quality!.cases[0] as { evidence_refs: string[] }).evidence_refs = ["diagnostic:absent"]; });
    const { standing } = read(result, demoModel());
    const view = renderAll(result, demoModel(), standing);
    const cells = await secondValuesByPosition(view.container);
    const expected = mSecond(result, demoModel());
    expect(cells.nodes).toEqual(expected.nodes);
    expect([cells.supportMax, cells.supportMin]).toEqual([expected.supportMax, expected.supportMin]);
    expect(new Set([...cells.supportKeys, ...cells.nodeKeys].filter(Boolean))).toEqual(new Set(["load_case:load:L-200"]));
    // The headline gives a second value for each quantity load:L-100 governs (derived above); their numbers are the
    // solve's own and are not written here.
    expect(cells.headline.map(([id]) => id)).toEqual(expected.headline);
    // The cells that give a number, counted from the derivation (none of them is load:L-100's): the nodes', the
    // support's and the headline's.
    const numbered = (cells: readonly unknown[]) => cells.filter((c) => c !== NOT_NEEDED).length;
    expect(numbered(Object.values(cells.nodes).flat())).toBe(numbered(Object.values(expected.nodes).flat()));
    expect(numbered([...cells.supportMax, ...cells.supportMin])).toBe(numbered([...expected.supportMax, ...expected.supportMin]));
    expect(view.container.querySelectorAll('[data-testid$="-checks-passed"]')).toHaveLength(numbered(Object.values(expected.nodes).flat()) + numbered([...expected.supportMax, ...expected.supportMin]) + expected.headline.length);
    // No governing value is withheld: the maximum and minimum rows are the demo's, read with its model.
    expect(cells.governing).toEqual((await demoWithModel()).governing);
  });
  it.each([
    ["C2, every case's record rejected", () => demo((source) => { for (const c of source.numerical_quality!.cases) (c as { evidence_refs: string[] }).evidence_refs = ["diagnostic:absent"]; }), () => demoModel(), NOT_GIVEN],
    ["the demo read with a model naming one more case (a finding of the whole result)", () => demo(), () => { const model = demoModel(); return { ...model, load_cases: [...model.load_cases, { ...model.load_cases[0], id: "load:L-999" }] } as PreviewModel; }, NOT_GIVEN_RESULT]
  ] as const)("%s: no case is stated as a pass, so no second value is given, with the product's reason; no governing value is withheld", async (_, result, model, reason) => {
    const { standing } = read(result(), model());
    const view = renderAll(result(), model(), standing);
    const cells = await secondValuesByPosition(view.container);
    expect(new Set([...cells.supportMax, ...cells.supportMin, ...Object.values(cells.nodes).flat()])).toEqual(new Set([reason]));
    expect([...cells.supportMax, ...cells.supportMin, ...Object.values(cells.nodes).flat()]).toHaveLength(88);
    expect(cells.headline).toEqual([]);
    expect(view.container.querySelectorAll('[data-testid$="-checks-passed"]')).toHaveLength(0);
    expect(cells.governing).toEqual((await demoWithModel()).governing);
  });
});

describe("REQ-023: a case whose own record is rejected in a result that also carries a finding of the whole result states the result's standing alone", () => {
  // M with the document's own status set to sensitive: the reader finds the contradiction (of the whole result)
  // and load:L-100's record rejected; load:L-100 states the result's standing, not its record's.
  const both = () => demo((source) => { source.numerical_quality!.status = "sensitive"; (source.numerical_quality!.cases[0] as { evidence_refs: string[] }).evidence_refs = ["diagnostic:absent"]; });
  const FINDINGS = `${NQ}, ${EI}, ${CONTRADICTION}`;
  const RESULT_WORDS = `Result standing: not numerically eligible (${FINDINGS}).`;
  it.each([["with its model", false], [READ_WITHOUT_MODEL, true]] as const)("%s", async (_, reopened) => {
    const result = both();
    const { standing, health } = reopened
      ? (() => { const h = standaloneNumericalHealth(result, null)!; return { standing: { eligible: false, health: h }, health: h }; })()
      : read(result, demoModel());
    expect(health.wholeResult).toBe(true);
    expect(health.resultFindings).toEqual([NQ, EI, CONTRADICTION]);
    const view = renderAll(result, demoModel(), standing);
    const ui = within(view.container);
    for (const caseId of CASES) {
      expect(ui.getByTestId(`numerical-health-case-badge-${caseId}`)).toHaveTextContent(`Numerical health: not numerically eligible (${FINDINGS})`);
      expect(ui.getByTestId(`numerical-health-case-text-${caseId}`)).toHaveTextContent(`The result reader does not find this result numerically eligible (${FINDINGS}): the finding is of the whole result, so no case of it reads as checked. The values of ${caseId} are kept for inspection.`);
    }
    expect(view.container.textContent).not.toContain(RECORD_SENTENCE_LEAD);
    expect(view.container.textContent).not.toContain("this case's record is not numerically eligible");
    const cells = await rowCellsByCase(result, health, view.container);
    for (const caseId of CASES) expect([...cells.get(caseId)!]).toEqual([JSON.stringify(["", RESULT_WORDS])]);
    for (const button of [...view.container.querySelectorAll<HTMLElement>("button[data-testid='support-load-export-csv'], button[data-testid='displacement-extremes-export-csv']")]) {
      const csv = await exported(button);
      const states = new Set(csv.header.filter((h) => / standing$/u.test(h)).flatMap((h) => csv.rows.map((row) => textField(csv, row, h))));
      expect([...states].filter(Boolean), button.getAttribute("data-testid") ?? "").toEqual([RESULT_WORDS]);
    }
  });
});

describe("REQ-023: the mixed result with one diagnostic id duplicated (a finding of the whole result beside a sensitive case)", () => {
  // A reviewer's document: the solver-written mixed result with diagnostic:physics:rule-inputs-missing
  // listed twice, so the reader adds NUMERICAL_EVIDENCE_ID_AMBIGUOUS. One rule for every finding of the
  // whole result (REQ-019): the indicator and the row tables give the sensitive case its own state, and
  // the checks-passed case the result's; the headline and the summaries give every value the result's standing.
  const ambiguous = () => {
    const source = JSON.parse(readFileSync(resolve(ROOT, "fixtures/results/health_one_rule_mixed-sparse_interactive.raw.json"), "utf8")) as MechanicsResult;
    source.diagnostics!.push({ ...source.diagnostics!.find((d) => d.id === "diagnostic:physics:rule-inputs-missing")! });
    const text = JSON.stringify(source);
    const result = JSON.parse(text) as MechanicsResult;
    rememberReceivedText(result, text);
    return result;
  };
  const model = () => (JSON.parse(readFileSync(resolve(ROOT, "fixtures/results/health_one_rule_mixed.request.json"), "utf8")) as { model: PreviewModel }).model;
  const FINDINGS = `${NQ}, NUMERICAL_EVIDENCE_ID_AMBIGUOUS, ${EI}`;
  const RESULT_WORDS = `Result standing: not numerically eligible (${FINDINGS}).`;
  it.each([["with its model", false], [READ_WITHOUT_MODEL, true]] as const)("%s: load:A reads sensitive on the indicator and the rows, load:B the result's; the headline and the summaries give both cases' values the result's standing", async (_, reopened) => {
    const result = ambiguous();
    const { standing, health } = reopened
      ? (() => { const h = standaloneNumericalHealth(result, null)!; return { standing: { eligible: false, health: h }, health: h }; })()
      : read(result, model());
    expect(health.wholeResult).toBe(true);
    expect(health.resultFindings).toEqual([NQ, "NUMERICAL_EVIDENCE_ID_AMBIGUOUS", EI]);
    expect(health.headline).toBe("Numerical health: 1 sensitive, 1 not numerically eligible");
    const view = renderAll(result, model(), standing);
    const ui = within(view.container);
    expect(ui.getByTestId("numerical-health-case-badge-load:A")).toHaveTextContent(/^Numerical health: sensitive$/u);
    expect(ui.getByTestId("numerical-health-case-text-load:A").textContent).toMatch(/^The solver's checks flagged load:A as numerically sensitive\. Its values are kept for inspection\./u);
    expect(ui.getByTestId("numerical-health-case-badge-load:B")).toHaveTextContent(`Numerical health: not numerically eligible (${FINDINGS})`);
    expect(ui.getByTestId("numerical-health-case-text-load:B")).toHaveTextContent(`The result reader does not find this result numerically eligible (${FINDINGS}): the finding is of the whole result, so no case of it reads as checked. The values of load:B are kept for inspection.`);
    for (const id of ["displacement", "support-force", "support-moment"]) expect(ui.getByTestId(`results-headline-${id}-standing`)).toHaveTextContent(RESULT_WORDS);
    for (const line of ["support-load-standing-line", "displacement-extremes-standing-line", "results-headline-standing-line"]) expect(ui.getByTestId(line)).toHaveTextContent(`${RESULT_WORDS} Every value here carries this standing.`);
    // Each summary's CSV: every standing cell of either case's values is the result's (or empty where no value).
    for (const button of [...view.container.querySelectorAll<HTMLElement>("button[data-testid='support-load-export-csv'], button[data-testid='displacement-extremes-export-csv']")]) {
      const csv = await exported(button);
      const states = new Set(csv.header.filter((h) => / standing$/u.test(h)).flatMap((h) => csv.rows.map((cells) => textField(csv, cells, h))));
      expect([...states].filter(Boolean), button.getAttribute("data-testid") ?? "").toEqual([RESULT_WORDS]);
    }
    // The row tables: load:A's rows "sensitive" with no Standing; load:B's the result's words, on the screen and in every row CSV.
    const cells = await rowCellsByCase(result, health, view.container);
    expect([...cells.get("load:A")!]).toEqual([JSON.stringify(["sensitive", ""])]);
    expect([...cells.get("load:B")!]).toEqual([JSON.stringify(["", RESULT_WORDS])]);
    expect(view.container.textContent).not.toContain(PASSED);
  });
});

describe("REQ-023: the mixed result the solver writes", () => {
  const request = () => JSON.parse(readFileSync(resolve(ROOT, "fixtures/results/health_one_rule_mixed.request.json"), "utf8")) as { model: PreviewModel };
  const mixed = () => {
    const text = readFileSync(resolve(ROOT, "fixtures/results/health_one_rule_mixed-sparse_interactive.raw.json"), "utf8");
    const result = JSON.parse(text) as MechanicsResult;
    rememberReceivedText(result, text);
    return result;
  };
  it.each([["with its model", false], [READ_WITHOUT_MODEL, true]] as const)("%s: its checks-passed case keeps the phrase, its sensitive case reads sensitive", async (_, reopened) => {
    const result = mixed();
    const { standing, health } = reopened
      ? (() => { const h = standaloneNumericalHealth(result, null)!; return { standing: { eligible: false, health: h }, health: h }; })()
      : read(result, request().model);
    expect(health.resultFindings).toEqual([NQ, EI]);
    expect(health.wholeResult).toBe(false);
    expect(health.cases.map((c) => [c.caseId, c.stated, c.headline])).toEqual([["load:A", "sensitive", "Numerical health: sensitive"], ["load:B", "checks_passed", `Numerical health: ${PASSED}`]]);
    expect(health.headline).toBe("Numerical health: 1 sensitive, 1 no problem found");
    const view = renderAll(result, request().model, standing);
    const ui = within(view.container);
    expect(ui.getByTestId("numerical-health-case-badge-load:B")).toHaveTextContent(`Numerical health: ${PASSED}`);
    expect(ui.getByTestId("numerical-health-case-badge-load:A")).toHaveTextContent("Numerical health: sensitive");
    const cells = await rowCellsByCase(result, health, view.container);
    expect([...cells.get("load:A")!]).toEqual([JSON.stringify(["sensitive", ""])]);
    expect([...cells.get("load:B")!]).toEqual([JSON.stringify([PASSED, ""])]);
  });
});

// DEL-07-05 REQ-023, the before-and-after: every committed result document on the ordinary routes
// (`fixtures/results/numerical_reading_corpus.json`) is read through the actual reader (the wasm build) both
// ways, with its model as a session reads it and reopened (read without a model,
// `standaloneNumericalHealth`), and every state the Results stage states of its cases is compared with what
// main 53040ed755 stated (`fixtures/results/stated_states_before_req023.json`). This test reads only what a
// person reads (the indicator's header, each case's badge and sentence, the results line, and the
// Numerical health and Standing cells of every row group's CSV export and every standing cell of the
// support load summary's and the displacement extremes' CSV exports), so the same file runs on main:
// STATED_STATES_BEFORE_WRITE=1 CI=1 npx vitest run src/features/results/statedStatesBeforeAfter.test.tsx
// on main 53040ed755 (with this file, the corpus and its mixed result copied in) wrote the baseline. A
// recorded run's document is read under its recorded table (the corpus's `recorded_binding`), as the app
// reads it (HistoricalRunContext.tsx); its model takes the members the corpus's `set` names.
// The native store's twin is `result_summary_tests.rs` `without_model_flag`
// `every_committed_document_states_what_it_stated` (the same documents, both ways, against main's replies).
// Every case of a committed document whose record the reader does not find eligible is already sensitive
// or unresolved, so the rule changes the state of none of them; it changes the given documents C2 and M
// (`healthOneRule.test.tsx`), which no committed document is.
import { act, cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { MechanicsResult, PreviewModel } from "../../types";
import { readCsv, textField } from "../../test/csvRead";
import { DisplacementExtremesPanel } from "./DisplacementExtremesPanel";
import { numericalHealthView, readNumericalHealth, type NumericalHealthView, type ResultOverlayStanding } from "./numericalHealth";
import { ResultsPanel, standaloneNumericalHealth } from "./ResultsPanel";
import { rememberReceivedText } from "./resultReader";
import { numericalResultStanding, recordedResultStanding } from "./resultStanding";
import { SupportLoadSummaryPanel } from "./SupportLoadSummaryPanel";

const saved: string[] = [];
vi.mock("../result-export/csvSave", () => ({
  saveCsvTable: vi.fn(async (input: { text: string; fileName: string }) => {
    saved.push(input.text);
    return { mode: "browser", file_name: input.fileName, byte_count: new TextEncoder().encode(input.text).length };
  })
}));
afterEach(() => { cleanup(); saved.length = 0; });

const ROOT = resolve(__dirname, "../../../../..");
const BASELINE = resolve(ROOT, "fixtures/results/stated_states_before_req023.json");
type Binding = { id: string; sha256: string };
type Entry = { result: string; model: { path: string; pointer: string } | null; set?: Record<string, unknown>; recorded_binding?: Binding };
const CORPUS = JSON.parse(readFileSync(resolve(ROOT, "fixtures/results/numerical_reading_corpus.json"), "utf8")) as { documents: Entry[] };

function pointer(value: unknown, path: string): unknown {
  return path === "" ? value : path.slice(1).split("/").reduce((at, token) => (at as Record<string, unknown>)[token.replace(/~1/g, "/").replace(/~0/g, "~")], value);
}
function load(entry: Entry): { result: MechanicsResult; model: PreviewModel } {
  const text = readFileSync(resolve(ROOT, entry.result), "utf8");
  const result = JSON.parse(text) as MechanicsResult;
  rememberReceivedText(result, text);
  const model = entry.model
    ? { ...pointer(JSON.parse(readFileSync(resolve(ROOT, entry.model.path), "utf8")), entry.model.pointer) as object, ...entry.set } as PreviewModel
    : { load_cases: (result.numerical_quality?.cases ?? []).map((c) => ({ id: c.basis_ref.ref_id })) } as unknown as PreviewModel;
  return { result, model };
}

/** The reader's standing, as the app reads it: a recorded run under its recorded table (HistoricalRunContext.tsx). */
const read = (result: MechanicsResult, binding: Binding | null, model?: PreviewModel) =>
  (binding ? recordedResultStanding(result, binding, model) : numericalResultStanding(result, model));

async function exportAll(container: HTMLElement, selector: string): Promise<string[]> {
  const texts: string[] = [];
  for (const button of [...container.querySelectorAll<HTMLElement>(selector)]) {
    const before = saved.length;
    await act(async () => { fireEvent.click(button); });
    await waitFor(() => expect(saved.length).toBe(before + 1));
    texts.push(saved[saved.length - 1]);
  }
  return texts;
}
/** Every cell of a CSV whose column states a standing or a numerical health, keyed by its row and column. */
function standingCells(text: string): string[] {
  const csv = readCsv(text);
  const columns = csv.header.filter((name) => /standing|Numerical health/u.test(name));
  const key = csv.header.find((name) => ["Result id", "Support id", "Node id", "Row"].includes(name));
  return csv.rows.flatMap((cells, index) => columns.map((column) => `${key ? textField(csv, cells, key) : index} | ${column} | ${textField(csv, cells, column)}`));
}
const textOf = (container: HTMLElement, testId: string) => container.querySelector(`[data-testid="${testId}"]`)?.textContent?.replace(/\s+/gu, " ").trim() ?? null;

/** What the Results stage states of one reading's cases. */
async function stated(result: MechanicsResult, model: PreviewModel, health: NumericalHealthView | null, reopened: boolean, binding: Binding | null) {
  const ids = [...new Set((result.numerical_quality?.cases ?? []).map((c) => c.basis_ref.ref_id))];
  const panel = render(reopened
    ? <ResultsPanel result={result} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => undefined} recordedTableRead={binding} />
    : <ResultsPanel result={result} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => undefined} recordedTableRead={binding} numericalHealth={health} />);
  const indicator = {
    header: textOf(panel.container, "numerical-health-header"),
    cases: ids.map((id) => [id, textOf(panel.container, `numerical-health-case-badge-${id}`), textOf(panel.container, `numerical-health-case-text-${id}`)]),
    resultsLine: (textOf(panel.container, "numerical-result-standing") ?? "").split(". ")[0]
  };
  const rows = (await exportAll(panel.container, "[data-testid^='result-group-'][data-testid$='-export-csv']")).flatMap(standingCells);
  cleanup();
  const standing: ResultOverlayStanding = { eligible: health ? read(result, binding, reopened ? undefined : model).eligible : false, health };
  // A model naming only the document's own load cases (the corpus's `model: null`) has no members the
  // summaries read; they are read with those members empty.
  const shown = Object.assign({ supports: [], nodes: [], pipe_segments: [], combinations: [] }, model) as PreviewModel;
  const summaries = render(<>
    <SupportLoadSummaryPanel model={shown} result={result} standing={standing} />
    <DisplacementExtremesPanel model={shown} result={result} standing={standing} />
  </>);
  const summaryCells = (await exportAll(summaries.container, "button[data-testid$='export-csv'], button[data-testid$='export-csv-all']")).flatMap(standingCells);
  cleanup();
  // The cells, sorted, as their count and digest: a difference names the part that differs; rewriting the
  // baseline on a branch and comparing it with this one shows each cell.
  const held = (cells: string[]) => { const sorted = [...cells].sort(); return { count: sorted.length, sha256: createHash("sha256").update(sorted.join("\n"), "utf8").digest("hex") }; };
  return { indicator, rows: held(rows), summaries: held(summaryCells) };
}

describe("every state the Results stage states of a committed document, read both ways, is main's", () => {
  const write = process.env.STATED_STATES_BEFORE_WRITE === "1";
  const before = write ? null : JSON.parse(readFileSync(BASELINE, "utf8")) as { readings: Record<string, unknown> };
  const readings: Record<string, unknown> = {};

  it.each(CORPUS.documents)("$result", async (entry) => {
    const { result, model } = load(entry);
    const binding = entry.recorded_binding ?? null;
    const verdict = read(result, binding, model);
    const withModel = numericalHealthView(readNumericalHealth(result, verdict.findings), {
      eligible: verdict.eligible, verdictHold: false, documentStatus: result.numerical_quality?.status, findings: verdict.findings
    });
    const now = {
      withModel: await stated(result, model, withModel, false, binding),
      reopened: await stated(result, model, standaloneNumericalHealth(result, binding), true, binding)
    };
    if (write) { readings[entry.result] = now; return; }
    expect(now).toEqual(before!.readings[entry.result]);
  }, 120_000);

  it("names every corpus document in the baseline", () => {
    if (write) {
      writeFileSync(BASELINE, `${JSON.stringify({ document_kind: "swbpipe.desktop.stated_states_before_req023",
        note: "What the Results stage stated of each committed result document on the ordinary routes, read with its model and reopened, at main 53040ed755 before DEL-07-05 REQ-023's one rule: written by apps/desktop/src/features/results/statedStatesBeforeAfter.test.tsx with STATED_STATES_BEFORE_WRITE=1 on that commit.",
        readings }, null, 1)}\n`);
      return;
    }
    expect(Object.keys(before!.readings).sort()).toEqual(CORPUS.documents.map((e) => e.result).sort());
  });
});

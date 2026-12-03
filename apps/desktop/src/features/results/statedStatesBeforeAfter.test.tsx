// DEL-07-05 REQ-023, the before-and-after: every committed result document on the ordinary routes
// (`fixtures/results/numerical_reading_corpus.json`) is read through the actual reader (the wasm build) both
// ways, with its model as a session reads it and reopened (read without a model,
// `standaloneNumericalHealth`), and every state the Results stage states of its cases is compared with what
// main 4c6b3fff4e stated (`fixtures/results/stated_states_before_req023.json`). This test reads only what a
// person reads (the indicator's header, each case's badge and sentence, the results line, and the
// Numerical health and Standing cells of every row group's CSV export, every standing cell and every
// second value cell (the value among the cases whose solver checks found no problem, with its unit, case
// and result id) of the support load summary's and the displacement extremes' CSV exports, and the
// headline's and the summaries' second values and standings on the screen, read with the model: a
// reopened run is offered no headline values and no summaries), each cell at its place (its row and
// column, or its test id), so the same file runs on main:
// STATED_STATES_BEFORE_WRITE=1 CI=1 npx vitest run src/features/results/statedStatesBeforeAfter.test.tsx
// on main 4c6b3fff4e (with this file, the corpus and its mixed result copied in) wrote the baseline. A
// recorded run's document is read under its recorded table (the corpus's `recorded_binding`), as the app
// reads it (HistoricalRunContext.tsx); its model takes the members the corpus's `set` names.
// The native store's twin is `result_summary_tests.rs` `without_model_flag`
// `every_committed_document_states_what_it_stated` (the same documents, both ways, against main's replies).
// Every case of a committed document whose record the reader does not find eligible is already sensitive
// or unresolved, so the rule changes the state of none of them; it changes the given documents C2 and M
// (`healthOneRule.test.tsx`), which no committed document is.
// The documents the spring preload law re-solved (`fixtures/results/preload_law_moved_documents.json`, one list
// read also by the native twin) are read instead against a second capture,
// `fixtures/results/stated_states_after_preload_law.json`, written by this file with
// STATED_STATES_AFTER_PRELOAD_WRITE=1 CI=1 at their bytes after the law: it records this branch's reading of
// them, not an independent derivation, and each must differ from its capture at main.
// A corpus document committed after the baseline has no reading at main: the documents of
// `fixtures/results/stated_states_added_after_baseline.json` (each its path, the commit that added it and why;
// one list, read also by the native twin) are read instead against their own capture,
// `fixtures/results/stated_states_added_after_baseline_readings.json`, written by this file with
// STATED_STATES_ADDED_WRITE=1 CI=1, as strictly as a moved document's. Every corpus document is in exactly one of
// the baseline and that list, and a baseline document can never be listed.
import { act, cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { MechanicsResult, PreviewModel } from "../../types";
import { readCsv, textField } from "../../test/csvRead";
import { DisplacementExtremesPanel } from "./DisplacementExtremesPanel";
import { numericalHealthView, readNumericalHealth, type NumericalHealthView, type ResultOverlayStanding } from "./numericalHealth";
import { ResultsHeadline } from "./ResultsHeadline";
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
const AFTER_PRELOAD = resolve(ROOT, "fixtures/results/stated_states_after_preload_law.json");
const ADDED_READINGS = resolve(ROOT, "fixtures/results/stated_states_added_after_baseline_readings.json");
const ADDED = JSON.parse(readFileSync(resolve(ROOT, "fixtures/results/stated_states_added_after_baseline.json"), "utf8")) as { documents: { path: string; commit: string; reason: string }[] };
const ADDED_PATHS = ADDED.documents.map((entry) => entry.path);
type Binding = { id: string; sha256: string };
type Entry = { result: string; model: { path: string; pointer: string } | null; set?: Record<string, unknown>; recorded_binding?: Binding };
const CORPUS = JSON.parse(readFileSync(resolve(ROOT, "fixtures/results/numerical_reading_corpus.json"), "utf8")) as { documents: Entry[] };
/** The documents whose captured reading the preload law changed (one list, read also by the native twin), with its
 * criterion, recorded in the list itself: "The preload law changed this document's captured reading when its model
 * was re-solved with an applied cold load; the capture's reading of it is of the bytes at 4c6b3fff4e." The list is
 * the exception to DEL-07-05 VER-007's baseline comparison that the preload law (DEL-04-11 REQ-014) made, decided by
 * Agent 0. Each must be a corpus document, and is read against the capture after the law; every other document is
 * read against the capture at main, so each document is read against exactly one of the two. */
const MOVED = JSON.parse(readFileSync(resolve(ROOT, "fixtures/results/preload_law_moved_documents.json"), "utf8")) as { criterion: string; documents: string[] };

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
/** Every cell of a CSV whose column states a standing or a numerical health, or a second value (the
 * value among the cases whose solver checks found no problem: its number, unit, case and result id),
 * and every cell of a row that gives second values (the support load summary's "maximum, checks
 * passed" and "minimum, checks passed"), keyed by its row and column: each cell at its place. */
function standingCells(text: string): string[] {
  const csv = readCsv(text);
  const columns = csv.header.filter((name) => /standing|Numerical health|among cases with/u.test(name));
  const key = csv.header.find((name) => ["Result id", "Support id", "Node id", "Row"].includes(name));
  const rowName = (cells: string[], index: number) => `${key ? textField(csv, cells, key) : index}${csv.header.includes("Row") && key !== "Row" ? ` ${textField(csv, cells, "Row")}` : ""}`;
  return csv.rows.flatMap((cells, index) => {
    const secondValueRow = csv.header.includes("Row") && /checks passed/u.test(textField(csv, cells, "Row"));
    return (secondValueRow ? csv.header : columns).map((column) => `${rowName(cells, index)} | ${column} | ${textField(csv, cells, column)}`);
  });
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
  const held = (cells: string[]) => { const sorted = [...cells].sort(); return { count: sorted.length, sha256: createHash("sha256").update(sorted.join("\n"), "utf8").digest("hex") }; };
  // A reopened run is offered no headline values and no summaries (the historical panel shows the results
  // panel only), so they are read only with the model.
  if (reopened) return { indicator, rows: held(rows), summaries: null };
  const standing: ResultOverlayStanding = { eligible: health ? read(result, binding, reopened ? undefined : model).eligible : false, health };
  // A model naming only the document's own load cases (the corpus's `model: null`) has no members the
  // summaries read; they are read with those members empty.
  const shown = Object.assign({ supports: [], nodes: [], pipe_segments: [], combinations: [] }, model) as PreviewModel;
  const summaries = render(<>
    <ResultsHeadline model={shown} result={result} standing={standing} />
    <SupportLoadSummaryPanel model={shown} result={result} standing={standing} />
    <DisplacementExtremesPanel model={shown} result={result} standing={standing} />
  </>);
  // The second values the headline and the summaries show on the screen, each at its place (its test id).
  const shownSecondValues = [...summaries.container.querySelectorAll('[data-testid$="-checks-passed"], [data-testid^="results-headline-"][data-testid$="-standing"]')]
    .map((item) => `${item.getAttribute("data-testid")} | ${item.textContent?.replace(/\s+/gu, " ").trim()}`);
  const summaryCells = [...shownSecondValues, ...(await exportAll(summaries.container, "button[data-testid$='export-csv'], button[data-testid$='export-csv-all']")).flatMap(standingCells)];
  cleanup();
  // The cells, each named by its place, sorted, as their count and digest: a difference names the part
  // that differs; rewriting the baseline on a branch and comparing it with this one shows each cell.
  return { indicator, rows: held(rows), summaries: held(summaryCells) };
}

describe("every state the Results stage states of a committed document, read both ways, is main's", () => {
  const writeAfter = process.env.STATED_STATES_AFTER_PRELOAD_WRITE === "1";
  const writeAdded = process.env.STATED_STATES_ADDED_WRITE === "1";
  const writeBefore = process.env.STATED_STATES_BEFORE_WRITE === "1";
  const write = writeBefore || writeAfter || writeAdded;
  const before = write ? null : JSON.parse(readFileSync(BASELINE, "utf8")) as { readings: Record<string, unknown> };
  const after = write ? null : JSON.parse(readFileSync(AFTER_PRELOAD, "utf8")) as { readings: Record<string, unknown> };
  const added = write ? null : JSON.parse(readFileSync(ADDED_READINGS, "utf8")) as { readings: Record<string, unknown> };
  const readings: Record<string, unknown> = {};
  const selected = (entry: Entry) => writeAfter ? MOVED.documents.includes(entry.result)
    : writeAdded ? ADDED_PATHS.includes(entry.result)
    : writeBefore ? !ADDED_PATHS.includes(entry.result)
    : true;

  it.each(CORPUS.documents.filter(selected))("$result", async (entry) => {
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
    if (ADDED_PATHS.includes(entry.result)) {
      // Added after the baseline: read against its own capture, exactly.
      expect(now).toEqual(added!.readings[entry.result]);
      return;
    }
    if (MOVED.documents.includes(entry.result)) {
      // Listed: moved by the preload law, so read against the capture after it, which must differ from main's.
      expect(after!.readings[entry.result], `${entry.result} is listed as moved but its capture after the law reads as at main`).not.toEqual(before!.readings[entry.result]);
      expect(now).toEqual(after!.readings[entry.result]);
      return;
    }
    expect(now).toEqual(before!.readings[entry.result]);
  }, 120_000);

  it("names every corpus document in exactly one of the baseline and the added-after list", () => {
    if (writeAdded) {
      writeFileSync(ADDED_READINGS, `${JSON.stringify({ document_kind: "swbpipe.desktop.stated_states_added_after_baseline_readings",
        note: "What the Results stage states of each document of stated_states_added_after_baseline.json (committed after the baseline at main 4c6b3fff4e, so with no reading there), read with its model and reopened: written by apps/desktop/src/features/results/statedStatesBeforeAfter.test.tsx with STATED_STATES_ADDED_WRITE=1 CI=1. It records this branch's reading of them, not an independent derivation.",
        readings }, null, 1)}\n`);
      return;
    }
    if (writeAfter) {
      writeFileSync(AFTER_PRELOAD, `${JSON.stringify({ document_kind: "swbpipe.desktop.stated_states_after_preload_law",
        note: "What the Results stage states of each document of preload_law_moved_documents.json, read with its model and reopened, at its bytes after the spring preload law (DEL-04-11 REQ-014): written by apps/desktop/src/features/results/statedStatesBeforeAfter.test.tsx with STATED_STATES_AFTER_PRELOAD_WRITE=1 on the branch that applied the law. It records that branch's reading of them, not an independent derivation; the test reads every other document against stated_states_before_req023.json.",
        readings }, null, 1)}\n`);
      return;
    }
    if (write) {
      writeFileSync(BASELINE, `${JSON.stringify({ document_kind: "swbpipe.desktop.stated_states_before_req023",
        note: "What the Results stage stated of each committed result document on the ordinary routes, read with its model and reopened, at main 4c6b3fff4e before DEL-07-05 REQ-023's one rule: written by apps/desktop/src/features/results/statedStatesBeforeAfter.test.tsx with STATED_STATES_BEFORE_WRITE=1 on that commit.",
        readings }, null, 1)}\n`);
      return;
    }
    const corpus = CORPUS.documents.map((e) => e.result);
    // Exactly one of the two: the baseline names every corpus document not listed as added after it, and the
    // list names only corpus documents, each once, none of them a baseline or a moved document.
    expect(Object.keys(before!.readings).sort()).toEqual(corpus.filter((path) => !ADDED_PATHS.includes(path)).sort());
    expect(ADDED_PATHS.filter((path) => !corpus.includes(path))).toEqual([]);
    expect(new Set(ADDED_PATHS).size).toBe(ADDED_PATHS.length);
    expect(ADDED_PATHS.filter((path) => MOVED.documents.includes(path))).toEqual([]);
    expect(ADDED.documents.map((entry) => Object.keys(entry).sort())).toEqual(ADDED.documents.map(() => ["commit", "path", "reason"]));
    expect(Object.keys(added!.readings).sort()).toEqual([...ADDED_PATHS].sort());
    // The moved list names only corpus documents, each once, and the capture after the law holds exactly them.
    expect(MOVED.documents.filter((path) => !CORPUS.documents.some((e) => e.result === path))).toEqual([]);
    expect(new Set(MOVED.documents).size).toBe(MOVED.documents.length);
    expect(Object.keys(after!.readings).sort()).toEqual([...MOVED.documents].sort());
  });
});

it("a baseline document can never be listed as added after the baseline", () => {
  const baseline = JSON.parse(readFileSync(BASELINE, "utf8")) as { readings: Record<string, unknown> };
  expect(ADDED_PATHS.filter((path) => path in baseline.readings)).toEqual([]);
});

// The pressure-source route, reopened: the argument and the browser's flag are set for every reopened run
// whatever its route, and the reader raises neither of the reading's own findings there
// (numericalReadingCorpus.test.ts), so every one of the 24 committed pressure-source result documents,
// reopened, states what main 4c6b3fff4e stated: the indicator's header, each case's badge and sentence,
// the results line and every row group's Numerical health and Standing cells. Its baseline,
// fixtures/results/stated_states_pressure_source_before_req023.json, is written by the same command on main.
const PRESSURE_SOURCE_BASELINE = resolve(ROOT, "fixtures/results/stated_states_pressure_source_before_req023.json");
const PRESSURE_SOURCE = ["fixtures/product_preview/pressure_source/physics_source", "fixtures/product_preview/pressure_source/load_reference_source"]
  .flatMap((dir) => readdirSync(resolve(ROOT, dir)).filter((name) => name.endsWith(".raw.json")).sort().map((name) => `${dir}/${name}`));

describe("every committed pressure-source result document, reopened, states what main stated", () => {
  const write = process.env.STATED_STATES_BEFORE_WRITE === "1";
  const before = write ? null : JSON.parse(readFileSync(PRESSURE_SOURCE_BASELINE, "utf8")) as { readings: Record<string, unknown> };
  const readings: Record<string, unknown> = {};
  it.each(PRESSURE_SOURCE)("%s", async (path) => {
    const { result, model } = load({ result: path, model: null });
    const now = await stated(result, model, standaloneNumericalHealth(result, null), true, null);
    if (write) { readings[path] = now; return; }
    expect(now).toEqual(before!.readings[path]);
  }, 120_000);
  it("names the 24 documents in the baseline", () => {
    expect(PRESSURE_SOURCE).toHaveLength(24);
    if (write) {
      writeFileSync(PRESSURE_SOURCE_BASELINE, `${JSON.stringify({ document_kind: "swbpipe.desktop.stated_states_pressure_source_before_req023",
        note: "What the Results stage stated of each committed pressure-source result document, reopened, at main 4c6b3fff4e: written by apps/desktop/src/features/results/statedStatesBeforeAfter.test.tsx with STATED_STATES_BEFORE_WRITE=1 on that commit.",
        readings }, null, 1)}\n`);
      return;
    }
    expect(Object.keys(before!.readings).sort()).toEqual([...PRESSURE_SOURCE].sort());
  });
});

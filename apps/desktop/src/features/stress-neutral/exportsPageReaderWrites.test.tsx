/** The Exports page's three result panels write the whole result as JSON text a number of
 * times that does not grow with the result's rows. A COUNT, not a clock: the result reader
 * writes a value's JSON text on every dispatch (so that a changed value is read as changed),
 * so a reader made for each row writes the whole result once a row or more. At 837 rows the
 * stress-neutral panel's per-row readers kept the page busy for over half a minute in the
 * launched application.
 *
 * Each panel is rendered alone with a Current session's props (as
 * `ResultExportPanel.test.tsx` builds them) and settles until its export is offered. It is
 * then given the same session's second solve (the other solver mode) and settles again.
 * Offered means the link holds its document (`href`), which a checked link does only after
 * its check of the decoded document has passed; a person's local-private intent is given
 * where the link asks for it. In each phase the writes of the reader's JSON writer
 * (`jsonTextKeepingNegativeZero`) that are at least half as long as the whole result's text
 * are counted. There are two sizes:
 * - 89 rows: the preview replay (`createNativeMechanicsReplay`, profile `preview`,
 *   preview-physics-2, one load case), sparse then dense;
 * - 837 rows: the demonstration model and its committed sparse and dense results
 *   (`fixtures/product_preview/invented_demo_*`, preview-physics-2, two load cases), solved
 *   through the same native transport replay (`createSolveJobTransport`).
 * Each result is Current: it carries the live native invocation of the model rendered, and
 * its run record and input manifest are the desktop's own. Every panel must OFFER its export,
 * not refuse it: a bound held by a refusal holds nothing.
 * Unit transport replay of committed producer bytes through mocked IPC; NOT a native UI
 * qualification. */
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { ReactElement } from "react";

const writes = vi.hoisted(() => ({ on: false, lengths: [] as number[] }));
vi.mock("../../services/jsonText", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../services/jsonText")>();
  // A counting pass-through: the writer's text, unchanged.
  return { ...actual, jsonTextKeepingNegativeZero: (value: unknown) => {
    const text = actual.jsonTextKeepingNegativeZero(value);
    if (writes.on) writes.lengths.push(text.length);
    return text;
  } };
});
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
// The browser download: each link holds its document as a data `href`.
vi.mock("../result-export/nativeResultSave", () => ({ isNativeResultSaveRuntime: vi.fn(() => false), saveNativeResultJson: vi.fn() }));

import demoModel from "../../../../../fixtures/product_preview/invented_demo_model.json";
import demoSparse from "../../../../../fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json?raw";
import demoDense from "../../../../../fixtures/product_preview/invented_demo_result_preview_physics_1_dense.json?raw";
import { jsonTextKeepingNegativeZero } from "../../services/jsonText";
import { buildCurrentSessionInputManifest } from "../../services/inputManifestService";
import { buildAnalysisRunPreview, hasNativeMechanicsInvocation, runPreviewMechanics, type PreviewSolverMode } from "../../services/previewService";
import { createNativeMechanicsReplay, createSolveJobTransport, nativeMechanicsReplayPair } from "../../test/nativeMechanicsReplay";
import type { PreviewModel } from "../../types";
import { ResultExportPanel } from "../result-export/ResultExportPanel";
import { LocalFeaHandoffPanel } from "../local-fea-handoff/LocalFeaHandoffPanel";
import { StressNeutralExportPanel } from "./StressNeutralExportPanel";

afterEach(() => { cleanup(); writes.on = false; writes.lengths = []; vi.mocked(invoke).mockReset(); delete (window as any).__TAURI_INTERNALS__; });

type Size = "preview-89" | "demo-837";
const SIZES: readonly Size[] = ["preview-89", "demo-837"];

/** A Current solve of the session's model in `mode`, with the desktop's own manifest and run record. */
async function solve(size: Size, mode: PreviewSolverMode) {
  const model = size === "preview-89" ? nativeMechanicsReplayPair("sparse_interactive", { profile: "preview" }).model : structuredClone(demoModel) as unknown as PreviewModel;
  const answer = size === "preview-89" ? createNativeMechanicsReplay({ profile: "preview" }).invoke : createSolveJobTransport(sent => {
    if (JSON.stringify(sent.model) !== JSON.stringify(model)) throw new Error("DEMO_REPLAY_MODEL_MISMATCH");
    return sent.mode === "dense_scrutiny" ? demoDense : demoSparse;
  }).invoke;
  (window as any).__TAURI_INTERNALS__ = {};
  vi.mocked(invoke).mockImplementation(answer);
  const result = await runPreviewMechanics(model, mode);
  const inputManifest = await buildCurrentSessionInputManifest({ model, solver: { solver_name: result.producer!.component_name, solver_version: result.producer!.component_version, solver_build_ref: "open_pipe_stress_product_physics@0.2.0", solver_mode: mode, settings: {} }, active_rule_packs: [], external_assets: [] });
  const analysisRun = await buildAnalysisRunPreview(result, { inputManifest });
  vi.mocked(invoke).mockReset();
  expect(hasNativeMechanicsInvocation(result, model, mode)).toBe(true);
  expect(result.results.length).toBe(size === "preview-89" ? 89 : 837);
  return { model, result, analysisRun, inputManifest, whole: jsonTextKeepingNegativeZero(result).length };
}
type Props = Awaited<ReturnType<typeof solve>>;

type Panel = { name: string; link: string; ceiling: number; spread: number; element: (props: Props) => ReactElement };
/** Each ceiling is the largest count measured with each operation reading the source's rows
 * through one reader (a replaced result: one more render than a first mount), and each
 * sentence names what makes it. `spread` is how much the 837-row count may exceed the
 * 89-row count in the same phase. */
const PANELS: readonly Panel[] = [
  // 55: 18 by three renders (the live binding's four reads, the precision summary, the
  // notices), 8 by the effect's two live-binding checks, 4 by the intent click's check, and
  // 25 by one build with its document check. The build reads the route once per LoadCase load
  // basis (`exactLoadCase`): two in the demonstration, one in the preview, hence the spread of
  // one. That is a per-case read, not a per-row one.
  { name: "result export", link: "result-export-link", ceiling: 55, spread: 1, element: p => <ResultExportPanel model={p.model} result={p.result} analysisRun={p.analysisRun} inputManifest={p.inputManifest} /> },
  // 74: 21 by three renders (the live binding's four reads, the output refusal, the precision
  // summary, the notices), 8 by the effect's two live-binding checks, 4 by the intent click's
  // check, and 41 by one build and its two validation passes (the builder's self-check and the
  // link's check of the document), each reading the source's rows through one row reader and
  // one contract.
  { name: "stress-neutral", link: "stress-neutral-export-link", ceiling: 74, spread: 0, element: p => <StressNeutralExportPanel model={p.model} result={p.result} analysisRun={p.analysisRun} /> },
  // 2: the notices and the load/reference output gate. The packet's own reads write no whole text.
  { name: "local FEA handoff", link: "local-fea-export-link", ceiling: 2, spread: 0, element: p => <LocalFeaHandoffPanel model={p.model} result={p.result} analysisRun={p.analysisRun} /> },
];

/** Counts the whole-result writes while the panel settles: until its link holds its
 * document, or as soon as the count passes the ceiling (the assertions then fail with the
 * count). */
async function settle(panel: Panel, whole: number, start: () => void): Promise<number> {
  const count = () => writes.lengths.filter(length => length * 2 >= whole).length;
  const offered = () => /^data:/.test(screen.queryByTestId(panel.link)?.getAttribute("href") ?? "");
  writes.lengths = []; writes.on = true;
  start();
  await waitFor(() => { if (!screen.queryByTestId(panel.link) && count() <= panel.ceiling) throw new Error(`${panel.name}: not yet offered`); }, { timeout: 30_000 });
  const intent = screen.queryByTestId(`${panel.link}-local-private-intent`) as HTMLInputElement | null;
  if (intent && !intent.checked) fireEvent.click(intent);
  await waitFor(() => { if (!offered() && count() <= panel.ceiling) throw new Error(`${panel.name}: document not yet held`); }, { timeout: 30_000 });
  await act(async () => {});
  writes.on = false;
  return count();
}

it.each(PANELS)("the $name panel writes the whole result a number of times that does not grow with its rows, for a first result and for the same session's second", async (panel) => {
  const counts: Record<string, { first: number; second: number }> = {};
  for (const size of SIZES) {
    const first = await solve(size, "sparse_interactive");
    let view!: ReturnType<typeof render>;
    const firstCount = await settle(panel, first.whole, () => { view = render(panel.element(first)); });
    const second = await solve(size, "dense_scrutiny");
    const secondCount = await settle(panel, second.whole, () => view.rerender(panel.element(second)));
    counts[size] = { first: firstCount, second: secondCount };
    const measured = `${panel.name}: ${JSON.stringify(counts)}`;
    cleanup();
    expect(firstCount, measured).toBeLessThanOrEqual(panel.ceiling);
    expect(secondCount, measured).toBeLessThanOrEqual(panel.ceiling);
  }
  const measured = `${panel.name}: ${JSON.stringify(counts)}`;
  for (const phase of ["first", "second"] as const) {
    expect(counts["demo-837"][phase] - counts["preview-89"][phase], measured).toBeGreaterThanOrEqual(0);
    expect(counts["demo-837"][phase] - counts["preview-89"][phase], measured).toBeLessThanOrEqual(panel.spread);
  }
}, 60_000);

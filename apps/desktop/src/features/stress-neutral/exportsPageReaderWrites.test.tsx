/** The Exports page's three result panels write the whole result as JSON text a number of
 * times that does not grow with the result's rows. A COUNT, not a clock: the result reader
 * writes a value's JSON text on every dispatch (so that a changed value is read as changed),
 * so a reader made for each row writes the whole result once a row or more. At 839 rows the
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
 * - 839 rows: the demonstration model and its committed sparse and dense results (837 before the spring
 *   preload law, DEL-04-11 REQ-014, added SH-140's applied cold load in each of its two load cases)
 *   (`fixtures/product_preview/invented_demo_*`, preview-physics-2, two load cases), solved
 *   through the same native transport replay (`createSolveJobTransport`).
 * Each result is Current: it carries the live native invocation of the model rendered, and
 * its run record and input manifest are the desktop's own. Each of these three panels must
 * OFFER its export, not refuse it: a bound held by a refusal holds nothing. The Report page's
 * panels and comparisons, below, are each counted in the one state named there: the report
 * offered, the rendered report as shown (not rendered), comparisons with none shown.
 * Unit transport replay of committed producer bytes through mocked IPC; NOT a native UI
 * qualification. */
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { ReactElement } from "react";

const writes = vi.hoisted(() => ({ on: false, lengths: [] as number[], views: 0 }));
vi.mock("../../services/jsonText", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../services/jsonText")>();
  // A counting pass-through: the writer's text, unchanged. Beside every length it counts the
  // writes of a metadata view: an object with its own run_id and producer and no rows of its own
  // (the stress-neutral annotation pass's view; the transport header has no run_id).
  return { ...actual, jsonTextKeepingNegativeZero: (value: unknown) => {
    const text = actual.jsonTextKeepingNegativeZero(value);
    if (writes.on) {
      writes.lengths.push(text.length);
      if (value !== null && typeof value === "object" && !Array.isArray(value)
        && Object.hasOwn(value, "run_id") && Object.hasOwn(value, "producer") && !Object.hasOwn(value, "results")) writes.views += 1;
    }
    return text;
  } };
});
// The stress-neutral link's check of its document runs the run record's check once a pass:
// counting those calls counts the passes (a build makes its own, apart from these).
const checks = vi.hoisted(() => ({ passes: 0 }));
// An edit made while a pass of the link's check is under way, with no render after it: the
// panel makes one row reader per operation (`analysisRowSemanticsReader`); once armed, the next
// reader made is the pass's, and at its fifth row the edit is made, given the rows already read.
type MidPassEdit = (rowsRead: readonly any[]) => void;
const midPass = vi.hoisted(() => ({ readers: 0, edit: null as null | ((rowsRead: readonly any[]) => void), edited: false }));
vi.mock("../../services/analysisRunCompatibility", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../services/analysisRunCompatibility")>();
  return { ...actual,
    validateAnalysisRunV03: (...args: Parameters<typeof actual.validateAnalysisRunV03>) => { checks.passes += 1; return actual.validateAnalysisRunV03(...args); },
    analysisRowSemanticsReader: (source: Parameters<typeof actual.analysisRowSemanticsReader>[0]) => {
      const read = actual.analysisRowSemanticsReader(source), armed = midPass.edit !== null && ++midPass.readers === 1, rowsRead: unknown[] = [];
      return (row: Parameters<typeof read>[0]) => {
        if (armed && rowsRead.length === 5 && !midPass.edited) { midPass.edited = true; midPass.edit!(rowsRead); }
        rowsRead.push(row);
        return read(row);
      };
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
import { StressNeutralExportPanel, buildStressNeutralExportPacket, liveStressBinding, plainDataNegativeZeros, validateDesktopStressNeutralExportPacket } from "./StressNeutralExportPanel";
import { modelLoadBasisRefs } from "../../services/analysisRunCompatibility";
import { ReportPanel } from "../report/ReportPanel";
import { RenderedReportPanel } from "../report/RenderedReportPanel";
import { ComparisonPanel } from "../comparison/ComparisonPanel";
import { loadDesignKnowledge } from "../../services/previewService";

afterEach(() => { cleanup(); writes.on = false; writes.lengths = []; writes.views = 0; vi.mocked(invoke).mockReset(); delete (window as any).__TAURI_INTERNALS__; });

/** DEL-04-11 REQ-014: the spring preload law adds to the demo SH-140's applied cold load in each load case, named here. */
const PRELOAD_APPLIED_ROWS = ["result:spring-hanger:support-SH-140:applied-load", "result:loadcase:load-L-200:spring-hanger:support-SH-140:applied-load"];
type Size = "preview-89" | "demo-839";
const SIZES: readonly Size[] = ["preview-89", "demo-839"];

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
  expect(result.results.length).toBe(size === "preview-89" ? 89 : 837 + PRELOAD_APPLIED_ROWS.length);
  if (size === "demo-839") for (const id of PRELOAD_APPLIED_ROWS) expect(result.results.some(row => row.id === id), id).toBe(true);
  return { model, result, analysisRun, inputManifest, whole: jsonTextKeepingNegativeZero(result).length };
}
type Props = Awaited<ReturnType<typeof solve>>;

type Counts = { first: number; second: number };
type Panel = { name: string; link: string; exact: Record<Size, Counts>; element: (props: Props) => ReactElement };
/** Each panel's exact count at each size, for a first result and for the same session's
 * second (a replaced result costs one more render than a first mount), with each operation
 * reading the source's rows through one reader. Each comment names what makes the count. */
const PANELS: readonly Panel[] = [
  // 48 at 89 rows (54 replaced): 12 by two renders (the live binding's four reads, the
  // precision summary, the notices), 8 by the effect's two live-binding checks, 4 by the intent
  // click's check, and 24 by one build with its document check (6 more by the replaced
  // result's extra render). The build reads the route once per LoadCase load basis
  // (`exactLoadCase`): two in the demonstration, one in the preview, hence one more at 839 rows.
  // That is a per-case read, not a per-row one.
  { name: "result export", link: "result-export-link", exact: { "preview-89": { first: 48, second: 54 }, "demo-839": { first: 49, second: 55 } }, element: p => <ResultExportPanel model={p.model} result={p.result} analysisRun={p.analysisRun} inputManifest={p.inputManifest} /> },
  // 71 (78 replaced): 14 by two renders (the live binding's four reads, the output refusal, the
  // precision summary, the notices; 7 more by the replaced result's extra render), 8 by the
  // effect's two live-binding checks, 4 by the intent click's check, 41 by one build and its
  // two validation passes (the builder's self-check, and the link's check of the document),
  // each reading the source's rows through one row reader and one contract, and 4 by the link's
  // check comparing, at its completion, the live binding it checked against the one it was made for.
  { name: "stress-neutral", link: "stress-neutral-export-link", exact: { "preview-89": { first: 71, second: 78 }, "demo-839": { first: 71, second: 78 } }, element: p => <StressNeutralExportPanel model={p.model} result={p.result} analysisRun={p.analysisRun} /> },
  // 2: the notices and the load/reference output gate. The packet's own reads write no whole text.
  { name: "local FEA handoff", link: "local-fea-export-link", exact: { "preview-89": { first: 2, second: 2 }, "demo-839": { first: 2, second: 2 } }, element: p => <LocalFeaHandoffPanel model={p.model} result={p.result} analysisRun={p.analysisRun} /> },
];
const ceiling = (panel: Panel) => Math.max(...SIZES.flatMap(size => [panel.exact[size].first, panel.exact[size].second]));

/** Counts the whole-result writes while the panel settles: until its link holds its
 * document, or as soon as the count passes the ceiling (the assertions then fail with the
 * count). */
async function settle(panel: Panel, whole: number, start: () => void): Promise<number> {
  const count = () => writes.lengths.filter(length => length * 2 >= whole).length;
  const offered = () => /^data:/.test(screen.queryByTestId(panel.link)?.getAttribute("href") ?? "");
  writes.lengths = []; writes.on = true;
  start();
  await waitFor(() => { if (!screen.queryByTestId(panel.link) && count() <= ceiling(panel)) throw new Error(`${panel.name}: not yet offered`); }, { timeout: 30_000 });
  const intent = screen.queryByTestId(`${panel.link}-local-private-intent`) as HTMLInputElement | null;
  if (intent && !intent.checked) fireEvent.click(intent);
  await waitFor(() => { if (!offered() && count() <= ceiling(panel)) throw new Error(`${panel.name}: document not yet held`); }, { timeout: 30_000 });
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
    expect(counts[size], measured).toStrictEqual(panel.exact[size]);
  }
}, 60_000);

/** One validation pass of a stress-neutral document runs its source-annotation pass
 * (`validateRetainedSourceAnnotations`, on every route), which reads the rows through one
 * metadata view (`{...header, run_id}`, without the rows) and one reader of it: the reader
 * writes the view's text once. A view made for each row writes it once a row (89 and 839 here,
 * measured with the view made per row by hand). The view is far shorter than the whole result,
 * so the counts above do not see it; this counts its writes alone, at both sizes. */
it("the stress-neutral annotation pass writes its metadata view once, whatever the rows", async () => {
  const views: Record<string, number> = {};
  for (const size of SIZES) {
    const { model, result, analysisRun } = await solve(size, "sparse_interactive");
    const packet = await buildStressNeutralExportPacket({ model, result, analysisRun });
    writes.views = 0; writes.on = true;
    await validateDesktopStressNeutralExportPacket(packet, result, analysisRun, modelLoadBasisRefs(model));
    writes.on = false;
    views[size] = writes.views;
  }
  expect(views).toStrictEqual({ "preview-89": 1, "demo-839": 1 });
}, 60_000);

/* -------------------------------------------------------------------------- *
 * The stress-neutral link checks its document again exactly when what it checks changes
 * -------------------------------------------------------------------------- */
/** What the stress-neutral link shows: absent, offered (it holds its document), or held. */
function linkState(): "no link" | "offered" | "held" {
  const link = screen.queryByTestId("stress-neutral-export-link");
  return !link ? "no link" : /^data:/.test(link.getAttribute("href") ?? "") ? "offered" : "held";
}
async function offeredStressNeutral(props: Props) {
  const view = render(<StressNeutralExportPanel model={props.model} result={props.result} analysisRun={props.analysisRun} />);
  await waitFor(() => expect(screen.getByTestId("stress-neutral-export-link")).toBeTruthy(), { timeout: 30_000 });
  fireEvent.click(screen.getByTestId("stress-neutral-export-link-local-private-intent"));
  await waitFor(() => expect(linkState()).toBe("offered"), { timeout: 30_000 });
  checks.passes = 0;
  return view;
}
type Rerender = (props: Props) => void;
/** Each input the check reads, changed in turn, and what the link then shows. The outcome of
 * every one is main's (7c0f022be0) for the same change: measured at both. Where the panel's
 * own live binding (its checked JSON text of model, result and run record, and the native
 * capture's received text) no longer admits the objects, the link is withdrawn at once and
 * nothing is checked; where it still admits them, the check runs again on the new content. */
const CHANGES: ReadonlyArray<readonly [string, "no link" | "offered" | "held", (p: Props, again: Rerender) => void | Promise<void>]> = [
  ["a zero row value made -0 in place", "no link", (p, again) => { p.result.results.find(row => row.value === 0)!.value = -0; again(p); }],
  ["a zero in the result's contract evidence made -0 in place", "no link", (p, again) => { (p.result.contract_evidence as any).preview_cases[0].pipe_stress_extrema[0].local_fraction = -0; again(p); }],
  ["a zero model node position made -0 in place", "no link", (p, again) => { (p.model as any).nodes[0].position.x = -0; again(p); }],
  ["a member set to undefined in place", "no link", (p, again) => { (p.result.results[0] as any).extra = undefined; again(p); }],
  ["a non-enumerable property added in place", "no link", (p, again) => { Object.defineProperty(p.result, "hidden", { value: 1, enumerable: false }); again(p); }],
  ["a symbol-keyed property added in place", "no link", (p, again) => { (p.result as any)[Symbol("added")] = 1; again(p); }],
  // Not plain data, and refused by the fingerprint's own walk too, so the link is withdrawn at
  // once (held by both, not by the plain-data walk alone).
  ["an own member that is not an index added to an array in place", "no link", (p, again) => { (p.result.results as any).extra = 1; again(p); }],
  ["an accessor put in place of a row's value", "no link", (p, again) => { const row = p.result.results[0], value = row.value; Object.defineProperty(row, "value", { get: () => value, enumerable: true, configurable: true }); again(p); }],
  ["the producer's keys reordered in place", "no link", (p, again) => { const producer = p.result.producer as any, entries = Object.entries(producer).reverse(); for (const key of Object.keys(producer)) delete producer[key]; for (const [key, value] of entries) producer[key] = value; again(p); }],
  ["a row value changed in place", "no link", (p, again) => { const row = p.result.results.find(item => item.value !== 0)!; row.value += 1; again(p); }],
  ["the model edited in place (unknown_metadata)", "no link", (p, again) => { (p.model as any).unknown_metadata = "edited"; again(p); }],
  ["the run record edited in place", "no link", (p, again) => { (p.analysisRun as any).analysis_run.notes = ["edited"]; again(p); }],
  ["a new model object with the same id (unknown_metadata)", "no link", (p, again) => { again({ ...p, model: { ...structuredClone(p.model), unknown_metadata: "edited" } as PreviewModel }); }],
  ["a new result object of the same content", "no link", (p, again) => { again({ ...p, result: structuredClone(p.result) }); }],
  // A new run record rebuilds the package; the new link waits for its own intent.
  ["a new run record object of the same content", "held", (p, again) => { again({ ...p, analysisRun: structuredClone(p.analysisRun) }); }],
  ["the same session's second result", "held", async (p, again) => { again(await solve("preview-89", "dense_scrutiny")); }],
  // The panel's click guard (its live binding read again at activation) withdraws the link.
  ["the model edited in place, not rendered, then the link clicked", "no link", (p) => { (p.model as any).unknown_metadata = "edited"; fireEvent.click(screen.getByTestId("stress-neutral-export-link")); }],
  ["a zero row value made -0 in place, not rendered, then the link clicked", "no link", (p) => { p.result.results.find(row => row.value === 0)!.value = -0; fireEvent.click(screen.getByTestId("stress-neutral-export-link")); }],
];

describe("the stress-neutral link checks its document again exactly when what it checks changes", () => {
  it("rendered again with the same props, it checks nothing and writes no whole result for the check", async () => {
    const props = await solve("preview-89", "sparse_interactive");
    const view = await offeredStressNeutral(props);
    for (let i = 0; i < 5; i++) view.rerender(<StressNeutralExportPanel model={props.model} result={props.result} analysisRun={props.analysisRun} />);
    expect(linkState()).toBe("offered");
    await act(async () => {});
    expect(linkState()).toBe("offered");
    // At 7c0f022be0 each render started the whole check again: five passes.
    expect(checks.passes).toBe(0);
  }, 60_000);

  it("a run record's zero made -0 in place, which its checked JSON text does not show, is checked again", async () => {
    const props = await solve("preview-89", "sparse_interactive");
    const view = await offeredStressNeutral(props);
    const walk = (value: any): boolean => Object.keys(value).some(key => {
      if (value[key] === 0 && !Object.is(value[key], -0)) { value[key] = -0; return true; }
      return value[key] !== null && typeof value[key] === "object" && walk(value[key]);
    });
    expect(walk(props.analysisRun)).toBe(true);
    view.rerender(<StressNeutralExportPanel model={props.model} result={props.result} analysisRun={props.analysisRun} />);
    // The check is under way (the link is held), then admits the same document, as at 7c0f022be0.
    expect(linkState()).toBe("held");
    await waitFor(() => expect(linkState()).toBe("offered"), { timeout: 30_000 });
    expect(checks.passes).toBe(1);
  }, 60_000);

  // What the fingerprint's checked JSON walk admits and its text does not carry, and the check
  // can read: a replaced prototype. Such data is not plain, so the check is not held and runs
  // on every render, with 7c0f022be0's outcome.
  it("an array of the run record given another prototype in place is checked again, and refused as at 7c0f022be0", async () => {
    const props = await solve("preview-89", "sparse_interactive");
    const view = await offeredStressNeutral(props);
    const before = liveStressBinding(props.model, props.result, props.analysisRun);
    const prototype = Object.create(Array.prototype);
    Object.defineProperty(prototype, "includes", { value: () => false });
    Object.setPrototypeOf(props.analysisRun.analysis_run.analysis_status, prototype);
    expect(liveStressBinding(props.model, props.result, props.analysisRun)).toBe(before);
    view.rerender(<StressNeutralExportPanel model={props.model} result={props.result} analysisRun={props.analysisRun} />);
    await waitFor(() => expect(screen.queryByTestId("stress-neutral-export-link-canonical-block-reason")?.textContent).toBe("PAYLOAD_VALIDATION_FAILED"), { timeout: 30_000 });
    expect(checks.passes).toBe(1);
  }, 60_000);

  it.each([
    ["the run record's analysis_run", (p: Props) => p.analysisRun.analysis_run as object],
    ["the result's producer", (p: Props) => p.result.producer as object],
    ["the model's project", (p: Props) => p.model.project as object],
  ] as const)("%s made a null-prototype object in place is checked again, and offered as at 7c0f022be0", async (_name, part) => {
    const props = await solve("preview-89", "sparse_interactive");
    const view = await offeredStressNeutral(props);
    const before = liveStressBinding(props.model, props.result, props.analysisRun);
    Object.setPrototypeOf(part(props), null);
    expect(liveStressBinding(props.model, props.result, props.analysisRun)).toBe(before);
    view.rerender(<StressNeutralExportPanel model={props.model} result={props.result} analysisRun={props.analysisRun} />);
    // The check is under way (the link is held), then admits the same document.
    expect(linkState()).toBe("held");
    await waitFor(() => expect(linkState()).toBe("offered"), { timeout: 30_000 });
    expect(checks.passes).toBe(1);
  }, 60_000);

  it("data that is not plain is checked on every render, and once made plain again is not", async () => {
    const props = await solve("preview-89", "sparse_interactive");
    const view = await offeredStressNeutral(props);
    const statuses = props.analysisRun.analysis_run.analysis_status;
    Object.setPrototypeOf(statuses, Object.create(Array.prototype));
    const again = async () => {
      view.rerender(<StressNeutralExportPanel model={props.model} result={props.result} analysisRun={props.analysisRun} />);
      await waitFor(() => expect(linkState()).toBe("offered"), { timeout: 30_000 });
    };
    for (let i = 0; i < 3; i++) await again();
    expect(checks.passes).toBe(3);
    Object.setPrototypeOf(statuses, Array.prototype);
    // The first render with plain data gives a new function once (its dependency is text again).
    await again();
    expect(checks.passes).toBe(4);
    for (let i = 0; i < 3; i++) await again();
    expect(checks.passes).toBe(4);
  }, 60_000);

  // At the completion of a pass the link's check refuses unless what it checked is still what
  // it was made for. 7c0f022be0 caught the first two by reading the source again for each row,
  // and admitted the third (an already-read row given another finite value), leaving it to the
  // click; this head refuses all three at the pass's completion.
  const EDITS: ReadonlyArray<readonly [string, (props: Props) => MidPassEdit]> = [
    ["the result's semantic contract identity changed", (props) => () => { props.result.producer!.semantic_contract_id = "openpipestress.result_semantics/edited"; }],
    ["an already-read row's value made NaN", () => (rowsRead) => { rowsRead[0].value = Number.NaN; }],
    ["an already-read row's value given another finite value", () => (rowsRead) => { rowsRead[0].value += 100; }],
  ];
  /** The link offered, then a new pass of its check started by a render (a run record's zero
   * made -0 in place, which the check admits), with `edit` made at that pass's fifth row. */
  async function passWithEdit(edit: (props: Props) => MidPassEdit) {
    const props = await solve("preview-89", "sparse_interactive");
    const view = await offeredStressNeutral(props);
    const zeroToNegative = (value: any): boolean => Object.keys(value).some(key => {
      if (value[key] === 0 && !Object.is(value[key], -0)) { value[key] = -0; return true; }
      return value[key] !== null && typeof value[key] === "object" && zeroToNegative(value[key]);
    });
    expect(zeroToNegative(props.analysisRun)).toBe(true);
    midPass.readers = 0; midPass.edited = false; midPass.edit = edit(props);
    view.rerender(<StressNeutralExportPanel model={props.model} result={props.result} analysisRun={props.analysisRun} />);
    return props;
  }
  it.each(EDITS)("a pass under way when %s, with no render, is refused at its completion", async (_name, edit) => {
    try {
      await passWithEdit(edit);
      await waitFor(() => expect(screen.queryByTestId("stress-neutral-export-link-canonical-block-reason")?.textContent).toBe("PAYLOAD_VALIDATION_FAILED"), { timeout: 30_000 });
      expect(midPass.edited).toBe(true);
      expect(linkState()).toBe("held");
    } finally { midPass.edit = null; }
  }, 60_000);

  it("a pass with nothing edited while it is under way is admitted, and the link is offered", async () => {
    try {
      await passWithEdit(() => () => {});
      await waitFor(() => { expect(checks.passes).toBe(1); expect(linkState()).toBe("offered"); }, { timeout: 30_000 });
      expect(midPass.edited).toBe(true);
    } finally { midPass.edit = null; }
  }, 60_000);

  it.each(CHANGES)("%s: the link shows %s, as at 7c0f022be0", async (_name, outcome, change) => {
    const props = await solve("preview-89", "sparse_interactive");
    const view = await offeredStressNeutral(props);
    await change(props, (next) => view.rerender(<StressNeutralExportPanel model={next.model} result={next.result} analysisRun={next.analysisRun} />));
    await waitFor(() => expect(linkState()).toBe(outcome), { timeout: 30_000 });
  }, 60_000);
});

/* -------------------------------------------------------------------------- *
 * The other consumers of the full copy (C2ResultGate): the Report page's two, and comparisons
 * -------------------------------------------------------------------------- *
 * The rule-pack editor's solved-result selector, the gate's seventh consumer, writes no whole
 * result (measured at both sizes): it is not held here. */
type ReportCounts = Record<Size, Counts>;
/** Each panel's exact count in the one state counted here, read at render time only: the
 * report with its link offered reads the route twice (its load/reference output gate, and the
 * gate's refusal for its withheld-words line); comparisons with no comparison shown reads it once
 * (the result's route; one more per shown delta, at most four, is not counted here); the
 * rendered report as shown, not through Render or the package save, reads it once (its
 * load/reference output gate). None reads a row in these states. */
const REPORT_PANELS: ReadonlyArray<{ name: string; ready: string; offered?: string; exact: ReportCounts; element: (props: Props, knowledge: Awaited<ReturnType<typeof loadDesignKnowledge>>) => ReactElement }> = [
  { name: "report", ready: "report-panel", offered: "report-export-link", exact: { "preview-89": { first: 2, second: 2 }, "demo-839": { first: 2, second: 2 } }, element: (p, knowledge) => <ReportPanel model={p.model} knowledge={knowledge} result={p.result} analysisRun={p.analysisRun} comparison={null} editorIntents={[]} projectOperation="idle" projectSummary={null} proposal={null} selectedReviewTarget={null} storageCapability={null} /> },
  { name: "comparisons", ready: "comparison-panel", exact: { "preview-89": { first: 1, second: 1 }, "demo-839": { first: 1, second: 1 } }, element: p => <ComparisonPanel comparison={null} result={p.result} onSelectResult={() => {}} /> },
  { name: "rendered report", ready: "rendered-report-render", exact: { "preview-89": { first: 1, second: 1 }, "demo-839": { first: 1, second: 1 } }, element: p => <RenderedReportPanel model={p.model} result={p.result} analysisRun={p.analysisRun} projectSummary={null} inputManifest={p.inputManifest} /> },
];

it.each(REPORT_PANELS)("the $name panel writes the whole result a number of times that does not grow with its rows, for a first result and for the same session's second", async (panel) => {
  const knowledge = await loadDesignKnowledge();
  const counts: Record<string, Counts> = {};
  for (const size of SIZES) {
    const phase = async (whole: number, start: () => void) => {
      writes.lengths = []; writes.on = true;
      start();
      await waitFor(() => expect(screen.getByTestId(panel.ready)).toBeTruthy(), { timeout: 30_000 });
      // The report is counted as offered: its link holds its document.
      if (panel.offered) await waitFor(() => expect(screen.getByTestId(panel.offered!).getAttribute("href") ?? "").toMatch(/^data:/), { timeout: 30_000 });
      await act(async () => {});
      writes.on = false;
      return writes.lengths.filter(length => length * 2 >= whole).length;
    };
    const first = await solve(size, "sparse_interactive");
    let view!: ReturnType<typeof render>;
    const firstCount = await phase(first.whole, () => { view = render(panel.element(first, knowledge)); });
    const second = await solve(size, "dense_scrutiny");
    const secondCount = await phase(second.whole, () => view.rerender(panel.element(second, knowledge)));
    counts[size] = { first: firstCount, second: secondCount };
    cleanup();
  }
  expect(counts, panel.name).toStrictEqual(panel.exact);
}, 60_000);

/* -------------------------------------------------------------------------- *
 * The plain-data walk on its own. Each clause refuses a case below by itself: a hole and an
 * array's own extra member each by the keys count, the two together (the count then right) by
 * the index test's pattern half (`/^(0|[1-9][0-9]*)$/`). Its bound half (`Number(key) < length`)
 * is held by no case here: it needs a hole together with a key of 2^32 − 1 or more, which matches
 * the pattern and is not an index. An accessor is refused twice over, by the `"value" in descriptor` test and
 * by the walk of its absent value (undefined), so that half of the enumerable-data test holds
 * nothing by itself.
 * -------------------------------------------------------------------------- */
describe("plainDataNegativeZeros: the places of negative zeros in plain data, and null for anything else", () => {
  const withPrototype = <T extends object>(value: T, prototype: object | null): T => Object.setPrototypeOf(value, prototype);
  const cyclic = () => { const value: Record<string, unknown> = { a: 1 }; value.self = value; return value; };
  const withHole = () => { const value = [1, 2, 3]; delete value[1]; return value; };
  const extraMember = () => Object.assign([1, 2], { extra: 1 });
  // Keys "0", "length" and "extra": as many as a full array of two has, so only the index test's
  // pattern half refuses it.
  const holeAndExtraMember = () => { const value: number[] = [1, 2]; delete value[1]; return Object.assign(value, { extra: 3 }); };
  const objectAccessor = () => Object.defineProperty({ a: 1 }, "b", { get: () => 2, enumerable: true });
  const indexAccessor = () => Object.defineProperty([1, 2], "1", { get: () => 2, enumerable: true });
  const hidden = () => Object.defineProperty({ a: 1 }, "b", { value: 2, enumerable: false });
  it("plain data with no negative zero: no places", () => expect(plainDataNegativeZeros([{ a: [1, "x", true, null, 0] }, { b: { c: 2 } }])).toStrictEqual([]));
  it("plain data with negative zeros at two depths: their exact places", () => expect(plainDataNegativeZeros({ a: -0, b: [{ "c d": [0, -0] }] })).toStrictEqual(['/"a"', '/"b"/0/"c d"/1']));
  it.each([
    ["an array with another prototype", () => [withPrototype([1], Object.create(Array.prototype))]],
    ["an array with an own member that is not an index", () => [extraMember()]],
    ["an array with a hole", () => [withHole()]],
    ["an array with a hole and an own member that is not an index", () => [holeAndExtraMember()]],
    ["an accessor on an object", () => [objectAccessor()]],
    ["an accessor on an array index", () => [indexAccessor()]],
    ["a non-enumerable member", () => [hidden()]],
    ["a symbol key", () => [{ a: 1, [Symbol("k")]: 2 }]],
    ["a null-prototype object", () => [withPrototype({ a: 1 }, null)]],
    ["an object with another prototype", () => [withPrototype({ a: 1 }, Object.create({ b: 2 }))]],
    ["a cycle", () => [cyclic()]],
    ["undefined", () => [{ a: undefined }]],
    ["a function", () => [{ a: () => 1 }]],
    ["a bigint", () => [{ a: 1n }]],
  ] as const)("%s: null", (_name, make) => expect(plainDataNegativeZeros(make())).toBeNull());
});

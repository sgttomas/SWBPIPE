// C1 slice 4 (DEL-04-05 `c1-native-custody-plan.md`; DEL-07-05 `results-navigator.md`; DEL-08-04
// `csv-export.md`): the results panel for a result held natively, through the actual raw-body
// ingress and the actual Rust commands' recorded replies (`test/nativeReplayStore.ts`,
// `src-tauri/src/native_replay_tests.rs`):
// - the navigator's entity axis equals `navigatorEntities` and `firstRowOf` over the full rows at
//   each filter boundary, with probes;
// - stepping every axis (buttons and key chords) lands on the first matching published row on its
//   native page, across pages, and stops at both ends; stale and disposed replies are discarded;
// - a lone surrogate in the search is the typed refusal, on the rows and on the entity list;
// - every group's CSV, written through the native stream in pages, is byte for byte the CSV the
//   full rows give through the unchanged formatters (the browser panel's `saveCsvTable` text).
// Unit transport replay; NOT native UI qualification. The paged source is invented: the preview
// fixture's rows with its node rows copied under new ids and entities, so entities begin past page 1.
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { awaitPreviewMechanicsJob, disposeDeliveredMechanicsResult, readNativeFreshResult, resetSessionResultCustodyForTests, startPreviewMechanicsJob } from "../../services/previewService";
import { nativeCustody, queryNativeNavigator, resetNativeResultsForTests, type NativeResult } from "../../services/nativeResult";
import * as nativeServices from "../../services/nativeResult";
import { readNativeEndpointPair } from "./NativeResultsPanel";
import { panelDetailFilter } from "../../services/resultDetail";
import { createSolveJobTransport, nativeMechanicsReplayPair, REPLAY_COMMANDS, solveBytes } from "../../test/nativeMechanicsReplay";
import { rememberReceivedText } from "./resultReader";
import { semanticLabels } from "./resultSemantics";
import { firstRowOf, navigatorEntities, rowCaseKey } from "./resultsNavigator";
import { ResultsPanel, resultViewIdentity, rowsUnderFilters, countResultFrames, standaloneNumericalHealth } from "./ResultsPanel";
import type { NumericalHealthView } from "./numericalHealth";
import type { MechanicsResult, PreviewModel } from "../../types";

type Row = MechanicsResult["results"][number];
const pair = nativeMechanicsReplayPair("sparse_interactive", { profile: "preview" });

/** The invented paged source: the preview fixture's rows, then its global (node) rows seven more
 * times, copy `c` under ids and entities suffixed `:c<c>`: 173 rows over 19 entities, whose
 * copies begin past the first page of 50. */
function pagedSource(): string {
  const source = JSON.parse(pair.bytes) as MechanicsResult;
  const rows: Row[] = [...source.results];
  const global = source.results.filter((row) => row.kind.startsWith("global"));
  for (let copy = 1; copy < 8; copy += 1) {
    for (const row of global) rows.push({ ...row, id: `${row.id}:c${copy}`, entity_ref: `${row.entity_ref}:c${copy}` });
  }
  return solveBytes({ ...source, results: rows });
}
const SOURCES = { fixture: pair.bytes, paged: pagedSource() } as const;
type SourceName = keyof typeof SOURCES;

type Captured = { begin: Record<string, unknown>[]; append: Record<string, unknown>[]; finish: Record<string, unknown>[]; abort: Record<string, unknown>[]; saved: string[] };
let captured: Captured;
let hold: ((command: string, args: Record<string, unknown>) => Promise<void> | null) | null = null;

function install(source: string) {
  const transport = createSolveJobTransport(() => source, { jobIdPrefix: "native-panel" });
  invokeMock.mockImplementation(async (command: string, args?: unknown, options?: unknown) => {
    const decoded = args as Record<string, unknown>;
    const waiting = hold?.(command, decoded);
    if (waiting) await waiting;
    // A lone surrogate in an argument: the native ingress refuses it typed, before parsing
    // (`ingress::prescan`; `the_navigator_refuses_by_name_and_prices_its_list` pins that refusal on
    // the actual command). A request JSON holding one cannot be kept in the replay's requests file
    // (serde refuses it there), so its refusal is answered here in the command's serialized shape.
    const plainArgs = !!args && typeof args === "object" && !ArrayBuffer.isView(args) && !(args instanceof ArrayBuffer);
    const lone = plainArgs && /(?:[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff])/.exec(JSON.stringify(decoded ?? null).replace(/\\u(d[89a-f][0-9a-f]{2})/gi, (_, hex) => String.fromCharCode(parseInt(hex, 16))));
    if (lone) throw { code: "RESOURCE_UNAVAILABLE", refusal: { kind: "ingress_invalid", reason: "lone leading surrogate at byte 0" }, pool: null };
    // The native CSV stream, as `native_csv_stream.rs` answers a well-formed sequence (its own
    // refusals and file writes are the Rust tests'); the texts are kept to compare.
    if (command === "begin_local_csv_stream") {
      captured.begin.push(decoded);
      const text = (decoded.request as { text: string }).text;
      return { outcome: "streaming", stream_id: "0123456789abcdef0123456789abcdef", file_name: (decoded.request as { file_name: string }).file_name, sequence: 1, byte_count: new TextEncoder().encode(text).length };
    }
    if (command === "append_local_csv_stream") {
      captured.append.push(decoded);
      return { outcome: "streaming", sequence: (decoded.sequence as number) + 1, byte_count: 0 };
    }
    if (command === "finish_local_csv_stream") {
      captured.finish.push(decoded);
      const name = (captured.begin.at(-1)!.request as { file_name: string }).file_name;
      return { outcome: "saved", file_name: name, byte_count: decoded.byteCount, replaced_existing: false, durability: "not_guaranteed", path_containment: "best_effort_non_adversarial" };
    }
    if (command === "abort_local_csv_stream") {
      captured.abort.push(decoded);
      return { outcome: "aborted", partial_file_name: null, cleanup: "removed" };
    }
    if (command === "save_local_result_json") {
      // The browser panel's single save of the same table (the full rows' CSV).
      const href = (decoded.request as { href: string }).href;
      const text = decodeURIComponent(href.slice("data:text/csv;charset=utf-8,".length));
      captured.saved.push(text);
      return { outcome: "saved", file_name: (decoded.request as { file_name: string }).file_name, byte_count: new TextEncoder().encode(text).length, replaced_existing: false, durability: "not_guaranteed", path_containment: "best_effort_non_adversarial" };
    }
    if (REPLAY_COMMANDS.includes(command)) return transport.invoke(command, args, options);
    throw new Error(`UNEXPECTED_COMMAND: ${command}`);
  });
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
}

async function nativeResult(name: SourceName): Promise<{ result: NativeResult; full: MechanicsResult; text: string }> {
  const text = SOURCES[name];
  install(text);
  const started = await startPreviewMechanicsJob(pair.model, "sparse_interactive", { custody: "native" });
  if (started.mode !== "backend_job") throw new Error("not a backend job");
  const terminal = await awaitPreviewMechanicsJob(started.job_id);
  const reading = await readNativeFreshResult(started.job_id, terminal.result_bytes ?? 0, { standingModel: pair.model, summaryModel: pair.model });
  const full = JSON.parse(text) as MechanicsResult;
  rememberReceivedText(full, text);
  return { result: reading.result, full, text };
}

beforeEach(() => {
  resetSessionResultCustodyForTests();
  resetNativeResultsForTests();
  captured = { begin: [], append: [], finish: [], abort: [], saved: [] };
  hold = null;
});
afterEach(() => {
  vi.restoreAllMocks();
  cleanup();
  invokeMock.mockReset();
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

it("reads matching endpoint rows beyond the first 1,000 and preserves the legacy family gate", async () => {
  const {result,full} = await nativeResult("fixture");
  const labels = semanticLabels(full);
  const selected = full.results.find((row) => row.metadata?.location === "end_i" && ["force", "moment", "stress"].includes(labels.family(row)))!;
  expect(selected).toBeDefined();
  const semantics = vi.spyOn(nativeServices,"readNativeRowSemantics").mockResolvedValue([
    {ok:true,signature:{category:"physical_quantity",family:"force"},complete_metadata:true,canonical_metadata:{}}
  ]);
  const stations = new Map(["end_i","end_j"].map((station) => [station, [
    ...Array.from({length:1001},(_,i) => ({...selected,id:`unrelated:${station}:${i}`,metadata:{...selected.metadata!,location:station,component:"another component"}})),
    {...selected,id:`matching:${station}`,metadata:{...selected.metadata!,location:station}}
  ]]));
  // Exercise the production paging decoder/iterator over bounded response bodies;
  // the host's byte-page behavior is separately pinned by its Rust corpus.
  const invoke = vi.fn(async (_command: string,args: Record<string,unknown>) => {
    const station = (args.filter as {station:string}).station;
    const rows = stations.get(station)!;
    const offset = args.offset as number;
    const page = rows.slice(offset,offset+(args.limit as number));
    const texts = page.map((row) => new TextEncoder().encode(JSON.stringify(row)));
    const header = new TextEncoder().encode(JSON.stringify({document_kind:"swbpipe.desktop.result_detail_rows",version:1,job_id:nativeCustody(result).jobId,
      total:rows.length,offset,returned:page.length,truncated:false,ordinals:page.map((_,i) => offset+i),lengths:texts.map((text) => text.length)}));
    const bytes = new Uint8Array(16+header.length+texts.reduce((n,text) => n+text.length,0));
    bytes.set(new TextEncoder().encode("SWBDETv1"));
    new DataView(bytes.buffer).setBigUint64(8,BigInt(header.length),true);
    bytes.set(header,16);
    let at=16+header.length;
    for (const text of texts) { bytes.set(text,at); at+=text.length; }
    return bytes.buffer;
  });
  vi.spyOn(nativeServices,"nativeQueryInvoke").mockReturnValue(invoke);
  expect((await readNativeEndpointPair(result,selected,0)).map((row) => row.id)).toEqual(["matching:end_i","matching:end_j"]);
  expect(invoke.mock.calls.map(([,args]) => args.offset)).toEqual([0,1000,1002,0,1000,1002]);
  invoke.mockClear();
  semantics.mockResolvedValue([{ok:true,signature:{category:"physical_quantity",family:"displacement"},complete_metadata:true,canonical_metadata:{}}]);
  expect(await readNativeEndpointPair(result,selected,0)).toEqual([]);
  expect(invoke).not.toHaveBeenCalled();
});

/** The panel with the session's selection held as the app holds it (a step selects through it). */
function Harness({ result, model, onSelected, numericalHealth = null }: { result: NativeResult | MechanicsResult; model: PreviewModel; onSelected?: (id: string) => void; numericalHealth?: NumericalHealthView | null }) {
  const [selected, setSelected] = useState<string | null>(null);
  return (
    <ResultsPanel
      result={result as never}
      knowledge={null}
      analysisRun={null}
      selectedResultId={selected}
      onSelectResult={(id) => { setSelected(id); onSelected?.(id); }}
      model={model}
      numericalHealth={numericalHealth}
    />
  );
}

const position = (axis: string) => screen.getByTestId(`results-navigator-${axis}-position`).textContent ?? "";

describe("the native navigator's entity axis", () => {
  for (const name of ["fixture", "paged"] as const) {
    it(`${name}: equals navigatorEntities and firstRowOf over the full rows at each filter boundary, with probes`, async () => {
      const { result, full } = await nativeResult(name);
      const labels = semanticLabels(full);
      const families = [...new Set(full.results.map((row) => labels.family(row)))];
      const cases = [...new Set(full.results.map(rowCaseKey))];
      const frames = [...countResultFrames(full.results).keys()];
      const states = [
        { filterText: "", familyFilter: "all", frame: "all", caseKey: "all" },
        ...families.map((familyFilter) => ({ filterText: "", familyFilter, frame: "all", caseKey: "all" })),
        ...cases.map((caseKey) => ({ filterText: "", familyFilter: "all", frame: "all", caseKey })),
        ...frames.map((frame) => ({ filterText: "", familyFilter: "all", frame, caseKey: "all" })),
        { filterText: " TIP ", familyFilter: "all", frame: "all", caseKey: "all" },
        { filterText: "no row says this", familyFilter: "all", frame: "all", caseKey: "all" },
        { filterText: "", familyFilter: families[0], frame: "all", caseKey: cases[0], kind: full.results[0].kind }
      ];
      let crossing = 0;
      const reads = await Promise.all(states.map((state) => queryNativeNavigator(result, panelDetailFilter(state))));
      for (const [at, state] of states.entries()) {
        const rows = rowsUnderFilters(full.results, labels, state as never).filter((row) => !("kind" in state) || row.kind === state.kind);
        const read = reads[at];
        const entities = navigatorEntities(rows);
        expect(read.entities, JSON.stringify(state)).toEqual(entities);
        expect(read.total).toBe(rows.length);
        entities.forEach((entity, i) => {
          const first = firstRowOf(rows, entity)!;
          expect(read.firstIndices[i]).toBe(rows.indexOf(first));
          expect(read.firstOrdinals[i]).toBe(full.results.indexOf(first));
          if (read.firstIndices[i] >= 50) crossing += 1;
        });
      }
      if (name === "paged") expect(crossing).toBeGreaterThan(5);
      // Probes: an admitted row at its position, a row the filter leaves out.
      const family = families.find((item) => item !== "other") ?? families[0];
      const state = { filterText: "", familyFilter: family, frame: "all", caseKey: "all" };
      const rows = rowsUnderFilters(full.results, labels, state as never);
      const inside = full.results.indexOf(rows.at(-1)!);
      const outside = full.results.findIndex((row) => !rows.includes(row));
      expect((await queryNativeNavigator(result, panelDetailFilter(state), inside)).probe).toEqual({ ordinal: inside, admitted: true, index: rows.length - 1 });
      expect((await queryNativeNavigator(result, panelDetailFilter(state), outside)).probe).toEqual({ ordinal: outside, admitted: false, index: null });
      await disposeDeliveredMechanicsResult(result);
    }, 60_000);
  }
});

describe("stepping the native results navigator", () => {
  it("steps every entity across native pages to its first published row, stops at both ends, and steps kind and case by chord", async () => {
    const { result, full } = await nativeResult("paged");
    const selections: string[] = [];
    render(<Harness result={result} model={pair.model} onSelected={(id) => selections.push(id)} />);
    const panel = screen.getByTestId("results-panel");
    const labels = semanticLabels(full);
    const rows = rowsUnderFilters(full.results, labels, { filterText: "", familyFilter: "all", frame: "all", caseKey: "all" });
    const entities = navigatorEntities(rows);
    await waitFor(() => expect(position("entity")).toBe(`None chosen; ${entities.length} in this table`));
    const pages = new Set<number>();
    for (let i = 0; i < entities.length; i += 1) {
      fireEvent.click(screen.getByTestId("results-navigator-entity-next"));
      const first = firstRowOf(rows, entities[i])!;
      expect(position("entity")).toBe(`${entities[i]} (${i + 1} of ${entities.length})`);
      await waitFor(() => expect(selections.at(-1)).toBe(first.id));
      // The row is shown, selected, on its own native page (50 rows a page: past page 1 it is
      // in the document only if that page was read).
      await waitFor(() => expect(screen.getByTestId(`result-row-${first.id}`)).toHaveAttribute("aria-selected", "true"));
      pages.add(Math.floor(rows.indexOf(first) / 50));
      await waitFor(() => expect(screen.getByTestId("results-navigator-status")).toHaveTextContent(`${entities[i]}, row ${first.id}.`));
    }
    expect(pages.size).toBeGreaterThan(3);
    // At the last entity Next stops (no wrap); the selection stays.
    const before = selections.length;
    expect(screen.getByTestId("results-navigator-entity-next")).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(screen.getByTestId("results-navigator-entity-next"));
    expect(screen.getByTestId("results-navigator-status")).toHaveTextContent("Last support or element reached.");
    expect(selections.length).toBe(before);
    // The chord from a result row: the previous entity, focus following its row.
    const selectedRow = screen.getByTestId(`result-row-${selections.at(-1)}`);
    fireEvent.keyDown(selectedRow, { key: "ArrowLeft", altKey: true });
    const previous = firstRowOf(rows, entities.at(-2)!)!;
    await waitFor(() => expect(selections.at(-1)).toBe(previous.id));
    await waitFor(() => expect(document.activeElement?.getAttribute("data-testid")).toBe(`result-row-${previous.id}`));
    // Kind by chord: the next table kind with the entity kept, on its first row there (or none).
    const entity = entities.at(-2)!;
    fireEvent.keyDown(panel, { key: "ArrowRight", altKey: true, shiftKey: true });
    const family = position("kind");
    expect(family).not.toMatch(/^All kinds/);
    const familyId = [...new Set(full.results.map((row) => labels.family(row)))].find((id) => family.toLowerCase().startsWith(id)) ?? null;
    if (familyId) {
      const kindRows = rowsUnderFilters(full.results, labels, { filterText: "", familyFilter: familyId as never, frame: "all", caseKey: "all" });
      const expected = firstRowOf(kindRows, entity);
      if (expected) await waitFor(() => expect(selections.at(-1)).toBe(expected.id));
    }
    // Case by chord.
    fireEvent.keyDown(panel, { key: "ArrowDown", altKey: true });
    expect(position("case")).not.toMatch(/^All cases/);
    // No model edit, nothing but selection: the panel only called its selection callback.
    expect(invokeMock.mock.calls.map(([command]) => command).filter((command) => !REPLAY_COMMANDS.includes(command))).toEqual([]);
    await act(async () => { await disposeDeliveredMechanicsResult(result); });
  }, 120_000);

  it("discards a stale step's reply, and a step on a disposed result selects nothing", async () => {
    const { result, full } = await nativeResult("paged");
    const selections: string[] = [];
    render(<Harness result={result} model={pair.model} onSelected={(id) => selections.push(id)} />);
    const labels = semanticLabels(full);
    await waitFor(() => expect(position("entity")).toMatch(/^None chosen; \d+ in this table$/));
    // Hold the lookup the first entity step makes; a second step supersedes it.
    let release: () => void = () => undefined;
    hold = (command) => command === "lookup_preview_mechanics_job_rows" && selections.length === 0 ? new Promise<void>((resolve) => { release = () => { hold = null; resolve(); }; }) : null;
    fireEvent.click(screen.getByTestId("results-navigator-entity-next"));
    const rows = rowsUnderFilters(full.results, labels, { filterText: "", familyFilter: "all", frame: "all", caseKey: "all" });
    const entities = navigatorEntities(rows);
    await waitFor(() => expect(position("entity")).toBe(`${entities[0]} (1 of ${entities.length})`));
    // The second step reads its lookup only after the first is released.
    fireEvent.click(screen.getByTestId("results-navigator-entity-next"));
    expect(position("entity")).toBe(`${entities[1]} (2 of ${entities.length})`);
    release();
    await waitFor(() => expect(selections.at(-1)).toBe(firstRowOf(rows, entities[1])!.id));
    expect(selections).not.toContain(firstRowOf(rows, entities[0])!.id);
    // A step whose reply arrives after the result's disposal selects nothing and throws nothing.
    let releaseLate: () => void = () => undefined;
    hold = (command) => command === "lookup_preview_mechanics_job_rows" ? new Promise<void>((resolve) => { releaseLate = resolve; }) : null;
    const count = selections.length;
    fireEvent.click(screen.getByTestId("results-navigator-entity-next"));
    await act(async () => { await disposeDeliveredMechanicsResult(result); });
    hold = null;
    releaseLate();
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(selections.length).toBe(count);
    expect(nativeCustody(result).jobId).toBeTruthy();
  }, 60_000);

  it("shows a lone surrogate in the search as the typed refusal, on the rows and on the entity list", async () => {
    const { result } = await nativeResult("fixture");
    render(<Harness result={result} model={pair.model} />);
    fireEvent.change(screen.getByTestId("result-filter-input"), { target: { value: "\ud800" } });
    expect(await screen.findByTestId("result-query-refused")).toHaveTextContent(/could not be read: Refused by the native memory pool: .*lone leading surrogate/);
    await waitFor(() => expect(position("entity")).toMatch(/could not be read: .*(surrogate|refused)/i));
    expect(screen.queryByTestId("result-filter-empty")).toBeNull();
    await act(async () => { await disposeDeliveredMechanicsResult(result); });
  }, 60_000);
});

describe("a native group's CSV through the native stream", () => {
  // The fixture's groups; crossing native pages is the generator's own test (page sizes 1 to 1000)
  // and the stepping test's (the paged source), so the paged source's CSV adds no case here.
  for (const name of ["fixture"] as const) {
    it(`${name}: every group's streamed CSV is byte for byte the full rows' CSV`, async () => {
      const { result, full } = await nativeResult(name);
      // The full rows' CSV: the browser panel's own export of each group, through the single save.
      // The same health on both sides (the session gives both panels its own).
      const health = standaloneNumericalHealth(full, null);
      const fullView = render(<Harness result={full} model={pair.model} numericalHealth={health} />);
      const groups = [...fullView.container.querySelectorAll<HTMLElement>("[data-testid^='result-group-'][data-testid$='-export-csv']")].map((button) => button.dataset.testid!);
      expect(groups.length).toBeGreaterThan(1);
      const expected = new Map<string, string>();
      for (const testId of groups) {
        fireEvent.click(within(fullView.container).getByTestId(testId));
        await waitFor(() => expect(within(fullView.container).getByTestId(`${testId}-status`)).toHaveTextContent(/^Saved /));
        expected.set(testId, captured.saved.at(-1)!);
      }
      fullView.unmount();
      const nativeView = render(<Harness result={result} model={pair.model} numericalHealth={health} />);
      for (const testId of groups) {
        const button = await within(nativeView.container).findByTestId(testId);
        const begun = captured.begin.length;
        const appended = captured.append.length;
        fireEvent.click(button);
        await waitFor(() => expect(within(nativeView.container).getByTestId(`${testId}-status`)).toHaveTextContent(/^Saved /));
        const begin = captured.begin[begun];
        const appends = captured.append.slice(appended);
        expect(appends.map((item) => item.sequence)).toEqual(appends.map((_, i) => i + 1));
        const streamed = [(begin.request as { text: string }).text, ...appends.map((item) => (item.chunk as { text: string }).text)].join("");
        expect(streamed, testId).toBe(expected.get(testId));
        expect(begin.jobId).toBe(nativeCustody(result).jobId);
        expect(captured.finish.at(-1)).toMatchObject({ sequence: appends.length + 1, byteCount: new TextEncoder().encode(streamed).length });
        // Every chunk carries its own screening evidence on the CSV route with explicit intent.
        for (const chunk of [begin.request, ...appends.map((item) => item.chunk)] as { screening: Record<string, unknown>; local_first: Record<string, unknown> }[]) {
          expect(chunk.screening).toMatchObject({ route_id: "DOTH-CSV-011", export_context: "local_private", explicit_local_private_intent: true, blocked: false, exact_payload_match: true });
          expect(chunk.local_first).toMatchObject({ route_id: "DOTH-CSV-011", reason_code: "PRIVATE_LOCAL_METADATA_ALLOWED", explicit_local_private_intent: true });
        }
      }
      expect(captured.abort).toEqual([]);
      nativeView.unmount();
      await disposeDeliveredMechanicsResult(result);
    }, 120_000);
  }
});

// Issue 588: two native runs publishing the same run id (two jobs of one source). Swapped directly
// from run A to run B, the panel shows run B's own default view: page 1, every kind, no navigator
// entity; a re-render of run A keeps run A's view.
describe("the native panel's view identity", () => {
  async function twoRuns(): Promise<{ a: NativeResult; b: NativeResult; full: MechanicsResult }> {
    const text = SOURCES.paged;
    install(text);
    const read = async () => {
      const started = await startPreviewMechanicsJob(pair.model, "sparse_interactive", { custody: "native" });
      if (started.mode !== "backend_job") throw new Error("not a backend job");
      const terminal = await awaitPreviewMechanicsJob(started.job_id);
      return (await readNativeFreshResult(started.job_id, terminal.result_bytes ?? 0, { standingModel: pair.model, summaryModel: pair.model })).result;
    };
    const a = await read();
    const b = await read();
    const full = JSON.parse(text) as MechanicsResult;
    rememberReceivedText(full, text);
    expect(b.run_id).toBe(a.run_id);
    expect(nativeCustody(b).jobId).not.toBe(nativeCustody(a).jobId);
    return { a, b, full };
  }
  function View({ result, request = null }: { result: NativeResult; request?: import("./ResultsPanel").ResultsViewRequest | null }) {
    return <ResultsPanel result={result as never} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => undefined} model={pair.model} viewRequest={request} />;
  }
  const summary = () => screen.getByTestId("result-page-summary").textContent ?? "";

  it("resets the page index and navigator entity on a direct swap to run B, and keeps them across a re-render of run A", async () => {
    const { a, b, full } = await twoRuns();
    const { rerender } = render(<View result={a} />);
    const entities = navigatorEntities(rowsUnderFilters(full.results, semanticLabels(full), { filterText: "", familyFilter: "all", frame: "all", caseKey: "all" }));
    await waitFor(() => expect(position("entity")).toBe(`None chosen; ${entities.length} in this table`));
    fireEvent.click(screen.getByTestId("results-navigator-entity-next"));
    expect(position("entity")).toBe(`${entities[0]} (1 of ${entities.length})`);
    await waitFor(() => expect(screen.getByTestId("next-result-page")).not.toBeDisabled());
    fireEvent.click(screen.getByTestId("next-result-page"));
    await waitFor(() => expect(summary()).toMatch(/page 2 of \d+$/u));
    rerender(<View result={a} />);
    expect(summary()).toMatch(/page 2 of \d+$/u);
    expect(position("entity")).toBe(`${entities[0]} (1 of ${entities.length})`);
    rerender(<View result={b} />);
    // Run B's own first page, read and populated (not the empty "page 1 of 1" of a pending read).
    const total = full.results.length;
    expect(total).toBeGreaterThan(50);
    await waitFor(() => expect(summary()).toBe(`Rows 1–50 of ${total}; page 1 of ${Math.ceil(total / 50)}`));
    expect(document.querySelectorAll("tr[data-testid^='result-row-']").length).toBe(50);
    await waitFor(() => expect(position("entity")).toBe(`None chosen; ${entities.length} in this table`));
    await act(async () => { await disposeDeliveredMechanicsResult(a); await disposeDeliveredMechanicsResult(b); });
  }, 120_000);

  it("resets the kind filter on a direct swap to run B, even with run A's request still given", async () => {
    const { a, b, full } = await twoRuns();
    const request = { serial: 1, runId: a.run_id, viewKey: resultViewIdentity(a)!, kind: full.results[0].kind, standings: {} };
    const { rerender } = render(<View result={a} request={request} />);
    expect(screen.getByTestId("results-kind-filter")).toBeInTheDocument();
    rerender(<View result={a} request={request} />);
    expect(screen.getByTestId("results-kind-filter")).toBeInTheDocument();
    rerender(<View result={b} request={request} />);
    expect(screen.queryByTestId("results-kind-filter")).toBeNull();
    rerender(<View result={b} request={{ ...request, serial: 2, viewKey: resultViewIdentity(b)! }} />);
    expect(screen.getByTestId("results-kind-filter")).toBeInTheDocument();
    await act(async () => { await disposeDeliveredMechanicsResult(a); await disposeDeliveredMechanicsResult(b); });
  }, 120_000);

  it("never applies a request made for run A to a newly shown run B that has seen no request", async () => {
    const { a, b, full } = await twoRuns();
    const forA = { serial: 1, runId: a.run_id, viewKey: resultViewIdentity(a)!, kind: full.results[0].kind, standings: {} };
    render(<View result={b} request={forA} />);
    await waitFor(() => expect(summary()).toBe(`Rows 1–50 of ${full.results.length}; page 1 of ${Math.ceil(full.results.length / 50)}`));
    expect(screen.queryByTestId("results-kind-filter")).toBeNull();
    await act(async () => { await disposeDeliveredMechanicsResult(a); await disposeDeliveredMechanicsResult(b); });
  }, 120_000);
});

// PR 626 second-round review item C: a native page that stops early (`truncated`, under the
// response's byte limit) is completed before it is shown, from the row after the last returned, so
// no row is skipped and "Rows a–b of n; page i of k" stays true. The page shape is the reviewer's:
// 61 rows, at most 20 returned per answer, pages of 50. Item F/I: the selected row's detail states
// the stored value and unit as stored, a stored -0 as -0.
describe("a truncated native page", () => {
  it("is completed before it is shown, under the publication order and a value order alike", async () => {
    const { result, full } = await nativeResult("fixture");
    const template = full.results.find((item) => item.kind.startsWith("global_nodal_displacement"))!;
    const data = Array.from({ length: 61 }, (_, ordinal) => { const item = { ...template, id: `size:${ordinal}`, value: 61 - ordinal }; return { row: item, ordinal, text: JSON.stringify(item) }; });
    const calls: [string, number, number][] = [];
    vi.spyOn(nativeServices, "queryNativeRows").mockImplementation(async (_result, _filter, offset, limit, sort = "publication") => {
      const rows = data.slice(offset, offset + Math.min(limit, 20));
      calls.push([sort, offset, limit]);
      return { total: data.length, offset, truncated: offset + rows.length < data.length && rows.length < limit, rows };
    });
    vi.spyOn(nativeServices, "readNativeRowSemantics").mockImplementation(async (_result, ordinals) => ordinals.map(() => ({ ok: true, signature: { category: "physical_quantity", family: "displacement", derivative_target_dimension: "displacement" }, complete_metadata: true, canonical_metadata: {} }) as never));
    render(<ResultsPanel result={result} selectedResultId={null} onSelectResult={() => {}} knowledge={null} analysisRun={null} />);
    await waitFor(() => expect(screen.getByTestId("result-row-size:49")).toBeInTheDocument());
    expect(screen.getByTestId("result-page-summary").textContent).toBe("Rows 1–50 of 61; page 1 of 2");
    for (let ordinal = 0; ordinal < 50; ordinal += 1) expect(screen.getByTestId(`result-row-size:${ordinal}`)).toBeInTheDocument();
    expect(calls).toEqual([["publication", 0, 50], ["publication", 20, 30], ["publication", 40, 10]]);
    fireEvent.change(screen.getByTestId("result-sort"), { target: { value: "magnitude_descending" } });
    await waitFor(() => expect(calls.at(-1)).toEqual(["magnitude_descending", 40, 10]));
    await waitFor(() => expect(screen.getByTestId("result-row-size:49")).toBeInTheDocument());
    fireEvent.click(screen.getByTestId("next-result-page"));
    await waitFor(() => expect(screen.getByTestId("result-row-size:50")).toBeInTheDocument());
    expect(screen.getByTestId("result-page-summary").textContent).toBe("Rows 51–61 of 61; page 2 of 2");
    expect(calls.at(-1)).toEqual(["magnitude_descending", 50, 50]);
  });

  // Third-round review: replies the native side does not produce are refused, never shown as rows
  // under a wrong count.
  for (const [name, answer] of [
    ["a continuation that returns no rows", (offset: number) => (offset === 0 ? { total: 61, count: 20 } : { total: 61, count: 0 })],
    ["a total that changes between the answers of one page", (offset: number) => (offset === 0 ? { total: 61, count: 20 } : { total: 25, count: 5 })]
  ] as const) {
    it(`refuses ${name}, showing no rows under a wrong count`, async () => {
      const { result, full } = await nativeResult("fixture");
      const template = full.results.find((item) => item.kind.startsWith("global_nodal_displacement"))!;
      const data = Array.from({ length: 61 }, (_, ordinal) => { const item = { ...template, id: `odd:${ordinal}`, value: ordinal }; return { row: item, ordinal, text: JSON.stringify(item) }; });
      vi.spyOn(nativeServices, "queryNativeRows").mockImplementation(async (_result, _filter, offset) => {
        const { total, count } = answer(offset);
        return { total, offset, truncated: true, rows: data.slice(offset, offset + count) };
      });
      vi.spyOn(nativeServices, "readNativeRowSemantics").mockImplementation(async (_result, ordinals) => ordinals.map(() => ({ ok: true, signature: { category: "physical_quantity", family: "displacement", derivative_target_dimension: "displacement" }, complete_metadata: true, canonical_metadata: {} }) as never));
      render(<ResultsPanel result={result} selectedResultId={null} onSelectResult={() => {}} knowledge={null} analysisRun={null} />);
      await waitFor(() => expect(screen.getByTestId("result-query-refused")).toBeInTheDocument());
      expect(screen.getByTestId("result-query-refused").textContent).toMatch(/^The result rows could not be read: /);
      expect(screen.queryByTestId("result-row-odd:0")).toBeNull();
    });
  }

  it("states a selected row's stored value as stored in its detail, a stored -0 as -0", async () => {
    const { result, full } = await nativeResult("fixture");
    const template = full.results.find((item) => item.kind.startsWith("global_nodal_displacement"))!;
    const zero = { ...template, id: "zero:row", value: -0 };
    const entry = { row: zero, ordinal: 0, text: JSON.stringify(zero).replace('"value":0', '"value":-0') };
    vi.spyOn(nativeServices, "queryNativeRows").mockImplementation(async (_result, _filter, offset) => ({ total: 1, offset, truncated: false, rows: offset === 0 ? [entry] : [] }));
    vi.spyOn(nativeServices, "lookupNativeRows").mockImplementation(async (_result, request) => ({ rowCount: 1, kinds: [], ordinals: (request.ordinals ?? []).map(() => entry), ids: (request.ids ?? []).map((id) => (id === zero.id ? entry : null)) }) as never);
    vi.spyOn(nativeServices, "readNativeRowSemantics").mockImplementation(async (_result, ordinals) => ordinals.map(() => ({ ok: true, signature: { category: "physical_quantity", family: "displacement", derivative_target_dimension: "displacement" }, complete_metadata: true, canonical_metadata: {} }) as never));
    render(<ResultsPanel result={result} selectedResultId={zero.id} onSelectResult={() => {}} knowledge={null} analysisRun={null} />);
    await waitFor(() => expect(screen.getByTestId("result-detail-stored-value")).toBeInTheDocument());
    expect(screen.getByTestId("result-detail-stored-value").textContent).toBe(`stored value -0 ${zero.unit}`);
  });
});

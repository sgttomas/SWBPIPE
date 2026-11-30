// Release exit criterion 18 (LIM-026), fail closed: a load case's support-state line is hidden only where the desktop has positively established that there is nothing to confirm:
// the model the result is read with is known and has no nonlinear support, or the reader's record
// gives the case an outcome that takes no line. Everywhere else every load case the indicator lists
// says its confirmation record could not be read: the confirmation read refused or failed, not made,
// the record unreadable under today's reader, or no model available. And the confirmation read is
// optional: a saved project always opens; what cannot be read is said, never the cause of a refused
// open. Paths: the standalone (whole-value) historical panel, a recorded run, and the native reopen
// (`restoredNativeResult`) with its read refused at the native command, with no model, with a model
// known to have no nonlinear support, readable, and a run recorded before RT-A4 held under its table
// (the native summary gives no confirmations for a run today's reader does not read). Unit transport replay (`nativeReplayStore.ts`);
// NOT native UI qualification. Committed fixtures only.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const invokeMock = vi.hoisted(() => vi.fn());
/** The native result commands the restored handle answered, in order, and the refusal to inject. */
const replay = vi.hoisted(() => ({ calls: [] as { command: string; args: Json }[], refuseConfirmations: false }));
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));
vi.mock("../../test/nativeReplayStore", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../test/nativeReplayStore")>();
  return {
    ...actual,
    nativeReplayReply: (command: string, args: Json, ...rest: unknown[]) => {
      replay.calls.push({ command, args: structuredClone(args) });
      // The native summary's capped lease refusing the model it was sent (`result_summary.rs`, "Capped
      // as the args lease was admitted"), as the command returns it.
      if (replay.refuseConfirmations && command === "read_preview_mechanics_job_summary" && args?.modelUse === "confirmations") {
        throw "INGRESS-ALLOCATION-REFUSED: read_preview_mechanics_job_summary: the interactive ingress cap does not admit this input";
      }
      return (actual.nativeReplayReply as (...a: unknown[]) => unknown)(command, args, ...rest);
    }
  };
});

import type { LocalProjectEnvelope, MechanicsResult, PreviewModel } from "../../types";
import { computeModelHash, computeProjectEnvelopeHash } from "../../services/hashService";
import { openLocalProjectNative, restoredNativeResult, type NativeProjectEnvelope } from "../../services/nativeReopen";
import { nativeReplayReply } from "../../test/nativeReplayStore";
import { recordedReaderDispatch } from "./resultReader";
import { isNativeJobLive, isNativeResult, nativeCustody, resetNativeResultsForTests } from "../../services/nativeResult";
import { resetSessionResultCustodyForTests } from "../../services/previewService";
import { resetNativeReopenEmulation } from "../../test/nativeReopenEmulation";
import { buildHistoricalRunContext, buildNativeHistoricalRunContext, buildRecordedRunContext, HistoricalRunPanel, type HistoricalRunContext } from "./HistoricalRunContext";
import { standaloneNumericalHealth } from "./ResultsPanel";
import { reportStanding } from "./resultStanding";
import { CONFIRMATION_STATEMENTS, SUPPORT_STATES_UNREAD_LINE, supportStatesText } from "./integrityStatus";

const root = resolve(__dirname, "../../../../../");
const json = <T,>(path: string) => JSON.parse(readFileSync(resolve(root, path), "utf8")) as T;
const DEMO_MODEL = "fixtures/product_preview/invented_demo_model.json";
const DEMO_RESULT = "fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json";
/** The invented demo's result at main 6c3cb46d3, verbatim: recorded before RT-A4 under preview-physics-2. */
const DEMO_PRE_RT_A4 = "fixtures/persistence/recorded_pre_rt_a4_pf/preview_physics_2/invented_demo_result_preview_physics_1_sparse.json";
/** The model that recorded result was solved on, committed beside it (main's demo model at 6c3cb46d3, verbatim). */
const DEMO_PRE_RT_A4_MODEL = "fixtures/persistence/recorded_pre_rt_a4_pf/preview_physics_2/invented_demo_model.json";
const PRE_RT_A4_TABLE = { id: "openpipestress.result_semantics/0.3.0/preview-physics-2", sha256: "1ccc9561cb4ce59d047f3dab7927a927c44a707efb3acb90e7b07a21b3bad0a2" };
/** The registered pre-S-K1 table (`recorded_tables.rs`): the demo's bytes are unchanged since then, and today's reader reads them. */
const PRE_SK1_TABLE = { id: "openpipestress.result_semantics/0.3.0/preview-physics-2", sha256: "563db3c7c44279face3adc60a76a512de38520357e89ea4b49ad11d20946db89" };
const LINEAR_RESULT = "fixtures/results/preview_physics_connected_sparse.json";
const LINEAR_MODEL = "fixtures/model_operations/precision_connected_ui_model.json";
const UNREAD = SUPPORT_STATES_UNREAD_LINE.text;
const SUMMARY = "read_preview_mechanics_job_summary";

let envelope: Json = null;
beforeEach(() => {
  resetSessionResultCustodyForTests();
  resetNativeResultsForTests();
  resetNativeReopenEmulation();
  replay.calls = [];
  replay.refuseConfirmations = false;
  invokeMock.mockImplementation(async (command: string) => {
    if (command === "open_local_project") return structuredClone(envelope);
    throw new Error(`UNEXPECTED_COMMAND: ${command}`);
  });
});
afterEach(() => {
  cleanup();
  invokeMock.mockReset();
  delete (window as Json).__TAURI_INTERNALS__;
});

async function storedEnvelope(model: PreviewModel, source: MechanicsResult): Promise<Json> {
  const payload = { model, mechanics_result: source, analysis_run: null, model_hash: await computeModelHash(model), editor_intents: [], proposal: null, selected_review_target: null };
  return { ...payload, project_envelope_hash: await computeProjectEnvelopeHash(payload as never), summary: { project_id: (model as Json).project?.id ?? "", message: "Opened the invented stored project." } };
}
/** The saved project opened natively, as the session opens it (`openLocalProjectNative`, then the context). */
async function openedNatively(model: PreviewModel, source: MechanicsResult): Promise<HistoricalRunContext> {
  envelope = await storedEnvelope(model, source);
  (window as Json).__TAURI_INTERNALS__ = {};
  return (await buildNativeHistoricalRunContext((await openLocalProjectNative(null))!))!;
}
const summaryReads = () => replay.calls.filter((call) => call.command === SUMMARY).map((call) => ({ model: call.args.modelJson === "null" ? "none" : "the saved model", modelUse: call.args.modelUse ?? null }));
/** Each load case's support-state line in the rendered indicator, by case id (null where it shows none). */
function linesShown(caseIds: readonly string[]): Record<string, string | null> {
  return Object.fromEntries(caseIds.map((id) => [id, screen.queryByTestId(`numerical-health-case-support-states-${id}`)?.textContent ?? null]));
}
const caseIdsOf = (result: MechanicsResult) => (result.numerical_quality!.cases as Json[]).map((c) => c.basis_ref.ref_id as string);

describe("the could-not-be-read statement", () => {
  it("is the desktop's own, apart from the reader's outcomes", () => {
    expect(SUPPORT_STATES_UNREAD_LINE).toEqual({ text: "Support states: not read here. This result's record of what the solver reported about this load case's support states could not be read.", detail: null });
    expect(Object.values(CONFIRMATION_STATEMENTS)).not.toContain(UNREAD);
  });
});

describe("the standalone historical panel", () => {
  it("a run recorded before RT-A4 with nonlinear supports: today's reader refuses its record, so each case says so", () => {
    const source = json<MechanicsResult>(DEMO_PRE_RT_A4), model = json<PreviewModel>(DEMO_PRE_RT_A4_MODEL);
    let readable = false;
    try { const reading = reportStanding(source, model); readable = reading.readability.readable && reading.readability.solved; } catch { readable = false; }
    expect(readable, "today's support-state reader refuses the recorded run").toBe(false);
    const health = standaloneNumericalHealth(source, PRE_RT_A4_TABLE, model)!;
    expect(health.cases.map((c) => c.caseId)).toEqual(["load:L-100", "load:L-200"]);
    for (const c of health.cases) expect(c.supportStates, c.caseId).toEqual(SUPPORT_STATES_UNREAD_LINE);
  });

  it("no model: the desktop cannot tell whether the model has a nonlinear support, so each case says so", () => {
    for (const path of [DEMO_RESULT, LINEAR_RESULT]) {
      const health = standaloneNumericalHealth(json<MechanicsResult>(path), null, null)!;
      expect(health.cases.length, path).toBeGreaterThan(0);
      for (const c of health.cases) expect(c.supportStates, `${path} ${c.caseId}`).toEqual(SUPPORT_STATES_UNREAD_LINE);
    }
  });

  it("a model known to have no nonlinear support: no line", () => {
    const health = standaloneNumericalHealth(json<MechanicsResult>(LINEAR_RESULT), null, json<PreviewModel>(LINEAR_MODEL))!;
    expect(health.cases.length).toBeGreaterThan(0);
    for (const c of health.cases) expect(c.supportStates, c.caseId).toBeNull();
  });

  it("a readable current result: each case shows the reader's statement for its outcome, as before", async () => {
    const source = json<MechanicsResult>(DEMO_RESULT), model = json<PreviewModel>(DEMO_MODEL);
    const reading = reportStanding(source, model);
    const outcomes = Object.fromEntries((reading.numerical_standing as Json).cases.map((c: Json) => [c.case_id, c.confirmation.outcome]));
    expect(Object.values(outcomes)).toEqual(["solver_reported_established", "solver_reported_established"]);
    const context = (await buildHistoricalRunContext(await storedEnvelope(model, source) as LocalProjectEnvelope))!;
    render(<HistoricalRunPanel context={context} />);
    await waitFor(() => expect(screen.getAllByTestId(/^numerical-health-case-support-states-/).length).toBe(2));
    expect(linesShown(caseIdsOf(source))).toEqual(Object.fromEntries(Object.entries(outcomes).map(([id, outcome]) => [id, supportStatesText(outcome)])));
  });

  it("a recorded run whose manifest gives no valid model: each case says its record could not be read", async () => {
    const source = json<MechanicsResult>(DEMO_RESULT);
    const read = {
      run: { project_id: source.model_ref, recording_id: "rec-1", state_id: "state-1", producer_run_id: source.run_id },
      state: { state_id: "state-1", project_id: source.model_ref, model_hash: "0".repeat(64) },
      result_json: JSON.stringify(source), input_manifest_canonical: "{not a manifest", record: null
    };
    const context = (await buildRecordedRunContext(read as never))!;
    expect(context.readModel ?? null).toBeNull();
    render(<HistoricalRunPanel context={context} />);
    await waitFor(() => expect(screen.getAllByTestId(/^numerical-health-case-support-states-/).length).toBe(2));
    for (const line of Object.values(linesShown(caseIdsOf(source)))) expect(line).toBe(UNREAD);
  });
});

describe("the native reopen", () => {
  it("the confirmation read refused: the project opens, its tables show, each case says so, the handle stays live", async () => {
    replay.refuseConfirmations = true;
    const source = json<MechanicsResult>(DEMO_RESULT);
    const context = await openedNatively(json<PreviewModel>(DEMO_MODEL), source);
    const result = context.mechanicsResult!;
    expect(isNativeResult(result)).toBe(true);
    // The confirmation read, then the plain read exactly as before round 1's repair.
    expect(summaryReads()).toEqual([{ model: "the saved model", modelUse: "confirmations" }, { model: "none", modelUse: null }]);
    const custody = nativeCustody(result as never);
    expect(custody.supportConfirmations).toBe("not_read");
    expect(isNativeJobLive(custody.jobId)).toBe(true);
    render(<HistoricalRunPanel context={context} />);
    const panel = screen.getByTestId("historical-run-context");
    await waitFor(() => expect(panel.querySelectorAll("tr[data-testid^='result-row-']").length).toBeGreaterThan(0));
    await waitFor(() => expect(screen.getAllByTestId(/^numerical-health-case-support-states-/).length).toBe(2));
    for (const line of Object.values(linesShown(caseIdsOf(source)))) expect(line).toBe(UNREAD);
    // Nothing was disposed: the handle still answers.
    expect(replay.calls.some((call) => call.command === "dispose_preview_mechanics_result")).toBe(false);
    expect(isNativeJobLive(custody.jobId)).toBe(true);
  });

  it("no model to read with: one plain read, and each case says its record could not be read", async () => {
    const context = await openedNatively(json<PreviewModel>(DEMO_MODEL), json<MechanicsResult>(DEMO_RESULT));
    replay.calls = [];
    resetNativeResultsForTests();
    const result = await restoredNativeResult(context.restored!, null);
    expect(summaryReads()).toEqual([{ model: "none", modelUse: null }]);
    expect(nativeCustody(result as never).supportConfirmations).toBe("not_read");
  });

  it("a saved model known to have no nonlinear support: one plain read and no line", async () => {
    const source = json<MechanicsResult>(LINEAR_RESULT);
    const context = await openedNatively(json<PreviewModel>(LINEAR_MODEL), source);
    expect(summaryReads()).toEqual([{ model: "none", modelUse: null }]);
    expect(nativeCustody(context.mechanicsResult as never).supportConfirmations).toBe("no_nonlinear_support");
    render(<HistoricalRunPanel context={context} />);
    await waitFor(() => expect(screen.getByTestId("numerical-health-detail")).toBeTruthy());
    expect(screen.queryAllByTestId(/^numerical-health-case-support-states-/)).toEqual([]);
  });

  it("a run recorded before RT-A4 held under its table: the confirmation read answers with none, so each case says its record could not be read, as the browser path does", async () => {
    // The native open of a saved project holding the pre-RT-A4 demo run, as the native host restores
    // it: held under the record's table (`HeldResult::read_under`) with its recorded dispatch. The
    // handle's reads are the actual commands' replies on a handle restored under that table
    // (`native_replay_tests.rs`).
    const sourceText = readFileSync(resolve(root, DEMO_PRE_RT_A4), "utf8");
    const source = JSON.parse(sourceText) as MechanicsResult, model = json<PreviewModel>(DEMO_PRE_RT_A4_MODEL);
    const handle = "restored-stored-result-pre-rt-a4-demo";
    invokeMock.mockImplementation(async (command: string, args: Json) => {
      if (args?.jobId === handle && command !== "dispose_preview_mechanics_result") return nativeReplayReply(command, args, handle, sourceText, PRE_RT_A4_TABLE);
      if (command === "dispose_preview_mechanics_result") return { job_id: handle, released: true, released_bytes: 0, delivered: false };
      throw new Error(`UNEXPECTED_COMMAND: ${command}`);
    });
    (window as Json).__TAURI_INTERNALS__ = {};
    const recorded = recordedReaderDispatch(source, PRE_RT_A4_TABLE);
    const opened = {
      model, model_hash: null, project_envelope_hash: null, editor_intents: [], proposal: null, selected_review_target: null,
      summary: { project_id: (model as Json).project?.id ?? "", message: "Opened the invented stored project." },
      stored_run: {
        state: "restored", handle, origin: "restored_saved_run",
        source: { kind: "saved_project_run", project_id: (model as Json).project?.id ?? "", recording_id: null, result_sha256: "invented", record_sha256: "invented" },
        result_bytes: sourceText.length, record_bytes: 0, result_present: true, record_present: true,
        findings: { findings: [], check_findings: [], recorded_table_read: PRE_RT_A4_TABLE, historical_reader_findings: [...((recorded.standing as Json)?.findings ?? [])], run_id: source.run_id, renderable: true, mechanics: "MECHANICS_SOLVED", envelope_payload_hash: null, model_hash: null },
        recorded_dispatch: recorded, record_header: { record: null, rule_pack_ref_diagnostics: [], result_ref_count: null, diagnostic_count: null, carried_members: [] }, record_header_bytes: null
      }
    } as unknown as NativeProjectEnvelope;
    const context = (await buildNativeHistoricalRunContext(opened))!;
    // The confirmation read was made with the saved model and answered (no fallback): the native summary
    // itself gives no confirmations for this run.
    expect(summaryReads()).toEqual([{ model: "the saved model", modelUse: "confirmations" }]);
    expect(nativeCustody(context.mechanicsResult as never).supportConfirmations).toBe("read");
    // The native summary gives no confirmations for a run today's reader does not read: no member.
    expect(Object.hasOwn(nativeCustody(context.mechanicsResult as never).summary.header, "support_confirmations")).toBe(false);
    render(<HistoricalRunPanel context={context} />);
    await waitFor(() => expect(screen.getAllByTestId(/^numerical-health-case-support-states-/).length).toBe(2));
    for (const line of Object.values(linesShown(caseIdsOf(source)))) expect(line).toBe(UNREAD);
    // The browser path's sentence for the same run (`the standalone historical panel` above).
    for (const c of standaloneNumericalHealth(source, PRE_RT_A4_TABLE, model)!.cases) expect(c.supportStates!.text).toBe(UNREAD);
  });

  it("a run held under its pre-S-K1 table that today's reader reads: the natively opened path shows the browser path's lines", async () => {
    // The same native open as above, of the current demo held under its registered pre-S-K1 table.
    const sourceText = readFileSync(resolve(root, DEMO_RESULT), "utf8");
    const source = JSON.parse(sourceText) as MechanicsResult, model = json<PreviewModel>(DEMO_MODEL);
    const handle = "restored-stored-result-pre-sk1-demo";
    invokeMock.mockImplementation(async (command: string, args: Json) => {
      if (args?.jobId === handle && command !== "dispose_preview_mechanics_result") return nativeReplayReply(command, args, handle, sourceText, PRE_SK1_TABLE);
      if (command === "dispose_preview_mechanics_result") return { job_id: handle, released: true, released_bytes: 0, delivered: false };
      throw new Error(`UNEXPECTED_COMMAND: ${command}`);
    });
    (window as Json).__TAURI_INTERNALS__ = {};
    const recorded = recordedReaderDispatch(source, PRE_SK1_TABLE);
    const opened = {
      model, model_hash: null, project_envelope_hash: null, editor_intents: [], proposal: null, selected_review_target: null,
      summary: { project_id: (model as Json).project?.id ?? "", message: "Opened the invented stored project." },
      stored_run: {
        state: "restored", handle, origin: "restored_saved_run",
        source: { kind: "saved_project_run", project_id: (model as Json).project?.id ?? "", recording_id: null, result_sha256: "invented", record_sha256: "invented" },
        result_bytes: sourceText.length, record_bytes: 0, result_present: true, record_present: true,
        findings: { findings: [], check_findings: [], recorded_table_read: PRE_SK1_TABLE, historical_reader_findings: [...((recorded.standing as Json)?.findings ?? [])], run_id: source.run_id, renderable: true, mechanics: "MECHANICS_SOLVED", envelope_payload_hash: null, model_hash: null },
        recorded_dispatch: recorded, record_header: { record: null, rule_pack_ref_diagnostics: [], result_ref_count: null, diagnostic_count: null, carried_members: [] }, record_header_bytes: null
      }
    } as unknown as NativeProjectEnvelope;
    const context = (await buildNativeHistoricalRunContext(opened))!;
    expect(summaryReads()).toEqual([{ model: "the saved model", modelUse: "confirmations" }]);
    expect(nativeCustody(context.mechanicsResult as never).supportConfirmations).toBe("read");
    render(<HistoricalRunPanel context={context} />);
    await waitFor(() => expect(screen.getAllByTestId(/^numerical-health-case-support-states-/).length).toBe(2));
    // The browser path's lines for the same run under the same table: the reader's statements.
    const browser = Object.fromEntries(standaloneNumericalHealth(source, PRE_SK1_TABLE, model)!.cases.map((c) => [c.caseId, c.supportStates?.text ?? null]));
    const outcomes = (reportStanding(source, model).numerical_standing as Json).cases.map((c: Json) => [c.case_id, supportStatesText(c.confirmation.outcome)]);
    expect(browser).toEqual(Object.fromEntries(outcomes));
    expect(Object.values(browser)).not.toContain(UNREAD);
    expect(linesShown(caseIdsOf(source))).toEqual(browser);
  });

  it("the confirmation read answered: each case shows the reader's statement, as before", async () => {
    const source = json<MechanicsResult>(DEMO_RESULT), model = json<PreviewModel>(DEMO_MODEL);
    const context = await openedNatively(model, source);
    expect(summaryReads()).toEqual([{ model: "the saved model", modelUse: "confirmations" }]);
    expect(nativeCustody(context.mechanicsResult as never).supportConfirmations).toBe("read");
    render(<HistoricalRunPanel context={context} />);
    await waitFor(() => expect(screen.getAllByTestId(/^numerical-health-case-support-states-/).length).toBe(2));
    const outcomes = (reportStanding(source, model).numerical_standing as Json).cases.map((c: Json) => [c.case_id, supportStatesText(c.confirmation.outcome)]);
    expect(linesShown(caseIdsOf(source))).toEqual(Object.fromEntries(outcomes));
  });
});

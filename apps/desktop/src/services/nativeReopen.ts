/** C1 slice 6: saved and recorded runs reopen into native
 * custody (`src-tauri/src/stored_custody.rs`). The stored result text and its stored v0.3 record stay
 * in the desktop process; the webview receives a restored handle, the historical findings the native
 * port of `buildHistoricalRunContext` / `buildRecordedRunContext` computed on the stored texts, the
 * record's header and the project's or run's small members.
 *
 * - **Delivery.** Both commands reply with a JSON body, which Tauri delivers parsed; the decoders
 *   accept exactly that and refuse text, bytes and every other shape by name
 *   (`NATIVE-REOPEN-MALFORMED`).
 * - **Origin.** A restored handle is never a fresh solve: its `NativeResult` carries the restored
 *   origin, no capture or registration, no binding to a model's standing, and S read with no model
 *   (as the historical panel's `ResultsPanel` read the rows) and only its standalone historical
 *   findings for the numerical health (`historicalStanding`, never eligible in S). Fresh persistence
 *   and reports refuse it natively; the session never makes it the current result.
 * - **Saving.** A project save re-saves a reopened saved run from its handle
 *   (`nativePersistence.saveRestoredLocalProject`, `src-tauri/src/stored_save.rs`); nothing whole crosses.
 * - **C2 consumers.** An approved whole-value consumer loads the stored result and record whole only at
 *   or under 64 MiB (`read_preview_mechanics_job_rows_all`, `read_restored_result_record_all`); above it
 *   they are refused by name (`RESULT-DETAIL-WEBVIEW-LIMIT`), the run staying held natively. */
import { invoke } from "@tauri-apps/api/core";
import { invokeWithIngress, nativeFailureText } from "./nativeIngress";
import { nativeInvokeError, ResourceUnavailableError } from "./memoryPool";
import { disposePreviewMechanicsResult } from "./previewService";
import {
  createNativeResult,
  forgetNativeJob,
  isNativeJobLive,
  NATIVE_FULL_COPY_COMMAND,
  NATIVE_FULL_COPY_RELEASE_COMMAND,
  parseFullResultRefusal,
  readNativeSummary,
  readNativeVerdict,
  queryNativeRecovery,
  type NativeCustody,
  type NativeOrigin,
  type NativeResult
} from "./nativeResult";
import type { AnalysisRunEnvelope, LocalProjectEnvelope, MechanicsResult } from "../types";
import type { ReaderDispatch } from "../features/results/resultReader";
import { isRetainedRoute } from "../features/results/numericalResultQuality";
import { recordedPreRtA4Binding } from "./recordedPreRtA4";
import { jsonTextKeepingNegativeZero } from "./jsonText";
import type { ResultSummary } from "./resultSummary";
import { nonlinearSupportKnowledge } from "../features/results/integrityStatus";
import type { AnalysisRunSummary } from "./analysisRunService";
import type { ModelStateSummary } from "./modelStateService";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any

export const NATIVE_OPEN_PROJECT_COMMAND = "open_local_project_in_native_custody";
export const NATIVE_READ_RUN_COMMAND = "read_analysis_run_in_native_custody";
export const NATIVE_RESTORED_RECORD_COPY_COMMAND = "read_restored_result_record_all";
export const NATIVE_REOPEN_MALFORMED = "NATIVE-REOPEN-MALFORMED";
export const STORED_RESULT_RESTORE_REFUSED = "STORED-RESULT-RESTORE-REFUSED";
/** The prefix of a restored handle (a solve's is `backend-solve-job-`). */
export const RESTORED_HANDLE_PREFIX = "restored-stored-result-";

/** The native findings of a reopened run (`HistoricalFindings`), in RT-A4 §10.4's scopes: `findings`
 * (displayed), `check_findings` (the checks' alone) and, for a run recorded before RT-A4, the table
 * it was read under and the historical reader's findings under it. */
export type RestoredFindings = Readonly<{
  findings: readonly string[];
  check_findings: readonly string[];
  recorded_table_read: Readonly<{ id: string; sha256: string }> | null;
  historical_reader_findings: readonly string[];
  run_id: string;
  renderable: boolean;
  mechanics: string | null;
  envelope_payload_hash: string | null;
  model_hash: Json;
}>;

/** A stored run held natively (`RestoredRun`). */
export type RestoredRun = Readonly<{
  handle: string;
  origin: Exclude<NativeOrigin, "fresh_job">;
  source: Readonly<{ kind: string; project_id: string; recording_id: string | null; result_sha256: string; record_sha256: string | null }>;
  result_bytes: number;
  record_bytes: number;
  result_present: boolean;
  record_present: boolean;
  findings: RestoredFindings;
  /** the recorded dispatch (no model) under `findings.recorded_table_read`, for a
   * renderable run read under one; null otherwise. */
  recorded_dispatch: ReaderDispatch | null;
  /** `{record, result_ref_count, diagnostic_count, carried_members}`: the stored record without its
   * row-scale members, or null with `record_header_bytes` above the header limit. */
  record_header: Json;
  record_header_bytes: number | null;
}>;

/** The project's stored run as the native open found it. */
export type NativeStoredRun =
  | Readonly<{ state: "none" }>
  | (Readonly<{ state: "restored" }> & RestoredRun)
  | Readonly<{ state: "refused"; code: string; message: string; result_bytes: number; analysis_run_bytes: number }>;

/** `open_local_project`'s envelope without its run, and the run (`NativeProjectEnvelope`). */
export type NativeProjectEnvelope = Omit<LocalProjectEnvelope, "mechanics_result" | "analysis_run" | "stored_result_withheld"> & { stored_run: NativeStoredRun };

/** The recorded run's reopen (`NativeRunRead`). */
export type NativeRunRead = Readonly<{ run: AnalysisRunSummary; state: ModelStateSummary; input_manifest_canonical: string; restored: RestoredRun }>;

function malformed(reason: string): never {
  throw new Error(`${NATIVE_REOPEN_MALFORMED}: ${reason}`);
}
function plain(value: unknown): value is Record<string, Json> {
  return !!value && typeof value === "object" && !Array.isArray(value) && !(value instanceof ArrayBuffer) && !ArrayBuffer.isView(value);
}
const isText = (value: unknown): value is string => typeof value === "string";
const isCount = (value: unknown): value is number => typeof value === "number" && Number.isSafeInteger(value) && value >= 0;

function decodeRestored(value: unknown, origin: RestoredRun["origin"]): RestoredRun {
  if (!plain(value)) malformed("the restored run is not an object");
  if (!isText(value.handle) || !value.handle.startsWith(RESTORED_HANDLE_PREFIX)) malformed("the restored handle is not a restored result's");
  if (value.origin !== origin) malformed(`the restored origin is ${String(value.origin)}, not ${origin}`);
  const source = value.source;
  if (!plain(source) || !isText(source.kind) || !isText(source.project_id) || !isText(source.result_sha256)) malformed("the restored source is not readable");
  if (!isCount(value.result_bytes) || !isCount(value.record_bytes) || typeof value.result_present !== "boolean" || typeof value.record_present !== "boolean") malformed("the restored lengths are not readable");
  const found = value.findings;
  if (!plain(found) || !Array.isArray(found.findings) || !found.findings.every(isText) || !isText(found.run_id) || typeof found.renderable !== "boolean") malformed("the findings are not readable");
  if (!Array.isArray(found.check_findings) || !found.check_findings.every(isText) || !Array.isArray(found.historical_reader_findings) || !found.historical_reader_findings.every(isText)) malformed("the findings' scopes are not readable");
  // a recorded table is exactly a registry variant's binding; without one there is no
  // historical reader finding and no recorded dispatch.
  const table = found.recorded_table_read;
  if (table !== null && (!plain(table) || Object.keys(table).length !== 2 || recordedPreRtA4Binding(table) === null)) malformed("the recorded table is not a registry variant");
  if (table === null && found.historical_reader_findings.length > 0) malformed("historical reader findings without a recorded table");
  const dispatch = value.recorded_dispatch;
  if (!(dispatch === null || (table !== null && found.renderable && plain(dispatch) && typeof dispatch.ok === "boolean" && isText(dispatch.route) && plain(dispatch.standing)))) malformed("the recorded dispatch is not readable");
  if (table !== null && found.renderable && dispatch === null) malformed("a renderable recorded run has no recorded dispatch");
  if (!(value.record_header === null ? isCount(value.record_header_bytes) : plain(value.record_header) && value.record_header_bytes === null)) malformed("the record header is not readable");
  // The header never carries a row-scale member.
  const record = plain(value.record_header) ? value.record_header.record : null;
  if (plain(record) && plain(record.analysis_run) && ["result_refs", "diagnostics", "contract_evidence", "source_block_recovery", "retained_precision"].some((member) => member in record.analysis_run)) malformed("the record header carries a row-scale member");
  return Object.freeze(value as RestoredRun);
}

/** Reads the project open's delivery: a parsed JSON body (or null: no project). */
export function decodeNativeProjectOpen(delivered: unknown): NativeProjectEnvelope | null {
  if (delivered === null) return null;
  if (!plain(delivered)) malformed(`the delivery is ${typeof delivered === "string" ? "text" : delivered instanceof ArrayBuffer || ArrayBuffer.isView(delivered) ? "bytes" : "not an object"}, not the parsed envelope`);
  if ("mechanics_result" in delivered || "analysis_run" in delivered) malformed("the envelope carries its run whole");
  if (!plain(delivered.summary) || !plain(delivered.model)) malformed("the envelope has no summary or model");
  const run = delivered.stored_run;
  if (!plain(run)) malformed("the envelope has no stored run");
  if (run.state === "restored") decodeRestored(run, "restored_saved_run");
  else if (run.state === "refused") {
    if (!isText(run.code) || !isText(run.message) || !isCount(run.result_bytes) || !isCount(run.analysis_run_bytes)) malformed("the refusal is not readable");
  } else if (run.state !== "none") malformed(`the stored run's state ${String(run.state)} is not known`);
  return delivered as NativeProjectEnvelope;
}

/** Reads the recorded run's delivery: a parsed JSON body. */
export function decodeNativeRunRead(delivered: unknown): NativeRunRead {
  if (!plain(delivered)) malformed(`the delivery is ${typeof delivered === "string" ? "text" : "not an object"}, not the parsed read`);
  if ("result_json" in delivered || "record" in delivered) malformed("the read carries its run whole");
  if (!plain(delivered.run) || !plain(delivered.state) || !isText(delivered.input_manifest_canonical)) malformed("the read has no run, state or manifest");
  decodeRestored(delivered.restored, "restored_recorded_run");
  return delivered as NativeRunRead;
}

/** The native project open (`stillCurrent` retires a superseded request before it is sent). */
export async function openLocalProjectNative(projectId: string | null, options: { stillCurrent?: () => boolean } = {}): Promise<NativeProjectEnvelope | null> {
  return decodeNativeProjectOpen(await invokeWithIngress<unknown>(NATIVE_OPEN_PROJECT_COMMAND, { projectId }, { ...options, act: true }));
}

/** The native recorded-run reopen. */
export async function readAnalysisRunNative(projectId: string, recordingId: string): Promise<NativeRunRead> {
  return decodeNativeRunRead(await invokeWithIngress<unknown>(NATIVE_READ_RUN_COMMAND, { projectId, recordingId }, { act: true }));
}

/** S's model text for a restored run: none, as the historical panel read the rows without a model. */
export const RESTORED_SUMMARY_MODEL_TEXT = "null";

/** A restored run's standalone historical standing (`NativeCustody.historicalStanding`), as
 * `standaloneNumericalHealth` reads a whole reopened run's: `recordedResultStanding(result, table)`
 * under a recorded table (the recorded dispatch's standing; a pressure-source route's is the bare
 * verdict's), else `numericalResultStanding(result)` with no model (the bare verdict's). A retained
 * route's (its registration's) is none: no health indicator shows on that route (`routeHealth`).
 * An unreadable standing is none (no indicator), as the whole-value read's throw is. */
export function restoredHistoricalStanding(verdict: ReaderDispatch, recordedVerdict: ReaderDispatch | null): NativeCustody["historicalStanding"] {
  const route = (recordedVerdict ?? verdict).route;
  if (isRetainedRoute(route as never)) return null;
  const standing = recordedVerdict && route !== "pressure_source" ? recordedVerdict.standing : verdict.standing;
  if (!plain(standing) || typeof standing.eligible !== "boolean" || !Array.isArray(standing.findings) || !standing.findings.every(isText)) return null;
  return { eligible: standing.eligible, findings: [...standing.findings] };
}

/** The `NativeResult` of a restored, renderable run: the header dispatch, S with no model and the
 * standalone historical findings only (`restoredHistoricalStanding`; never eligible), and the
 * recovery facts where the route carries them. Its standing binding is empty, so
 * `numericalResultStanding` on it reads as not bound (fail closed), never as eligible.
 * Release exit criterion 18: where the model the run is read with (`readModel`, the saved project's)
 * has a nonlinear support and S has a standing (the native summary derives its confirmations only
 * then, and only where today's reader reads the run as readable and solved: `result_summary.rs`
 * `support_confirmations`; otherwise S's header has no such member, read as null), S is first read with
 * that model for its support-state confirmations only (`modelUse: "confirmations"`; its tables are
 * still read with no model). That read is optional: on any failure of it (a refusal, a parse
 * failure, anything) S is read with no model exactly as before, the project opens, and each case
 * states that its confirmation record could not be read (`supportConfirmations`). A failure of the
 * verdict, the plain read or the recovery query rejects with `StoredRunReadFailed`, naming that read
 * and keeping its failure; the open then withholds the run as it does a refused one. */
export async function restoredNativeResult(restored: RestoredRun, readModel: unknown = null): Promise<NativeResult> {
  const jobId = restored.handle;
  const verdict = await reading("verdict", () => readNativeVerdict(jobId, {}));
  const recordedTable = restored.findings.recorded_table_read;
  const recordedVerdict = recordedTable ? restored.recorded_dispatch : null;
  const historicalStanding = restoredHistoricalStanding(verdict, recordedVerdict);
  // S's numerical health is read with the historical findings; S itself admits nothing (`eligible: false`).
  // They were read without a model: the findings that reading raises of itself are the reading's (REQ-023).
  const summaryStanding = historicalStanding ? { eligible: false, findings: historicalStanding.findings, readWithoutModel: true } : null;
  const knowledge = nonlinearSupportKnowledge(readModel);
  let summary: ResultSummary | null = null;
  if (knowledge === "nonlinear" && summaryStanding) {
    try { summary = await readNativeSummary(jobId, jsonTextKeepingNegativeZero(readModel), summaryStanding, "confirmations"); } catch { summary = null; }
  }
  const supportConfirmations: NativeCustody["supportConfirmations"] = summary ? "read" : knowledge === "none" ? "no_nonlinear_support" : "not_read";
  if (!summary) summary = await reading("summary", () => readNativeSummary(jobId, RESTORED_SUMMARY_MODEL_TEXT, summaryStanding));
  const recovery = verdict.route === "pressure_source" || summary.header.omitted_members.includes("source_block_recovery") ? await reading("recovery", () => queryNativeRecovery(jobId, 0, 1)) : null;
  return createNativeResult({
    jobId,
    origin: restored.origin,
    resultBytes: restored.result_bytes,
    summary,
    verdict,
    // Never bound to a model's standing: a restored run has no current standing.
    binding: { standingModelText: "\u0000restored", invocationText: null, summaryModelText: RESTORED_SUMMARY_MODEL_TEXT, standing: null },
    recovery,
    // the table the native readers of this handle read under, and its recorded dispatch.
    recordedTable: recordedTable ? { id: recordedTable.id, sha256: recordedTable.sha256 } : null,
    recordedVerdict,
    historicalStanding,
    supportConfirmations
  });
}

/** Ends a restored handle's custody once (later calls send nothing). */
export function disposeRestoredRun(restored: RestoredRun | null | undefined): Promise<boolean> {
  if (!restored || !isNativeJobLive(restored.handle)) return Promise.resolve(false);
  forgetNativeJob(restored.handle);
  return disposePreviewMechanicsResult(restored.handle);
}

/** A whole stored run for a C2 consumer (at or under 64 MiB each). */
export type LoadedRestoredRun = Readonly<{ result: MechanicsResult | null; analysisRun: AnalysisRunEnvelope | null }>;

/** C2 interim: the stored result and record, copied whole and parsed (each at or under 64 MiB; above,
 * `FullResultRefused` by name). The result copy's custody lease is released once parsed. */
export async function loadRestoredRun(restored: RestoredRun): Promise<LoadedRestoredRun> {
  const jobId = restored.handle;
  if (!isNativeJobLive(jobId)) throw new Error(`NATIVE-RESULT-DISPOSED: ${jobId}'s native custody has ended.`);
  const text = (delivered: unknown): string => {
    if (delivered instanceof ArrayBuffer || ArrayBuffer.isView(delivered)) {
      const view = delivered instanceof ArrayBuffer ? new Uint8Array(delivered) : new Uint8Array(delivered.buffer, delivered.byteOffset, delivered.byteLength);
      return new TextDecoder("utf-8", { fatal: true }).decode(view);
    }
    if (Object.prototype.toString.call(delivered) === "[object ArrayBuffer]") return new TextDecoder("utf-8", { fatal: true }).decode(new Uint8Array(delivered as ArrayBuffer));
    malformed("a whole copy is not bytes");
  };
  const refused = (error: unknown) => parseFullResultRefusal(error) ?? nativeInvokeError(error);
  let resultText: string;
  try { resultText = text(await invoke(NATIVE_FULL_COPY_COMMAND, { jobId })); } catch (error) { throw refused(error); }
  try {
    let recordText: string;
    try { recordText = text(await invoke(NATIVE_RESTORED_RECORD_COPY_COMMAND, { jobId })); } catch (error) { throw refused(error); }
    return Object.freeze({ result: JSON.parse(resultText) as MechanicsResult | null, analysisRun: JSON.parse(recordText) as AnalysisRunEnvelope | null });
  } finally {
    try { await invoke(NATIVE_FULL_COPY_RELEASE_COMMAND, { jobId }); } catch { /* best effort: disposal releases it */ }
  }
}

/** A restored record's rule-pack reference diagnostics (its header's), as the run's references read them. */
export function restoredRecordDiagnostics(restored: RestoredRun): { analysis_run: { diagnostics: readonly unknown[] } } {
  const listed = restored.record_header?.rule_pack_ref_diagnostics;
  return { analysis_run: { diagnostics: Array.isArray(listed) ? listed : [] } };
}

/** The person-facing text of a refused restoration (the model opened for editing). */
export function describeRestoreRefused(run: Extract<NativeStoredRun, { state: "refused" }>): string {
  return run.message;
}

/** A stored run restored but not read: the restore did not refuse, a later read of it failed. */
export const STORED_RESULT_READ_FAILED = "STORED-RESULT-READ-FAILED";
/** The reads of a restored run the open needs, by what a person calls each. */
const STORED_RUN_READS = { verdict: "numerical verdict", summary: "results summary", recovery: "recovery record" } as const;
export type StoredRunRead = keyof typeof STORED_RUN_READS;

/** One of `restoredNativeResult`'s reads failed: which one, and its failure as it arrived. */
export class StoredRunReadFailed extends Error {
  constructor(readonly read: StoredRunRead, readonly failure: unknown) {
    super(`${STORED_RESULT_READ_FAILED}: the stored run's ${STORED_RUN_READS[read]} could not be read`);
    this.name = "StoredRunReadFailed";
  }
}

async function reading<T>(read: StoredRunRead, run: () => Promise<T>): Promise<T> {
  try { return await run(); } catch (error) { throw new StoredRunReadFailed(read, error); }
}

/** A failure in the product's plain form: a memory refusal as its refusal sentence
 * (`nativeFailureText`), an error as its message, a rejection's text as it is. Null where that is
 * empty or there is no text (an Error without a message, whose `String` is its bare class name; an
 * object, whose `String` is `[object Object]`; undefined; null): a class name is never shown. */
export function plainFailureText(error: unknown): string | null {
  const text = error instanceof ResourceUnavailableError ? nativeFailureText(error)
    : error instanceof Error ? error.message : typeof error === "string" ? error : "";
  return text.trim() || null;
}

/** The status line's sentence for a stored run restored but not read (the model opened for editing),
 * as the refused restoration's (`stored_custody.rs` `refused`) clause for clause, made here because a
 * read failure has only its error. The failure's plain form is given in parentheses, without its own
 * final period; with none, the parentheses are left out. */
export function describeStoredRunReadFailed(projectId: string, failed: StoredRunReadFailed): string {
  const plain = plainFailureText(failed.failure)?.replace(/\.$/, "") || null;
  return `${STORED_RESULT_READ_FAILED}: project \`${projectId}\`'s stored run was not opened: its ${STORED_RUN_READS[failed.read]} could not be read${plain ? ` (${plain})` : ""}. The stored run is kept unchanged and the model is open for editing. Opening the project again may read the run; saving the project in place is refused until a new solve replaces the run (model edits can be kept with File > Save Model Document…).`;
}

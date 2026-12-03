/** C1 native custody, slice 4: the webview's handle on a
 * fresh solve result held natively (`solve_jobs::HeldResult`), and the one access layer to it.
 *
 * - **The handle.** A `NativeResult` carries the envelope members S states (`header.envelope`:
 *   identity, status, summary, numerical quality, formulation basis, professional boundary,
 *   diagnostics and `contract_evidence` without its per-row combination evidence), S itself, the
 *   native verdict and the native analysis-run preview, each bound to the exact texts it was read
 *   with. It has no `results` and no row-scale member: the type omits them, so every full-row
 *   consumer fails to compile against it, and at run time `results`, `source_block_recovery`,
 *   `retained_precision`, `toJSON` (so `JSON.stringify`) and `structuredClone` throw
 *   `NATIVE-RESULT-ROWS-GUARDED` rather than read a header as a result. Reader text
 *   (`readerSourceText`) refuses it too.
 * - **Access.** Rows come by bounded native page (`query`/`lookup`/`semantics`/`recovery`,
 *   `resultDetail.ts`), never as the envelope. A C2 consumer (reports, comparisons, derivative
 *   exports, handoffs; a rule check reads the held result natively, by handle) may load the full result lazily through `loadFullResult`, only
 *   at or under 64 MiB; above it the native host refuses `RESULT-DETAIL-WEBVIEW-LIMIT` and
 *   `FullResultRefused` carries the sizes and the advice. No C1 surface calls it.
 * - **Delivery kinds.** The verdict command returns JSON through Tauri, so the webview receives an
 *   already parsed value (`decodeNativeVerdict` accepts exactly that); the summary, detail, row
 *   semantics and analysis-run preview commands return raw bytes (an ArrayBuffer), decoded by
 *   their readers. A text where bytes are expected, or bytes where a value is expected, is refused.
 * - **Binding.** A verdict is cached by (job, reader or dispatch, exact model text, exact
 *   invocation text); S by (job, exact model text, exact standing); the preview by (job,
 *   manifest, aggregate, exclusions). Disposal drops every entry of the job and marks the handle
 *   disposed, so a reply that arrives afterwards is discarded by its caller (`isLive`). */
import { invoke } from "@tauri-apps/api/core";
import { invokeWithIngress, type NativeIngressCommand } from "./nativeIngress";
import { nativeInvokeError } from "./memoryPool";
import { jsonTextKeepingNegativeZero } from "./jsonText";
import { decodeResultSummary, summaryDisplayRows, type ResultSummary } from "./resultSummary";
import {
  lookupResultRows,
  queryResultNavigator,
  queryResultRows,
  queryResultSourceRecovery,
  readResultRowSemantics,
  type DetailFilter,
  type Lookup,
  type LookupRequest,
  type NavigatorAxisRead,
  type ResultDetailCommand,
  type RowSemanticsOutcome,
  type RowsPage,
  type SourceRecovery
} from "./resultDetail";
import { ANALYSIS_RUN_PREVIEW_COMMAND, readAnalysisRunPreview, type AnalysisRunPreview } from "./analysisRunPreview";
import { PRESSURE_SOURCE_CONTRACT_ID, PRESSURE_CONTRACT_ID, PREVIEW_PHYSICS_CONTRACT_IDS, PREVIEW_PHYSICS_RETAINED_CONTRACT_ID, PHYSICS_RETAINED_CONTRACT_ID, type SourceContract } from "../features/results/numericalResultQuality";
import type { ContractBinding, ReaderDispatch, ReaderName } from "../features/results/resultReader";
import type { AnalysisRunEnvelope, MechanicsResult } from "../types";
import type { ResultSortOrder } from "../features/results/resultSort";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any

export const NATIVE_RESULT_ROWS_GUARDED = "NATIVE-RESULT-ROWS-GUARDED";
export const NATIVE_VERDICT_COMMAND = "read_preview_mechanics_job_verdict";
export const NATIVE_SUMMARY_COMMAND = "read_preview_mechanics_job_summary";
export const NATIVE_FULL_COPY_COMMAND = "read_preview_mechanics_job_rows_all";
export const NATIVE_FULL_COPY_RELEASE_COMMAND = "release_preview_mechanics_job_full_copy";
export const NATIVE_VERDICT_MALFORMED = "NATIVE-VERDICT-MALFORMED";
export const NATIVE_RESULT_DISPOSED = "NATIVE-RESULT-DISPOSED";
export const RESULT_DETAIL_WEBVIEW_LIMIT = "RESULT-DETAIL-WEBVIEW-LIMIT";
/** The limit the native host applies to a C2 full copy (PR #51's 64 MiB), for messages only. */
export const RESULT_DETAIL_WEBVIEW_LIMIT_BYTES = 64 * 1024 * 1024;

/** Members of the envelope a native handle never carries (row-scale, or omitted from S). */
export const NATIVE_GUARDED_MEMBERS = Object.freeze(["results", "source_block_recovery", "retained_precision"] as const);

/** What a native handle states of the envelope: S's `header.envelope` members. */
export type NativeResultHeader = Readonly<Omit<MechanicsResult, (typeof NATIVE_GUARDED_MEMBERS)[number]>>;

/** The bound inputs a native reading was read with. */
export type NativeBinding = Readonly<{
  /** The model text the verdict (standing) was read with: the solve's manifest model. */
  standingModelText: string;
  /** The invocation text the pressure-source standing was read with, when registered. */
  invocationText: string | null;
  /** The model text S was built with (the panels' model). */
  summaryModelText: string;
  /** The standing S was built with. */
  /** `readWithoutModel`: the standing was read without a model (a restored run), so the findings that
   * reading raises of itself are the reading's, not the result's (REQ-023). */
  standing: Readonly<{ eligible: boolean; findings: readonly string[]; readWithoutModel?: boolean }> | null;
}>;

/** Where a native handle's bytes came from (C1 slice 6). Only `fresh_job` is a native solve:
 * registration, capture, intake and fresh persistence are for it alone. A restored handle holds a
 * saved project's run or a recorded run reopened into native custody; it has historical standing
 * under its stored evidence and never becomes Current because it reads like a fresh handle. */
export type NativeOrigin = "fresh_job" | "restored_saved_run" | "restored_recorded_run";

/** Native custody of one result: a fresh solve's, or a restored stored run's. */
export type NativeCustody = Readonly<{
  /** The native handle: a solve job's id, or a restored result's (`restored-stored-result-<tag>-<n>`;
 * the issue tag is the issuing registry's, `SolveJobRegistry::issue_tag`). */
  jobId: string;
  origin: NativeOrigin;
  /** The held result's exact length in bytes (the job's status). */
  resultBytes: number;
  summary: ResultSummary;
  /** The header dispatch and the standing, read natively with `binding`. */
  verdict: ReaderDispatch;
  binding: NativeBinding;
  /** The pressure-source recovery facts (page 0, no case texts), for routes that carry them. */
  recovery: SourceRecovery | null;
  /** a restored run recorded before RT-A4: the registry table the native reopen read it
   * under and its native readers (S, row semantics, detail filter, navigator) read it under, held
   * with the handle (`stored_custody`, never a request's); null for every other result. */
  recordedTable?: ContractBinding | null;
  /** That run's recorded dispatch with no model (`recordedReaderDispatch(result, table)`), the route a
   * display surface classifies it under (`displayRoute`); display only, never a standing. */
  recordedVerdict?: ReaderDispatch | null;
  /** DEL-07-05 numerical health of a restored run: the standalone historical
   * standing `standaloneNumericalHealth` reads a reopened run's health with, for the result alone (no
   * model, no hold): under a recorded table the recorded dispatch's (`recordedResultStanding`), else
   * the bare verdict's (`numericalResultStanding` with no model). S's `numerical_health` was read with
   * these findings and `eligible: false` (so S admits no overlay or support state). Display only: it
   * never binds a standing (`binding.standing` stays null). Null for a solve, and for a retained
   * route, whose panel shows no health indicator (`routeHealth`). */
  historicalStanding?: Readonly<{ eligible: boolean; findings: readonly string[] }> | null;
  /** Release exit criterion 18: what a restored run's S says of its support-state confirmations.
   * `"read"`: S was read with the saved model for them (`support_confirmations` is the reader's
   * record, or null where none could be derived); `"no_nonlinear_support"`: the saved model is known
   * to have none, so no case has a line; `"not_read"`: the confirmation read was not made or failed,
   * or no model was available, so every case states that its record could not be read. Absent for a
   * solve, whose S is read with its own model. */
  supportConfirmations?: "read" | "no_nonlinear_support" | "not_read";
}>;

const NATIVE = Symbol("swbpipe.nativeResult");
export type NativeResult = NativeResultHeader & { readonly [NATIVE]: NativeCustody };

/** A full-row access on a native handle. */
export class NativeResultRowsGuarded extends Error {
  constructor(readonly member: string) {
    super(`${NATIVE_RESULT_ROWS_GUARDED}: a native result holds no ${member} in the webview; read it through S or a bounded native page.`);
    this.name = "NativeResultRowsGuarded";
  }
}

/** A value that is not a native handle: a full-row consumer's input type (with this, a
 * `NativeResult` does not compile as its argument, whatever members the consumer picks). */
export type NotNativeResult = { readonly [NATIVE]?: never };

export function isNativeResult(value: unknown): value is NativeResult {
  return !!value && typeof value === "object" && NATIVE in (value as object);
}
/** The custody of a native handle. */
export function nativeCustody(result: NativeResult): NativeCustody {
  return result[NATIVE];
}
/** The custody when `value` is a native handle, else null. */
export function nativeCustodyOf(value: unknown): NativeCustody | null {
  return isNativeResult(value) ? value[NATIVE] : null;
}
/** Whether a value is a fresh solve's native handle (never a restored one). */
export function isFreshNativeResult(value: unknown): value is NativeResult {
  return isNativeResult(value) && value[NATIVE].origin === "fresh_job";
}

/** Builds a handle from S and the readings. The envelope members come from S's header only. */
export function createNativeResult(custody: NativeCustody): NativeResult {
  const handle: Record<string | symbol, unknown> = {};
  for (const [key, value] of Object.entries(custody.summary.header.envelope)) handle[key] = value;
  for (const member of NATIVE_GUARDED_MEMBERS) {
    Object.defineProperty(handle, member, { enumerable: true, get() { throw new NativeResultRowsGuarded(member); } });
  }
  Object.defineProperty(handle, "toJSON", { enumerable: false, value() { throw new NativeResultRowsGuarded("serializable envelope"); } });
  Object.defineProperty(handle, NATIVE, { enumerable: false, value: custody });
  return Object.freeze(handle) as unknown as NativeResult;
}

/* -------------------------------------------------------------------------- *
 * The diagnostics presentation facts (RT-A3 §4 on a native handle)
 * -------------------------------------------------------------------------- */

/** S's header member carrying the diagnostics presentation facts (Rust `diagnostics_presentation`). */
export const DIAGNOSTICS_PRESENTATION_MEMBER = "diagnostics_presentation";
/** What the Diagnostics list and explanation classify a native result's diagnostics with
 * (`suppliedDiagnostics.ts` `presentedResultDiagnostics`): Rust's source-only facts of the held
 * bytes, each defined as its whole-value helper on the same bytes (Rust `diagnostics_presentation`
 * module docs): the population (`documentCombinationIdentities`), the route reader's acceptance of
 * the source alone (`rosterCheckedByReader`) and the registered retained reader's attestation
 * (`certificateAttestedByRetainedReader`, false for every native snapshot). */
export type NativeDiagnosticsPresentation = Readonly<{
  combinations: ReadonlySet<string>;
  rosterChecked: boolean;
  certificateAttested: boolean;
}>;

const PRESENTATION_KEYS = ["version", "binding", "combination_identities", "roster_checked", "certificate_attested"];
const PRESENTATION_BINDING_KEYS = ["result_bytes", "source_sha256", "route", "reader_table", "recorded_table"];
const presentationTable = (value: unknown): ContractBinding | null | undefined => {
  if (value === null) return null;
  if (!plain(value) || Object.keys(value).length !== 2 || typeof value.id !== "string" || typeof value.sha256 !== "string" || !/^[a-f0-9]{64}$/.test(value.sha256)) return undefined;
  return { id: value.id, sha256: value.sha256 };
};
/** A decoded table (`undefined`: malformed) equal to the handle's own (null: none). */
const sameTable = (decoded: ContractBinding | null | undefined, own: ContractBinding | null): boolean =>
  decoded !== undefined && (decoded === null || own === null ? decoded === own : decoded.id === own.id && decoded.sha256 === own.sha256);

/** Strict Unicode scalar-value (code point) order: Rust's `String` order, its UTF-8 bytes, in which
 * `diagnostics_presentation` sorts the population. JavaScript's `<` compares UTF-16 code units and
 * disagrees for a supplementary-plane character against U+E000..U+FFFF (review of #143), so it is
 * not used. Equal strings are not less, so a duplicate is refused. */
export function codePointLess(a: string, b: string): boolean {
  const left = a[Symbol.iterator](), right = b[Symbol.iterator]();
  for (;;) {
    const x = left.next(), y = right.next();
    if (x.done || y.done) return Boolean(x.done) && !y.done;
    const cx = x.value.codePointAt(0)!, cy = y.value.codePointAt(0)!;
    if (cx !== cy) return cx < cy;
  }
}

/** The diagnostics presentation facts of a native handle, or null (fail closed: the classifier then
 * quotes every message) when they are missing, malformed or not this handle's: a disposed custody,
 * or a binding (the held bytes' length, the route and its table, the recorded table the handle
 * holds) other than the handle's own native readings. Never read from a request, the envelope's
 * claims, route metadata or a diagnostic's wording; never from the guarded row members. */
export function nativeDiagnosticsPresentation(result: NativeResult): NativeDiagnosticsPresentation | null {
  const custody = result[NATIVE];
  if (!isNativeJobLive(custody.jobId)) return null;
  const facts = (custody.summary.header as Record<string, unknown>)[DIAGNOSTICS_PRESENTATION_MEMBER];
  const exact = (value: Record<string, unknown>, keys: readonly string[]) => Object.keys(value).length === keys.length && keys.every((key) => Object.prototype.hasOwnProperty.call(value, key));
  if (!plain(facts) || !exact(facts, PRESENTATION_KEYS) || facts.version !== 1) return null;
  const binding = facts.binding, ids = facts.combination_identities;
  if (!plain(binding) || !exact(binding, PRESENTATION_BINDING_KEYS)) return null;
  if (typeof facts.roster_checked !== "boolean" || typeof facts.certificate_attested !== "boolean") return null;
  if (!Array.isArray(ids) || !ids.every((id, i) => typeof id === "string" && id !== "" && (i === 0 || codePointLess(ids[i - 1] as string, id)))) return null;
  // The route reader's acceptance is read only for a population, and never on a retained successor,
  // whose certificate attestation it excludes.
  if ((facts.roster_checked && ids.length === 0) || (facts.roster_checked && facts.certificate_attested)) return null;
  const readerTable = presentationTable(binding.reader_table), recordedTable = presentationTable(binding.recorded_table);
  if (binding.result_bytes !== custody.resultBytes || typeof binding.source_sha256 !== "string" || !/^[a-f0-9]{64}$/.test(binding.source_sha256)) return null;
  if (binding.route !== custody.verdict.route || !sameTable(readerTable, custody.verdict.binding ?? null) || !sameTable(recordedTable, custody.recordedTable ?? null)) return null;
  return Object.freeze({ combinations: new Set(ids as string[]), rosterChecked: facts.roster_checked, certificateAttested: facts.certificate_attested });
}

/* -------------------------------------------------------------------------- *
 * Transport
 * -------------------------------------------------------------------------- */

/** The native result commands that take a raw-body ingress. */
export type NativeResultCommand =
  | typeof NATIVE_VERDICT_COMMAND
  | typeof NATIVE_SUMMARY_COMMAND
  | typeof ANALYSIS_RUN_PREVIEW_COMMAND
  | ResultDetailCommand;
/** Sends a native result command's arguments; returns what Tauri delivers. `options.act`: read for the person's own
 * press (a held group's Export CSV), not for a view's showing (DEL-07-07, round one's S2). */
export type NativeResultInvoke = (command: NativeResultCommand, args: Record<string, unknown>, options?: { act?: true }) => Promise<unknown>;

/** The production transport: the raw-body ingress (`nativeIngress.ts`). */
export const tauriNativeResultInvoke: NativeResultInvoke = (command, args, options = {}) => invokeWithIngress<unknown>(command as NativeIngressCommand, args, options);

let transport: NativeResultInvoke = tauriNativeResultInvoke;
/** Test support: the transport the access layer uses. */
export function setNativeResultTransportForTests(next: NativeResultInvoke | null): void {
  transport = next ?? tauriNativeResultInvoke;
}
function send(command: NativeResultCommand, args: Record<string, unknown>, options: { act?: true } = {}): Promise<unknown> {
  return transport(command, args, options);
}
/** The byte-response commands' adapter: an ArrayBuffer or a typed array, never text. */
const bytesInvokeAs = (options: { act?: true }) => (command: NativeResultCommand, args: Record<string, unknown>) => send(command, args, options).then((delivered) => {
  if (delivered instanceof ArrayBuffer || ArrayBuffer.isView(delivered)) return delivered as ArrayBuffer | Uint8Array;
  if (Object.prototype.toString.call(delivered) === "[object ArrayBuffer]") return delivered as ArrayBuffer;
  if (typeof delivered === "string") return delivered;
  throw new Error(`NATIVE-RESULT-RESPONSE-KIND: ${command} delivered a ${delivered === null ? "null" : typeof delivered}, not bytes`);
});
const bytesInvoke = bytesInvokeAs({});

/* -------------------------------------------------------------------------- *
 * The verdict (a parsed JSON value through Tauri)
 * -------------------------------------------------------------------------- */

function plain(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === "object" && !Array.isArray(value) && !(value instanceof ArrayBuffer) && !ArrayBuffer.isView(value);
}
function freeze<T>(value: T): T {
  if (value && typeof value === "object") {
    for (const item of Object.values(value)) freeze(item);
    Object.freeze(value);
  }
  return value;
}
function malformed(reason: string): never {
  throw new Error(`${NATIVE_VERDICT_MALFORMED}: ${reason}`);
}

/** Reads the verdict command's delivery: Tauri delivers its JSON body already parsed, so an object
 * with the dispatch's members. A string or bytes is not the command's delivery and is refused. */
export function decodeNativeVerdict(delivered: unknown): ReaderDispatch {
  if (!plain(delivered)) malformed(`the delivery is ${typeof delivered === "string" ? "text" : delivered === null ? "null" : "not an object"}, not the parsed dispatch`);
  const standing = delivered.standing;
  if (typeof delivered.ok !== "boolean" || typeof delivered.route !== "string" || !plain(standing)) malformed("not a dispatch outcome");
  if (typeof standing.eligible !== "boolean" || !Array.isArray(standing.findings)) malformed("the standing is not readable");
  return freeze(delivered as unknown as ReaderDispatch);
}

/** Reads a reader validation delivery (`reader` given): `{ok, ...}` as `readerValidate`'s outcome. */
export function decodeNativeValidation(delivered: unknown): { ok: true; eligible?: boolean; findings?: string[] } | { ok: false; error: { code: string; detail: string | null } } {
  if (!plain(delivered) || typeof delivered.ok !== "boolean") malformed("not a reader validation outcome");
  if (delivered.ok === false && !(plain(delivered.error) && typeof delivered.error.code === "string")) malformed("a refusal without a code");
  return freeze(delivered as Json);
}

/** A route/table reading only; it is neither a result nor a numerical verdict. */
export type NativeRouteHeader = Readonly<{
  document_kind: "swbpipe.desktop.result_route_header"; version: 1; job_id: string;
  header_status: "recognized" | "refused"; route: SourceContract;
  binding: Readonly<{id:string;sha256:string}> | null;
  refusal: Readonly<{code:string;detail:string|null}> | null;
}>;
const ROUTE_HEADER_KEYS = ["document_kind", "version", "job_id", "header_status", "route", "binding", "refusal"];
const routeIdentities: Readonly<Record<string, readonly string[]>> = {
  pressure: [PRESSURE_CONTRACT_ID], pressure_source: [PRESSURE_SOURCE_CONTRACT_ID],
  preview_physics: PREVIEW_PHYSICS_CONTRACT_IDS,
  retained_preview_physics: [PREVIEW_PHYSICS_RETAINED_CONTRACT_ID], retained_physics: [PHYSICS_RETAINED_CONTRACT_ID]
};
export function decodeNativeRouteHeader(delivered: unknown, jobId: string): NativeRouteHeader {
  const exact = (value: Record<string, unknown>, keys: readonly string[]) => Object.keys(value).length === keys.length && Object.keys(value).every(key => keys.includes(key));
  if (!plain(delivered) || !exact(delivered, ROUTE_HEADER_KEYS) || delivered.document_kind !== "swbpipe.desktop.result_route_header" || delivered.version !== 1 || delivered.job_id !== jobId) malformed("not this job's distinct route header");
  if (delivered.header_status === "recognized") {
    const binding = delivered.binding;
    if (typeof delivered.route !== "string" || !Object.prototype.hasOwnProperty.call(routeIdentities, delivered.route) || !plain(binding) || !exact(binding,["id","sha256"]) || typeof binding.id !== "string" || !routeIdentities[delivered.route].includes(binding.id) || typeof binding.sha256 !== "string" || !/^[a-f0-9]{64}$/.test(binding.sha256) || delivered.refusal !== null) malformed("inconsistent recognized route/binding");
  } else if (delivered.header_status === "refused") {
    const error = delivered.refusal;
    if (delivered.route !== "unsupported" || delivered.binding !== null || !plain(error) || !exact(error,["code","detail"]) || typeof error.code !== "string" || !error.code || !(error.detail === null || typeof error.detail === "string")) malformed("inconsistent refused route header");
  } else malformed("unknown route-header status");
  return freeze(delivered as unknown as NativeRouteHeader);
}
/** Exact binding agreement with the compulsory full reading, before a handle
 * can be published. A syntactically valid digest in metadata is not a proof. */
export function requireRouteHeaderAgreement(header: NativeRouteHeader, verdict: ReaderDispatch): void {
  const bindingMatches = header.binding === null ? verdict.binding === null : plain(verdict.binding) && header.binding.id === verdict.binding.id && header.binding.sha256 === verdict.binding.sha256;
  const refusalMatches = header.refusal === null ? verdict.error === null : plain(verdict.error) && header.refusal.code === verdict.error.code && header.refusal.detail === verdict.error.detail;
  if (header.route !== verdict.route || (header.header_status === "recognized") !== verdict.ok || !bindingMatches || !refusalMatches) malformed("route header differs from the compulsory full verdict");
}

export type VerdictRequest = Readonly<{ modelText?: string | null; invocationText?: string | null; reader?: ReaderName | null }>;

/** DEL-08-01 REQ-024, "Package and user release": the report's frame statements for a held
 * result, as the native host gives them (the verdict command's `report_frame_statements`
 * operation): the renderer's own lines for the result's standing record, each a line, in
 * the frame's order. The webview composes none of them. */
export type NativeFrameStatements = Readonly<{
  document_kind: "swbpipe.desktop.report_frame_statements"; version: 1; job_id: string;
  frame_statements: readonly string[];
}>;
const FRAME_STATEMENTS_KEYS = ["document_kind", "version", "job_id", "frame_statements"];
export function decodeNativeFrameStatements(delivered: unknown, jobId: string): NativeFrameStatements {
  const keys = plain(delivered) ? Object.keys(delivered) : [];
  if (!plain(delivered) || keys.length !== FRAME_STATEMENTS_KEYS.length || !keys.every((key) => FRAME_STATEMENTS_KEYS.includes(key))
    || delivered.document_kind !== "swbpipe.desktop.report_frame_statements" || delivered.version !== 1 || delivered.job_id !== jobId
    || !Array.isArray(delivered.frame_statements) || !delivered.frame_statements.every((line) => typeof line === "string" && line.length > 0)) {
    malformed("not this job's report frame statements");
  }
  return freeze({ ...(delivered as unknown as NativeFrameStatements), frame_statements: freeze([...(delivered.frame_statements as string[])]) });
}
/** The held result's frame statements, read natively with the standing's bound texts, cached
 * by them. A refusal (`REPORT-FRAME-STATEMENTS-UNAVAILABLE: ...`) is thrown and not kept.
 * `options.act`: read for the person's own press (DEL-07-07), as `send`'s other marked reads. */
export function readNativeFrameStatements(jobId: string, request: Readonly<{ modelText: string; invocationText: string | null }>, options: { act?: true } = {}): Promise<NativeFrameStatements> {
  return cached(jobId, keyOf("report_frame_statements", request.modelText, request.invocationText), async () => {
    const delivered = decodeNativeFrameStatements(await send(NATIVE_VERDICT_COMMAND, {
      jobId,
      operation: "report_frame_statements",
      modelJson: request.modelText,
      ...(request.invocationText != null ? { invocationJson: request.invocationText } : {})
    }, options), jobId);
    live(jobId); // A late reply cannot resurrect disposed custody.
    return delivered;
  });
}

/* -------------------------------------------------------------------------- *
 * Per-job caches, bound by exact inputs, dropped on disposal
 * -------------------------------------------------------------------------- */

type JobEntries = { disposed: boolean; readings: Map<string, Promise<unknown>>; fullCopy: Promise<MechanicsResult> | null };
const jobs = new Map<string, JobEntries>();
function entries(jobId: string): JobEntries {
  let job = jobs.get(jobId);
  if (!job) {
    job = { disposed: false, readings: new Map(), fullCopy: null };
    jobs.set(jobId, job);
  }
  return job;
}
function live(jobId: string): JobEntries {
  const job = entries(jobId);
  if (job.disposed) throw new Error(`${NATIVE_RESULT_DISPOSED}: ${jobId}'s native custody has ended.`);
  return job;
}
function cached<T>(jobId: string, key: string, read: () => Promise<T>): Promise<T> {
  const job = live(jobId);
  const existing = job.readings.get(key);
  if (existing) return existing as Promise<T>;
  const pending = read().catch((error) => {
    // A refusal is not kept: a later request reads afresh (memory may permit it then).
    if (job.readings.get(key) === pending) job.readings.delete(key);
    throw error;
  });
  job.readings.set(key, pending);
  return pending;
}
const keyOf = (...parts: readonly (string | null | undefined)[]) => parts.map((part) => part ?? "\u0001").join("\u0000");

/** Whether the job's native custody is still held by this webview (no disposal seen). */
export function isNativeJobLive(jobId: string): boolean {
  return !jobs.get(jobId)?.disposed;
}
/** Marks the job disposed and drops every reading; a later reply is discarded by its caller. */
export function forgetNativeJob(jobId: string): void {
  const job = entries(jobId);
  job.disposed = true;
  job.readings.clear();
  job.fullCopy = null;
}
/** Test support: forget every job. */
export function resetNativeResultsForTests(): void {
  jobs.clear();
}

/** Metadata-only cache, never shared with dispatch or reader validation. */
export function readNativeRouteHeader(jobId: string): Promise<NativeRouteHeader> {
  return cached(jobId, keyOf("route_header"), async () => {
    const header = decodeNativeRouteHeader(await send(NATIVE_VERDICT_COMMAND, {jobId, operation:"route_header"}), jobId);
    live(jobId); // A late metadata reply cannot resurrect disposed custody.
    return header;
  });
}

/** The verdict (dispatch, or one reader's validation with `reader`), cached by its exact inputs. */
export function readNativeVerdict(jobId: string, request: VerdictRequest): Promise<ReaderDispatch> {
  if (request.reader) throw new Error("readNativeVerdict: use readNativeValidation for a reader");
  return cached(jobId, keyOf("dispatch", request.modelText, request.invocationText), async () =>
    decodeNativeVerdict(await send(NATIVE_VERDICT_COMMAND, {
      jobId,
      ...(request.modelText != null ? { modelJson: request.modelText } : {}),
      ...(request.invocationText != null ? { invocationJson: request.invocationText } : {})
    })));
}
export function readNativeValidation(jobId: string, reader: ReaderName, request: Omit<VerdictRequest, "reader">) {
  return cached(jobId, keyOf("validate", reader, request.modelText, request.invocationText), async () =>
    decodeNativeValidation(await send(NATIVE_VERDICT_COMMAND, {
      jobId,
      reader,
      ...(request.modelText != null ? { modelJson: request.modelText } : {}),
      ...(request.invocationText != null ? { invocationJson: request.invocationText } : {})
    })));
}

/** S for the model text and standing, cached by both (`null`: no standing). `modelUse`
 * "confirmations" (a restored run, release exit criterion 18): the model is read for S's support-state
 * confirmations only, and every table is read with no model. */
export function readNativeSummary(jobId: string, modelText: string, standing: NativeBinding["standing"], modelUse?: "confirmations"): Promise<ResultSummary> {
  const standingArg = standing ? { eligible: standing.eligible, findings: [...standing.findings], ...(standing.readWithoutModel ? { withoutModel: true } : {}) } : null;
  return cached(jobId, keyOf("summary", modelText, JSON.stringify(standingArg), modelUse ?? null), async () => {
    const delivered = await bytesInvoke(NATIVE_SUMMARY_COMMAND, { jobId, modelJson: modelText, standing: standingArg, ...(modelUse ? { modelUse } : {}) });
    if (typeof delivered === "string") throw new Error("RESULT-SUMMARY-MALFORMED: a text response where bytes were expected");
    return decodeResultSummary(delivered);
  });
}

/** The native analysis-run preview (no record tree in the webview), cached by its inputs. */
export function readNativeRunPreview(
  jobId: string,
  inputs: Parameters<typeof readAnalysisRunPreview>[2]
): Promise<AnalysisRunPreview> {
  const key = keyOf("preview", inputs.inputManifest.manifest_sha256, inputs.inputManifest.canonical_bytes, inputs.ruleCheckAggregate ?? null, JSON.stringify(inputs.rulePackExclusions ?? []));
  return cached(jobId, key, () => readAnalysisRunPreview(bytesInvoke as never, jobId, inputs));
}

/* -------------------------------------------------------------------------- *
 * Bounded pages (C1 surfaces)
 * -------------------------------------------------------------------------- */

/** A native query the host refused for its arguments (for example a lone surrogate in a search,
 * which serde refuses as `INGRESS-ARGS-INVALID`): shown as a typed refusal, never as no rows. */
export class NativeQueryRefused extends Error {
  constructor(readonly code: string, message: string) {
    super(message);
    this.name = "NativeQueryRefused";
  }
}
function refusalOf(error: unknown): unknown {
  const read = nativeInvokeError(error);
  const text = read instanceof Error ? read.message : typeof read === "string" ? read : null;
  if (text) {
    const match = /(?:INVALID_REQUEST: )?([A-Z][A-Z0-9-]+(?:-[A-Z0-9]+)*):/.exec(text);
    if (match && (match[1] === "INGRESS-ARGS-INVALID" || match[1].startsWith("RESULT-DETAIL-"))) return new NativeQueryRefused(match[1], text);
  }
  return read;
}
async function page<T>(jobId: string, read: () => Promise<T>): Promise<T> {
  live(jobId);
  let delivered: T;
  try {
    delivered = await read();
  } catch (error) {
    // A refusal for a handle whose custody ended meanwhile is the disposal, not the reply.
    live(jobId);
    throw refusalOf(error);
  }
  // A reply for a handle whose custody ended meanwhile is neither returned nor kept.
  live(jobId);
  return delivered;
}
const detailInvoke = bytesInvoke as unknown as Parameters<typeof queryResultRows>[0];
/** The same reads for the person's own press (DEL-07-07, round one's S2). */
const personDetailInvoke = bytesInvokeAs({ act: true }) as unknown as Parameters<typeof queryResultRows>[0];

export function queryNativeRows(result: NativeResult, filter: DetailFilter, offset: number, limit: number, sort: ResultSortOrder = "publication", locate: number | null = null): Promise<RowsPage> {
  const { jobId } = nativeCustody(result);
  return page(jobId, () => queryResultRows(detailInvoke, jobId, filter, offset, limit, sort, locate));
}
export function lookupNativeRows(result: NativeResult, request: LookupRequest, options: { act?: true } = {}): Promise<Lookup> {
  const { jobId } = nativeCustody(result);
  return page(jobId, () => lookupResultRows(options.act ? personDetailInvoke : detailInvoke, jobId, request));
}
export function readNativeRowSemantics(result: NativeResult, ordinals: readonly number[], options: { act?: true } = {}): Promise<readonly RowSemanticsOutcome[]> {
  const { jobId } = nativeCustody(result);
  return page(jobId, () => readResultRowSemantics(options.act ? personDetailInvoke : detailInvoke, jobId, ordinals));
}
/** The results navigator's entity axis under `filter` (the panel's filters without its selected
 * entity), with `probe`'s admission and position when an ordinal is given. */
export function queryNativeNavigator(result: NativeResult, filter: DetailFilter, probe: number | null = null): Promise<NavigatorAxisRead> {
  const { jobId } = nativeCustody(result);
  return page(jobId, () => queryResultNavigator(detailInvoke, jobId, filter, probe));
}
export function queryNativeRecovery(jobId: string, offset: number, limit: number, raw = false): Promise<SourceRecovery> {
  return page(jobId, () => queryResultSourceRecovery(detailInvoke, jobId, offset, limit, raw));
}
/** The id of the row at each ordinal, by bounded lookup (pages of at most 1,000 keys). `options.act`: looked up for
 * the person's own press (the Stress and ratio table's Export CSV), not a view's showing (DEL-07-07, PR 689 round two). */
export async function nativeIdsOf(result: NativeResult, ordinals: readonly number[], options: { act?: true } = {}): Promise<Map<number, string>> {
  const ids = new Map<number, string>();
  const unique = [...new Set(ordinals)];
  for (let i = 0; i < unique.length; i += 1000) {
    const keys = unique.slice(i, i + 1000);
    const found = await lookupNativeRows(result, { ordinals: keys, match: "first" }, options);
    found.ordinals.forEach((row, at) => {
      if (row) ids.set(keys[at], row.row.id);
    });
  }
  return ids;
}

/* -------------------------------------------------------------------------- *
 * C2's bounded full copy
 * -------------------------------------------------------------------------- */

/** A C2 consumer's full copy refused for its size (`RESULT-DETAIL-WEBVIEW-LIMIT`). */
export class FullResultRefused extends Error {
  constructor(readonly code: string, readonly resultBytes: number | null, readonly limitBytes: number | null, readonly nativeMessage: string, readonly payloadKind: "result" | "record" = "result") {
    super(nativeMessage);
    this.name = "FullResultRefused";
  }
}

const MIB = 1024 * 1024;
/** A size as a person reads it: MiB to two places with trailing zeros dropped, GiB from 1024 MiB. */
function size(bytes: number): string {
  const mib = bytes / MIB;
  return mib >= 1024 ? `${(mib / 1024).toFixed(2).replace(/\.?0+$/, "")} GiB` : `${mib.toFixed(2).replace(/\.?0+$/, "")} MiB`;
}

/** A size refusal in a person's words, part by part; each part is true alone. */
export type FullResultRefusalWords = Readonly<{
  /** Always shown: what is too large for what, and the two sizes. */
  fact: string;
  /** At a gate, after the fact: what can still be read. */
  stillWorks: string;
  /** At a gate, last: what to do to use the feature. */
  advice: string;
  /** Behind Details and in outcome records: the code and the exact sizes in bytes. */
  details: string;
  /** The fact as the output strip reads it after its outcome words (lower case, "it" for the feature). */
  reading: string;
}>;

/** The words for a C2 consumer's size refusal. `feature` is the noun phrase the caller names
 * ("the report package", "the rendered report", "comparisons", …), read as "too large for {feature}". */
export function fullResultRefusalWords(refusal: FullResultRefused, feature: string): FullResultRefusalWords {
  const subject = refusal.payloadKind === "record" ? "run record" : "result";
  const known = refusal.resultBytes !== null && refusal.limitBytes !== null;
  const bytes = refusal.resultBytes === null ? "of unknown size" : `${refusal.resultBytes} bytes`;
  const limit = refusal.limitBytes === null ? "not known" : `${refusal.limitBytes} bytes`;
  // A size that rounds to the limit's own figure reads "just over" it, so the line is not "64 MiB … 64 MiB".
  const most = known ? size(refusal.limitBytes!) : "";
  const shown = known ? (refusal.resultBytes! > refusal.limitBytes! && size(refusal.resultBytes!) === most ? `just over ${most}` : size(refusal.resultBytes!)) : "";
  return Object.freeze({
    fact: known
      ? `This ${subject} is too large for ${feature}: ${shown}, and the most it can take is ${most}.`
      : `This ${subject} is too large for ${feature}.`,
    stillWorks: "The results can still be read: the summary, the tables and the model view.",
    advice: `To use ${feature} for this model, solve fewer load cases at a time: remove the cases and combinations this review does not need, or solve them in groups, each in its own copy of the model (File > Save Model Document…), or split the model into parts.`,
    details: `${refusal.code}: ${subject} ${bytes}; limit ${limit}.`,
    reading: known
      ? `this ${subject} is too large for it (${shown}; the most it can take is ${most})`
      : `this ${subject} is too large for it`
  });
}

/** A gate's refusal as one text: the fact, what still works and what to do (parts 1 to 3). */
export function describeFullResultRefused(refusal: FullResultRefused, feature: string): string {
  const words = fullResultRefusalWords(refusal, feature);
  return `${words.fact} ${words.stillWorks} ${words.advice}`;
}

/** Parses the native refusal text `RESULT-DETAIL-WEBVIEW-LIMIT (result_bytes=…, limit_bytes=…): …`. */
export function parseFullResultRefusal(error: unknown): FullResultRefused | null {
  const read = nativeInvokeError(error);
  const text = read instanceof Error ? read.message : typeof read === "string" ? read : "";
  const match = /RESULT-DETAIL-WEBVIEW-LIMIT \(result_bytes=(\d+), limit_bytes=(\d+)\)/.exec(text);
  if (!match) return null;
  return new FullResultRefused(RESULT_DETAIL_WEBVIEW_LIMIT, Number(match[1]), Number(match[2]), text.replace(/^INVALID_REQUEST: /, ""));
}

/** Reads the delivered bytes of a full copy into text. */
function copyText(delivered: unknown): string {
  let bytes: Uint8Array;
  if (Object.prototype.toString.call(delivered) === "[object ArrayBuffer]") bytes = new Uint8Array(delivered as ArrayBuffer);
  else if (ArrayBuffer.isView(delivered)) bytes = new Uint8Array(delivered.buffer, delivered.byteOffset, delivered.byteLength);
  else throw new Error("RESULT-DETAIL-FULL-COPY-KIND: the full copy is delivered as bytes");
  return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
}

/** The full-copy transport (a plain command with a small JSON argument; the response is bytes). */
export type FullCopyInvoke = (command: typeof NATIVE_FULL_COPY_COMMAND | typeof NATIVE_FULL_COPY_RELEASE_COMMAND, args: { jobId: string }) => Promise<unknown>;
let fullCopyTransport: FullCopyInvoke = (command, args) => invoke<unknown>(command, args);
export function setFullCopyTransportForTests(next: FullCopyInvoke | null): void {
  fullCopyTransport = next ?? ((command, args) => invoke<unknown>(command, args));
}

/** C2 only (reports, comparisons, derivative exports, handoffs; not rule checks, which read the
 * held result natively by handle): the full result,
 * copied once per job at or under 64 MiB and registered by `register` (the legacy reader path on
 * the exact copied bytes). Above the limit, rejects with `FullResultRefused`. The copy's custody
 * lease is released with the job's disposal, or at once when the delivered copy is not kept. */
export function loadFullResult(result: NativeResult, register: (text: string) => Promise<MechanicsResult>): Promise<MechanicsResult> {
  const { jobId } = nativeCustody(result);
  const job = live(jobId);
  if (job.fullCopy) return job.fullCopy;
  const pending = (async () => {
    let delivered: unknown;
    try {
      delivered = await fullCopyTransport(NATIVE_FULL_COPY_COMMAND, { jobId });
    } catch (error) {
      throw parseFullResultRefusal(error) ?? nativeInvokeError(error);
    }
    if (job.disposed) throw new Error(`${NATIVE_RESULT_DISPOSED}: ${jobId}'s native custody ended while its full copy was read.`);
    try {
      return await register(copyText(delivered));
    } catch (error) {
      // The delivered copy is not kept (unreadable, or its registration refused): its custody lease
      // is released natively, so a later request can copy again rather than meet
      // `RESULT-DETAIL-FULL-COPY-HELD` for a copy the webview no longer holds.
      if (!job.disposed) await fullCopyTransport(NATIVE_FULL_COPY_RELEASE_COMMAND, { jobId }).catch(() => undefined);
      throw error;
    }
  })();
  job.fullCopy = pending;
  pending.catch(() => {
    if (job.fullCopy === pending) job.fullCopy = null;
  });
  return pending;
}
/** The C2 full copy already loaded for this handle, without loading it. */
export function loadedFullResult(result: NativeResult): Promise<MechanicsResult> | null {
  return jobs.get(nativeCustody(result).jobId)?.fullCopy ?? null;
}

/* -------------------------------------------------------------------------- *
 * The native analysis-run record (its preview header)
 * -------------------------------------------------------------------------- */

const NATIVE_RUN = Symbol("swbpipe.nativeAnalysisRun");
type RowScaleRunMember = "diagnostics" | "result_refs" | "contract_evidence" | "source_block_recovery" | "retained_precision";
/** The record the session holds for a native result: the preview's record header (every member
 * but the row-scale ones), branded. Its row-scale members are not in the type, and at run time
 * reading them, `JSON.stringify` or `structuredClone` throws `NATIVE-RESULT-ROWS-GUARDED`; the full
 * record stays native, for Record Run and Save Project. */
export type NativeAnalysisRun = Readonly<Omit<AnalysisRunEnvelope, "analysis_run">> & {
  readonly analysis_run: Readonly<Omit<AnalysisRunEnvelope["analysis_run"], RowScaleRunMember>>;
  readonly [NATIVE_RUN]: AnalysisRunPreview;
};

export function isNativeAnalysisRun(value: unknown): value is NativeAnalysisRun {
  return !!value && typeof value === "object" && NATIVE_RUN in (value as object);
}
/** The native preview a native record was made from. */
export function nativeRunPreview(run: NativeAnalysisRun): AnalysisRunPreview {
  return run[NATIVE_RUN];
}
/** The record header of a native preview, branded and guarded. */
export function createNativeAnalysisRun(preview: AnalysisRunPreview): NativeAnalysisRun {
  const run: Record<string | symbol, unknown> = { ...preview.record.analysis_run };
  for (const member of ["diagnostics", "result_refs", "contract_evidence", "source_block_recovery", "retained_precision"] as const) {
    Object.defineProperty(run, member, { enumerable: true, get() { throw new NativeResultRowsGuarded(`analysis_run.${member}`); } });
  }
  const record: Record<string | symbol, unknown> = { ...preview.record, analysis_run: Object.freeze(run) };
  Object.defineProperty(record, "toJSON", { enumerable: false, value() { throw new NativeResultRowsGuarded("serializable analysis-run record"); } });
  Object.defineProperty(record, NATIVE_RUN, { enumerable: false, value: preview });
  return Object.freeze(record) as unknown as NativeAnalysisRun;
}

/** The session's result: a full result in the webview (historical, browser reference, legacy) or a
 * native handle (a fresh desktop solve). */
export type SessionResult = MechanicsResult | NativeResult;
/** The session's record: the full record, or a native result's record header. */
export type SessionAnalysisRun = AnalysisRunEnvelope | NativeAnalysisRun;

/** The result's row count: S's for a native handle, else its rows'. */
export function resultRowCount(result: SessionResult): number {
  return isNativeResult(result) ? result[NATIVE].summary.header.row_count : result.results.length;
}
/** The result's distinct units in first-seen order: S's for a native handle, else its rows'. */
export function resultUnits(result: SessionResult): string[] {
  return isNativeResult(result) ? result[NATIVE].summary.header.units.map((unit) => unit as string) : [...new Set(result.results.map((row) => row.unit))];
}
/** The record's result value checksums: a native record's ResultRef count (the v0.3 record writes
 * exactly one `result_row` checksum per ResultRef, `analysis_run_v03_build::write_result_ref`),
 * else the full record's hash refs. */
export function runResultHashCount(run: SessionAnalysisRun | null | undefined): number {
  if (!run) return 0;
  if (isNativeAnalysisRun(run)) return run[NATIVE_RUN].result_ref_count;
  return run.analysis_run.result_refs.reduce((count, item) => count + item.hash_refs.length, 0);
}

/* -------------------------------------------------------------------------- *
 * Internal row keys and the viewport's rows
 * -------------------------------------------------------------------------- */

const ROW_KEY_PREFIX = "⁠native-row:";
/** An internal render key for a native row (its ordinal in `results`). Never a published result
 * id: a surface that names a row resolves it by bounded lookup (`resolveNativeRowKey`). */
export function nativeRowKey(ordinal: number): string {
  return `${ROW_KEY_PREFIX}${ordinal}`;
}
/** The ordinal an internal row key names, or null for any other text (a real result id). */
export function nativeRowOrdinal(key: string | null | undefined): number | null {
  if (typeof key !== "string" || !key.startsWith(ROW_KEY_PREFIX)) return null;
  const ordinal = Number(key.slice(ROW_KEY_PREFIX.length));
  return Number.isSafeInteger(ordinal) && ordinal >= 0 ? ordinal : null;
}
/** A row key's published result id: itself unless it is an internal native key, which is looked up. */
export async function resolveNativeRowKey(result: SessionResult | null, key: string): Promise<string | null> {
  const ordinal = nativeRowOrdinal(key);
  if (ordinal === null) return key;
  if (!result || !isNativeResult(result)) return null;
  return (await nativeIdsOf(result, [ordinal])).get(ordinal) ?? null;
}

/** What the viewport's overlay builders read: a full result as it is, or, for a native result,
 * S's envelope members with S's display rows (internal row keys as their ids) and the full row
 * count (`stated_row_count`). The overlays over it equal the overlays over the full rows
 * (`resultSummaryParity.test.ts`); it is the overlay builders' input only, never a session result. */
export type OverlaySource = MechanicsResult & { readonly stated_row_count?: number };
const overlaySources = new WeakMap<object, OverlaySource>();
export function overlaySourceOf(result: SessionResult | null | undefined): OverlaySource | null {
  if (!result) return null;
  if (!isNativeResult(result)) return result;
  const cached = overlaySources.get(result);
  if (cached) return cached;
  const { summary } = result[NATIVE];
  const source = Object.freeze({ ...summary.header.envelope, results: summaryDisplayRows(summary, nativeRowKey), stated_row_count: summary.header.row_count }) as unknown as OverlaySource;
  overlaySources.set(result, source);
  return source;
}

const modelTexts = new WeakMap<object, string>();
/** S of a native result when it was built with this model's text (the panels' model); null for a
 * full result, or when the model differs (an edited model clears its result; a summary for
 * another model text is never shown as this model's). */
export function boundSummary(result: SessionResult | null | undefined, model: object | null | undefined): ResultSummary | null {
  if (!result || !isNativeResult(result) || !model) return null;
  let text = modelTexts.get(model);
  if (text === undefined) {
    try { text = jsonTextKeepingNegativeZero(model); } catch { return null; }
    modelTexts.set(model, text);
  }
  return text === result[NATIVE].binding.summaryModelText ? result[NATIVE].summary : null;
}
/** A copy of `value` with every internal native row key replaced by its published id (`ids`),
 * for a surface that writes ids (CSV). Keys without an id become empty. */
export function withPublishedIds<T>(value: T, ids: ReadonlyMap<number, string>): T {
  const visit = (item: unknown): unknown => {
    if (typeof item === "string") { const ordinal = nativeRowOrdinal(item); return ordinal === null ? item : ids.get(ordinal) ?? ""; }
    if (Array.isArray(item)) return item.map(visit);
    if (item && typeof item === "object") return Object.fromEntries(Object.entries(item).map(([key, child]) => [key, visit(child)]));
    return item;
  };
  return visit(value) as T;
}
/** Every internal native row key inside `value`, as ordinals. */
export function nativeOrdinalsIn(value: unknown): number[] {
  const found = new Set<number>();
  const visit = (item: unknown) => {
    if (typeof item === "string") { const ordinal = nativeRowOrdinal(item); if (ordinal !== null) found.add(ordinal); }
    else if (Array.isArray(item)) item.forEach(visit);
    else if (item && typeof item === "object") Object.values(item).forEach(visit);
  };
  visit(value);
  return [...found];
}

/** The detail adapter's transport for a native result (for `resultRowPages`); checks custody first. */
export function nativeQueryInvoke(result: NativeResult, options: { act?: true } = {}): Parameters<typeof queryResultRows>[0] {
  live(nativeCustody(result).jobId);
  return options.act ? personDetailInvoke : detailInvoke;
}

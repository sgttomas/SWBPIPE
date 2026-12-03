// Raw-body ingress for the model-sized native commands (DEL-04-07
// memory-budget decision). Tauri would parse a JSON invoke body into native
// values before a command runs; these commands instead receive the UTF-8 JSON
// bytes of their argument object, so the native host can reserve memory for
// the request before it parses it. The argument object, its camelCase keys and
// its JSON text are exactly what Tauri itself sent (JSON.stringify semantics:
// undefined members are left out and -0 is written as 0). Responses are
// unchanged.
import { invoke } from "@tauri-apps/api/core";
import { describeResourceRefusal, nativeInvokeError, ResourceUnavailableError } from "./memoryPool";

/** The header that marks a raw-body invocation and names its body format. */
export const NATIVE_INGRESS_HEADER = "x-swbpipe-ingress";
export const NATIVE_INGRESS_FORMAT = "args-json-v1";

/** The commands the native host takes as a raw body. */
export const NATIVE_INGRESS_COMMANDS = [
  "embedded_agent_host",
  "render_calculation_report",
  "sample_agent_proposal",
  "validate_model_operation",
  "apply_model_operation",
  "generate_self_weight_operation_plan",
  "validate_model_operation_batch",
  "apply_model_operation_batch",
  "convert_display_quantities",
  "check_preview_model",
  "create_local_project",
  "save_local_project",
  "validate_rule_pack",
  "run_rule_checks",
  "preview_rule_solver_rows",
  "compute_rule_pack_document_checksum",
  "save_local_rule_pack",
  "validate_library_import",
  "save_local_library",
  "save_report_package",
  // DEL-08-01 REQ-022: the rendered report's Save canonical HTML… and Print… (through
  // `services/renderedReportRoutes.ts`; its retirement `retire_rendered_report` takes only a source and request ordinal).
  "save_rendered_report_html",
  "print_rendered_report",
  // DEL-08-01 REQ-022: Open in a window (`report_view.rs`), named like the print; no document is sent.
  "open_rendered_report_view",
  "save_local_result_json",
  "begin_local_csv_stream",
  "append_local_csv_stream",
  "finish_local_csv_stream",
  "abort_local_csv_stream",
  "save_model_state",
  "list_model_states",
  "read_model_state",
  "edit_model_state_labels",
  "delete_model_state",
  "admit_model_state_comparison",
  "read_model_state_for_comparison",
  "record_analysis_run",
  "list_analysis_runs",
  "read_analysis_run",
  "edit_analysis_run_labels",
  "delete_analysis_run",
  "admit_analysis_run_comparison",
  "save_model_document_file",
  "save_stored_model_document_file",
  "save_handoff_package",
  "write_project_autosave",
  "list_project_autosaves",
  "read_project_autosave",
  "discard_project_autosave",
  "get_autosave_settings",
  "set_autosave_settings",
  "configure_project_backup",
  "write_project_backup",
  // C1 native custody: the held result's readers.
  "read_preview_mechanics_job_verdict",
  "read_preview_mechanics_job_summary",
  "query_preview_mechanics_job_rows",
  "lookup_preview_mechanics_job_rows",
  "read_preview_mechanics_job_row_semantics",
  "query_preview_mechanics_job_source_recovery",
  "query_preview_mechanics_job_navigator",
  "read_preview_mechanics_job_analysis_run_preview",
  // C1 slice 5's persistence: Record Run and Save/Create Project from the job handle.
  "record_preview_mechanics_job_analysis_run",
  // C1 slice 6: saved and recorded runs reopened into native custody.
  "open_local_project_in_native_custody",
  "read_analysis_run_in_native_custody",
  // C1 slice 6's save continuity: Save/Create Project of a reopened saved run from its handle.
  "save_restored_result_local_project",
  "save_preview_mechanics_job_local_project",
  // DEL-17-04 slice 4b.2a: File > Export MBF…'s review and save (through `features/caepipe-mbf/mbfExportCancel.ts`,
  // whose keyed retirement `cancel_mbf_export` is sent as JSON arguments instead).
  "review_mbf_export",
  "save_mbf_export",
  // DEL-04-11 increment 3c part 2: hanger sizing in the capped worker (through `services/hangerSizingService.ts`,
  // whose keyed cancel `cancel_hanger_sizing` is sent as JSON arguments instead).
  "size_hangers",
  // DEL-17-04 slice 5: File > Import MBF…'s starts (through `features/caepipe-mbf/mbfImportCancel.ts`, whose keyed
  // retirement `cancel_mbf_import` is sent as JSON arguments instead).
  "open_mbf_import",
  "review_mbf_import",
  "adopt_mbf_import",
  // Import MBF…'s Designate original source… (through `mbfImportCancel.ts`, as the other starts).
  "designate_mbf_import_source"
] as const;
export type NativeIngressCommand = (typeof NATIVE_INGRESS_COMMANDS)[number];

/** How long a command refused at admission only because this Mac's free
 * memory queue was short (`headroom_insufficient`) keeps being re-sent, and
 * the pause between sends. On a loaded Mac that queue swings between about
 * zero and gigabytes within a second at normal pressure. The native host
 * refuses before it parses the arguments, so nothing has run; each re-send
 * is judged afresh by the unchanged native rule (DEL-04-07 memory-budget
 * decision). */
export const HEADROOM_RESEND_WINDOW_MS = 2000;
export const HEADROOM_RESEND_INTERVAL_MS = 100;

/** A request its caller retired before a send (see `invokeWithIngress`):
 * nothing was sent for that attempt. */
export class IngressRequestRetiredError extends Error {
  constructor(readonly command: NativeIngressCommand) {
    super(`INGRESS-REQUEST-RETIRED: ${command} is no longer current; it was not sent.`);
    this.name = "IngressRequestRetiredError";
  }
}

/** What a caller may pass `invokeWithIngress` besides its arguments; never sent. `act`: the person's own act sends this
 * call (a Save, an Apply, an export they chose). A call not marked is the product's own (an autosave tick, a listing, a
 * view's conversion), so a call nobody thought about is never taken for the person's. Only what a refusal of the
 * window's writes says again depends on it (`subscribeWindowCannotWrite`). */
export type IngressOptions = { stillCurrent?: () => boolean; act?: true };

// A window that can no longer write (DEL-07-07, Agent 0's decision: telling, for v1.0). Tauri 2.11.1's IPC script
// (`ipc-protocol.js`) switches the whole page to `postMessage` the first time a custom-protocol `fetch`, or the reading
// of its reply, fails, and re-sends that call there. `postMessage` cannot carry a raw body: the native admission
// refuses every ingress command from then on, `INGRESS-RAW-BODY-REQUIRED` (`command_ingress.rs` `raw_args_body`),
// until the page is reloaded. The flag is private to Tauri's script; the first such refusal is the page's only sign of
// it. Every ingress call passes here, so the first one from ANY command (a save, an autosave, a model edit) sets this
// state, and it lasts for the page, as the switch does. A solve's start (`previewService.ts`), which takes a raw body by
// its own command, sets it too (`readSolveStartRefusal`). Each later refusal is told to the listeners too, so that a
// surface that was closed can say it again.
//
// The principle (round one, Agent 0): a refusal of a call begun after this state stood is CERTAIN. Tauri checks its flag
// before every send, so such a call went straight to `postMessage`, and the native admission refused it before it opened
// anything: nothing it asked for reached the store. A refusal of a call begun before the state stood, the first
// included, is AMBIGUOUS: its first send may have been carried out before its reply was lost. A call begun between
// Tauri's flag and this state is counted as ambiguous, which errs toward "not confirmed". The rejection carries the fact
// to its caller (`refusalIsCertain`).

/** The ingress refusal that shows the page's IPC fell back (its code, as the native host writes it). */
export const INGRESS_RAW_BODY_REQUIRED = "INGRESS-RAW-BODY-REQUIRED";

/** The solve's start's refusal of a JSON body: its one producer is `start_preview_mechanics_job` (`lib.rs`), for a body
 * that is not raw, which only Tauri's `postMessage` fallback sends (the desktop always sends the model's bytes). */
export const PREVIEW_SOLVE_RAW_BODY_REQUIRED = "PREVIEW-SOLVE-RAW-BODY-REQUIRED";
export const SOLVE_START_COMMAND = "start_preview_mechanics_job";

/** The page-wide fact: the command whose refusal first showed it, and the native refusal's sentence as the desktop
 * reads it ("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: …"). */
export type WindowCannotWrite = Readonly<{ command: NativeIngressCommand | typeof SOLVE_START_COMMAND; sentence: string }>;

/** The rejection of a call refused because the window can no longer write: its text is the native refusal's, as before
 * (`INVALID_REQUEST: …`), and `certain` says whether the call began after the state stood (the principle above). */
export class WindowCannotWriteRefusal extends Error {
  constructor(message: string, readonly certain: boolean) {
    super(message);
    // Read as before: `String(error)` is "Error: INVALID_REQUEST: …".
    this.name = "Error";
  }
}

/** Whether `error` is a refusal of a call begun after the window could no longer write: nothing it asked for reached the
 * store. False for the call that met the fault, any other call begun before the state stood, and any other error. */
export function refusalIsCertain(error: unknown): boolean {
  return error instanceof WindowCannotWriteRefusal && error.certain;
}

/** One refusal as the listeners are told it: `first`, the one that set the state; `background`, a call the product sent on
 * its own (any call not marked `IngressOptions.act`). */
export type CannotWriteRefusal = Readonly<{ first: boolean; background: boolean }>;

let cannotWrite: WindowCannotWrite | null = null;
const cannotWriteListeners = new Set<(fact: WindowCannotWrite, refusal: CannotWriteRefusal) => void>();

/** Whether this page's ingress has met `INGRESS-RAW-BODY-REQUIRED`, and the first refusal that showed it. */
export function windowCannotWrite(): WindowCannotWrite | null {
  return cannotWrite;
}

/** Calls `listener` at each `INGRESS-RAW-BODY-REQUIRED` refusal (the first sets the state), before the call's own
 * rejection reaches its caller. Returns the unsubscribe. A listener that throws does not change the call's outcome. */
export function subscribeWindowCannotWrite(listener: (fact: WindowCannotWrite, refusal: CannotWriteRefusal) => void): () => void {
  cannotWriteListeners.add(listener);
  return () => { cannotWriteListeners.delete(listener); };
}

/** The state as a store a component reads at render (`useSyncExternalStore`): `onChange` is called at each refusal. */
export function subscribeWindowCannotWriteStore(onChange: () => void): () => void {
  return subscribeWindowCannotWrite(() => onChange());
}

/** A fresh page for each test case (the state otherwise lasts for the page, as Tauri's switch does). */
export function resetWindowCannotWriteForTests(): void {
  cannotWrite = null;
  cannotWriteListeners.clear();
}

/** The native admission's refusal of a raw-body command sent as JSON: `{code: "INVALID_REQUEST", message:
 * "INGRESS-RAW-BODY-REQUIRED: …"}`, as the host rejects it (not a command's own failure that names the code). */
function isRawBodyRequired(error: unknown): error is { code: "INVALID_REQUEST"; message: string } {
  if (error === null || typeof error !== "object") return false;
  const record = error as { code?: unknown; message?: unknown };
  return record.code === "INVALID_REQUEST" && typeof record.message === "string" && record.message.startsWith(`${INGRESS_RAW_BODY_REQUIRED}:`);
}

function metRawBodyRequired(command: WindowCannotWrite["command"], read: unknown, background: boolean): void {
  const refusal = { first: cannotWrite === null, background };
  const fact = cannotWrite ?? { command, sentence: read instanceof Error ? read.message : String(read) };
  cannotWrite = fact;
  for (const listener of [...cannotWriteListeners]) {
    try { listener(fact, refusal); } catch { /* the call's own outcome stands */ }
  }
}

/** Invokes a raw-body command with the UTF-8 JSON of `args`. A typed native
 * rejection becomes a `ResourceUnavailableError` (or an `INVALID_REQUEST`
 * error); a plain string rejection is the command's own failure and passes
 * through unchanged, as does any other rejection. A `headroom_insufficient`
 * refusal is re-sent within `HEADROOM_RESEND_WINDOW_MS`; the last refusal
 * stands after it. When `stillCurrent` is given it is checked immediately
 * before every send, the first and each re-send; a retired request is never
 * sent again and rejects with `IngressRequestRetiredError`. An
 * `INGRESS-RAW-BODY-REQUIRED` refusal also sets the page-wide state
 * (`windowCannotWrite`) before it rejects, with a `WindowCannotWriteRefusal` that says whether the call began after the
 * state stood. */
export async function invokeWithIngress<T>(
  command: NativeIngressCommand,
  args: Record<string, unknown>,
  options: IngressOptions = {}
): Promise<T> {
  const body = new TextEncoder().encode(JSON.stringify(args));
  const deadline = performance.now() + HEADROOM_RESEND_WINDOW_MS;
  // Whether the state already stood when this call began (the principle above).
  const begunAfter = cannotWrite !== null;
  for (;;) {
    let refusal: ResourceUnavailableError;
    if (options.stillCurrent && !options.stillCurrent()) throw new IngressRequestRetiredError(command);
    try {
      return await invoke<T>(command, body, { headers: { [NATIVE_INGRESS_HEADER]: NATIVE_INGRESS_FORMAT } });
    } catch (error) {
      const read = nativeInvokeError(error);
      if (isRawBodyRequired(error)) {
        metRawBodyRequired(command, read, options.act !== true);
        throw new WindowCannotWriteRefusal(read instanceof Error ? read.message : String(read), begunAfter);
      }
      if (!(read instanceof ResourceUnavailableError) || read.refusal.kind !== "headroom_insufficient") throw read;
      refusal = read;
    }
    if (performance.now() + HEADROOM_RESEND_INTERVAL_MS > deadline) throw refusal;
    await new Promise((resolve) => setTimeout(resolve, HEADROOM_RESEND_INTERVAL_MS));
    // A late timer must not start a send after the window: the last refusal stands.
    if (performance.now() > deadline) throw refusal;
  }
}

/** The text a feature shows for a failed native request: a resource refusal
 * reads as the plain-language refusal sentence, anything else as before. */
export function nativeFailureText(error: unknown): string {
  if (error instanceof ResourceUnavailableError) return `Refused by the native memory pool: ${describeResourceRefusal(error.refusal)}`;
  return String(error);
}

/** A solve's start refused: `error` as the native host rejected it. A refusal of its JSON body
 * (`PREVIEW-SOLVE-RAW-BODY-REQUIRED`) sets the page-wide state as an ingress refusal does, told as the person's act where
 * `act` (the person's Run), and is returned as a `WindowCannotWriteRefusal` (`begunAfter`: the state stood when the
 * start began). Anything else is returned as `nativeInvokeError` reads it. */
export function readSolveStartRefusal(error: unknown, begunAfter: boolean, act: boolean): unknown {
  const read = nativeInvokeError(error);
  if (error === null || typeof error !== "object") return read;
  const record = error as { code?: unknown; message?: unknown };
  if (record.code !== "INVALID_REQUEST" || typeof record.message !== "string" || !record.message.startsWith(`${PREVIEW_SOLVE_RAW_BODY_REQUIRED}:`)) return read;
  metRawBodyRequired(SOLVE_START_COMMAND, read, !act);
  return new WindowCannotWriteRefusal(read instanceof Error ? read.message : String(read), begunAfter);
}

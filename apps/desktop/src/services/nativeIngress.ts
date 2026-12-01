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

/** What a caller may pass `invokeWithIngress` besides its arguments; never sent. */
export type IngressOptions = { stillCurrent?: () => boolean };

/** Invokes a raw-body command with the UTF-8 JSON of `args`. A typed native
 * rejection becomes a `ResourceUnavailableError` (or an `INVALID_REQUEST`
 * error); a plain string rejection is the command's own failure and passes
 * through unchanged, as does any other rejection. A `headroom_insufficient`
 * refusal is re-sent within `HEADROOM_RESEND_WINDOW_MS`; the last refusal
 * stands after it. When `stillCurrent` is given it is checked immediately
 * before every send, the first and each re-send; a retired request is never
 * sent again and rejects with `IngressRequestRetiredError`. */
export async function invokeWithIngress<T>(
  command: NativeIngressCommand,
  args: Record<string, unknown>,
  options: { stillCurrent?: () => boolean } = {}
): Promise<T> {
  const body = new TextEncoder().encode(JSON.stringify(args));
  const deadline = performance.now() + HEADROOM_RESEND_WINDOW_MS;
  for (;;) {
    let refusal: ResourceUnavailableError;
    if (options.stillCurrent && !options.stillCurrent()) throw new IngressRequestRetiredError(command);
    try {
      return await invoke<T>(command, body, { headers: { [NATIVE_INGRESS_HEADER]: NATIVE_INGRESS_FORMAT } });
    } catch (error) {
      const read = nativeInvokeError(error);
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

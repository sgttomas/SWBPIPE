/** C1 native custody, slice 5's persistence: Record
 * Run and Save/Create Project of a native-custody solve, from the job handle and small arguments.
 *
 * - **What is sent.** The job id, the record's inputs as the native preview read them (the session's
 *   manifest evidence without its parsed copy, the rule-check aggregate, the rule-pack exclusions),
 *   the record the session previewed (its run id and both checksums) and the model text the job was
 *   sent (`deliveredIntakeText`: `checkedJsonText` of the captured model, exactly what
 *   `startPreviewMechanicsJob` sent; null once the result is no longer held or its registration
 *   does not hold), with Record Run's base, state and labels or the project's small fields. No
 *   result, no record, no envelope hash and no C2 full copy: the native host checks the model text
 *   against the digest it recorded when it admitted the job and against the manifest's model
 *   (`NATIVE-PERSISTENCE-CUSTODY`), rebuilds the record from the held bytes, refuses a record that
 *   is not the previewed one (`NATIVE-PERSISTENCE-RECORD-STALE`), and stores today's forms.
 * - **What comes back.** Record Run's outcome, as `record_analysis_run`'s. Save Project's small
 *   reply (`NativeProjectSave`): the stored project's summary, proposal, review target, model hash,
 *   the envelope hash computed natively over what was stored, the stored model's hash and what
 *   happened to the result (saved, or not saved because it did not fit the store:
 *   `PROJECT-SAVE-RESULT-TOO-LARGE`, the model-only save). Both are JSON bodies (Tauri delivers a
 *   parsed value); a reply carrying a model, result or record, or of another shape, is refused.
 * - **A reopened saved run** (C1 slice 6's save continuity, `src-tauri/src/stored_save.rs`). A project
 *   whose saved run was reopened into native custody is saved or created from the restored handle:
 *   the request names the handle, its stored source (as the reopen returned it) and the envelope
 *   basis the session holds, with the project's small fields; no result, record, model hash or
 *   envelope hash. The native host writes the stored run as the legacy session wrote it back (its
 *   stored values as `JSON.stringify` of their parse, read by serde_json), the stored project's model
 *   hash evidence, and the envelope hash over what was stored (the basis's stored evidence when the
 *   payload is unchanged). The reply adds `restored`: the handle (still held), its stored source and
 *   the findings of the project as stored. */
import { invokeWithIngress, type IngressOptions } from "./nativeIngress";
import { previewChecksum } from "./analysisRunPreview";
import { nativeCustody, nativeRunPreview, type NativeAnalysisRun, type NativeResult } from "./nativeResult";
import { deliveredIntakeText } from "./previewService";
import type { RestoredFindings, RestoredRun } from "./nativeReopen";
import { wellFormedEnvelopeHashClaim } from "./projectService";
import type { CurrentSessionInputManifestEvidence } from "./inputManifestService";
import type { ExcludedRulePackRef } from "./rulePackRefDiagnostics";
import type { RuleCheckStatus } from "./ruleCheckService";
import type {
  AgentProposal,
  EditorOperationIntent,
  LocalProjectSummary,
  ModelDocumentVersionStatus,
  ModelHashEvidence,
  PreviewModel,
  ProjectEnvelopeHashEvidence,
  SelectedReviewTarget,
  StoredRunName
} from "../types";

export const NATIVE_RECORD_RUN_COMMAND = "record_preview_mechanics_job_analysis_run";
export const NATIVE_SAVE_PROJECT_COMMAND = "save_preview_mechanics_job_local_project";
export const NATIVE_SAVE_RESTORED_PROJECT_COMMAND = "save_restored_result_local_project";
export const NATIVE_PROJECT_SAVE_MALFORMED = "NATIVE-PROJECT-SAVE-MALFORMED";
/** An error raised in reading a native save's, create's or re-save's reply: the host call has resolved, so the store
 * may hold the write (PR 644, the one classification: after dispatch). Every reader of such a reply raises only this
 * (`decodeSave`'s `fail`); the session reads it by its class, not its text. */
export class NativeReplyUnreadableError extends Error {}
export const PROJECT_SAVE_RESULT_TOO_LARGE = "PROJECT-SAVE-RESULT-TOO-LARGE";
export const PROJECT_SAVE_TOO_LARGE = "PROJECT-SAVE-TOO-LARGE";
export const RUN_RECORD_RESULT_TOO_LARGE = "RUN-RECORD-RESULT-TOO-LARGE";

/** The inputs a native record was built with (the session keeps them with the record). */
export type NativeRunInputs = {
  inputManifest: CurrentSessionInputManifestEvidence;
  ruleCheckAggregate: RuleCheckStatus | null;
  rulePackExclusions: readonly ExcludedRulePackRef[];
};

/** The members every native persistence request carries: the job and the previewed record. */
export type NativePersistenceRequest = Readonly<{
  jobId: string;
  inputManifest: Readonly<Pick<CurrentSessionInputManifestEvidence, "manifest_ref" | "manifest_sha256" | "canonical_bytes">>;
  ruleCheckAggregate: RuleCheckStatus | null;
  rulePackExclusions: readonly ExcludedRulePackRef[];
  expectedRecord: Readonly<{ run_id: string; record_sha256: string; received_sha256: string }>;
  /** The model text the job was sent (`deliveredIntakeText`), or null when it is not held. */
  intakeText: string | null;
}>;

/** The request members for a native result and its native record, as the preview read them. */
export function nativePersistenceRequest(result: NativeResult, run: NativeAnalysisRun, inputs: NativeRunInputs): NativePersistenceRequest {
  const preview = nativeRunPreview(run);
  return Object.freeze({
    jobId: nativeCustody(result).jobId,
    inputManifest: Object.freeze({ manifest_ref: inputs.inputManifest.manifest_ref, manifest_sha256: inputs.inputManifest.manifest_sha256, canonical_bytes: inputs.inputManifest.canonical_bytes }),
    ruleCheckAggregate: inputs.ruleCheckAggregate,
    rulePackExclusions: inputs.rulePackExclusions,
    expectedRecord: Object.freeze({
      run_id: preview.record.analysis_run.run_id,
      record_sha256: previewChecksum(preview, "analysis_run_record"),
      received_sha256: previewChecksum(preview, "received_result")
    }),
    intakeText: deliveredIntakeText(result)
  });
}

/** Record Run's own members (as `record_analysis_run`'s request, without its record, result and manifest). */
export type NativeRecordRunMembers = {
  expected_base: string;
  state_id: string | null;
  new_state: { labels: unknown; parent_state_id: string | null } | null;
  run_labels: unknown;
};

/** Records the native run; the reply is the store's outcome (`RecordRunOutcome`). */
export async function recordNativeAnalysisRun<T>(request: NativePersistenceRequest, members: NativeRecordRunMembers): Promise<T> {
  return invokeWithIngress<T>(NATIVE_RECORD_RUN_COMMAND, { ...request, request: members }, { act: true });
}

/** The project's small fields a native save sends (as `create_local_project`'s and `save_local_project`'s). */
export type NativeProjectFields = {
  mode: "create" | "save";
  model: PreviewModel;
  editorIntents: EditorOperationIntent[];
  proposal: AgentProposal | null;
  selectedReviewTarget: SelectedReviewTarget | null;
  modelHash: ModelHashEvidence | null;
  confirmedRevision: string | null;
  /** A save of the session's own stored project: the stored envelope hash it last opened or saved. */
  expectedBase: string | null;
  /** Issue 519: a save in place that keeps the stored proposal as stored (sent only as true, with no
   * proposal); absent otherwise, so every other request is unchanged. */
  keepStoredProposal?: true;
  /** The stored run the session held for this project (DEL-02-05 REQ-028), for a model-only save; sent
   * only when named. */
  heldRun?: StoredRunName;
};

/** What happened to the result in a native save. */
export type NativeSavedResult =
  | { outcome: "saved"; run_id: string; result_bytes: number; record_bytes: number }
  | { outcome: "not_saved"; code: typeof PROJECT_SAVE_RESULT_TOO_LARGE; message: string; result_bytes: number; record_bytes: number; row_bytes: number; limit_bytes: number; refused: { what: string; bytes: number } };

/** What a reopened saved run's re-save says of the run (`RestoredSave`). */
export type NativeRestoredSave = Readonly<{
  /** The restored handle, still held: the save neither disposes nor requalifies it. */
  handle: string;
  origin: "restored_saved_run";
  source: RestoredRun["source"];
  /** The findings of the project as stored (its native reopen's); null after a model-only save. */
  findings: RestoredFindings | null;
  /** `sha256:<hex>`: the envelope payload hash of what was stored. */
  envelope_payload_hash: string;
  envelope_basis_kept: boolean;
}>;

/** The native save's reply: no model, result or record. */
export type NativeProjectSave = Readonly<{
  summary: LocalProjectSummary;
  proposal: AgentProposal | null;
  selected_review_target: SelectedReviewTarget | null;
  model_hash: ModelHashEvidence | null;
  /** Null only when a reopened project's unchanged re-save keeps a stored project that had none. */
  project_envelope_hash: ProjectEnvelopeHashEvidence | null;
  model_document_version: ModelDocumentVersionStatus | null;
  /** `sha256:<hex>` of the stored model's canonical text (`computeModelHash`'s value). */
  stored_model_hash: string;
  result: NativeSavedResult;
  /** A reopened saved run's re-save only. */
  restored?: NativeRestoredSave;
  /** The name of the run the store holds for the project after the write; absent when it holds none. */
  stored_run_name?: StoredRunName;
}>;

const isObject = (value: unknown): value is Record<string, unknown> => !!value && typeof value === "object" && !Array.isArray(value);
const count = (value: unknown) => typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
/** A stored run's name as the store gives it: two SHA-256 digests in lowercase hex. */
export const isStoredRunName = (value: unknown): value is StoredRunName => isObject(value) && Object.keys(value).length === 2
  && typeof value.result_sha256 === "string" && /^[0-9a-f]{64}$/.test(value.result_sha256)
  && typeof value.record_sha256 === "string" && /^[0-9a-f]{64}$/.test(value.record_sha256);

/** The reply as the session reads it, or `NATIVE-PROJECT-SAVE-MALFORMED`. */
export function decodeNativeProjectSave(value: unknown): NativeProjectSave {
  return decodeSave(value, null, false);
}

/** A reopened saved run's re-save reply (`restored` carries the restored run's members). With
 * `expectedBasis`, the envelope basis the request sent: a re-save that kept it carries exactly its
 * claim. */
export function decodeRestoredProjectSave(value: unknown, restored: RestoredRun, expectedBasis?: RestoredEnvelopeBasis): NativeProjectSave {
  return decodeSave(value, restored, false, expectedBasis);
}

/** The same claim, member for member (none is the same as none only). */
function sameEnvelopeClaim(expected: ProjectEnvelopeHashEvidence | null, actual: unknown): boolean {
  return expected === null ? actual === null
    : isObject(actual) && Object.keys({ ...expected, ...actual }).every((key) => Reflect.get(expected, key) === Reflect.get(actual, key));
}

/** `keptStoredProposal`: the request asked the store to keep the stored proposal, so the reply carries
 * none. `expectedBasis`: a restored re-save's envelope basis as sent. */
function decodeSave(value: unknown, restored: RestoredRun | null, keptStoredProposal: boolean, expectedBasis?: RestoredEnvelopeBasis): NativeProjectSave {
  const fail = (detail: string): never => { throw new NativeReplyUnreadableError(`${NATIVE_PROJECT_SAVE_MALFORMED}: ${detail}`); };
  if (!isObject(value)) return fail("the reply is not an object");
  for (const member of ["model", "mechanics_result", "analysis_run", "editor_intents"]) {
    if (member in value) fail(`the reply carries ${member}`);
  }
  const summary = value.summary;
  if (!isObject(summary) || typeof summary.project_id !== "string" || typeof summary.message !== "string") fail("the summary is not a project summary");
  // Issue 519: a kept save leaves the stored proposal in the store; its reply carries none.
  if (keptStoredProposal && value.proposal !== null) fail("a kept save's reply must carry a null proposal");
  if (typeof value.stored_model_hash !== "string" || !/^sha256:[0-9a-f]{64}$/.test(value.stored_model_hash)) fail("the stored model hash is not one");
  const result = value.result;
  if (!isObject(result)) return fail("the result outcome is missing");
  if (result.outcome === "saved") {
    if (typeof result.run_id !== "string" || !count(result.result_bytes) || !count(result.record_bytes)) fail("the saved result's facts are malformed");
  } else if (result.outcome === "not_saved") {
    if (result.code !== PROJECT_SAVE_RESULT_TOO_LARGE || typeof result.message !== "string" || !["result_bytes", "record_bytes", "row_bytes", "limit_bytes"].every((key) => count(result[key]))) {
      fail("the unsaved result's facts are malformed");
    }
  } else {
    fail("the result outcome is neither saved nor not_saved");
  }
  if ("stored_run_name" in value && !isStoredRunName(value.stored_run_name)) fail("the stored run's name is not one");
  if (!restored) {
    if ("restored" in value) fail("a fresh save's reply carries a restored run");
  } else {
    const run = (isObject(value.restored) ? value.restored : fail("the reply has no restored run")) as Record<string, unknown>;
    if (run.handle !== restored.handle || run.origin !== "restored_saved_run") fail("the restored run is not the handle's");
    const source = run.source;
    if (!isObject(source) || (["kind", "project_id", "recording_id", "result_sha256", "record_sha256"] as const).some((key) => source[key] !== restored.source[key])) fail("the restored run's stored source is not the handle's");
    if (typeof run.envelope_payload_hash !== "string" || typeof run.envelope_basis_kept !== "boolean") fail("the restored run's envelope facts are malformed");
    const found = run.findings;
    const texts = (value: unknown) => Array.isArray(value) && value.every((item: unknown) => typeof item === "string");
    // the findings in their scopes, as the native reopen sends them.
    const findingsRead = isObject(found) && texts(found.findings) && texts(found.check_findings) && texts(found.historical_reader_findings)
      && (found.recorded_table_read === null || isObject(found.recorded_table_read)) && typeof found.run_id === "string";
    if (result.outcome === "saved" ? !findingsRead : found !== null) fail("the restored run's findings are malformed");
  }
  // The envelope claim, read once the summary and the restored run are: a fresh claim (a fresh save, or
  // a re-save that did not keep its basis) is the store's, of the form a save computes for the
  // project; a re-save that kept its basis preserves the stored claim as stored (stale or none), so it
  // is the claim of the basis the request sent.
  const envelope = value.project_envelope_hash;
  const basisKept = restored !== null && (value.restored as Record<string, unknown>).envelope_basis_kept === true;
  if (!basisKept) {
    if (!wellFormedEnvelopeHashClaim(envelope, (summary as Record<string, unknown>).project_id as string)) fail("the envelope hash is not the store's for the project");
  } else if (expectedBasis !== undefined) {
    if (!sameEnvelopeClaim(expectedBasis.evidence, envelope)) fail("a re-save that kept its basis carries another envelope claim");
  } else if (!(envelope === null || (isObject(envelope) && typeof envelope.value === "string"))) {
    fail("the envelope hash is not one");
  }
  return Object.freeze(value) as unknown as NativeProjectSave;
}

/** Saves or creates the project with the native result (module docs). */
export async function saveNativeLocalProject(request: NativePersistenceRequest, fields: NativeProjectFields, ingress: IngressOptions = {}): Promise<NativeProjectSave> {
  const reply = await invokeWithIngress<unknown>(NATIVE_SAVE_PROJECT_COMMAND, {
    ...request,
    mode: fields.mode,
    projectId: fields.mode === "save" ? fields.model.project.id : null,
    projectName: fields.mode === "save" ? fields.model.project.name : null,
    model: fields.model,
    editorIntents: fields.editorIntents,
    proposal: fields.proposal,
    selectedReviewTarget: fields.selectedReviewTarget,
    modelHash: fields.modelHash,
    confirmedRevision: fields.confirmedRevision,
    expectedBase: fields.expectedBase,
    ...(fields.keepStoredProposal ? { keepStoredProposal: true } : {}),
    ...(fields.heldRun ? { heldRun: fields.heldRun } : {})
  }, { ...ingress, act: true });
  return decodeSave(reply, null, Boolean(fields.keepStoredProposal));
}

/** The envelope basis the session holds for a reopened saved run: the payload hash and the stored
 * envelope evidence of the project as it last opened or re-saved it (the host accepts only a basis
 * it established for the handle). */
export type RestoredEnvelopeBasis = Readonly<{ payload_sha256: string | null; evidence: ProjectEnvelopeHashEvidence | null }>;

/** Saves or creates the project whose saved run is `restored`, from its handle (module docs). The
 * model hash written is the stored project's, held natively; `fields.modelHash` is not sent. */
export async function saveRestoredLocalProject(restored: RestoredRun, basis: RestoredEnvelopeBasis, fields: NativeProjectFields, ingress: IngressOptions = {}): Promise<NativeProjectSave> {
  const reply = await invokeWithIngress<unknown>(NATIVE_SAVE_RESTORED_PROJECT_COMMAND, {
    jobId: restored.handle,
    expectedSource: restored.source,
    envelopeBasis: basis,
    mode: fields.mode,
    projectId: fields.mode === "save" ? fields.model.project.id : null,
    projectName: fields.mode === "save" ? fields.model.project.name : null,
    model: fields.model,
    editorIntents: fields.editorIntents,
    proposal: fields.proposal,
    selectedReviewTarget: fields.selectedReviewTarget,
    confirmedRevision: fields.confirmedRevision,
    expectedBase: fields.expectedBase,
    ...(fields.keepStoredProposal ? { keepStoredProposal: true } : {}),
    ...(fields.heldRun ? { heldRun: fields.heldRun } : {})
  }, { ...ingress, act: true });
  return decodeSave(reply, restored, Boolean(fields.keepStoredProposal), basis);
}

/** The stored model's hash evidence, as `computeModelHash` writes it for the request's model. */
export function storedModelHashEvidence(reply: NativeProjectSave, model: PreviewModel): ModelHashEvidence {
  return { algorithm: "sha256", canonicalization: "rfc8785_jcs", payload_scope: "model_payload", payload_ref: model.project.id, value: reply.stored_model_hash, hash_status: "computed_local_preview" };
}

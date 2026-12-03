import type { ReportComposition } from "../report/reportComposition";
import { EmbeddedAgentSession, type AgentContext, type AgentRunReceipt, type AgentSolveFailure, type AgentSolveOutcome, type AgentSolverMode } from "../../services/embeddedAgentSession";
import { presentedResultDiagnostics } from "../results/suppliedDiagnostics";
import { stampEditorCommit, editorBuilderRefusal, ownEditorInput, editorFailureText, type ImportContext } from "../../services/operationAuthorship";
import { hasCurrentSourceContract } from "../results/resultReader";
import type React from "react";
import {
  acknowledgeNativeCloseRequest, isTauriRuntime, NATIVE_CLOSE_REQUEST_DOM_EVENT, nativeCloseRequestFrom,
  resolveNativeCloseRequest, syncNativeShellState, type NativeCloseRequest
} from "../../services/nativeMenu";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { MutableRefObject } from "react";
import {
  canonicalSha256Hex,
  checkedJsonText,
  computeModelHash,
  computeProjectEnvelopeHash
} from "../../services/hashService";
import { buildCurrentSessionInputManifest } from "../../services/inputManifestService";
import { NO_RULE_PACK_RESOLUTION, recordRulePackExclusions, resolveModelRulePacks } from "../../services/modelRulePackResolution";
import type { CurrentSessionInputManifestEvidence } from "../../services/inputManifestService";
import { applyOperationBatch, validateOperationBatch } from "../../services/operationBatchService";
import type { OperationBatch, OperationBatchOutcome } from "../../services/operationBatchService";
import {
  applyModelOperation,
  validateModelOperation,
  warmupOperationEngine
} from "../../services/operationService";
import {
  buildAnalysisRunPreview,
  abandonPreviewMechanicsJob,
  beginSessionResultCustodyReset,
  cancelPreviewMechanicsJob,
  loadDesignKnowledge,
  loadBundledMechanicsReference,
  loadPreviewModel,
  hasNativeMechanicsInvocation,
  discardPreviewMechanicsJobResult,
  disposeDeliveredMechanicsResult,
  startPreviewMechanicsJob,
  readNativeFreshResult,
  loadNativeFullResult,
  describeStoredResultWithheld,
  storedResultWithheldSizes,
  ResultTooLargeError,
  terminalJobError
} from "../../services/previewService";
import { ResourceUnavailableError } from "../../services/memoryPool";
import {
  createNativeAnalysisRun,
  FullResultRefused,
  fullResultRefusalWords,
  isFreshNativeResult,
  isNativeAnalysisRun,
  isNativeResult,
  nativeCustody,
  nativeRunPreview,
  readNativeRunPreview,
  RESULT_DETAIL_WEBVIEW_LIMIT,
  RESULT_DETAIL_WEBVIEW_LIMIT_BYTES,
  resultRowCount,
  type NativeResult,
  type SessionAnalysisRun,
  type SessionResult
} from "../../services/nativeResult";
import { jsonTextKeepingNegativeZero } from "../../services/jsonText";
import { lookupNativeRows } from "../../services/nativeResult";
import { NativeReplyUnreadableError,
  isStoredRunName,
  nativePersistenceRequest,
  saveNativeLocalProject,
  saveRestoredLocalProject,
  storedModelHashEvidence,
  type NativePersistenceRequest,
  type NativeProjectSave,
  type RestoredEnvelopeBasis
} from "../../services/nativePersistence";
import type { AnalysisRunPreview } from "../../services/analysisRunPreview";
import type { C2FullResult } from "../results/C2ResultGate";
import { beginSolveTimeline, markSolveCommittedAndPaint, traceNativeReaderAwait } from "../../services/solveTimeline";
import { IngressRequestRetiredError, nativeFailureText, refusalIsCertain, subscribeWindowCannotWrite, windowCannotWrite, type CannotWriteRefusal, type WindowCannotWrite } from "../../services/nativeIngress";
import {
  buildBlankLocalModelDocument,
  buildBlankLoadStateModelDocument,
  browserPreviewStoreHoldsProjects,
  createLocalProject,
  findLocalProject,
  getLocalStorageCapability,
  listLocalProjects,
  openStoredProject,
  StoredProjectUnitsRefusal,
  saveLocalProject,
  saveLocalProjectKeepingStoredProposal,
  SI_PROJECT_UNITS,
  wellFormedEnvelopeHashClaim,
  type ProjectUnitMap
} from "../../services/projectService";
import type { BlankProjectKind, BlankProjectUnitsRequest } from "../project-units/ProjectUnitsDialog";
import { MODEL_DOCUMENT_FILE_SOURCE, OPEN_MODEL_DOCUMENT_CANCELLED, checkNativeOutcome, modelFileRefusalMessage, modelFileWarningSuffix, type ModelDocumentSource } from "../../services/modelDocumentFile";
import { checkModelLibraryRefs, modelLibraryRefs } from "../../services/libraryImportService";
import {
  beginLibraryRefCheck,
  currentLibraryRefFindings,
  libraryRefDiagnostics,
  publishLibraryRefFindingsIfCurrent,
  publishedLibraryRefFindings,
  setActiveLibraryRefProject,
  subscribeLibraryRefFindings,
  type LibraryRefFindingsState
} from "../library/libraryRefFindings";
import { cancelNativeModelChecks, modelChecksNotCompleted, runModelChecks, withLibraryRefFindings, type ModelCheckRun } from "../diagnostics/modelChecks";
import { retireMbfExportSession, reviewMbfExport, saveMbfExport } from "../caepipe-mbf/mbfExportCancel";
import type { MbfExportDialogRequest, MbfSaveAttempt } from "../caepipe-mbf/MbfExportDialog";
import { closedSaveStatusLine, mbfSaveRefusalText } from "../caepipe-mbf/mbfExport";
import { mbfExportRetirementOwner } from "../caepipe-mbf/mbfExportSession";
import { mbfImportRetirementOwner } from "../caepipe-mbf/mbfImportSession";
import { adoptMbfImport, designateMbfImportSource, openMbfImport, retireMbfImportSession, reviewMbfImport } from "../caepipe-mbf/mbfImportCancel";
import type { MbfImportDialogRequest } from "../caepipe-mbf/MbfImportDialog";
import {
  MBF_IMPORT_BUSY_MESSAGE,
  MBF_IMPORT_NATIVE_ONLY,
  MBF_IMPORT_REVIEW_STALE,
  importCodeText,
  importFailureDiagnostic,
  importedStatusLine,
  productDiagnostics,
  type MbfAdoptCapture
} from "../caepipe-mbf/mbfImport";
import { modelDocumentSlotValidation } from "../model-file/modelDocumentShape";
import {
  keptStoredProjectMessage,
  type ReplaceProjectChoice,
  type ReplaceProjectPromptState,
  type StoredProjectWrite,
  type WrittenProjectEnvelope
} from "../project-storage/storedProjectConflict";
import { MODEL_FILE_SHAPE } from "../model-file/modelDocumentShape";
import {
  MODEL_DOC_SAVE_HASH_PENDING,
  MODEL_DOCUMENT_SAVE_CANCELLED,
  MODEL_DOC_SAVE_RECEIPT_INVALID,
  modelDocumentSaveFailed,
  modelDocumentSaveMessage,
  modelDocumentSaveRefused,
  prepareModelDocumentSave,
  resolveLibraryDispositions,
  saveModelDocumentFile
} from "../model-file/modelDocumentSave";
import type { ModelDocumentSaveDialogRequest } from "../model-file/ModelDocumentSaveDialog";
import {
  saveStoredModelDocumentFile,
  storedDocumentExportFailureMessage,
  storedDocumentExportMessage,
  storedProjectDescription,
  type StoredDocumentExportTarget
} from "../model-file/storedDocumentExport";
import {
  HANDOFF_SAVE_CANCELLED,
  HANDOFF_SAVE_DESKTOP_ONLY,
  HANDOFF_SAVE_ROUTE,
  handoffBasis,
  handoffBasisFailed,
  handoffBasisUnreadable,
  handoffSaveFailed,
  handoffSaveMessage,
  handoffSaveRefused,
  saveHandoffPackage,
  type HandoffBasis
} from "../handoff/handoffPackageSave";
import type { HandoffSaveChoice, HandoffSaveDialogRequest } from "../handoff/HandoffSaveDialog";
import { invokeReportPackageSave, prepareReportPackageSave, type PreparedReportPackageSave } from "../../services/reportPackageSaveService";
import type { RuleCheckStatus } from "../../services/ruleCheckService";
import type { ExcludedRulePackRef } from "../../services/rulePackRefDiagnostics";
import type { SessionRuleCheckRun } from "../report/renderableReportInput";
import type {
  AnalysisRunEnvelope,
  AppliedOperationReceipt,
  OperationOutcome,
  OperationOutcomeDiagnostic,
  EditorOperationIntent,
  EntityRef,
  LocalProjectEnvelope,
  MechanicsResult,
  ModelHashEvidence,
  ProjectEnvelopeHashEvidence,
  PreviewModel,
  SolveJobAuditState,
  StoredRunName
} from "../../types";
import { defaultSelection } from "../model-workspace/modelView";
import { intentKey } from "../operations/OperationApplyPanel";
import { buildReportPackageRequest, REPORT_PACKAGE_NO_CURRENT_RESULT, REPORT_PACKAGE_NOT_CURRENT_ELIGIBLE, reportPackageExactSubmission, reportPackageNotSavedText, ReportPackageStandingRefusal, userReleaseModelRefusal, userReleasedReportPackageUnavailableReason } from "../report/reportPackageRequest";
import type { UserReleaseDialogRequest } from "../report/UserReleaseDialog";
import { isExactReportSource } from "../report/exactReportSections";
import { invokeUserReleasedReportPackageSave, prepareShareableReportPackageSave, type UserReleaseConfirmation } from "../report/userReleasedReportPackageSave";
import { controlReportPackageRequest } from "../report/reportRedactionProjector";
import type { ControlledRouteExport } from "../redaction-controls/redactionExportControls";
import { buildBundledReferenceContext, buildHistoricalRunContext, buildNativeHistoricalRunContext } from "../results/HistoricalRunContext";
import { describeStoredRunReadFailed, disposeRestoredRun, plainFailureText, STORED_RESULT_READ_FAILED, STORED_RESULT_RESTORE_REFUSED, StoredRunReadFailed, type RestoredRun } from "../../services/nativeReopen";
import type { HistoricalRunContext } from "../results/HistoricalRunContext";
import {
  resolveDiagnosticEntitySelection,
  diagnosticResultRefs,
  resolveEntitySelection
} from "../results/resultInterpretation";
import { MODEL_SCHEMA_VERSION } from "../../services/modelSchemaVersion";
import type { RuleCheckRunBasis } from "../rule-check/RuleCheckRunPanel";
import { batchRequiresPreview, operationRequiresPreview, previewSatisfied, PREVIEW_REQUIRED_REASON, type QueuedBatch } from "../toolkit/BatchReviewPanel";
import { SUPPORT_HANGER_WRITE_REFUSED_TEXT, writesSupportHangerSelection } from "../hanger-selection/hangerSelection";
import { capabilityAvailability, capabilityRoute } from "../toolkit/capabilityCatalog";
import type { ToolkitCapability } from "../toolkit/capabilityCatalog";
import type { CreationTool, ViewportExposureInteraction } from "../viewport/PipeViewport";
import {
  applyResultMatchesSubmission,
  sameSubmission,
  validationMatchesSubmission
} from "../viewport/routeDraft";
import type { AddDraftResult, DraftSubmission, FrozenDraftReview } from "../viewport/routeDraft";
import { finding, findingsBySteps, type ApplyOutcome, type ClearControl } from "./applyOutcome";
import { routedToBatchReview } from "./outcomeWords";
import { deriveViewportVisibility } from "../viewport/viewportVisibility";
import { useChromeSessionState } from "./chromeSessionState";
import type { R3JourneyEvent } from "./chromeSessionState";
import { isMenuCommandId } from "./menuCommands";
import type { MenuCommandId } from "./menuCommands";
import { buildModelIndex, modelIndexFor } from "./modelIndex";
import { useModelSessionState } from "./modelSessionState";
import { useOperationsSessionState } from "./operationsSessionState";
import {
  canPublishPersistenceObservation,
  ownsOpenPersistenceObservation,
  verifiedWriteBasis, isLocalModelEdited,
  deriveModelHashIntegrity,
  deriveProjectEnvelopeHashIntegrity
} from "./projectPersistenceIntegrity";
import { modelHashClaimMatches, persistenceHashesMatch } from "./savedModelBasis";
import { COPY_NOT_TAKEN_UP_WHY, copyNotTakenUpSentence, useModelStateHistory, type LandedProjectSave, type ProjectBinding } from "../history/useModelStateHistory";
import { CHECK_LAST_SAVED, ENTERED_WHILE_SAVING, LOOK_FOR_IT, atStakeSentences, atStakeShort, chosenSaveQuitRequest, guardRefusalOutcome, enteredWhileAskedRefusal, handOverQuitRequest, projectOperationQuitRequest, savedWorkSentence, withdrawnSentence, unappliedWorkPhrase, unsavedChangesRefusal, useUnsavedChangesGuard, workEnteredRefusal, workEnteredSince, type EngineStanding, type ProjectOperationKind, type QuitWhileBusyChoice, type SaveContinuation, type SaveWritten, type SavedQueue, type UnappliedWork, type UnsavedChangesDecision, type UnsavedChangesOutcome, type WorkStake } from "../project-storage/unsavedChangesGuard";
import { cancelled, done, notDone, progress, unconfirmed, type NoticeSource, type ProjectOperation, type ProjectOutcome, type StatusOwner, type StatusReport } from "./projectOutcome";
import { noticeParts, standingNotice } from "./projectStatus";
import {
  afterDone, alsoBehind, asSaid, basisKeptNotice, importRefusedByCode, blankFailed, blankNotOpened, blankUnconfirmed, carrying, checkSentence, codeOf, copyNotSwitched, copyUnconfirmed, couldNot, exportUnconfirmed,
  failed, fromDiagnostics, fromService, handoffAfterKept, handoffNotWritten, importFailed, noticeFromService, notSafelyOnDisk,
  blankCertainProjectSaved, certainNotWritten, EDIT_CANNOT_WRITE, failureCode, isRawBodyRefusal, keptStored, writerUnconfirmed, ownRefusal, plain, projectNotFound, projectUnconfirmed, saveFailed, withDidNot, withheldRun, type GuardedCommand, type Said, windowCannotWriteNotice
} from "./outcomeWords";
import { NO_RUN_SHEET_WORK, type RunSheetWork } from "../model-tree/runSheet/runSheetLedger";
import { recordContentKey, requeueRefusal, requeueStoredRecord } from "./storedRecordRequeue";
import { createHandOvers, type HandOverToken, type HandOvers } from "./handOvers";
import { openAutosaveSource, useAutosave } from "../autosave";
import { createModalHolds, type ModalHolds } from "../project-storage/modalHolds";
import { packagedComparisonForRun, withinRunBusyReason, type WithinRunPair } from "../comparison/withinRunComparison";
import { listModelStates, modelStateDescription, saveModelState, type ModelStateRead } from "../../services/modelStateService";
import { useProjectSessionState } from "./projectSessionState";
import { useResultsSessionState } from "./resultsSessionState";
import { useSelectionSessionState } from "./selectionSessionState";
import {
  applyBoxSelection,
  applyDisplayedRange,
  applySelection,
  emptySelection,
  entityKey,
  primarySelection,
  pruneSelection,
  sameSelection,
  singletonSelection
} from "./selectionState";
import type { EntityKey, OrderedSelectionState, SelectionModifiers } from "./selectionState";
import {
  clonePreviewModel,
  selectionForOperationOutcome,
  uiModelIdentityHash,
  type SessionModelCheckpoint
} from "./sessionModel";
import { commitModelAfterSolveInvalidation, readSolveGate, solveWithheldReason, type SolveGateOutcome, type SolveGateReading, type SolveGateStop } from "./solveGates";
import {
  awaitBackendSolveJob,
  blankProjectCreatedSolveJob,
  cancelledBeforeBackendStartSolveJob,
  cancelledSolveJob,
  cancelledWithoutBackendSolveJob,
  completeSolveJob,
  failSolveJob,
  initialSolveJob,
  modelChangedSolveJob,
  pendingBackendStartCancellationSolveJob,
  progressSolveJob,
  refusedBeforeBackendStartSolveJob,
  refusedSolveJob,
  resultTooLargeSolveJob,
  recordBackendCancellationFailure,
  recordBackendCancellationReceipt,
  requestSolveCancellation,
  sessionHistoryChangedSolveJob,
  startSolveJob
} from "./solveJobAudit";
import { publishUiModelAssignmentStarted } from "./uiDiagnostics";
import {
  EMPTY_STAGE_VIEW_MEMORY,
  SHELL_STAGES,
  SHELL_VIEWS,
  canvasAuthoringPanelActive,
  isStageSurface,
  railStageState,
  rememberStageView,
  runPresenceFromCells,
  sectionAfterPageClose,
  sectionForStage,
  shellLocation,
  stageSurfaceAfter,
  viewForStage
} from "./shellLayout";
import type { ShellStage, ShellView } from "./shellLayout";
import type { UiDensityPreference, UiThemePreference } from "./uiPreferences";
import { updateUiPreferences, writeUiPreferences } from "./uiPreferences";
import { observeWorkspaceCanvasBudget } from "./workspaceCanvasBudget";
import { EXPENSIVE_LIFECYCLE_SECTIONS } from "./workspaceSections";
import { createSessionEventChannel } from "./sessionEvents";
import type { WorkspaceSectionId } from "./workspaceSections";
import { useReportSourceSequence, useSequencedState } from "./reportSourceSequence";
import {
  PROJECT_OPERATION_OPEN_REFUSAL,
  packageFailureSettlement,
  packageNotSentSettlement,
  packageReceiptSettlement,
  packageRetiredSettlement,
  packageSizeRefusedSettlement,
  reportOutputBasisOf,
  useReportOutputOutcomes,
  type ReportOutputBasis,
  type ReportPackageKind,
  type ReportPackageSettlement
} from "../report/reportOutputOutcomes";
import { admitStoredProposal, readStoredEditorIntents, storedEditorIntentsSentence, storedProposalSentence, writtenStoredProposalSentence, REPLACE_REMOVES_STORED_PROPOSAL, type UnadmittedStoredProposal } from "./storedProposalAdmission";

/** W-13 §3.5 / W-17 §2.7: the model's library references checked against the
 * local store at open and load. Warnings only; the recorded versions stand. A check
 * that answers after a later check began, or after the project changed, publishes
 * nothing and adds no warning. */
async function libraryReferenceWarnings(model: PreviewModel): Promise<string> {
  const projectId = model.project.id;
  const sequence = beginLibraryRefCheck(projectId);
  publishLibraryRefFindingsIfCurrent(projectId, sequence, []);
  try {
    const checked = await checkModelLibraryRefs(projectId, modelLibraryRefs(model));
    if (checked.route !== "tauri_backend" || checked.findings.length === 0) return "";
    if (!publishLibraryRefFindingsIfCurrent(projectId, sequence, checked.findings)) return "";
    return modelFileWarningSuffix(checked.findings.map((finding) => ({ code: finding.code, path: finding.entity_ref, message: finding.message })));
  } catch (error) {
    return ` Library references were not checked: ${String(error)}.`;
  }
}

/** DEL-07-11 REQ-011: the person's cancel of a project command's dialog, said as cancelled (Agent 0's words). */
const NEW_BLANK_CANCELLED = "New blank project cancelled; nothing was created.";
const EXPORT_MBF_CANCELLED = "Export MBF cancelled; nothing was written.";
const IMPORT_MBF_CANCELLED = "Import MBF cancelled; nothing was opened.";
/** A closed MBF export's save with no confirmed result. */

/** DEL-02-05 REQ-028: a project save or create while a solve runs is refused before anything is sent. */
const PROJECT_SAVE_SOLVE_RUNNING = "Not saved: a solve was running. Save the project when it has finished.";

// Diagnostics generations must not repeat across real same-page App remounts.
let nextUiModelPublicationGeneration = 0;

/** C1 slice 5: a native save's small reply as the session adopts a write. The model and editor
 * intents are the request's own (the store hashed the stored model natively and the reply names it
 * by that hash, which the session checks); the stored result and record are not sent back, so the
 * adopted envelope holds none. */
function adoptNativeSave(reply: NativeProjectSave, model: PreviewModel, editorIntents: EditorOperationIntent[]): WrittenProjectEnvelope {
  return {
    summary: reply.summary,
    model,
    editor_intents: editorIntents,
    proposal: reply.proposal,
    selected_review_target: reply.selected_review_target,
    mechanics_result: null,
    analysis_run: null,
    model_hash: reply.model_hash,
    project_envelope_hash: reply.project_envelope_hash,
    model_document_version: reply.model_document_version,
    native: reply
  };
}

function formatPackageSaveError(error: unknown): string {
  if (error instanceof ReportPackageStandingRefusal) return reportPackageNotSavedText(error);
  if (error instanceof Error) return error.message;
  if (error && typeof error === "object") {
    try {
      return JSON.stringify(error);
    } catch {
      return "REPORT-PACKAGE-SAVE-FAILED: native error was not serializable";
    }
  }
  return String(error);
}

/** DEL-08-01 REQ-019, AC-010; DEL-02-05 AX-005: what a failed shareable save says about
 * the file before its diagnostic. Before the bytes of the native save leave, and for a coded
 * refusal or a writer error of the save, nothing was written. A writer error whose cleanup
 * also failed may leave the whole package, record included, in a temporary file beside the
 * selected one, so it says only what is known of the selected file and that file. A worker
 * failure, or an error that cannot be read, leaves the outcome unknown, and it is reported
 * as unknown. */
const SHAREABLE_SAVE_NOT_WRITTEN = "Not saved: no shareable report package was written and no user release was made.";
const SHAREABLE_SAVE_OUTCOME_UNKNOWN = "It is not known whether the shareable report package was written.";
/** Repair e: the continuation's words after a save whose reply could not be verified (the store may hold it). */
const SAVE_UNCONFIRMED = "the save could not be confirmed, because its reply could not be verified; the store may hold this write, and the next save asks before anything is replaced";
const SHAREABLE_SAVE_TEMP_MAY_REMAIN = "The shareable report package was not saved to the selected file. A temporary file may remain beside it.";
const LOCAL_PRIVATE_SAVE_TEMP_MAY_REMAIN = "The report package was not saved to the selected file. A temporary file may remain beside it.";
const REPORT_PACKAGE_SAVE_WORKER_FAILED = "REPORT-PACKAGE-SAVE-WORKER-FAILED";

/** The save's own error (`ReportPackageSaveCommandError`, a refusal or the atomic writer's)
 * other than the worker's failure, and whether the writer's temporary-file cleanup failed
 * with it (`cleanup_code`, `REPORT-PACKAGE-TEMP-CLEANUP-FAILED`). The error names no
 * temporary file: the writer's temporary name is not one of its members, so none is named. */
function readSaveCommandError(error: unknown): { cleanupFailed: boolean } | null {
  if (!error || typeof error !== "object" || error instanceof Error) return null;
  const { code, stage, message, cleanup_code } = error as { code?: unknown; stage?: unknown; message?: unknown; cleanup_code?: unknown };
  if (typeof code !== "string" || typeof stage !== "string" || typeof message !== "string" || code === REPORT_PACKAGE_SAVE_WORKER_FAILED) return null;
  return { cleanupFailed: typeof cleanup_code === "string" };
}

function shareableSaveFailureStatement(error: unknown, sent: boolean): string {
  if (!sent) return SHAREABLE_SAVE_NOT_WRITTEN;
  const command = readSaveCommandError(error);
  if (command?.cleanupFailed) return SHAREABLE_SAVE_TEMP_MAY_REMAIN;
  if (command) return SHAREABLE_SAVE_NOT_WRITTEN;
  // The memory pool's refusal and the ingress's refusal of the arguments precede admission.
  if (error instanceof ResourceUnavailableError) return SHAREABLE_SAVE_NOT_WRITTEN;
  if (error instanceof Error && error.message.startsWith("INVALID_REQUEST: ")) return SHAREABLE_SAVE_NOT_WRITTEN;
  return SHAREABLE_SAVE_OUTCOME_UNKNOWN;
}

/** A failed local-private package save's status: its diagnostic, led by the same statement
 * when the writer's temporary-file cleanup also failed. */
function localPrivateSaveFailureText(error: unknown): string {
  const diagnostic = formatPackageSaveError(error);
  return readSaveCommandError(error)?.cleanupFailed ? `${LOCAL_PRIVATE_SAVE_TEMP_MAY_REMAIN} ${diagnostic}` : diagnostic;
}

/** The local-private package request's control and its save's preparation, in that order:
 * `keep` receives the control result for the session's package state; a blocked control is
 * passed to `blocked`, at once, and ends here (null); otherwise the request's exact
 * submission (W-11) is taken and the save prepared. The save handler itself never holds the
 * control result: it is in this function's frame, which has ended before the native save is
 * awaited, and in whatever `keep` keeps. The session keeps it whole (`resultsSessionState.ts`):
 * on this route that state is the one place a caller can read the control's findings after
 * the save (DEL-12-02 REQ-006, AC-004), so its records are kept on purpose. */
async function controlAndPrepareReportPackageSave(
  request: object,
  privateIntent: boolean,
  model: PreviewModel,
  inputManifest: unknown,
  on: { keep: (controlled: ControlledRouteExport) => void; blocked: (diagnostic: string) => void }
): Promise<{ prepared: PreparedReportPackageSave; exactSubmission: ReturnType<typeof reportPackageExactSubmission> } | null> {
  const controlled = controlReportPackageRequest(request, privateIntent);
  on.keep(controlled);
  if (controlled.blocked || controlled.payload === null) {
    on.blocked(`REPORT-PACKAGE-REDACTION-BLOCKED: ${controlled.findings.length} finding(s) prevent package assembly or persistence.`);
    return null;
  }
  // W-11 (DEL-08-01 Design `exact-route-report-sections.md` §3.1, §3.6): a request
  // from an exact source carries the texts the native save binds, and its admission
  // is re-checked immediately before each send (null for a pressure-free request).
  const exactSubmission = reportPackageExactSubmission(request);
  const prepared = await prepareReportPackageSave(controlled, model, request, inputManifest, exactSubmission);
  return { prepared, exactSubmission };
}

/** The shareable save's preparation, for the session: the prepared save and the request (for
 * the exact re-check). The preparation returns its control result to this caller, as it does
 * to any caller; the session reads nothing of that result and keeps nothing of it (REQ-019
 * "Selection"; what the session keeps of a shareable save is its status and receipt), so the
 * result ends with this function's frame and is not held while the native save is awaited. */
async function prepareShareableSaveForSession(
  input: Parameters<typeof prepareShareableReportPackageSave>[0]
): Promise<Pick<Awaited<ReturnType<typeof prepareShareableReportPackageSave>>, "prepared" | "request">> {
  const { prepared, request } = await prepareShareableReportPackageSave(input);
  return { prepared, request };
}

/**
 * The workspace session: the six state hooks, all thirteen effects and every
 * handler, in one closure and in the order `AppSession` declared them.
 * `AppSession` in `App.tsx` calls it once and renders what it returns; nothing
 * else calls it.
 *
 * The order is kept because it carries meaning. The results hook bumps the two
 * basis refs during render, before `ruleCheckRunBasis` and `dormantOutputBasis`
 * read them. The layout effect on `[model]` advances `modelRevision` and
 * invalidates the solve gate. The mount effect keeps the first render's closure
 * on purpose. `runMenuCommandRef` is assigned on every render, so the native
 * menu listener, registered once, runs the current `runMenuCommand`.
 * `nextUiModelPublicationGeneration` is module state beside `commitModel`, so a
 * generation does not repeat across remounts.
 *
 * It returns six slices: `model`, `selection`, `results`, `operations`,
 * `project` and `chrome`. Each holds only what the view reads. Apart from the
 * chrome setters, the setters handed out are the two visibility sets
 * (`setHiddenEntityKeys`, `setIsolationSelectionKeys`) and the two run options
 * (`setSolverMode`, `setReportPackagePrivateIntent`). No setter of the model,
 * of a result, of an operations cell or of a project cell leaves the session:
 * those change only in its effects and handlers, where the stale-response
 * guards and the paths that clear computed state sit together.
 */
export function useWorkspaceSession() {
  // DEL-08-01 REQ-022: the report source sequence, advanced synchronously by every
  // report-bound cell below (model, results, runs, manifest, summary, rule check,
  // composition, within-run choice), and the session's report output outcomes. Both
  // belong to the session, not to the Report section's dormant subtree.
  const reportSource = useReportSourceSequence();
  const reportOutputs = useReportOutputOutcomes();
  const {
    uiPreferences, setUiPreferences,
    setSystemDark,
    resolvedTheme,
    activeSection, setActiveSection,
    activatedExpensiveSections, setActivatedExpensiveSections,
    toolkitFocus, setToolkitFocus,
    propertyTaskRequestSequenceRef,
    propertyTaskRequest, setPropertyTaskRequest,
    openMenu, setOpenMenu,
    armedCreationTool, setArmedCreationTool,
    viewportViewCommandRef,
    workspaceShellRef,
    workspaceBudgetRef,
    narrowWindow, setNarrowWindow,
    treeCollapsed, setTreeCollapsed,
    inspectorCollapsed, setInspectorCollapsed,
    treeToggleRef,
    inspectorToggleRef,
    activeResizeCleanupRef,
    operationTab, setOperationTab,
    setR3JourneyState,
    reviewDetailsOpen, setReviewDetailsOpen,
    issuesDrawerOpen, setIssuesDrawerOpen,
    stageSurface, setStageSurface,
    stageViewMemory, setStageViewMemory
  } = useChromeSessionState();
  const {
    model, setModel,
    knowledge, setKnowledge,
    projectSessionGeneration, setProjectSessionGeneration,
    projectSessionGenerationRef,
    uiModelRevision, setUiModelRevision,
    uiModelRevisionRef,
    modelPublicationGenerationRef,
    modelAssignment, setModelAssignment,
    modelHash, setModelHash,
    modelRevision,
    currentModel,
    activeModelIndex
  } = useModelSessionState(reportSource.owner.advance);
  // DEL-08-01 REQ-022 (round-two F1): the library-reference findings that apply to the
  // report's model are a report input. The store's publication is bridged into a sequenced
  // cell for this workspace's lifetime: a publication that changes the findings applicable to
  // the current model (a new or changed warning, or a clear) advances the report source in
  // the same synchronous step; one that changes nothing applicable (another project's, or
  // the same findings again) is adopted without advancing. A report captures this cell's
  // publication with its model and number, and derives the applicable findings from both.
  const [libraryRefFindingsState, setLibraryRefFindingsState, adoptLibraryRefFindingsState] =
    useSequencedState<LibraryRefFindingsState>(publishedLibraryRefFindings, reportSource.owner.advance);
  const libraryRefFindingsLatest = useRef<LibraryRefFindingsState>(libraryRefFindingsState);
  useEffect(() => {
    const reconcile = () => {
      const next = publishedLibraryRefFindings();
      const previous = libraryRefFindingsLatest.current;
      if (next === previous) return;
      libraryRefFindingsLatest.current = next;
      const model = currentModel.current;
      const applicable = (state: LibraryRefFindingsState) => (model ? JSON.stringify(currentLibraryRefFindings(model, state)) : "[]");
      if (applicable(previous) === applicable(next)) adoptLibraryRefFindingsState(next);
      else {
        setLibraryRefFindingsState(next);
        // DEL-04-06 REQ-013: a completed check of the model as it stands lists the
        // library-reference findings the store now publishes for it (a warning that
        // arrived after the engine's check, or a clear), without checking again.
        const standing = modelCheckRunRef.current;
        if (standing && standing.model === model && standing.solve.kind !== "unavailable") {
          setModelCheckRun(withLibraryRefFindings(standing, () => libraryRefDiagnostics(currentLibraryRefFindings(standing.model, next))));
        }
      }
    };
    const unsubscribe = subscribeLibraryRefFindings(reconcile);
    reconcile(); // a publication made before this lifetime subscribed
    return unsubscribe;
  }, [adoptLibraryRefFindingsState, currentModel, setLibraryRefFindingsState]);
  // Chrome-only canonical comparison. A revision shortcut is used only for a
  // verified snapshot, or the untouched initial loaded-source snapshot (which
  // makes no claim of a file save). Later revisions need a current owned hash.
  const [savedModelBasis, setSavedModelBasis] = useState<{
    generation: number; revision: number; hash: string | null;
    source: "loaded-source" | "open" | "create" | "save";
  } | null>(null);
  const savedBasisSequence = useRef(0);
  // The open replace prompt, if a save onto a stored project id is waiting for the user.
  const [replaceProjectPrompt, setReplaceProjectPrompt] = useState<ReplaceProjectPromptState | null>(null);
  // While the prompt is open, menu commands and shell accelerators are ignored.
  const replacePromptOpenRef = useRef(false);
  // The prompts' shared hold on that flag: set until the last open prompt closes.
  const modalHolds = useRef<ModalHolds | null>(null);
  if (!modalHolds.current) modalHolds.current = createModalHolds(replacePromptOpenRef);
  const holdModal = () => modalHolds.current!.hold();
  // Hand-overs (rule 2, `handOvers.ts`): a change on its way into the queue makes the session busy, and
  // none begins while a question holds the window (the shared modal flag), a dialog is open or a project
  // operation runs (`projectSessionBusy`).
  const handOversRef = useRef<HandOvers | null>(null);
  // Questions being decided (the guard's prompt, until the command it decided has begun).
  const decidingRef = useRef(0);
  // What became of work in hand whose form is not shown is said beside the review queue (`useHandOver`), in
  // the project session it was raised in and in no other.
  const reportHandOverRef = useRef<(message: string) => void>(() => {});
  if (!handOversRef.current) handOversRef.current = createHandOvers(() => decidingRef.current > 0 || projectSessionBusy(),
    (message, generation) => { if (generation === projectSessionGenerationRef.current) reportHandOverRef.current(message); },
    () => projectSessionGenerationRef.current, () => currentModel.current);
  const handOvers = handOversRef as MutableRefObject<HandOvers>;
  // The open "Units at creation" dialog (W-17 §3), if a blank project is waiting
  // for its units. It is modal in the same way as the replace prompt.
  const [blankProjectUnitsRequest, setBlankProjectUnitsRequest] = useState<BlankProjectUnitsRequest | null>(null);
  const projectUnitsDialogOpenRef = useRef(false);
  // The open Save Model Document… dialog (DEL-15-01 W-6a), modal in the same way.
  const [modelDocumentSaveRequest, setModelDocumentSaveRequest] = useState<ModelDocumentSaveDialogRequest | null>(null);
  const modelDocumentSaveDialogOpenRef = useRef(false);
  // The open Save Handoff… dialog (DEL-15-01 W-6b), modal in the same way.
  const [handoffSaveRequest, setHandoffSaveRequest] = useState<HandoffSaveDialogRequest | null>(null);
  const handoffSaveDialogOpenRef = useRef(false);
  // The open Save Shareable Report Package… dialog (W-18b, DEL-08-01 Design `report-user-release.md`
  // §2.2), modal in the same way. The selection lives only in the dialog and the one save it starts.
  const [userReleaseRequest, setUserReleaseRequest] = useState<UserReleaseDialogRequest | null>(null);
  const userReleaseDialogOpenRef = useRef(false);
  // The open Export MBF… dialog (DEL-17-04 slice 4b.2b), modal in the same way.
  const [mbfExportRequest, setMbfExportRequest] = useState<MbfExportDialogRequest | null>(null);
  const mbfExportDialogOpenRef = useRef(false);
  // File > Import MBF… (DEL-17-04 §4.1, §4.8.6): the open dialog's request, its modal hold (in every list that holds
  // project commands), and the request's one logical retirement (the dialog's close, or after Adopt the import
  // flow's; a session's end calls the same one, so only the first call sends anything).
  const [mbfImportRequest, setMbfImportRequest] = useState<MbfImportDialogRequest | null>(null);
  const mbfImportDialogOpenRef = useRef(false);
  const [mbfImportRetirement] = useState(() => mbfImportRetirementOwner(() => {
    if (isTauriRuntime()) void retireMbfImportSession();
  }));
  // The session's ownership of the export's retirements and of a closed dialog's save (`mbfExportSession.ts`): one
  // logical retirement per close, unmount or session end.
  const [mbfExportRetirement] = useState(() => mbfExportRetirementOwner(retireMbfExportSession));
  // The stored project this session is, at the revision it last opened or wrote:
  // its id and stored envelope hash. Set wherever an open or a write lands for
  // this project session, whether or not a later edit superseded the request,
  // so a save in place always carries the revision this session itself last saw.
  const storedBaseRef = useRef<{ projectId: string; value: string | null } | null>(null);
  /** Repair b: the stored base of `projectId` (a write in place), retired where its write is dispatched; the base the
   * write names is returned. Null (a copy, or another project's base) retires nothing. */
  function retireStoredBase(projectId: string | null): string | null {
    if (projectId === null || storedBaseRef.current?.projectId !== projectId) return null;
    const base = storedBaseRef.current.value;
    storedBaseRef.current = null;
    return base;
  }
  /** Repair e: a write in place whose reply named another model or project, or could not be read. The store may
   * hold it: the write's sentence says its reply could not be verified, never that it failed or was not saved. */
  const replyUnverified = (kind: "save" | "create", reason: string | null) =>
    `The ${kind}'s reply could not be verified${reason ? `: ${reasonText(reason)}` : ""}. The store may hold this write; the next save asks before anything is replaced. ${CHECK_LAST_SAVED}`;
  /** A reason inside a sentence: without the transport's "Error: " and without its own closing period. */
  const reasonText = (reason: string) => reason.replace(/^Error: /, "").replace(/\.$/, "");
  /** Agent 0 (PR 644, after the bounded reading): a dispatched write whose reply verified (whole, naming this project and
   * model) but is not this write's own (`replyIsOfThisWrite`): the store holds a revision of the project, not shown to be
   * this write, so the ending is the third class, never "Saved" or "Created". */
  const replyNotOwn = (kind: "save" | "create") =>
    `The ${kind}'s reply is not this write's own: the store may hold this write, and the next save asks before anything is replaced. ${CHECK_LAST_SAVED}`;
  const blankReplyNotOwn = (asked: { name: string; id: string }) =>
    `The create's reply is not this write's own: the store may hold this write, as the new blank project "${asked.name}"${asked.id ? ` (${asked.id})` : ""}; this window did not open it and kept the working model. ${checkSentence(asked.name, writeSentAt.current)}`;
  /** C (round four): the reply of a dispatched write named the requested model and project, but its hashes do not match. */
  const REPLY_HASHES_UNVERIFIED = "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the reply's hashes do not match what was written";
  const REPLY_IDENTITY_MISMATCH = "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the returned project identity does not match the requested project";
  const REPLY_MODEL_DIFFERS = "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the returned model differs from the requested model; the store never rewrites a model document";
  /** Round two (Gemini's should-fix 2; commit 10's rule, every unconfirmed statement carries the service's sentence and
   * code): why a copy's reply did not confirm it, in the integrity check's own sentence. */
  const copyReplyReason = (identityMismatch: boolean, responseModelChanged: boolean, verifiedResponse: boolean) =>
    identityMismatch ? REPLY_IDENTITY_MISMATCH : responseModelChanged ? REPLY_MODEL_DIFFERS : !verifiedResponse ? REPLY_HASHES_UNVERIFIED : null;
  /** C: whether a failure came after the write was dispatched: the write returned, a native reply was delivered and could
   * not be read (`NativeReplyUnreadableError`, raised only once the host call resolved), or the failure names its reply. */
  // R2 (round two's finding 5): the integrity code is read only where a refusal puts it, never searched for in the
  // whole text, so an identifier that contains it (a project id in a stored-run refusal) changes nothing.
  const afterDispatch = (replied: boolean, error: unknown) => replied || error instanceof NativeReplyUnreadableError || failureCode(String(error)) === "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY"
    // The wording piece's sixth commit (Agent 0, on the read-only determination): the ingress refuses the transport's
    // fallback resend of a call whose first send may already have committed (Tauri 2.11.1's ipc-protocol.js), so the
    // store may hold this write.
    || isRawBodyRefusal(String(error));
  /** C: a copy not taken up, named by the id and name it asked for, never by an unverified reply's. */
  const copyAsked = (copy: CopyRequest, why: "unconfirmed" | "entered" | "changed") => ({ name: copy.renamed.project.name, id: copy.renamed.project.id, why, sentAt: writeSentAt.current });
  /** C: a New Blank whose create reply could not be verified: not taken up, named by the id asked for. */
  /** B32 (Agent 0): a New Blank whose create was not confirmed, named by the name it asked for. */
  const blankUnconfirmedOutcome = (message: string, name: string, reason: string | null) =>
    unconfirmed(message, blankUnconfirmed(name, { message, failure: reason, sentAt: writeSentAt.current }));
  const blankReplyUnverified = (asked: { name: string; id: string }, reason: string) =>
    `The create's reply could not be verified: ${reasonText(reason)}. The store may hold this write, as the new blank project "${asked.name}"${asked.id ? ` (${asked.id})` : ""}; this window did not open it and kept the working model. ${checkSentence(asked.name, writeSentAt.current)}`;
  /** The wording piece's fourth defect (Agent 0): what failed after an open or an import was done, told as a notice of
   * that project session; the status stays "Opened" or "Imported", and the failure is behind Details. */
  const tellAfterDone = (what: Parameters<typeof afterDone>[0], failure: string | null) => {
    const said = afterDone(what, failure);
    // The notice that says the project shows as edited also ends when it no longer does (`after-open-edited`).
    publishProjectNotice(said.line, said, failure, what === "project-model" ? "after-open-edited" : "after-open");
  };
  /** C finding 4: a save or create whose model hash came back empty writes nothing, and says so. */
  /** `speak`: how the refusal is said; a save's own `say` (so that a guarded command's Save first carries it, B13). */
  function hashRefused(refused: string, copy: boolean, owner: StatusOwner, operation: ProjectOperation, again = "Save again.", speak: (operation: ProjectOperation, outcome: ProjectOutcome) => void = (op, outcome) => publish(owner, op, outcome)) {
    speak(operation, ownNotDone(`${refused}: the model's hash could not be computed, so nothing was written${copy ? " and this command changed nothing" : ""}. ${again}`));
  }
  /** DEL-07-11 REQ-011 (Agent 0's form): a refusal in the desktop's own words, the band's first line by rules 1 and 2. */
  const ownNotDone = (message: string) => notDone(message, ownRefusal(message));
  /** B13 on the handoff's path: the save-first's refusal, its code and words carried, its Details whole (PR 689's final
   * repair, item 2: a renamed copy's id). */
  const carryingSave = (refusal: { said: Said; message: string }) =>
    carrying(asSaid(""), refusal.said.code, [refusal.said.line ? `Not saved: ${refusal.said.line}` : "Not saved.", refusal.message, ...refusal.said.details.filter((item) => item !== refusal.message)]);
  /** B9 (Agent 0): a write in place, or Save as New's create, whose reply could not be verified (its code where it has
   * one); B9's family for a reply that is not this write's own. The message is the session's own sentence. */
  const replyUnverifiedOutcome = (kind: "save" | "create", reason: string | null) => {
    // The wording piece's ninth commit (Agent 0): on the raw-body refusal the message is the native refusal's own sentence
    // and nothing composed around it; the after-dispatch sentence (the next save asks…, to see whether it does…) is untrue
    // in a window that can no longer save, and the message is also the Project page's line.
    const message = isRawBodyRefusal(reason) ? reason! : replyUnverified(kind, reason);
    return unconfirmed(message, projectUnconfirmed({ message, failure: reason }));
  };
  const replyNotOwnOutcome = (kind: "save" | "create") => {
    const message = replyNotOwn(kind);
    return unconfirmed(message, projectUnconfirmed({ message }));
  };
  function recordStoredBase(envelope: LocalProjectEnvelope) {
    storedBaseRef.current = { projectId: envelope.summary.project_id, value: envelope.project_envelope_hash?.value ?? null };
  }
  // Service fulfillment is our observable landed-write order, before canonical
  // verification can complete out of order. This is not a backend commit clock.
  const persistedWriteObservation = useRef(0);
  const latestVerifiedWriteObservation = useRef(0);
  // `modelRevision` is the model revision the hash was computed for (`modelRevision.current`).
  const modelHashOwner = useRef<{ generation: number; revision: number; modelRevision: number } | null>(null);
  const currentHashOwned = modelHashOwner.current?.generation === projectSessionGeneration &&
    modelHashOwner.current?.revision === uiModelRevision;
  const modelEdited = Boolean(model && isLocalModelEdited(savedModelBasis, projectSessionGeneration,
    uiModelRevision, currentHashOwned, modelHash));
  // The unsaved-changes guard reads the current notion when a command starts, as current as the queue it
  // reads with it (`useLiveState`): a model published since the last render (an apply that also took its
  // change out of the queue, an undo) counts as edited until the render decides, so that no work falls
  // between the two in the same turn.
  /** When the last project write was sent (a copy's or a new blank's check names it, to the minute). */
  const writeSentAt = useRef(0);
  const renderedEdited = useRef(modelEdited);
  renderedEdited.current = modelEdited;
  const renderedModel = useRef(model);
  renderedModel.current = model;
  // Rule b, words follow state: a sentence about the work at stake is composed once the session has rendered what
  // has just changed (a copy just adopted is saved; `modelEditedRef` counts a model published since the last render
  // as edited until that render decides, which is right for asking and wrong for telling).
  const [, setRenderTick] = useState(0);
  const renderWaiters = useRef<Array<() => void>>([]);
  useEffect(() => {
    if (renderWaiters.current.length === 0) return;
    for (const resolve of renderWaiters.current.splice(0)) resolve();
  });
  // Resolves at once when no model was published since the last render (the rendered notion is then exact), else
  // once the session has rendered it.
  const afterRender = () => currentModel.current === renderedModel.current
    ? Promise.resolve()
    : new Promise<void>((resolve) => { renderWaiters.current.push(resolve); setRenderTick((tick) => tick + 1); });
  const modelEditedRef = useMemo<MutableRefObject<boolean>>(() => ({
    get current() { return renderedEdited.current || currentModel.current !== renderedModel.current; },
    set current(_ignored: boolean) { /* derived; set by rendering */ }
  }), [currentModel]);
  // Work entered and not yet part of the model (`unsavedChangesGuard.ts`), rule 1: every queued change
  // (a single change, or a member of a batch not withdrawn) is at stake for as long as it is queued,
  // whatever any earlier save wrote. Nothing remembered of earlier writes, bases or receipts takes one
  // out of what the guard asks about, the stake or the toolbar's note. A change whose stored record the
  // reopen will refuse to queue again (the requeue rule, `storedRecordRequeue.ts`) is named with the
  // rule's own reason and remedy. The run sheet's work (read through the shell, which holds the sheet)
  // is kept by no save.
  const runSheetWorkRef = useRef<() => RunSheetWork>(() => NO_RUN_SHEET_WORK);
  // Notifies the toolbar when the sheet's open editor changes (it renders nothing of the session).
  const runSheetSubscribeRef = useRef<(listener: () => void) => () => void>(() => () => {});
  // The live queue (single changes, and the members of batches not withdrawn) is read from its cells as
  // last set (`operationsSessionState.ts`, `useLiveState`), not as last rendered: a change queued in the
  // same turn as a quit, a reload or a replacing command is at stake at once.
  // Save as a new project, once its copy's write is verified (C3): the renamed model, its hash and the
  // registration keys of the batches kept live on it (re-registered when the rename publishes a model
  // revision); every other live batch is withdrawn.
  const renameRebase = useRef<{ to: PreviewModel; hash: ModelHashEvidence; keep: ReadonlySet<string> } | null>(null);
  /** The queued batches a save in place carries: every batch not withdrawn. */
  function writtenBatches(): QueuedBatch[] {
    return queuedBatchesLive.current.filter((entry) => !entry.retired);
  }
  /** The live queue by registration (C4): each single change by the session's own queue_id and each member
   * of a live batch by its registration key and position. An id a person or a file supplied (a batch_id,
   * an operation_id) is a label only. */
  function liveRegistrations(intents: readonly EditorOperationIntent[] = editorIntentsLive.current, batches: readonly QueuedBatch[] = queuedBatchesLive.current): { id: string; record: unknown }[] {
    return [
      ...intents.map((intent) => ({ id: `intent:${intent.queue_id ?? intent.operation_id}`, record: intent as unknown })),
      ...batches.filter((entry) => !entry.retired).flatMap((entry) => (entry.batch.operations as unknown[]).map((record, index) => ({ id: `batch:${entry.key}#${index}`, record })))
    ];
  }
  const refusalCache = useRef(new Map<string, string | null>());
  type QueueRecordStatus = { key: string; refusal: string | null; standing?: EngineStanding };
  function statusesOf(records: readonly unknown[]): QueueRecordStatus[] {
    return records.map((record) => {
      const key = recordContentKey(record);
      if (!refusalCache.current.has(key)) refusalCache.current.set(key, requeueRefusal(record));
      return { key, refusal: refusalCache.current.get(key)! };
    });
  }
  /** The live queue's records by registration, each with the reopen's refusal, if any, and the operation
   * engine's last word on it (what the prompt's remedy follows). */
  function queueStatus(): QueueRecordStatus[] {
    return liveRegistrations().map(({ id, record }) => ({ ...statusesOf([record])[0], standing: engineStanding(id) }));
  }
  /** The operation engine's last word on a queued registration: passed, refused, or not checked. */
  function engineStanding(id: string): EngineStanding {
    if (id.startsWith("intent:")) {
      const outcome = operationOutcomes[id.slice("intent:".length)];
      if (!outcome) return "unknown";
      const refused = outcome.diagnostics?.some((item) => item.severity === "blocking" || item.severity === "error") || Object.values(outcome.validation ?? {}).some((value) => /blocked|failed|refused/.test(String(value)));
      return refused ? "refused" : "passed";
    }
    const key = id.slice("batch:".length).replace(/#\d+$/, "");
    const outcome = batchOutcomes[key];
    if (!outcome) return "unknown";
    return outcome.validation.batch_validation_status === "passed" && outcome.validation.schema_validation === "passed" ? "passed" : "refused";
  }
  function groupRefused(statuses: readonly QueueRecordStatus[]) {
    const groups = new Map<string, { reason: string; count: number; standing?: EngineStanding }>();
    for (const status of statuses) {
      if (status.refusal === null) continue;
      const groupKey = `${status.refusal}\u0000${status.standing ?? ""}`;
      const group = groups.get(groupKey) ?? { reason: status.refusal, count: 0, ...(status.standing ? { standing: status.standing } : {}) };
      group.count += 1;
      groups.set(groupKey, group);
    }
    return [...groups.values()];
  }
  function unappliedWork(): UnappliedWork {
    const sheet = runSheetWorkRef.current();
    const statuses = queueStatus();
    const refused = groupRefused(statuses);
    return {
      runSheetRows: sheet.draftRows,
      runSheetEditedRows: sheet.editedRows,
      queuedChanges: statuses.filter((status) => status.refusal === null).length,
      enterAgainChanges: refused.reduce((sum, group) => sum + group.count, 0),
      refused
    };
  }
  /** Whether this one write's reply shows the store holds what this write sent (the model and the
   * editor intents), the one place this is decided. It says nothing of any other write.
   * - A reply carrying the stored editor intents (the browser preview's store): verified, and its
   *   intents equal, by content and occurrence, the intents this write sent.
   * - A native write, fresh or a reopened run's re-save: the native store writes the model and this
   *   request's editor intents in one immediate transaction (native_persistence.rs run_save and
   *   stored_save.rs run_save: stage_save, finish_save, commit, with `editor_intents` taken from this
   *   request). The reply carries no digest of the intents, so they are taken as stored when the reply
   *   is verified, which confirms this write's stored model hash.
   * - `envelope_basis_kept` (stored_save.rs run_save) asserts only that the payload this request staged
   *   from what it sent has the hash of the basis payload this request named, so the basis's stored
   *   evidence was reused. A kept reply is not confirmed when the payload hash it reports is not the named
   *   basis's (a reply that contradicts its own flag), nor when this request carried a queued change: the
   *   basis it kept held none of them, so it confirms nothing this request added (C5). */
  function thisWriteConfirmed(reply: LocalProjectEnvelope & { native?: NativeProjectSave }, sent: readonly unknown[], verified: boolean, namedBasisPayload: string | null, carriedCount: number): boolean {
    // The model first: `verified` is this write's model and envelope checks (the stored model hash is
    // this request's). Nothing about the records is read from a reply whose model is not confirmed.
    if (!verified) return false;
    try {
      if (reply.native !== undefined) {
        if (!reply.native || typeof reply.native !== "object") return false;
        const restored = reply.native.restored;
        if (restored !== undefined && restored !== null) {
          if (typeof restored !== "object" || typeof restored.envelope_basis_kept !== "boolean" || typeof restored.envelope_payload_hash !== "string") return false;
          if (restored.envelope_basis_kept && restored.envelope_payload_hash !== namedBasisPayload) return false;
          // A reply that kept the earlier envelope confirms nothing this request added: the named basis held
          // no queued change of this session's, so a request that carried one cannot have kept it.
          if (restored.envelope_basis_kept && carriedCount > 0) return false;
        }
        return true;
      }
      const stored = reply.editor_intents;
      if (!Array.isArray(stored) || stored.length !== sent.length) return false;
      const counts = new Map<string, number>();
      for (const record of sent) { const key = recordContentKey(record); counts.set(key, (counts.get(key) ?? 0) + 1); }
      for (const record of stored) {
        const key = recordContentKey(record);
        const left = counts.get(key) ?? 0;
        if (left <= 0) return false;
        counts.set(key, left - 1);
      }
      return true;
    } catch {
      // A reply this function cannot read whole confirms nothing.
      return false;
    }
  }
  /** Readers G, G2 and I (Agent 0): whether a write's reply is of THIS write, the one condition under which it is taken as
   * the write's own (its stored base, its take-up, "Saved"/"Created"). The reply is verified, and the envelope hash this
   * window COMPUTED over what the reply returns is the one it COMPUTED over what this write sent (the hash covers the
   * model, the records, the proposal, the review target, the result and the run, so another revision's reply differs).
   * No stored or sent claim enters it (reader I: a reopened run's unchanged re-save sends the history's stored claim,
   * which may be stale or absent). Where the window computes neither (the native store's writes that hold a result, a
   * reopened run's re-save there, and a save that keeps the stored proposal), the reply is verified and confirms the
   * write: the premise REQ-006 states. One computed and not the other is not this write's own. */
  function replyIsOfThisWrite(computedSent: ProjectEnvelopeHashEvidence | null, computedReply: ProjectEnvelopeHashEvidence | null, verified: boolean, confirmed: boolean): boolean {
    if (!verified) return false;
    if (!computedSent && !computedReply) return confirmed;
    if (!computedSent || !computedReply) return false;
    return computedSent.value === computedReply.value;
  }
  /** What this save wrote of the queued changes it carried (information only, never a ground for not asking). Read only
   * on the ending of a write whose reply is its own, which stores everything it carried. */
  function savedQueueOf(carried: readonly unknown[]): SavedQueue {
    const statuses = statusesOf(carried);
    return { requeue: statuses.filter((status) => status.refusal === null).length, refused: groupRefused(statuses) };
  }
  // Save as a new project renames the working model: the renamed document is the same work, so a
  // decision taken before the rename still holds after it.
  const renamedModels = useRef(new WeakMap<PreviewModel, PreviewModel>());
  function workingModelIdentity(): unknown {
    let identity = currentModel.current;
    while (identity && renamedModels.current.has(identity)) identity = renamedModels.current.get(identity)!;
    return identity;
  }
  /** What is at stake now; the queued part by registration (C4), so a change removed and an identical one
   * queued is work entered. */
  function captureStake(): WorkStake {
    return { model: workingModelIdentity(), edited: modelEditedRef.current, queued: liveRegistrations().map((registration) => registration.id), sheet: new Set(runSheetWorkRef.current().items) };
  }
  /** DEL-07-11 REQ-011 (Agent 0): who may set the status. A command begins once, at its first act (`beginCommand`, the
   * only source of a `StatusOwner`): a prompt's opening is its command's begin, each Export MBF attempt is one, and the
   * operation acquired after a prompt's confirmation continues the command and begins nothing. Its ownership is its
   * request and the project session it began in; a command that adopts a project carries it into the new session
   * (`advanceProjectSession`). A publication that sets the status takes the ownership as an argument the compiler
   * requires, and the status decides (`publishedBy`): still the owner, it sets the status; no longer the owner (a newer
   * command began, or the project session changed), its sentence goes where the session attributes it (`elsewhere`, a
   * notice) or nowhere, where that is the rule. The table of where each command begins is in the PR's description. */
  function ownsStatus(owner: StatusOwner): boolean {
    return owner.request === projectRequest.current && owner.generation === projectSessionGenerationRef.current;
  }
  /** The request a publication is made for: -1 for a command of an earlier project session, which owns nothing. */
  const requestOf = (owner: StatusOwner) => (owner.generation === projectSessionGenerationRef.current ? owner.request : -1);
  function publish(owner: StatusOwner, operation: ProjectOperation, outcome: ProjectOutcome, details: string | null = null, backupOf: number | null = null, elsewhere: NoticeSource | null = null): boolean {
    const owned = ownsStatus(owner);
    publishProject(requestOf(owner), operation, outcome, details, backupOf, elsewhere);
    return owned;
  }
  /** Words added to the line the command still owns (library warnings found after an open). */
  function addToStatus(owner: StatusOwner, addition: string) {
    addToProjectMessage(requestOf(owner), addition);
  }
  /** Issue 519 under ownership: a write's outcome that arrives late takes the status while its command still owns it
   * (a notice, or the command's own refusal of a quit, published while it ran, does not change that); otherwise it is
   * added to the newer line, as Issue 519 rules. */
  function settleLate(owner: StatusOwner, operation: ProjectOperation, outcome: ProjectOutcome, addition: string, backupOf: number | null = null) {
    settleLateProject(requestOf(owner), operation, outcome, addition, backupOf);
  }
  /** The command whose unsaved-changes guard is asking: its Save first continues it (Save Local Project's flow under its
   * ownership), and begins nothing. */
  const guardedCommand = useRef<StatusOwner | null>(null);
  /** Why a guarded command did not go ahead, said once the session has rendered what the guard and its save did
   * (rule b): the work kept, as it then stands. */
  /** A guarded command's refusal as the Project page tells it (also History's Open State, round two's finding 1). */
  function guardOutcomeOf(refused: string, decision: Pick<UnsavedChangesDecision, "detail" | "opened" | "written" | "copy"> & { outcome: Exclude<UnsavedChangesOutcome, "proceed"> }, command: GuardedCommand): ProjectOutcome {
    const { outcome } = decision;
    // B13 (Agent 0): a Save first that ended in a refusal of its own: that refusal, carried by the command's; and a Save
    // first whose write was not confirmed, whose code (the raw-body refusal's) chooses its words.
    const said = projectSaveSaid.current;
    const saveFirst = (outcome === "not-saved" && said?.kind === "not-done") || (outcome === "not-confirmed" && said?.kind === "unconfirmed")
      ? { lead: said.kind === "not-done" ? "Not saved" : "Save not confirmed", said: said.said, message: said.message } : null;
    return guardRefusalOutcome(outcome, refused, { edited: modelEditedRef.current, unapplied: unappliedWork() }, decision, command, saveFirst);
  }
  function sayRefusal(owner: StatusOwner, operation: ProjectOperation, refused: string, decision: Pick<UnsavedChangesDecision, "detail" | "held" | "opened" | "written" | "copy"> & { outcome: Exclude<UnsavedChangesOutcome, "proceed"> }, command: GuardedCommand) {
    const { outcome, held = [] } = decision;
    const say = () => {
      publish(owner, operation, guardOutcomeOf(refused, decision, command));
      if (outcome !== "entered-while-asked") return;
      // Repair e: the held change is said as waiting until it has been handed over, then as added or not; the
      // sentence is replaced only while its command still owns the status (`publish`; a notice does not change that).
      void heldSettled(held).then((added) => {
        if (added === null) return;
        publish(owner, operation, ownNotDone(enteredWhileAskedRefusal(refused, added ? "added" : "not-added")));
      });
    };
    // Said at once unless a model was published since the last render (a copy just adopted).
    if (currentModel.current === renderedModel.current) say();
    else void afterRender().then(say);
  }
  /** C5: the one place a save's continuation (Save, then quit, close, open or create) is decided. It goes
   * on only when the save landed, its reply was verified and confirmed, no work was entered since the
   * person chose Save, and the write carried every registration that was at stake when the person chose
   * it (a copy's withdrawn batch, or anything omitted, stops it, and the reason says what was not kept). */
  function saveContinuation(stake: WorkStake, landed: LandedProjectSave | null): SaveContinuation {
    if (!landed) return { proceed: false, outcome: "not-saved" };
    // The write returned a reply that could not be verified: the store may hold it (repair e, never "not saved").
    if (landed.unverifiable) return { proceed: false, outcome: "not-confirmed", detail: SAVE_UNCONFIRMED, written: "in-place-unverified" };
    // C (round four): a copy written and not taken up says what happened to it, by the id it asked for; it is not
    // read as a save that left something out or did not confirm.
    // The one adoption check (C2, the guard's `enteredSince`), read once: work entered since, a hand-over in progress,
    // or a submission waiting at the gate (C1), pressed while the save ran and not yet queued.
    const entered = enteredSince(stake);
    // The commit 10 repair (second reader): a copy whose write could not be confirmed is said as that, its code and its
    // possible write kept, even when work was entered while it ran; the work entered is kept and the guard's sentence
    // names it among what was kept.
    if (landed.notTakenUp && (!entered || landed.notTakenUp.why === "unconfirmed")) {
      const { name, id, why } = landed.notTakenUp;
      // Only a verified copy is said to have been written; one whose reply could not be verified was sent (C).
      // Round two's finding 9: the fact that work was entered while the save ran stays with the statement, in the
      // guard's own words, beside the copy's possible write.
      const whileSaving = entered ? `; ${ENTERED_WHILE_SAVING}` : "";
      return { proceed: false, outcome: "not-confirmed", written: why === "unconfirmed" ? "copy-unverified" : "copy-verified", copy: { name, id, sentAt: landed.notTakenUp.sentAt, entered }, detail: why === "unconfirmed"
        ? `a copy was sent to be saved as a new local project, "${name}" (${id}), and ${COPY_NOT_TAKEN_UP_WHY[why]}, so this window did not take it up; the store may hold this copy${whileSaving}`
        : `the save wrote a copy as a new local project, "${name}" (${id}), and this window did not take it up: ${COPY_NOT_TAKEN_UP_WHY[why]}` };
    }
    if (entered) return { proceed: false, outcome: "entered-during-save" };
    const missing = stake.queued.filter((id) => !landed.written?.has(id));
    if (missing.length > 0) {
      const withdrawn = landed.withdrawn ?? [];
      const detail = withdrawn.length > 0
        ? `the save withdrew queued batch${withdrawn.length === 1 ? "" : "es"} ${withdrawn.join(", ")}, prepared on the old project's model`
        : `${missing.length} queued change${missing.length === 1 ? " was" : "s were"} not in that save`;
      // The copy the save took up is the project now open (repair e): named, not left as "nothing was replaced".
      const opened = landed.adopted === true && currentModel.current?.project.id === landed.projectId
        ? `"${currentModel.current.project.name}" (${landed.projectId})` : undefined;
      return { proceed: false, outcome: "not-kept", detail, ...(opened ? { opened } : {}) };
    }
    if (!landed.verified) return { proceed: false, outcome: "not-confirmed" };
    return { proceed: true };
  }
  /** What a write carried of the queue, taken from the value it wrote (`combinedContext`'s source). */
  function carriedQueueRecords(intents: readonly EditorOperationIntent[], batches: readonly QueuedBatch[]): unknown[] {
    return [...intents, ...batches.filter((entry) => !entry.retired).flatMap((entry) => entry.batch.operations as unknown[])];
  }
  // The saved project a row of the Project page is opening, while its open runs.
  const [openingProject, setOpeningProject] = useState<string | null>(null);
  // The Save Local Project that landed, for the continuations that ran it
  // (the guard's "Save first" and Save Model State's prerequisite save).
  const projectSaveLanded = useRef<LandedProjectSave | null>(null);
  /** The last outcome Save Local Project's flow said (DEL-07-11 REQ-011), for a command that ran it first (Save
   * Handoff): a save-first that ended cancelled or not confirmed leads that command's statement. */
  const projectSaveSaid = useRef<ProjectOutcome | null>(null);
  /** B2 (Agent 0, rounds one and two): the project ids that an ambiguous save or create of this model may have written
   * (INGRESS-RAW-BODY-REQUIRED on a call begun before the window knew it could no longer write: its first send may have
   * stored it). File > Save Local Project and File > Save as New Local Project write under the model's own id; the
   * conflict prompt's "Save as a new project" under the renamed copy's. Cleared only when the model in the window is
   * replaced (`advanceProjectSession`); New Blank records nothing. The Project page reads whether any is recorded; B3's
   * exception reads whether a later save's target is among them. */
  const saveUnconfirmedIds = useRef(new Set<string>());
  const [saveUnconfirmed, setSaveUnconfirmed] = useState(false);
  function noteSaveUnconfirmed(error: unknown, targetId: string) {
    if (!isRawBodyRefusal(String(error)) || refusalIsCertain(error)) return;
    saveUnconfirmedIds.current.add(targetId);
    setSaveUnconfirmed(true);
  }
  /** Round one's B3, round two's B2 and B3 (Agent 0): a save or create refused for certain (begun after the window could
   * no longer write) wrote nothing, and says so in the certain form, its lead "Not saved", the identifiers the unconfirmed
   * form keeps (`behind`) beside the service's sentence behind Details. The one exception: a save whose target id an
   * earlier ambiguous save or create in this window may have written keeps the unconfirmed form whole. Null where the
   * certain form does not apply. */
  function certainSaveRefusal(error: unknown, targetId: string, ...behind: readonly string[]): ProjectOutcome | null {
    if (!isRawBodyRefusal(String(error)) || !refusalIsCertain(error)) return null;
    if (saveUnconfirmedIds.current.has(targetId)) return null;
    const sentence = plainFailureText(error) ?? nativeFailureText(error);
    return notDone(sentence, alsoBehind(certainNotWritten(sentence), ...behind));
  }
  // What Save Model Document… saves: the session's current model and its hash,
  // only while that hash is owned by the current generation and revision.
  const modelDocumentSaveBasisRef = useRef<{ model: PreviewModel | null; modelHash: ModelHashEvidence | null }>({ model: null, modelHash: null });
  modelDocumentSaveBasisRef.current = { model, modelHash: currentHashOwned ? modelHash : null };

  const {
    selection, setPrimarySelection,
    orderedSelection, setOrderedSelection,
    orderedSelectionRef,
    hiddenEntityKeys, setHiddenEntityKeys,
    isolationSelectionKeys, setIsolationSelectionKeys,
    treePublication,
    handleTreePublication,
    selectedPipeRefs
  } = useSelectionSessionState();
  const {
    result, setResult: setResultCell,
    fullResultCopy, setFullResultCopy,
    historicalRun, setHistoricalRun: setHistoricalRunCell,
    currentSolvedResult,
    renderableSolvedResult,
    numericallyEligible,
    integrityBound,
    numericalHealth,
    numericalHealthHold,
    packageStandingGround,
    analysisRun, setAnalysisRun: setAnalysisRunCell,
    resultBasisRef,
    analysisBasisRef,
    inputManifest, setInputManifest: setInputManifestCell,
    ruleCheckAggregate, setRuleCheckAggregate: setRuleCheckAggregateCell,
    ruleCheckReportRun, heldRuleCheckRun, setRuleCheckReportRun,
    ruleCheckAggregateRef, ruleCheckReportRunRef,
    proposal, setProposal,
    selectedReviewTarget, setSelectedReviewTarget,
    solveJob, setSolveJob,
    solveProof, setSolveProof,
    running, setRunning,
    solverMode, setSolverMode,
    reportComposition, setReportComposition, reportCompositionRef,
    reportPackagePrivateIntent, setReportPackagePrivateIntent,
    reportPackageBusy, setReportPackageBusy,
    reportPackageRedaction, setReportPackageRedaction,
    reportPackageRoute, setReportPackageRoute,
    reportPackageRequestGenerationRef,
    reportPackageBusyGenerationRef,
    solveRunGate,
    ruleRevisionGate,
    currentSolvedResultRef,
    currentInputManifestRef,
    activeSolveJob,
    solveCancellationTombstones,
    comparison,
    comparisonUnavailable,
    packagedWithinRun,
    withinRun,
    droppedWithinRunBases,
    heldWithinRunSelection,
    heldWithinRunSelectionRef,
    setHeldWithinRunSelection,
    setDroppedWithinRunBases
  } = useResultsSessionState(reportSource.owner.advance);
  // DEL-16-03, Commit (P6): the held values an editor commit reads at publication, written synchronously at each of
  // their setters (not at the last render), so a value published in the same batch as the commit is seen. The cells
  // are written only through these setters; a functional update resolves against the same latest value the cell does.
  type EditorHeld = { result: typeof result; historicalRun: typeof historicalRun; analysisRun: typeof analysisRun; inputManifest: typeof inputManifest; ruleCheckAggregate: typeof ruleCheckAggregate };
  const editorHeld = useRef<EditorHeld>({ result, historicalRun, analysisRun, inputManifest, ruleCheckAggregate });
  const [{ setResult, setHistoricalRun, setAnalysisRun, setInputManifest, setRuleCheckAggregate }] = useState(() => {
    const held = <K extends keyof EditorHeld>(key: K, write: React.Dispatch<React.SetStateAction<EditorHeld[K]>>): React.Dispatch<React.SetStateAction<EditorHeld[K]>> =>
      (action) => {
        const next = typeof action === "function" ? (action as (previous: EditorHeld[K]) => EditorHeld[K])(editorHeld.current[key]) : action;
        editorHeld.current[key] = next;
        write(next);
      };
    return { setResult: held("result", setResultCell), setHistoricalRun: held("historicalRun", setHistoricalRunCell), setAnalysisRun: held("analysisRun", setAnalysisRunCell),
      setInputManifest: held("inputManifest", setInputManifestCell), setRuleCheckAggregate: held("ruleCheckAggregate", setRuleCheckAggregateCell) };
  });
  // C2 interim (DEL-04-05 `c1-native-custody-plan.md` slice 4): the inputs each native record was
  // built with, so a C2 consumer's full record is the same record, built on the full copy.
  const nativeRunInputs = useRef(new WeakMap<object, { inputManifest: CurrentSessionInputManifestEvidence; ruleCheckAggregate: RuleCheckStatus | null; rulePackExclusions: readonly ExcludedRulePackRef[] }>());
  const analysisRunRef = useRef<SessionAnalysisRun | null>(null);
  analysisRunRef.current = analysisRun;
  // Each native record's full record, built once on the job's one full copy (C2 consumers share it).
  const nativeFullRecords = useRef(new WeakMap<object, Promise<AnalysisRunEnvelope>>());
  /** C2 only: a native result's full copy (at or under 64 MiB) and, when the record is asked for,
   * the full record of its current record, built on that copy by the oracle builder and checked
   * against the native preview's checksums (and its stored length against the same limit; a record
   * above it is refused before the result is copied, unless the result is itself above the limit,
   * whose own refusal is shown). A consumer that does not ask for the record gets none: its length
   * is not read and nothing is built. The record is asked for unless `record: false` is given. A
   * full result passes through. */
  async function loadC2Full(target: SessionResult, { record }: { record: boolean } = { record: true }): Promise<C2FullResult> {
    const run = record ? analysisRunRef.current : null;
    if (!isNativeResult(target)) return { result: target, analysisRun: isNativeAnalysisRun(run) ? null : run };
    const inputs = run && isNativeAnalysisRun(run) && run.analysis_run.run_id === target.run_id ? nativeRunInputs.current.get(run) : undefined;
    const recordRefused = (bytes: number) => new FullResultRefused(RESULT_DETAIL_WEBVIEW_LIMIT, bytes, RESULT_DETAIL_WEBVIEW_LIMIT_BYTES,
      `${RESULT_DETAIL_WEBVIEW_LIMIT} (record_bytes=${bytes}, limit_bytes=${RESULT_DETAIL_WEBVIEW_LIMIT_BYTES}): the run record is above the size the webview can hold whole.`, "record");
    // A record that will be refused is refused before the copy, which would otherwise be paid for.
    // A result above the limit keeps its own refusal: the copy below refuses it and copies nothing.
    if (run && isNativeAnalysisRun(run) && inputs && nativeRunPreview(run).record_bytes > RESULT_DETAIL_WEBVIEW_LIMIT_BYTES
      && nativeCustody(target).resultBytes <= RESULT_DETAIL_WEBVIEW_LIMIT_BYTES) {
      throw recordRefused(nativeRunPreview(run).record_bytes);
    }
    const copy = await loadNativeFullResult(target);
    let full: AnalysisRunEnvelope | null = null;
    if (run && isNativeAnalysisRun(run) && inputs) {
      const preview = nativeRunPreview(run);
      if (preview.record_bytes > RESULT_DETAIL_WEBVIEW_LIMIT_BYTES) throw recordRefused(preview.record_bytes);
      let building = nativeFullRecords.current.get(run);
      if (!building) {
        building = (async () => {
          const built = await buildAnalysisRunPreview(copy, { inputManifest: inputs.inputManifest, ruleCheckAggregate: inputs.ruleCheckAggregate, rulePackExclusions: inputs.rulePackExclusions });
          const claim = (record: AnalysisRunEnvelope | AnalysisRunPreview["record"], scope: string) => record.analysis_run.hashes.find((hash) => hash.payload_scope === scope)?.value;
          if (claim(built, "analysis_run_record") !== claim(preview.record, "analysis_run_record") || claim(built, "received_result") !== claim(preview.record, "received_result")) {
            throw new Error("C2-RECORD-MISMATCH: the run record built on the full copy is not the native record (its checksums differ); nothing was handed to the C2 consumer.");
          }
          return built;
        })();
        const pending = building;
        nativeFullRecords.current.set(run, pending);
        // A failed build is not kept: a later request builds afresh.
        pending.catch(() => { if (nativeFullRecords.current.get(run) === pending) nativeFullRecords.current.delete(run); });
      }
      full = await building;
    }
    // The copy is the job's one copy (cached until disposal): an unchanged pair publishes nothing, so a
    // repeated load re-renders nothing.
    if (currentSolvedResultRef.current === target || heldResultRef.current === target) {
      setFullResultCopy((held) => (held?.of === target && held.copy === copy ? held : { of: target, copy }));
    }
    return { result: copy, analysisRun: full };
  }
  // Reference inspection is a transient view. Keep genuine persistence bytes
  // separate, scoped to the unchanged model/session, without retaining Current.
  const referencePersistence = useRef<{
    model: PreviewModel;
    generation: number;
    modelContent: string;
    history: HistoricalRunContext | null;
    result: MechanicsResult | null;
    analysisRun: AnalysisRunEnvelope | null;
    retentionNotice: { message: string; details: string | null } | null;
  } | null>(null);
  /** C1 slice 6: the project whose stored run the open left unopened, and why by code: refused (not
   * admitted into native custody) or restored but not read (its handle released). */
  const unopenedStoredRun = useRef<{ projectId: string; code: typeof STORED_RESULT_RESTORE_REFUSED | typeof STORED_RESULT_READ_FAILED } | null>(null);
  /** DEL-02-05 REQ-028: the stored run this session holds for a project, by name (the SHA-256 of its
   * stored texts, as the store gives it), with the model revision at which the session held it. Set when
   * an open's restored run is adopted and when a save or create of this session stored a run; kept
   * through an edit, an undo, Open State and a solve's start; replaced or cleared at every open that
   * commits, at a document, autosave or MBF open, at New Blank and when a reply says the store holds no
   * run. A write sends it only for its own project id and only when the model changed since: a save of
   * the same model with no result is refused by the store whatever it names. */
  const heldStoredRun = useRef<{ projectId: string; name: StoredRunName; revision: number } | null>(null);
  /** The run generation of the solve the session started (the person's Run or the agent's solve); a
   * solve runs while the solve gate still holds it ([`solveIsRunning`]). */
  const solveRunGeneration = useRef<number | null>(null);
  /** Issue 519: the open project's stored review proposal that was not admitted, for the project and
   * session generation it was opened in. Only its notice (identifier and member names) is held, never
   * the stored value, and the ref is private to the session: no view, report, export or agent read
   * reaches it. While it is current a save in place asks the store to keep the stored proposal as
   * stored. Set by the open, cleared by another open and by a write that does not keep it. */
  const unadmittedStoredProposal = useRef<UnadmittedStoredProposal | null>(null);
  const [unopenedRunSummary, setUnopenedRunSummary] = useState<import("../../types").LocalProjectSummary | null>(null);
  const withheldRunSentence = useRef<string | null>(null);
  /** The withheld run's notice in the band's words (N1 to N3), said again with it. */
  const withheldRunSaid = useRef<Said | null>(null);
  /** C1 slice 6: the restored runs this session holds natively (the shown historical run, and one a
   * reference inspection retains for its restore). Each is released once nothing references it. */
  const ownedRestoredRuns = useRef<Set<RestoredRun>>(new Set());
  const shownHistoricalRun = useRef<HistoricalRunContext | null>(null);
  function releaseUnreferencedRestoredRuns() {
    const keep = new Set<RestoredRun | undefined>([shownHistoricalRun.current?.restored, referencePersistence.current?.history?.restored]);
    for (const run of [...ownedRestoredRuns.current]) {
      if (keep.has(run)) continue;
      ownedRestoredRuns.current.delete(run);
      void disposeRestoredRun(run);
    }
  }
  function retainedReferencePersistence(requestModel: PreviewModel) {
    const retained = referencePersistence.current;
    try {
      return retained?.model === requestModel && retained.generation === projectSessionGenerationRef.current
        && retained.modelContent === checkedJsonText(requestModel) ? retained : null;
    } catch { return null; }
  }
  const {
    editorIntents, setEditorIntents, editorIntentsLive,
    retainedReviewContext, setRetainedReviewContext, retainedReviewContextLive,
    operationOutcomes, setOperationOutcomes,
    appliedOperations, setAppliedOperations,
    undoStack, setUndoStack,
    redoStack, setRedoStack,
    queuedBatches, setQueuedBatches, queuedBatchesLive,
    batchOutcomes, setBatchOutcomes,
    batchReceipts, setBatchReceipts,
    batchMessage, setBatchMessage,
    requestEpoch, setRequestEpoch,
    requestEpochRef,
    getPreparationEpoch,
    directDraftCommitToken, setDirectDraftCommitToken,
    batchSequence,
    operationBusy, setOperationBusy,
    operationMessage, setOperationMessage,
    historyFailure, setHistoryFailure,
    operationEngineStatus, setOperationEngineStatus,
    intentSequence,
    operationRequest,
    directDraftReviews,
    directDraftReviewSequence
  } = useOperationsSessionState();
  reportHandOverRef.current = setOperationMessage;
  const {
    projectRequest, projectOperationOwner,
    storageCapability, setStorageCapability,
    projectSummary, setProjectSummary,
    projectIndex, setProjectIndex,
    modelHashIntegrity, setModelHashIntegrity,
    projectEnvelopeHash, setProjectEnvelopeHash,
    modelDocumentVersion, setModelDocumentVersion,
    projectEnvelopeHashIntegrity, setProjectEnvelopeHashIntegrity,
    projectMessage, projectMessageDetails, projectStatus,
    publishProject, publishProjectNotice, publishLateBackup, addToProjectMessage, tellWindowCannotWrite,
    settleLateProject,
    beginCommand, currentOwner, closeProjectStatement, closeProjectNotice, endProjectNotices, holdProjectStatement,
    projectOperation,
    projectBusy, setProjectBusy
  } = useProjectSessionState(reportSource.owner.advance, () => projectSessionGenerationRef.current);

  // DEL-07-07 (Agent 0's decision, "a window that can no longer write"): the band says so at once, at the first
  // INGRESS-RAW-BODY-REQUIRED from any command, before that command's own outcome is published; and again, once closed,
  // when the person's own act is refused for it (`cannotWriteTold`). A session mounted in a page that already cannot
  // write says it at once.
  useEffect(() => {
    const tell = (fact: WindowCannotWrite, refusal: CannotWriteRefusal) => tellWindowCannotWrite(windowCannotWriteNotice(fact.sentence), refusal.first, refusal.background);
    const already = windowCannotWrite();
    if (already) tell(already, { first: true, background: false });
    return subscribeWindowCannotWrite(tell);
  }, [tellWindowCannotWrite]);
  /** DEL-07-07 (Agent 0's words): an edit refused because this window can no longer write takes the short form, and the
   * band's notice carries the rest; any other failure keeps its sentence. */
  // Round one's B5: the edit's own native sentence, the title and accessible description of the line its short form is on.
  const [editLineTitles, setEditLineTitles] = useState<{ operation: string | null; batch: string | null }>({ operation: null, batch: null });
  const editFailureLine = (line: "operation" | "batch", failed: string, error: unknown) => {
    const text = editFailureText(failed, error);
    const title = text === EDIT_CANNOT_WRITE ? plainFailureText(error) ?? nativeFailureText(error) : null;
    setEditLineTitles((current) => ({ ...current, [line]: title }));
    return text;
  };
  const editFailureText = (failed: string, error: unknown) => {
    const failure = nativeFailureText(error);
    return isRawBodyRefusal(failure) ? EDIT_CANNOT_WRITE : `${failed}: ${failure}`;
  };
  /** DEL-07-11 REQ-002 (the silent Apply): an Apply that failed to run, returned to the control that was pressed: the
   * window's state where the failure is the raw-body refusal (said by the ruled short form, the edit's own native
   * sentence behind its Details, made as `editFailureLine` makes the panel line's), else the failure's own text. */
  const failedOutcome = (error: unknown): ApplyOutcome => {
    const failure = nativeFailureText(error);
    return isRawBodyRefusal(failure) ? { kind: "window", failure, sentence: plainFailureText(error) ?? failure } : { kind: "failed", failure };
  };
  /** The findings that refused an outcome, and its warnings, as the engine gave them. */
  const findingsOf = (diagnostics: readonly OperationOutcomeDiagnostic[] | undefined) => (diagnostics ?? []).map(finding);
  const warningsOf = (diagnostics: readonly OperationOutcomeDiagnostic[] | undefined) => findingsOf(diagnostics).filter((item) => item.severity === "warning");
  // Round one, B2 (Agent 0's word): an applied change's info findings, kept behind Details after its warnings.
  const infoOf = (diagnostics: readonly OperationOutcomeDiagnostic[] | undefined) => findingsOf(diagnostics).filter((item) => item.severity === "info");
  // The commit 10 repair (second reader, finding 6; Agent 0: "A notice that says the project shows as edited ends when it
  // no longer does"): a save that sets the basis, or a reopen whose hash is computed, ends it for good.
  const editedNoticeStands = noticeParts(projectStatus.notice).some((part) => part.source === "after-open-edited");
  useEffect(() => {
    if (editedNoticeStands && !modelEdited) endProjectNotices("after-open-edited");
  }, [editedNoticeStands, modelEdited, endProjectNotices]);

  // Run sheet S2 (DEL-07-02 Design `run-sheet-entry.md` §3.6): the session's
  // one transient event callback. A listener's failure outside a publication
  // is reported in the batch message and changes nothing else.
  const [sessionEvents] = useState(() => createSessionEventChannel((error, event) => {
    setBatchMessage(`The run sheet did not follow the session's ${event.type} event: ${nativeFailureText(error)}`);
  }));

  const ruleCheckRunBasis: RuleCheckRunBasis = {
    projectSessionGeneration,
    modelRevision: uiModelRevision,
    resultSequence: resultBasisRef.current.sequence
  };
  // Dormant output panels receive this key only when they reconcile again.
  // Thus accepted model/result changes do not wake an inactive full-model scan,
  // while the next activation remounts local packet/route state before paint.
  const dormantOutputBasis = `${uiModelRevision}:${resultBasisRef.current.sequence}:${analysisBasisRef.current.sequence}`;
  useEffect(() => {
    if (!activeSection || !EXPENSIVE_LIFECYCLE_SECTIONS.has(activeSection)) return;
    setActivatedExpensiveSections((current) => {
      if (current.has(activeSection)) return current;
      return new Set([...current, activeSection]);
    });
  }, [activeSection]);
  // The stage surface follows the one navigation cell: a page leaves it alone,
  // anything else becomes it. A presentation cell only; it reads and writes
  // nothing of the model, the results, the operations or the project.
  useEffect(() => {
    setStageSurface((current) => stageSurfaceAfter(current, activeSection));
    // A section summoned into the table pane is meant to be read: where the pane
    // is a collapsed drawer, summoning one opens the drawer.
    if (activeSection !== null && isStageSurface(activeSection)) setTreeCollapsed(false);
  }, [activeSection]);
  // Where the shell is: derived on every render, never stored. The ref serves
  // the listeners that are registered once (the keys, the native menu).
  const shellNow = shellLocation(activeSection, stageSurface);
  const stageViewNow = viewForStage(stageViewMemory, shellNow.stage);
  // Routing temporarily borrows the inspector without changing its remembered
  // open/closed state. A queued viewport intent keeps the same routing surface.
  const routingPanelActive = canvasAuthoringPanelActive(armedCreationTool, editorIntents);
  const routingInspectorRestore = useRef<boolean | null>(null);
  useLayoutEffect(() => {
    if (routingPanelActive) {
      if (routingInspectorRestore.current === null) routingInspectorRestore.current = inspectorCollapsed;
      setInspectorCollapsed(false);
    } else if (routingInspectorRestore.current !== null) {
      const restoreCollapsed = routingInspectorRestore.current;
      routingInspectorRestore.current = null;
      if (restoreCollapsed && document.getElementById("shell-inspector")?.contains(document.activeElement)) {
        workspaceShellRef.current?.querySelector<HTMLButtonElement>('[data-testid="workspace-select"]')?.focus();
      }
      setInspectorCollapsed(restoreCollapsed);
    }
  }, [routingPanelActive]);
  const shellNowRef = useRef({ location: shellNow, view: stageViewNow, stageSurface });
  shellNowRef.current = { location: shellNow, view: stageViewNow, stageSurface };
  const pageReturnFocusRef = useRef<HTMLElement | null>(null);
  const previousPageRef = useRef(shellNow.page);
  useLayoutEffect(() => {
    const wasOpen = previousPageRef.current !== null;
    previousPageRef.current = shellNow.page;
    if (!wasOpen || shellNow.page) return;
    const shell = workspaceShellRef.current;
    if (!shell) return;
    const available = (element: HTMLElement | null): element is HTMLElement => {
      if (!element?.isConnected || element.closest('[inert], [hidden], [aria-hidden="true"]') ||
          element.matches(":disabled") || element.getAttribute("aria-disabled") === "true") return false;
      const box = element.getBoundingClientRect();
      return box.width > 0 && box.height > 0 && getComputedStyle(element).visibility !== "hidden";
    };
    // A deliberate navigation control may already own visible focus. Otherwise
    // restore the pre-page opener, or a persistent visible stage/Select control.
    const focused = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    if (focused !== document.body && available(focused)) return;
    const preferred = pageReturnFocusRef.current;
    const stage = shell.querySelector<HTMLElement>(`[data-testid="rail-stage-${shellNow.stage}"]`);
    const select = shell.querySelector<HTMLElement>('[data-testid="workspace-select"]');
    (available(preferred) ? preferred : available(stage) ? stage : select)?.focus();
  }, [shellNow.page, shellNow.stage]);
  useEffect(() => {
    const update = () => setNarrowWindow(window.innerWidth < 1280);
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);
  useLayoutEffect(() => {
    if (!toolkitFocus) return;
    const target = toolkitFocus.elementId ? document.getElementById(toolkitFocus.elementId) : document.querySelector<HTMLElement>(`[data-testid="${toolkitFocus.testId}"]`);
    // Reveal contextual details before transferring focus from command search.
    for (let parent = target?.parentElement; parent; parent = parent.parentElement) {
      if (parent instanceof HTMLDetailsElement) parent.open = true;
    }
    target?.focus();
    target?.scrollIntoView?.({ block: "nearest" });
  }, [toolkitFocus]);
  useLayoutEffect(() => {
    const workspace = workspaceBudgetRef.current;
    if (!model || !workspace) return;
    return observeWorkspaceCanvasBudget(workspace);
  }, [Boolean(model)]);
  const viewportVisibility = useMemo(
    () => activeModelIndex
      ? deriveViewportVisibility(activeModelIndex, hiddenEntityKeys, isolationSelectionKeys)
      : { hiddenKeys: new Set<EntityKey>(), dimmedKeys: new Set<EntityKey>(), hiddenCount: 0, isolationActive: isolationSelectionKeys !== null },
    [activeModelIndex, hiddenEntityKeys, isolationSelectionKeys]
  );

  function handleClearVisibility() {
    setHiddenEntityKeys(new Set());
    setIsolationSelectionKeys(null);
  }

  useEffect(() => {
    if (!activeModelIndex) return;
    setHiddenEntityKeys((current) => {
      const next = new Set([...current].filter((key) => activeModelIndex.entities.has(key)));
      return next.size === current.size ? current : next;
    });
    setIsolationSelectionKeys((current) => {
      if (current === null) return current;
      const next = new Set([...current].filter((key) => activeModelIndex.entities.has(key)));
      return next.size === current.size ? current : next;
    });
  }, [activeModelIndex]);

  useEffect(() => {
    writeUiPreferences(uiPreferences);
  }, [uiPreferences]);

  useEffect(() => () => activeResizeCleanupRef.current?.(), []);

  // The design tokens (tokens.css) are scoped on :root[data-theme]; the document root follows the
  // resolved theme so they hold for the shell and for anything rendered outside it.
  useLayoutEffect(() => {
    const root = document.documentElement;
    const previous = root.getAttribute("data-theme");
    root.setAttribute("data-theme", resolvedTheme);
    return () => {
      if (previous === null) root.removeAttribute("data-theme");
      else root.setAttribute("data-theme", previous);
    };
  }, [resolvedTheme]);

  useEffect(() => {
    if (typeof window.matchMedia !== "function") return;
    const query = window.matchMedia("(prefers-color-scheme: dark)");
    const update = () => setSystemDark(query.matches);
    query.addEventListener?.("change", update);
    return () => query.removeEventListener?.("change", update);
  }, []);

  function commitSelectionState(next: OrderedSelectionState, fallbackModel: PreviewModel | null = model): boolean {
    const previous = orderedSelectionRef.current;
    const membershipChanged = !sameSelection(previous, next);
    if (!membershipChanged && previous.focusKey === next.focusKey && previous.rangeAnchorKey === next.rangeAnchorKey) return false;
    orderedSelectionRef.current = next;
    setOrderedSelection(next);
    if (membershipChanged) {
      invalidateDirectDraftContext();
      if (fallbackModel) setPrimarySelection(primarySelection(next, defaultSelection(fallbackModel)));
      else setPrimarySelection(next.primaryKey ? primarySelection(next, { type: "project", id: "" }) : null);
    }
    return membershipChanged;
  }

  function setSelection(next: EntityRef | null): void {
    if (!next) {
      const previous = orderedSelectionRef.current;
      const empty = emptySelection(orderedSelectionRef.current.preparationEpoch + 1);
      orderedSelectionRef.current = empty;
      setOrderedSelection(empty);
      setPrimarySelection(null);
      if (!sameSelection(previous, empty)) invalidateDirectDraftContext();
      return;
    }
    commitSelectionState(singletonSelection(next, orderedSelectionRef.current));
  }

  useEffect(() => {
    let active = true;
    Promise.all([loadPreviewModel(), loadDesignKnowledge(), getLocalStorageCapability()]).then(
      ([loadedModel, loadedKnowledge, loadedStorageCapability]) => {
        if (!active) return;
        advanceProjectSession(loadedModel.project.id);
        commitModel(loadedModel);
        const generation = projectSessionGenerationRef.current;
        const revision = uiModelRevisionRef.current;
        const sequence = ++savedBasisSequence.current;
        setSavedModelBasis({ generation, revision, hash: null, source: "loaded-source" });
        computeModelHash(loadedModel).then((hash) => {
          if (active && generation === projectSessionGenerationRef.current && sequence === savedBasisSequence.current) {
            setSavedModelBasis({ generation, revision, hash: hash?.value ?? null, source: "loaded-source" });
          }
        }).catch(() => {
          // Keep only the untouched loaded-source revision. No saved-file claim
          // or canonical equality for a later revision follows from this failure.
        });
        setKnowledge(loadedKnowledge);
        setSelection(defaultSelection(loadedModel));
        setStorageCapability(loadedStorageCapability);
      }
    );
    return () => {
      active = false;
    };
  }, []);

  useLayoutEffect(() => {
    let active = true;
    const retained = referencePersistence.current;
    if (retained && (retained.model !== model || retained.generation !== projectSessionGenerationRef.current)) {
      referencePersistence.current = null;
      releaseUnreferencedRestoredRuns();
    }
    modelRevision.current += 1;
    // Run sheet S2 (§3.6 step 1): a registration prepared on an earlier model is retired.
    retireStaleBatchRegistrations();
    solveRunGate.current.invalidate();
    activeSolveJob.current = null;
    setRunning(false);
    setSolveProof(null);
    setModelHash(null);
    if (!model) return;
    const generation = projectSessionGenerationRef.current;
    const revision = uiModelRevisionRef.current;
    const counted = modelRevision.current;
    computeModelHash(model).then((hash) => {
      if (active && currentModel.current === model && generation === projectSessionGenerationRef.current && revision === uiModelRevisionRef.current) {
        modelHashOwner.current = { generation, revision, modelRevision: counted };
        setModelHash(hash);
      }
    }).catch(() => { /* An unavailable current hash cannot prove a clean comparison. */ });
    return () => {
      active = false;
    };
  }, [model]);

  // Native result custody (DEL-04-07): the session publishes a delivered result
  // only through `setResult`, so the result it stops holding (replaced by a new
  // solve, cleared by model edits, undo/redo, project changes or reference
  // inspection) is released to the native custody ledger here, as is the held
  // result when the session ends.
  const heldResultRef = useRef<SessionResult | null>(null);
  // A new webview session holds no delivered result, so whatever the native
  // host still retains or counts as held by an earlier page is released once,
  // before any solve can start (a start waits for it). Tauri runtime only; a
  // failure never blocks the session.
  useEffect(() => { void beginSessionResultCustodyReset(); }, []);
  // File > Export MBF… (DEL-17-04 §3.9.5): the page's (and each workspace's) first MBF interaction is a keyed
  // retirement, sent at mount whether or not the export is ever opened: it retires natively whatever an old page left
  // queued or running (the reset above does not touch the MBF export), and the starts wait for its acknowledgement.
  useEffect(() => { void retireMbfExportSession(); }, []);
  // File > Import MBF… (DEL-17-04 §4.8.6): the import's own keyed retirement at mount (page load included), so an old
  // page's chosen source and run are dropped natively; its starts wait for the acknowledgement. Separate from the
  // export's, and the performance reset touches neither. The browser-only route has no native import (it is refused
  // before anything is sent), so it sends none.
  useEffect(() => { if (isTauriRuntime()) void retireMbfImportSession(); }, []);
  useEffect(() => {
    const previous = heldResultRef.current;
    heldResultRef.current = result;
    if (previous && previous !== result) void disposeDeliveredMechanicsResult(previous);
  }, [result]);
  // RT-U4: the latest solve's result committed, then its first paint (solveTimeline.ts); a native
  // handle's paint follows its Results table's first page (NativeResultsPanel).
  useLayoutEffect(() => { markSolveCommittedAndPaint(result); }, [result]);
  useEffect(() => () => { void disposeDeliveredMechanicsResult(heldResultRef.current); }, []);
  // C1 slice 6: a restored run's native custody ends when the session stops showing it and no
  // reference inspection retains it, and when the session ends.
  useEffect(() => {
    shownHistoricalRun.current = historicalRun;
    if (historicalRun?.restored) ownedRestoredRuns.current.add(historicalRun.restored);
    releaseUnreferencedRestoredRuns();
  }, [historicalRun]);
  useEffect(() => () => {
    for (const run of ownedRestoredRuns.current) void disposeRestoredRun(run);
    ownedRestoredRuns.current.clear();
  }, []);

  // Advanced by every commit of the session's model (applied operations, undo/redo,
  // opens and creates), and by nothing else. A pending New Blank checks it rather
  // than the request epoch, which selection and draft invalidation also advance:
  // only a change to the model or project on screen supersedes the blank.
  const modelCommitEpochRef = useRef(0);

  // A model commit is split so that an apply path can order it as Prepare,
  // Publish, Notify: `prepareModelPublication` holds the fallible work and
  // changes nothing; `publishModel` only assigns session state and
  // session-owned refs; `retireViewportBoxGesture` calls out to the viewport.
  // `commitModel` keeps the earlier behaviour for every other caller: the
  // viewport is told first, so its failure still precedes publication.
  type ModelPublication = Readonly<{ model: PreviewModel; identityHash: string }>;

  function prepareModelPublication(nextModel: PreviewModel): ModelPublication {
    return { model: nextModel, identityHash: uiModelIdentityHash(nextModel) };
  }

  function retireViewportBoxGesture() {
    viewportViewCommandRef.current?.({ type: "retire-box-gesture" });
  }

  // Notify for an apply, undo or redo path: the viewport's failure is returned
  // for the caller to report beside its message; the publication stands.
  function retireViewportBoxGestureAfterPublication(): string | null {
    try {
      retireViewportBoxGesture();
      return null;
    } catch (error) {
      return `The viewport did not retire its box gesture: ${nativeFailureText(error)}`;
    }
  }

  // Prepare for a publication: the ordered selection pruned to the entities of
  // `nextModel`, under the index generation `publishModel` assigns, as
  // `preserveAndPruneSelection` would build it after the commit.
  function prunedSelectionForPublication(nextModel: PreviewModel): OrderedSelectionState {
    const nextIndex = modelIndexFor(nextModel, projectSessionGenerationRef.current, uiModelRevisionRef.current + 1);
    return pruneSelection(
      orderedSelectionRef.current,
      new Set(nextIndex.entities.keys()),
      { type: "project", id: nextModel.project.id }
    );
  }

  function commitModel(nextModel: PreviewModel, directDraftToken: string | null = null) {
    retireViewportBoxGesture();
    publishModel(prepareModelPublication(nextModel), directDraftToken);
  }

  function publishModel(prepared: ModelPublication, directDraftToken: string | null = null) {
    const { model: nextModel, identityHash } = prepared;
    modelCommitEpochRef.current += 1;
    // A later model supersedes an earlier undo or redo failure.
    setHistoryFailure(null);
    referencePersistence.current = null;

    releaseUnreferencedRestoredRuns();
    modelHashOwner.current = null;
    invalidateReportPackageComputedState();
    const assignmentStartedAt = performance.now();
    const modelPublicationGeneration = ++nextUiModelPublicationGeneration;
    publishUiModelAssignmentStarted(modelPublicationGeneration, assignmentStartedAt);
    const nextUiModelRevision = uiModelRevisionRef.current + 1;
    const indexGeneration = `${projectSessionGenerationRef.current}:${nextUiModelRevision}`;
    setModelAssignment({
      status: "started",
      generation: modelPublicationGeneration,
      indexGeneration,
      identityHash,
      startedAt: assignmentStartedAt,
      committedAt: null
    });
    requestEpochRef.current += 1;
    setRequestEpoch(requestEpochRef.current);
    setDirectDraftCommitToken(directDraftToken);
    uiModelRevisionRef.current = nextUiModelRevision;
    setUiModelRevision(nextUiModelRevision);
    currentModel.current = nextModel;
    setHistoricalRun(null);
    operationRequest.current.sequence += 1;
    operationRequest.current.busy = false;
    directDraftReviews.current.clear();
    setOperationBusy(false);
    commitModelAfterSolveInvalidation(solveRunGate.current, modelRevision, () => {
      modelPublicationGenerationRef.current = modelPublicationGeneration;
      activeSolveJob.current = null;
      setRunning(false);
      setSolveProof(null);
      setModelHash(null);
      setModelAssignment({
        status: "committed",
        generation: modelPublicationGeneration,
        indexGeneration,
        identityHash,
        startedAt: assignmentStartedAt,
        committedAt: performance.now()
      });
      setModel(nextModel);
    });
  }

  function preserveAndPruneSelection(nextModel: PreviewModel) {
    const nextIndex = modelIndexFor(
      nextModel,
      projectSessionGenerationRef.current,
      uiModelRevisionRef.current
    );
    commitSelectionState(
      pruneSelection(
        orderedSelectionRef.current,
        new Set(nextIndex.entities.keys()),
        { type: "project", id: nextModel.project.id }
      ),
      nextModel
    );
  }

  /** A new project session for the project `nextProjectId`. A library-reference
   * check still in flight for the session it replaces publishes nothing. */
  /** A new project session. `owner`: the command that adopts it, which keeps the status in it (DEL-07-11 REQ-011). */
  function advanceProjectSession(nextProjectId: string, owner: StatusOwner | null = null): void {
    setActiveLibraryRefProject(nextProjectId);
    viewportViewCommandRef.current?.({ type: "cancel-box-selection" });
    invalidateReportPackageComputedState();
    const nextGeneration = ++projectSessionGenerationRef.current;
    if (owner) owner.generation = nextGeneration;
    // B2: the model in the window is replaced; what a save of the earlier one may have stored is no longer this one's.
    saveUnconfirmedIds.current.clear();
    setSaveUnconfirmed(false);
    setProjectSessionGeneration(nextGeneration);
    setHiddenEntityKeys(new Set());
    setIsolationSelectionKeys(null);
    setPropertyTaskRequest(null);
  }

  // Warm up the operation engine and report its honest route/readiness.
  // Browser mode lazily loads the wasm32 operation_applier build; an absent
  // artifact surfaces as an explicit unavailable status, never a fallback.
  useEffect(() => {
    let active = true;
    warmupOperationEngine().then((status) => {
      if (active) setOperationEngineStatus(status);
    });
    return () => {
      active = false;
    };
  }, []);

  function dispatchActiveSolveCancellation(runGeneration: number) {
    const active = activeSolveJob.current;
    const tombstone = solveCancellationTombstones.current.get(runGeneration);
    if (
      !active ||
      active.generation !== runGeneration ||
      active.cancellation_dispatched ||
      !tombstone?.requested ||
      tombstone.dispatched ||
      !solveRunGate.current.isCurrent(runGeneration) ||
      active.job.backend_job_seam !== "tauri_backend_job" ||
      !active.job.backend_job_id
    ) return;
    active.cancellation_dispatched = true;
    tombstone.dispatched = true;
    void cancelPreviewMechanicsJob(
      active.job.backend_job_id,
      active.job.backend_cancellation_token
    )
      .then((receipt) => {
        if (
          !solveRunGate.current.isCurrent(runGeneration) ||
          receipt.job_id !== active.job.job_id
        ) return;
        setSolveJob((current) =>
          current.job_id === active.job.job_id
            ? recordBackendCancellationReceipt(current, receipt)
            : current
        );
      })
      .catch((error) => {
        if (!solveRunGate.current.isCurrent(runGeneration)) return;
        setSolveJob((current) =>
          current.job_id === active.job.job_id
            ? recordBackendCancellationFailure(current, error)
            : current
        );
      });
  }

  /** The session's full (taken or restored) result and record as today's store path writes them. A
   * native result is persisted from its job handle (`nativePersistence.ts`), never through a full
   * copy; one whose record inputs are not held is refused by name. */
  function persistableRun(): { result: MechanicsResult | null; analysisRun: AnalysisRunEnvelope | null } {
    if (result && isNativeResult(result)) throw new Error("PROJECT-SAVE-NATIVE-RECORD-UNAVAILABLE: the native result's record inputs are not held; nothing was saved.");
    return { result, analysisRun: isNativeAnalysisRun(analysisRun) ? null : analysisRun };
  }

  /** `computeProjectEnvelopeHash`'s evidence for a payload hash computed natively over the stored values. */
  function projectEnvelopeHashEvidence(projectModel: PreviewModel, value: string): ProjectEnvelopeHashEvidence {
    return { algorithm: "sha256", canonicalization: "rfc8785_jcs", payload_scope: "project_envelope_payload", payload_excludes: "storage_summary_and_envelope_hash_carrier_fields", payload_ref: projectModel.project.id, value, hash_status: "computed_local_preview" };
  }

  /** Issue 519: a plain kept save's returned claim may be accepted: the history's stored claim, kept as
   * it was on an unchanged re-save (none, where the reopened project was stored without one), or a
   * claim of the form the store computes for the project. `preservedHistory` is the reopened run's
   * history only when the store's read-back shows the payload unchanged (so it kept the stored claim);
   * otherwise null. Its digest is not recomputed (the kept proposal never reaches the webview). */
  function validPlainKeptEnvelopeClaim(claim: ProjectEnvelopeHashEvidence | null, projectModel: PreviewModel, preservedHistory: HistoricalRunContext | null): boolean {
    const historicalClaim = preservedHistory?.envelopeHash ?? null;
    if (!claim) return preservedHistory !== null && historicalClaim === null;
    if (historicalClaim && Object.keys({ ...claim, ...historicalClaim }).every((key) => Reflect.get(claim, key) === Reflect.get(historicalClaim, key))) return true;
    return wellFormedEnvelopeHashClaim(claim, projectModel.project.id)
      && Object.entries(projectEnvelopeHashEvidence(projectModel, claim.value)).every(([key, value]) => Reflect.get(claim, key) === value);
  }

  /** A fresh native save's envelope claim as evidence over its digest, where it has the store's form
   * for the project; none otherwise (the save's integrity then records no recomputation). */
  function freshNativeEnvelopeEvidence(reply: NativeProjectSave, projectModel: PreviewModel): ProjectEnvelopeHashEvidence | null {
    return wellFormedEnvelopeHashClaim(reply.project_envelope_hash, projectModel.project.id) ? projectEnvelopeHashEvidence(projectModel, reply.project_envelope_hash.value) : null;
  }

  /** C1 slice 6's save continuity: the envelope basis a reopened saved run's history holds (the
   * payload hash and stored evidence of the project as last opened or re-saved). */
  function restoredEnvelopeBasis(history: HistoricalRunContext): RestoredEnvelopeBasis {
    return { payload_sha256: history.envelopePayloadHash, evidence: history.envelopeHash };
  }

  /** The history after a reopened saved run's native re-save: the same restored handle and stored
   * source (historical provenance, never Current), with the findings and hashes of the project as
   * stored, as the legacy session rebuilt them from its save's reply. A model-only save (the run not
   * stored) leaves the history as it was. */
  function historyAfterRestoredSave(history: HistoricalRunContext, reply: NativeProjectSave): HistoricalRunContext {
    const found = reply.restored?.findings;
    if (!found) return history;
    return {
      ...history,
      findings: [...found.findings],
      // RT-A4 §10.4: the stored project's findings in their scopes (the re-save keeps the stored texts,
      // so a run recorded before RT-A4 is still read under its recorded table).
      checkFindings: [...found.check_findings],
      recordedTableRead: found.recorded_table_read ? { id: found.recorded_table_read.id, sha256: found.recorded_table_read.sha256 } : null,
      historicalReaderFindings: found.recorded_table_read ? [...found.historical_reader_findings] : [],
      runId: found.run_id,
      modelHash: reply.model_hash ?? null,
      envelopeHash: reply.project_envelope_hash ?? null,
      envelopePayloadHash: found.envelope_payload_hash
    };
  }

  /** C1 slice 6: a project opened with its stored run refused (not admitted into native custody), or
   * restored but not read, holds no result for it, so a save in place without a new result would
   * replace the stored run with none. Refused by name under the open's code, the stored run kept; a
   * new solve's save replaces it as any save does. */
  function refuseDroppingUnopenedRun(requestModel: PreviewModel, snapshotResult: unknown, nativeResult: boolean) {
    const unopened = unopenedStoredRun.current;
    if (!unopened || unopened.projectId !== requestModel.project.id || snapshotResult != null || nativeResult) return;
    throw new Error(`${unopened.code}: Not saved. Project \`${unopened.projectId}\`'s stored run was not opened, and saving the project in place would replace it with no result. The stored run is kept unchanged. Model edits can be kept with File > Save Model Document…; a new solve replaces the stored run when the project is saved.`);
  }

  /** DEL-02-05 REQ-028: the name a write of `requestModel` (at the model revision `revision`) sends: the
   * stored run this session holds for that project, when the model changed since it was held. */
  function heldRunFor(requestModel: PreviewModel, revision: number): StoredRunName | null {
    const held = heldStoredRun.current;
    return held && held.projectId === requestModel.project.id && held.revision !== revision ? held.name : null;
  }

  /** What a write's reply says the store now holds for its project: the run this session stored (held
   * from the request's revision on; the project's refused-run marker then describes nothing stored), or
   * no run (the name for that project is cleared). */
  function recordStoredRunOf(reply: WrittenProjectEnvelope, requestModel: PreviewModel, revision: number) {
    const projectId = reply.summary?.project_id;
    const name = reply.native ? reply.native.stored_run_name : reply.stored_run_name;
    if (isStoredRunName(name) && projectId === requestModel.project.id) {
      heldStoredRun.current = { projectId, name, revision };
      if (unopenedStoredRun.current?.projectId === projectId) unopenedStoredRun.current = null;
    } else if (heldStoredRun.current?.projectId === projectId) {
      heldStoredRun.current = null;
    }
  }

  /** Whether a solve this session started still runs, read from the solve gate at the call (never from a
   * render): its generation is the one the gate holds. A reference inspection's load holds the gate with
   * a generation of its own and is not a solve. */
  function solveIsRunning(): boolean {
    const generation = solveRunGeneration.current;
    return generation !== null && solveRunGate.current.isCurrent(generation);
  }

  /** The store's stored-run refusals of a save (DEL-02-05 REQ-028), read at the start of the error's text as the
   * Replace prompt's routing reads the store's codes. Each is returned by the command from inside its write
   * transaction, after the base check passed under the store's write lock, and the transaction is rolled back:
   * nothing was written and the base the write carried is still the stored revision. */
  const storedRunRefusal = (error: unknown) => /^(?:Error: )?(STORED-RUN-NOT-REPLACED|STORED-RUN-NOT-HELD): /.test(String(error));

  /** Puts back the base that a write retired where the write is known to have written nothing: it was never
   * sent (`sent` 0), or its first dispatch, which carried that base, came back as one of the store's stored-run
   * refusals with no reply read, or was retired by the ingress while a solve ran (`IngressRequestRetiredError`:
   * checked before every send; before its first send nothing was sent, a re-send follows only a headroom refusal,
   * and each is made before the command calls its store). Only that value, for that project, while the project
   * session is the same and no base was recorded since. A confirmed Replace is a later dispatch and gets nothing
   * back; an unverified or unreadable reply, or any other error, leaves the base retired, so the next save asks. */
  function putBackRetiredBase(projectId: string, base: string | null, generation: number, sent: number, error: unknown | null) {
    const unsent = sent === 0;
    const refusedFirst = sent === 1 && error !== null && (storedRunRefusal(error) || error instanceof IngressRequestRetiredError);
    if (base === null || !(unsent || refusedFirst)) return;
    if (storedBaseRef.current !== null || generation !== projectSessionGenerationRef.current || currentModel.current?.project.id !== projectId) return;
    storedBaseRef.current = { projectId, value: base };
  }

  /** C1 slice 5: the native persistence request of a native result and its native record (the job,
   * the inputs the record was built with, the previewed record), or null for any other pair. */
  function nativePersistenceRequestFor(target: SessionResult | null, run: SessionAnalysisRun | null): NativePersistenceRequest | null {
    // Only a fresh solve's handle is persisted from its job; a restored run never is (C1 slice 6).
    if (!target || !isFreshNativeResult(target) || !run || !isNativeAnalysisRun(run) || run.analysis_run.run_id !== target.run_id) return null;
    const inputs = nativeRunInputs.current.get(run);
    return inputs ? nativePersistenceRequest(target, run, inputs) : null;
  }

  /** The result and record a reference inspection retains for its restore: copies of a full result,
   * or a native result's C2 full copy and full record. */
  async function retainedReferenceRun(): Promise<{ result: MechanicsResult | null; analysisRun: AnalysisRunEnvelope | null; message?: string; details?: string | null }> {
    if (!result) return { result: null, analysisRun: isNativeAnalysisRun(analysisRun) ? null : (analysisRun ? structuredClone(analysisRun) : null) };
    if (!isNativeResult(result)) return { result: structuredClone(result), analysisRun: analysisRun && !isNativeAnalysisRun(analysisRun) ? structuredClone(analysisRun) : null };
    try {
      const full = await loadC2Full(result, { record: true });
      return { result: structuredClone(full.result), analysisRun: full.analysisRun ? structuredClone(full.analysisRun) : null };
    } catch (error) {
      if (error instanceof FullResultRefused) {
        // The bundled reference still opens; the size limit prevents keeping the current solve for the return (LIM-010).
        const words = fullResultRefusalWords(error, "keeping the current solve while inspecting the reference");
        return { result: null, analysisRun: null, message: `The current solve's result is not retained. ${words.fact}`, details: words.details };
      }
      return { result: null, analysisRun: null, message: `The current solve's result is not retained while the reference is inspected: ${nativeFailureText(error)}` };
    }
  }

  async function handleInspectBundledReference() {
    if (!model) return;
    const existingPersistence = retainedReferencePersistence(model);
    let retentionNotice: { message: string; details: string | null } | null = existingPersistence?.retentionNotice
      ? { ...existingPersistence.retentionNotice }
      : null;
    if (result || analysisRun || historicalRun?.designation === "historical_saved_run"
      || !existingPersistence) {
      const basis = {
        generation: projectSessionGenerationRef.current, revision: modelRevision.current,
        resultSequence: resultBasisRef.current.sequence, runSequence: analysisBasisRef.current.sequence,
        solve: solveRunGate.current.current(),
      };
      // Retaining native bytes/record can await C2 reads. A new action wins;
      // this older inspection must not clear or cancel it when the read ends.
      const retained = await retainedReferenceRun();
      if (currentModel.current !== model || projectSessionGenerationRef.current !== basis.generation
        || modelRevision.current !== basis.revision || resultBasisRef.current.sequence !== basis.resultSequence
        || analysisBasisRef.current.sequence !== basis.runSequence || solveRunGate.current.current() !== basis.solve) return;
      retentionNotice = retained.message ? { message: retained.message, details: retained.details ?? null } : null;
      if (retained.message) {
        publishProjectNotice(retained.message, asSaid(retained.message, retained.details ?? null), retained.details ?? null, "retention");
      }
      referencePersistence.current = {
        model, generation: basis.generation, modelContent: checkedJsonText(model),
        // A restored run is retained by its handle (its rows are native, never cloned); the
        // reference switch makes it no current result.
        history: historicalRun?.designation === "historical_saved_run" ? (historicalRun.restored ? historicalRun : structuredClone(historicalRun)) : null,
        result: retained.result, analysisRun: retained.analysisRun,
        retentionNotice,
      };
    }
    // Retire any pending backend publication before loading the separate example.
    handleCancelRun();
    solveRunGate.current.invalidate();
    activeSolveJob.current = null;
    const referenceGeneration = solveRunGate.current.tryStart()!;
    setRunning(false);
    setSolveProof(null);
    invalidateReportPackageComputedState();
    ruleRevisionGate.current.invalidate();
    setHistoricalRun(null);
    setResult(null); setAnalysisRun(null); setInputManifest(null);
    setRuleCheckAggregate(null); setSolveJob(initialSolveJob());
    // Review proposals and selected review context remain the user's work;
    // only current mechanics qualification is retired by reference inspection.
    try {
      const reference = await loadBundledMechanicsReference(solverMode);
      if (!solveRunGate.current.isCurrent(referenceGeneration)) return;
      setHistoricalRun(buildBundledReferenceContext(reference, retentionNotice));
      setActiveSection("results");
    } finally {
      solveRunGate.current.finish(referenceGeneration);
    }
  }

  async function handleRun(): Promise<void> { await handleSolveRequest(); }

  /** One Solve request, in the session's mode: the gate's outcome (null where a solve
   * already held the run, so this request did nothing), the solve's receipt where a
   * solved run was published, and the route's outcome. The gate's listener is set and
   * taken synchronously, so it belongs to this call. */
  async function handleSolveRequest(): Promise<SolveRequestOutcome> {
    let gate = null as SolveGateOutcome | null;
    solveGateListener.current = (outcome) => { gate = outcome; };
    const solve = await handleRunWithAgentReceipt(solverMode);
    return { gate, receipt: solve.kind === "completed" ? solve : undefined, solve };
  }
  /** Receives the gate's outcome for the Solve request that takes it; taken (and cleared)
   * synchronously at the head of `handleRunWithAgentReceipt`. */
  const solveGateListener = useRef<((outcome: SolveGateOutcome) => void) | null>(null);

  /** The check a Solve request runs where no model-check run is current: the run
   * token it holds, the model-check request it started (it owns that check only
   * while no later request has superseded it), the model value it reads, and why
   * it ended, once it has. */
  type ModelCheckOwner = Readonly<{ kind: "person" } | { kind: "recheck" } | { kind: "solve"; token: number; agent: boolean }>;
  type SolveGateCheck = { token: number; request: number; model: PreviewModel; ended: SolveGateStop | "completed" | null };
  const solveGateCheck = useRef<SolveGateCheck | null>(null);
  const sessionMounted = useRef(true);
  useEffect(() => {
    sessionMounted.current = true;
    return () => {
      sessionMounted.current = false;
      const check = solveGateCheck.current;
      if (check) endSolveGateCheck(check, "unmounted");
      // Every outstanding check ends with the workspace, whoever started it: retired (no
      // later publication) and cancelled natively.
      modelCheckRequest.current += 1;
      if (nativeModelCheckInFlight.current) void cancelNativeModelChecks();
      nativeModelCheckInFlight.current = false;
    };
  }, []);

  /** Ends a Solve request's check, once, releasing what it owns: the check itself
   * (retired, and cancelled natively) only while it is still the newest request, so
   * a newer check (Run model checks, or the re-check after an edit) is never
   * cancelled by an older request's end; running, unless a later solve holds it;
   * and the run token. Every later continuation of the request is inert. */
  function endSolveGateCheck(check: SolveGateCheck, reason: SolveGateStop) {
    if (check.ended) return;
    check.ended = reason;
    if (solveGateCheck.current === check) solveGateCheck.current = null;
    if (reason === "cancelled") {
      // DEL-07-07 REQ-008: a cancelled check is not started again behind the person's
      // back; the automatic check waits for the model to change or a request. Nothing
      // checked describes this model, so no earlier model's run stays beside it: the
      // page reads that the model has not been checked.
      cancelledCheckModel.current = check.model;
      const shown = modelCheckRunRef.current;
      if (shown !== null && shown.model !== check.model) setModelCheckRun(null);
    }
    const latest = latestModelCheck.current;
    const ownsNewestCheck = latest !== null && latest.request === check.request && modelCheckRequest.current === check.request
      && latest.owner.kind === "solve" && latest.owner.token === check.token;
    if (ownsNewestCheck) {
      modelCheckRequest.current += 1;
      if (nativeModelCheckInFlight.current) void cancelNativeModelChecks();
      nativeModelCheckInFlight.current = false;
      setModelCheckBusy(false);
    }
    const holder = solveRunGate.current.current();
    if (holder === null || holder === check.token) setRunning(false);
    solveRunGate.current.finish(check.token);
  }

  /** The Solve command's gate (DEL-07-07 REQ-008, DEL-07-04 AC-001), for the run
   * holding `runGeneration`: it reads the model checks for the model as it stands
   * (`readSolveGate`), running them first when no run is current for this model
   * value. `proceed` lets the solve start (the reading is open, or unknown where the
   * checks could not run or complete). Otherwise nothing starts, the run token is
   * released, nothing of the session is cleared and the model is untouched:
   * `withheld` (a solve-blocking finding stands; the Issues drawer opens on the Model
   * checks list, whose findings it names), `cancelled` (a cancel request during the
   * check) or `superseded` (a model change, a later check or project session, or the
   * workspace's unmount ended the check). Synchronous when a current run is reused,
   * so an open gate adds no await before the solve starts. While the checks run the
   * session reads as running, from the Solve request on as before the gate (the
   * progress panel's run starts there, and Cancel reaches the check). */
  function solveGateAllows(runGeneration: number, byAgent: boolean): SolveGateOutcome | Promise<SolveGateOutcome> {
    if (!model) return { kind: "proceed", reading: { kind: "unknown", reason: "not_checked" } }; // The solve's own refusal of no model stands.
    const settle = (reading: SolveGateReading): SolveGateOutcome => {
      if (reading.kind !== "withheld") return { kind: "proceed", reading };
      solveRunGate.current.finish(runGeneration);
      setIssuesDrawerOpen(true);
      // Focus goes to the Model checks outcome, also where the run that withholds was
      // published earlier (the opening check) and its outcome has been shown before.
      setModelCheckFocusRequest({});
      return { kind: "withheld", reading };
    };
    const published = modelCheckRunRef.current;
    if (published?.model === model) return settle(readSolveGate(model, published));
    cancelledCheckModel.current = null;
    const checked = model;
    const revision = modelRevision.current;
    const stillWanted = () => sessionMounted.current
      && solveRunGate.current.isCurrent(runGeneration)
      && !solveRunGate.current.isCancellationRequested(runGeneration)
      && modelRevision.current === revision;
    setRunning(true);
    const pending = runModelChecksRequest(checked, { kind: "solve", token: runGeneration, agent: byAgent }, stillWanted);
    // The request number is taken before the check's first await.
    const check: SolveGateCheck = { token: runGeneration, request: modelCheckRequest.current, model: checked, ended: null };
    solveGateCheck.current = check;
    const stopped = (reason: SolveGateStop): SolveGateOutcome => {
      endSolveGateCheck(check, reason);
      const ended = check.ended && check.ended !== "completed" ? check.ended : reason;
      return ended === "cancelled" ? { kind: "cancelled" } : { kind: "superseded", reason: ended };
    };
    return pending.then((run) => {
      if (check.ended && check.ended !== "completed") return stopped(check.ended);
      if (!sessionMounted.current) return stopped("unmounted");
      if (solveRunGate.current.isCancellationRequested(runGeneration)) return stopped("cancelled");
      if (!solveRunGate.current.isCurrent(runGeneration) || modelRevision.current !== revision) return stopped("model_changed");
      if (!run) return stopped("check_retired");
      check.ended = "completed";
      if (solveGateCheck.current === check) solveGateCheck.current = null;
      const outcome = settle(readSolveGate(checked, run));
      if (outcome.kind === "withheld") setRunning(false);
      return outcome;
    }).catch((): SolveGateOutcome => {
      // A failure anywhere in the check or its continuation starts nothing and holds nothing.
      if (check.ended === "completed") check.ended = null;
      endSolveGateCheck(check, "check_failed");
      return { kind: "superseded", reason: "check_failed" };
    });
  }

  /** The one solve route: the person's Run (in the session's mode, through
   * `handleSolveRequest`) and the agent's solve (in the mode it names, `requested`, which the
   * session's selection is then set to once its job has started). Both pass the Solve
   * command's gate first; a gate that does not proceed starts nothing and is reported as
   * `gateSolveOutcome` states. The outcome is the agent's; the person's Run reads only its
   * completed receipt. */
  async function handleRunWithAgentReceipt(solverMode: AgentSolverMode, requested = false): Promise<AgentSolveOutcome> {
    const reportGate = solveGateListener.current;
    solveGateListener.current = null;
    const runGeneration = solveRunGate.current.tryStart();
    if (runGeneration === null) return { kind: "not_started", message: "Another solve is running; nothing was started." };
    solveRunGeneration.current = runGeneration;
    const gate = solveGateAllows(runGeneration, requested);
    const gateOutcome = gate instanceof Promise ? await gate : gate;
    reportGate?.(gateOutcome);
    if (gateOutcome.kind !== "proceed") return gateSolveOutcome(gateOutcome, solverMode);
    // RT-U4: observation only (solveTimeline.ts); the run's path is unchanged.
    const timeline = beginSolveTimeline({ solver_mode: solverMode });
    invalidateReportPackageComputedState();
    ruleRevisionGate.current.invalidate();
    solveCancellationTombstones.current.set(runGeneration, {
      requested: false,
      dispatched: false
    });
    setRunning(true);
    setSolveProof(null);
    setResult(null);
    setAnalysisRun(null);
    setInputManifest(null);
    // A fresh solve invalidates any prior rule-check run against the old result.
    setRuleCheckAggregate(null);
    let startedJob: SolveJobAuditState | null = null;
    // A native result this run read but did not publish is released in `finally`.
    let deliveredOutput: NativeResult | null = null;
    // A started native job whose result this run has neither taken nor
    // released; `finally` releases it, so no path leaves it retained natively.
    // `completed` records that the job was seen completed (its result awaits a take).
    let unsettledJob: { jobId: string; token: string; completed: boolean } | null = null;
    let publishedOutput = false;
    // What the agent is told; each return below names what happened, and nothing is retried.
    let solvedModelHash: ModelHashEvidence | null = null;
    let jobFailed = false;
    const failed = (failure: AgentSolveFailure, message: string): AgentSolveOutcome =>
      ({ kind: "failed", failure, message, modelHash: solvedModelHash, solverMode });
    const superseded = () => failed("superseded", "The model changed or another solve began before this solve's result was published; nothing was published for it.");
    const lastMessage = (job: SolveJobAuditState, fallback: string) => job.events.at(-1)?.message ?? fallback;
    try {
      if (!model) {
        throw new Error(
          "INPUT-MANIFEST-MODEL-INCOMPLETE: a current session model is required before solve."
        );
      }
      // Keep the caller representation in the manifest (including -0). The
      // native service separately captures the exact serialized dispatch.
      const solveModel = structuredClone(model);
      const solveModelRevision = modelRevision.current;
      const solveModelHash = await computeModelHash(solveModel);
      solvedModelHash = solveModelHash ?? null;
      if (
        !solveModelHash ||
        modelRevision.current !== solveModelRevision ||
        !solveRunGate.current.isCurrent(runGeneration)
      ) return solveModelHash ? superseded() : failed("error", "The model's hash could not be computed; nothing was solved.");
      if (
        solveRunGate.current.isCancellationRequested(runGeneration) ||
        solveCancellationTombstones.current.get(runGeneration)?.requested
      ) {
        setSolveJob(cancelledBeforeBackendStartSolveJob(solveModel));
        return failed("cancelled", "The solve was cancelled before it started; nothing was published.");
      }
      // Capture the original live caller representation as well as dispatched JSON.
      let startReceipt: Awaited<ReturnType<typeof startPreviewMechanicsJob>>;
      try {
        // C1: the result stays in native custody; the webview never takes it whole.
        // The person's Run is the person's act; the agent's solve (`requested`) is not (DEL-07-07).
        startReceipt = await startPreviewMechanicsJob(model, solverMode, requested ? { custody: "native" } : { custody: "native", act: true });
      } catch (error) {
        // A start the native memory pool refuses is a typed refusal, recorded as such.
        if (error instanceof ResourceUnavailableError) {
          if (solveRunGate.current.isCurrent(runGeneration)) setSolveJob(refusedBeforeBackendStartSolveJob(solveModel, error));
          timeline.end("refused", error);
          return failed("resource_refused", lastMessage(refusedBeforeBackendStartSolveJob(solveModel, error), error.message));
        }
        throw error;
      }
      // Reference records never create a fresh solve. Only a real backend job
      // can publish current result/manifest/proof cells through this path.
      if (startReceipt.mode !== "backend_job") {
        throw new Error("SOLVE_BACKEND_INVOCATION_REQUIRED: a reference-only receipt cannot publish Current mechanics.");
      }
      unsettledJob = { jobId: startReceipt.job_id, token: startReceipt.backend_cancellation_token, completed: false };
      timeline.jobStarted(startReceipt.job_id);
      const cancellationTombstone = solveCancellationTombstones.current.get(runGeneration);
      if (
        modelRevision.current !== solveModelRevision ||
        !solveRunGate.current.isCurrent(runGeneration)
      ) {
        // The originating generation is already detached from visible UI: the
        // started job is abandoned in `finally` (cancellation, then release of
        // anything it retains); a failed best effort must not resurrect stale state.
        if (cancellationTombstone) cancellationTombstone.dispatched = true;
        return superseded();
      }
      if (startReceipt.mode !== "backend_job") throw new Error("BROWSER_REFERENCE_RECEIPT_NOT_A_CURRENT_SOLVE");
      startedJob = startSolveJob(solveModel, startReceipt);
      // The agent named this mode: the Solve panel shows the mode that runs.
      if (requested) setSolverMode(solverMode);
      const cancellationRequested =
        solveRunGate.current.isCancellationRequested(runGeneration) ||
        cancellationTombstone?.requested === true;
      const visibleStartedJob = cancellationRequested
        ? requestSolveCancellation(startedJob)
        : startedJob;
      activeSolveJob.current = {
        generation: runGeneration,
        job: visibleStartedJob,
        cancellation_dispatched: false
      };
      setSolveJob(visibleStartedJob);
      if (cancellationRequested) {
        if (startReceipt.mode === "backend_job") {
          dispatchActiveSolveCancellation(runGeneration);
        } else {
          setSolveJob(cancelledWithoutBackendSolveJob(visibleStartedJob));
          return failed("cancelled", "The solve was cancelled; nothing was published.");
        }
      }
      let output: NativeResult;
      if (startReceipt.mode === "backend_job") {
        const visibleJobId = startedJob.job_id;
        const terminal = await awaitBackendSolveJob(startReceipt.job_id, (status) => {
          // Show the native state while the job waits, including its queue reason.
          if (!solveRunGate.current.isCurrent(runGeneration)) return;
          setSolveJob((current) => current.job_id === visibleJobId ? progressSolveJob(current, status) : current);
        });
        timeline.mark("job_done", {
          state: terminal.state,
          result_bytes: terminal.result_bytes,
          worker_peak_footprint_bytes: terminal.resource?.worker_peak_footprint_bytes ?? null,
          worker_peak_grant_bytes: terminal.resource?.worker_peak_grant_bytes ?? null
        });
        // A completed job's result awaits a take; any other terminal job retains none.
        if (terminal.job_id === startReceipt.job_id) {
          if (terminal.state === "completed") unsettledJob.completed = true;
          else unsettledJob = null;
        }
        // A superseded run's completed result is released from native retention unread (`finally`).
        if (!solveRunGate.current.isCurrent(runGeneration)) return superseded();
        if (terminal.job_id !== startedJob.job_id) {
          throw new Error(
            `SOLVE-JOB-IDENTITY-MISMATCH: expected ${startedJob.job_id}; received ${terminal.job_id}`
          );
        }
        if (terminal.state === "cancelled") {
          setSolveJob((current) =>
            current.job_id === startedJob?.job_id
              ? cancelledSolveJob(current, terminal)
              : current
          );
          timeline.end("cancelled");
          return failed("cancelled", "The solve was cancelled; no result was published.");
        }
        if (terminal.state === "refused" && terminal.resource_refusal) {
          const refusal = terminal.resource_refusal;
          setSolveJob((current) =>
            current.job_id === startedJob?.job_id
              ? refusedSolveJob(current, refusal)
              : current
          );
          timeline.end("refused");
          return failed("resource_refused", lastMessage(refusedSolveJob(startedJob ?? initialSolveJob(), refusal), "Refused by the native memory pool."));
        }
        // Refused natively for its size: the result was discarded unread and is never taken.
        if (terminal.state === "refused" && terminal.result_too_large) {
          const refusal = terminal.result_too_large;
          setSolveJob((current) =>
            current.job_id === startedJob?.job_id
              ? resultTooLargeSolveJob(current, refusal)
              : current
          );
          return failed("result_too_large", lastMessage(resultTooLargeSolveJob(startedJob ?? initialSolveJob(), refusal), "The result is too large to display."));
        }
        if (terminal.state !== "completed") {
          jobFailed = true;
          throw terminalJobError(terminal);
        }
        // The poll carries no result, and the result is never taken: it is read natively, held by
        // its job (C1 native custody). A read the native memory pool refuses is recorded as a typed
        // refusal; the session does not retry it, so `finally` releases the held result.
        try {
          output = (await readNativeFreshResult(startReceipt.job_id, terminal.result_bytes ?? 0, { standingModel: solveModel, summaryModel: solveModel })).result;
        } catch (error) {
          if (!(error instanceof ResourceUnavailableError)) throw error;
          if (solveRunGate.current.isCurrent(runGeneration)) {
            setSolveJob((current) =>
              current.job_id === startedJob?.job_id ? refusedSolveJob(current, error.refusal, error.pool, "session_step") : current
            );
          }
          timeline.end("refused", error);
          return failed("resource_refused", lastMessage(refusedSolveJob(startedJob ?? initialSolveJob(), error.refusal, error.pool, "session_step"), error.message));
        }
        // The handle owns the held result from here (released by its disposal).
        deliveredOutput = output;
        unsettledJob = null;
      } else {
        throw new Error("SOLVE_BACKEND_INVOCATION_REQUIRED: browser references are not completed solve results.");
      }
      if (!hasNativeMechanicsInvocation(output, solveModel, solverMode)) {
        throw new Error("SOLVE_NATIVE_INVOCATION_BINDING_REQUIRED: the received result is not bound to this actual native model/mode invocation.");
      }
      if (!hasCurrentSourceContract(output) || !output.producer) {
        throw new Error("SOLVE-PRODUCER-CONTRACT-UNSUPPORTED: a fresh result requires a recognized current producer contract; historical and unsupported carriers remain available only through their inspection routes.");
      }
      // The model's rule-pack references, resolved against the local store now
      // (identity only: nothing here reaches the solve, and no check is run).
      // A model without references makes no store call and keeps `[]`.
      const rulePacks = solveModel.rule_pack_refs?.length
        ? await resolveModelRulePacks(solveModel)
        : NO_RULE_PACK_RESOLUTION;
      if (!solveRunGate.current.isCurrent(runGeneration)) return superseded();
      const manifest = await buildCurrentSessionInputManifest({
        model: solveModel,
        solver: {
          solver_name: output.producer.component_name,
          solver_version: output.producer.component_version,
          solver_build_ref: `${output.producer.component_name}@${output.producer.component_version}`,
          solver_mode: solverMode,
          settings: {
            nonlinear_iteration_policy:
              "DEC-046-CV-B-product-preview-active-set-count-v1",
            sparse_evidence_lane: solverMode === "sparse_interactive"
          }
        },
        active_rule_packs: rulePacks.active_rule_packs,
        external_assets: []
      });
      if (!solveRunGate.current.isCurrent(runGeneration)) return superseded();
      // The standing was read with the solve's model; the manifest records that same model, so its
      // text is the standing's bound text (a difference is refused, never re-bound silently).
      if (jsonTextKeepingNegativeZero(manifest.manifest.model_basis.model_payload) !== nativeCustody(output).binding.standingModelText) {
        throw new Error("SOLVE-NATIVE-STANDING-MODEL-MISMATCH: the input manifest's model is not the model the native standing was read with.");
      }
      // References left out of active_rule_packs become the record's diagnostics. The record is
      // built natively from the held bytes; the webview holds its header only.
      // RT-U4: the one awaited native call of reader_verdict_end → analysis_run_built, journalled
      // as the `run_preview` phase (solveTimeline.ts; native smoke only).
      const runRecord = createNativeAnalysisRun(await traceNativeReaderAwait("run_preview", () => readNativeRunPreview(nativeCustody(output).jobId, {
        inputManifest: manifest,
        rulePackExclusions: rulePacks.excluded
      })));
      nativeRunInputs.current.set(runRecord, { inputManifest: manifest, ruleCheckAggregate: null, rulePackExclusions: rulePacks.excluded });
      timeline.mark("analysis_run_built");
      if (
        modelRevision.current !== solveModelRevision ||
        !solveRunGate.current.isCurrent(runGeneration)
      ) return superseded();
      if (output.model_ref !== solveModel.project.id) {
        throw new Error(
          `SOLVE-RESULT-MODEL-MISMATCH: expected ${solveModel.project.id}; received ${output.model_ref}`
        );
      }
      setSolveJob((current) =>
        current.job_id === startedJob?.job_id
          ? completeSolveJob(current, output, runRecord)
          : current
      );
      referencePersistence.current = null;

      releaseUnreferencedRestoredRuns();
      setHistoricalRun(null);
      publishedOutput = true;
      setResult(output);
      timeline.mark("result_set", { rows: resultRowCount(output) });
      setSelectedReviewTarget(null);
      setProposal(null);
      setInputManifest(manifest);
      setAnalysisRun(runRecord);
      setModelHash(solveModelHash);
      setSolveProof({
        state: "completed",
        run_generation: runGeneration,
        job_id: startedJob.job_id,
        backend_job_seam: startedJob.backend_job_seam,
        project_ref: solveModel.project.id,
        model_sha256: solveModelHash.value,
        input_manifest_sha256: manifest.manifest_sha256,
        result_run_id: output.run_id,
        result_model_ref: output.model_ref,
        result_row_count: resultRowCount(output)
      });
      timeline.end("completed");
      // The solver refused the model (its blocked result: no rows, MODEL_INCOMPLETE): the
      // findings the Diagnostics panel shows, and no run.
      const health = output.status.mechanics;
      if (health !== "MECHANICS_SOLVED") {
        return { kind: "rejected", jobId: startedJob.job_id, modelHash: solveModelHash, solverMode, health,
          diagnostics: presentedResultDiagnostics(output), notListed: 0 };
      }
      return { kind: "completed", jobId: startedJob.job_id, runId: output.run_id, modelHash: solveModelHash,
        solverMode, health, result: output };
    } catch (error) {
      timeline.end("failed", error);
      if (solveRunGate.current.isCurrent(runGeneration)) {
        setSolveJob((current) =>
          !startedJob || current.job_id === startedJob.job_id
            ? failSolveJob(current, error)
            : current
        );
      }
      const kind: AgentSolveFailure = error instanceof ResourceUnavailableError ? "resource_refused"
        : error instanceof ResultTooLargeError ? "result_too_large" : jobFailed ? "job_failed" : "error";
      return failed(kind, lastMessage(failSolveJob(startedJob ?? initialSolveJob(), error), String(error)));
    } finally {
      // Every other return: cancelled before start, or superseded (a no-op once ended).
      timeline.end(solveCancellationTombstones.current.get(runGeneration)?.requested ? "cancelled" : "superseded");
      if (deliveredOutput && !publishedOutput) void disposeDeliveredMechanicsResult(deliveredOutput);
      if (unsettledJob?.completed) void discardPreviewMechanicsJobResult(unsettledJob.jobId);
      else if (unsettledJob) void abandonPreviewMechanicsJob(unsettledJob.jobId, unsettledJob.token);
      solveCancellationTombstones.current.delete(runGeneration);
      if (activeSolveJob.current?.generation === runGeneration) {
        activeSolveJob.current = null;
      }
      if (solveRunGate.current.finish(runGeneration)) setRunning(false);
    }
  }

  // Record (or clear) the GUI rule-check aggregate in the app-held analysis-run
  // envelope (TP-C4-APPAGG-001). Rebuilding re-derives only the
  // analysis_run_record status/hash and analysis_status; the embedded
  // result_envelope hash still binds the raw solve, so the hash-bound solve
  // envelope is never mutated. With no solved result there is no app-held
  // envelope to annotate.
  async function handleRuleCheckAggregate(
    aggregate: RuleCheckStatus | null,
    renderedBasis: Readonly<{
      projectSessionGeneration: number;
      modelRevision: number;
      result: SessionResult | null;
      inputManifest: CurrentSessionInputManifestEvidence | null;
    }>,
    run: SessionRuleCheckRun | null = null
  ) {
    const renderedBasisIsCurrent = () =>
      projectSessionGenerationRef.current === renderedBasis.projectSessionGeneration &&
      uiModelRevisionRef.current === renderedBasis.modelRevision &&
      currentSolvedResultRef.current === renderedBasis.result &&
      currentInputManifestRef.current === renderedBasis.inputManifest;
    if (!renderedBasisIsCurrent()) return;
    // The report reads the run only while its aggregate is the current one.
    const previousRun = heldRuleCheckRun;
    const nextRun = aggregate !== null && run?.result.aggregate_status === aggregate ? run : null;
    setRuleCheckReportRun(nextRun);
    // A different run makes the previously assembled report package stale, even
    // under the same aggregate (another pack or other outcomes; DEL-08-01 Design
    // `report-package-current-results.md` §2.5), so this comes before the early
    // return. The private-package intent remains an independent user choice.
    const runChanged = nextRun !== previousRun;
    if (runChanged) invalidateReportPackageComputedState();
    if (aggregate === ruleCheckAggregate) return;
    const previousAggregate = ruleCheckAggregate;
    const revision = ruleRevisionGate.current.start();
    // A different aggregate immediately makes the previously assembled report
    // package stale. Clear its computed route before publishing the new rule
    // state.
    if (!runChanged) invalidateReportPackageComputedState();
    setRuleCheckAggregate(aggregate);
    if (!currentSolvedResult || !inputManifest) return;
    const capturedResult = currentSolvedResult;
    const capturedManifest = inputManifest;
    // The solve-time record's rule-pack reference diagnostics carry over to the revised record.
    const capturedRulePackExclusions = recordRulePackExclusions(analysisRun, inputManifest.manifest, currentSolvedResult.diagnostics.length);
    const capturedModelRevision = modelRevision.current;
    const capturedSolveGeneration = solveRunGate.current.current();
    const stillCurrent = () =>
      ruleRevisionGate.current.isCurrent(revision) &&
      modelRevision.current === capturedModelRevision &&
      solveRunGate.current.current() === capturedSolveGeneration &&
      currentSolvedResultRef.current === capturedResult &&
      currentInputManifestRef.current === capturedManifest &&
      currentModel.current?.project.id === capturedResult.model_ref &&
      renderedBasisIsCurrent();
    try {
      // A native result's revised record is built natively too (its header in the webview).
      const revisedRecord: SessionAnalysisRun = isNativeResult(capturedResult)
        ? createNativeAnalysisRun(await readNativeRunPreview(nativeCustody(capturedResult).jobId, {
          inputManifest: capturedManifest,
          ruleCheckAggregate: aggregate,
          rulePackExclusions: capturedRulePackExclusions
        }))
        : await buildAnalysisRunPreview(capturedResult, {
          inputManifest: capturedManifest,
          ruleCheckAggregate: aggregate,
          rulePackExclusions: capturedRulePackExclusions
        });
      if (!stillCurrent()) return;
      if (isNativeAnalysisRun(revisedRecord)) nativeRunInputs.current.set(revisedRecord, { inputManifest: capturedManifest, ruleCheckAggregate: aggregate, rulePackExclusions: capturedRulePackExclusions });
      setAnalysisRun(revisedRecord);
    } catch {
      if (!stillCurrent()) return;
      // Recording the aggregate failed (e.g. hashing unavailable); keep the
      // solve-time analysis-run envelope rather than surfacing a false outcome.
      setRuleCheckAggregate(previousAggregate);
      setRuleCheckReportRun(previousRun);
    }
  }

  function recordR3JourneyEvent(event: R3JourneyEvent) {
    setR3JourneyState((current) => {
      if (current[event]) return current;
      return { ...current, [event]: true };
    });
  }

  function handleCancelRun() {
    const runGeneration = solveRunGate.current.current();
    if (runGeneration === null) return;
    if (!solveRunGate.current.requestCancellation(runGeneration)) return;
    // A Solve request still running its model checks has no job: its check ends here.
    const gateCheck = solveGateCheck.current;
    if (gateCheck && gateCheck.token === runGeneration) {
      endSolveGateCheck(gateCheck, "cancelled");
      return;
    }
    const tombstone = solveCancellationTombstones.current.get(runGeneration);
    if (tombstone) tombstone.requested = true;
    const active = activeSolveJob.current;
    if (!active || active.generation !== runGeneration) {
      setSolveJob((current) => pendingBackendStartCancellationSolveJob(current));
      return;
    }
    active.job = requestSolveCancellation(active.job);
    setSolveJob((current) =>
      current.job_id === active.job.job_id
        ? requestSolveCancellation(current)
        : current
    );
    if (active.job.backend_job_seam === "tauri_backend_job") {
      dispatchActiveSolveCancellation(runGeneration);
    } else {
      setSolveJob(cancelledWithoutBackendSolveJob(active.job));
    }
  }

  /** One of the queue's two sinks (C1): a single change joins the queue here and nowhere else. It is
   * inserted at once when the gate is open or when it is called within a live hand-over (a form's own,
   * `attempt.within`). Pressed while the gate is closed (a project operation running), it is held as work
   * in hand and inserted when the gate opens; it is refused, with its reason said beside the review queue,
   * only if another project replaced the one it was prepared in meanwhile. Returns "queued" or "held". */
  function handleQueueEditorIntent(intent: EditorOperationIntent): "queued" | "held" {
    const within = handOvers.current.ambient();
    if ((within && handOvers.current.live(within)) || !handOvers.current.blocked()) {
      insertEditorIntent(intent);
      // D: the producer's hand-over (a form that waited at the gate) added its change.
      if (within && handOvers.current.live(within)) handOvers.current.credit(within);
      return "queued";
    }
    const generation = projectSessionGenerationRef.current;
    const held = structuredClone(intent);
    void handOvers.current.begin().then((end) => {
      try {
        if (generation !== projectSessionGenerationRef.current) {
          setOperationMessage(`Not queued: ${held.change?.field_label ?? held.operation_id}: another project replaced the one it was prepared in while it waited; prepare it again.`);
          return;
        }
        insertEditorIntent(held);
        handOvers.current.credit(end);
      } finally {
        end();
      }
    });
    return "held";
  }
  function insertEditorIntent(intent: EditorOperationIntent) {
    intentSequence.current += 1;
    setEditorIntents((current) => [
      {
        ...intent,
        queue_id: `editor-intent-${intentSequence.current}`
      },
      ...current
    ]);
    setActiveSection("operations");
    setOperationTab("review");
  }

  /** G9 (DEL-07-02): moves the person's queued single
   * changes, in the order they were queued, into batch review as one batch. Nothing is
   * applied here: Apply entire batch validates and applies all of them or none, and a
   * change whose `before` depends on another queued change is refused by name there,
   * never rebased. Changes another author queued stay single. Changes that share an
   * operation id cannot be told apart in one batch, so the move is refused by name and
   * every change stays queued singly. */
  // Repair c: one move at a time; its control is inert while it runs (`movingToBatch`).
  const movingRef = useRef(false);
  const [movingToBatch, setMovingToBatch] = useState(false);
  async function handleReviewQueuedIntentsAsBatch(): Promise<void> {
    if (movingRef.current) return;
    const userSingles = () => [...editorIntentsLive.current].reverse().filter((intent) => intent.author_type === "user");
    if (userSingles().length < 2) return;
    movingRef.current = true;
    setMovingToBatch(true);
    try {
      // Taken inside the gate (repair c): one hand-over from the move until the singles have left the queue for the
      // batch (rule 2). The singles are read once the hand-over has begun, in the same turn as the registration
      // captures its queue epoch, so a Clear while the move waited is seen, and one during its registration refuses it.
      const end = handOvers.current.tryBegin() ?? await handOvers.current.begin();
      let moving: EditorOperationIntent[] = [];
      let others = 0;
      let key: string | null = null;
      try {
        moving = userSingles();
        // D (round four): the other authors' singles, counted before the move's own leave the queue.
        others = editorIntentsLive.current.filter((intent) => intent.author_type !== "user").length;
        if (moving.length < 2) return;
        const shared = [...new Set(moving.map((intent) => intent.operation_id).filter((id, index, ids) => ids.indexOf(id) !== index))];
        if (shared.length) {
          setOperationMessage(`The queued changes were not moved to batch review: ${shared.map((id) => `${moving.filter((intent) => intent.operation_id === id).length} changes share the operation id ${id}`).join("; ")}. Apply or remove all but one of them singly first; every change stays queued.`);
          return;
        }
        const moved = new Set(moving.map(intentKey));
        // C4: the batch is derived from these registrations and consumes them exactly once: it registers only while
        // every one is still queued, and they leave the queue in the same turn as it enters it.
        key = await registerOperationBatch({ batch_id: `queued-changes-${++batchSequence.current}`, operations: moving.map((intent) => structuredClone(intent)) }, {
          within: end,
          consumes: {
            still: () => { const live = new Set(editorIntentsLive.current.map(intentKey)); return [...moved].every((queued) => live.has(queued)); },
            take: () => {
              setEditorIntents((current) => current.filter((intent) => !moved.has(intentKey(intent))));
              setOperationOutcomes((current) => Object.fromEntries(Object.entries(current).filter(([queued]) => !moved.has(queued))));
            }
          }
        });
      } finally {
        end();
      }
      if (!key) return;
      setOperationMessage(`${moving.length} queued changes moved to batch review as one batch. Apply entire batch validates and applies them all or none; Validate batch checks them first without applying.${others > 0 ? ` ${others} change${others === 1 ? "" : "s"} from another author stay${others === 1 ? "s" : ""} queued singly.` : ""}`);
    } finally {
      movingRef.current = false;
      setMovingToBatch(false);
    }
  }

  // The control that last cleared pending changes: an Apply it overtook names it (Agent 0's third ruling).
  const lastClear = useRef<ClearControl>("changes-and-batches");
  // Round one, B4: how many Clears have run. An Apply takes it at its press, and says "cleared" only where it moved: a
  // request can stop being current for other reasons (a model publication moves the request at once, and the model's
  // revision only after it), and those are not a Clear.
  const clearCount = useRef(0);
  // Round one's second reader, SF1: the count when a viewport review was made (at its Add), so a Clear between its Add and
  // its Apply is said as that Clear.
  const reviewClears = useRef(new Map<string, number>());
  function handleClearReviewQueue(control: ClearControl = "changes-and-batches") {
    clearCount.current += 1;
    // A control's own handler may be passed an event: anything but the ledger's control is Batch review's.
    lastClear.current = control === "operations" ? "operations" : "changes-and-batches";
    requestEpochRef.current += 1;
    setRequestEpoch(requestEpochRef.current);
    withdrawBatchRegistrations();
    setQueuedBatches([]);
    setBatchOutcomes({});
    setBatchMessage("Pending batches cleared. Running requests will not change this session.");
    // Withdrawal invalidates callbacks synchronously, including the hash waits
    // in apply. An older response or finally block cannot revive this queue.
    operationRequest.current.sequence += 1;
    operationRequest.current.busy = false;
    setOperationBusy(false);
    setEditorIntents([]);
    setProposal(null);
    setOperationOutcomes({});
    setOperationMessage("Pending changes cleared. Requests already running will not change this session.");
  }

  // W-10: the live registry of queued submissions. A run resolves its batch
  // here (never from render-time state or the caller's entry), bound to the
  // queue epoch it was registered in. Every withdrawal (clear, new, open or
  // replaced project) revokes all registrations synchronously, with the
  // canonical fingerprint and outcome of their validation, and moves the
  // epoch. (The request epoch is not used: it also moves on every selection
  // change, which would strand queued batches whenever a ref is selected.)
  const batchRegistrations = useRef(new Map<string, BatchRegistration>());
  const batchQueueEpoch = useRef(0);
  function withdrawBatchRegistrations() {
    const withdrawn = [...batchRegistrations.current.values()];
    batchRegistrations.current.clear();
    batchQueueEpoch.current += 1;
    for (const { entry } of withdrawn) sessionEvents.emit({ type: "withdrawn", batchId: entry.batch.batch_id, key: entry.key });
  }
  // Run sheet S2 (DEL-07-02 Design `run-sheet-entry.md` §3.6 step 1): after the
  // revision advances, every registration prepared on another revision is
  // revoked, whatever its producer (none of them could run). Its Pending
  // changes entry becomes a retired notice whose only action is Dismiss, and
  // `invalidated` is emitted once per registration. An applied batch is
  // deregistered in its own Publish block, so it is never retired here.
  function retireStaleBatchRegistrations() {
    // Save as a new project renamed the document: its revision is the same work under a new project id.
    const rebase = renameRebase.current && renameRebase.current.to === currentModel.current ? renameRebase.current : null;
    renameRebase.current = null;
    const stale = [...batchRegistrations.current.values()].filter(({ entry }) => entry.basisRevision !== modelRevision.current);
    if (stale.length === 0) return;
    const rebased = new Map<string, QueuedBatch>();
    const retired = new Map<string, string>();
    for (const registration of stale) {
      const { entry } = registration;
      if (rebase && rebase.keep.has(entry.key)) {
        // Kept live on the renamed model: the same document but for its project identity. Its
        // validation is read again (the basis hash names the identity), as for any new basis.
        const live = deepFreeze({ ...entry, basisModel: clonePreviewModel(rebase.to), basisHash: rebase.hash, basisRevision: modelRevision.current }) as QueuedBatch;
        batchRegistrations.current.set(entry.key, { entry: live, epoch: registration.epoch, ...(registration.precondition ? { precondition: registration.precondition } : {}) });
        rebased.set(entry.key, live);
        continue;
      }
      batchRegistrations.current.delete(entry.key);
      retired.set(entry.key, rebase ? RENAME_WITHDRAWN_NOTICE : RETIRED_BATCH_NOTICE);
    }
    setQueuedBatches((current) => current.map((entry) => rebased.get(entry.key) ?? (retired.has(entry.key) && !entry.retired ? { ...entry, retired: retired.get(entry.key)! } : entry)));
    for (const { entry } of stale) if (retired.has(entry.key)) sessionEvents.emit({ type: "invalidated", batchId: entry.batch.batch_id, key: entry.key, reason: retired.get(entry.key)! });
  }
  function handleDismissRetiredBatch(key: string) {
    setQueuedBatches((current) => current.filter((entry) => !(entry.key === key && entry.retired)));
    setBatchOutcomes((current) => {
      if (!(key in current)) return current;
      const { [key]: _dismissed, ...rest } = current;
      return rest;
    });
  }

  const agentApplyingRef = useRef(new Set<string>());
  const agentProposalStandingRef = useRef(new Map<string, {status:"pending_review"|"withdrawn"|"applied"|"unknown";outcomeModelHash:ModelHashEvidence|null}>());
  useEffect(() => sessionEvents.listen(event => {
    if (event.type !== "withdrawn" && event.type !== "abandoned" && event.type !== "invalidated") return;
    const retained = agentProposalStandingRef.current.get(event.key);
    if (!retained || retained.status === "applied") return;
    return () => { retained.status = event.type === "withdrawn" ? "withdrawn" : "unknown"; };
  }), [sessionEvents]);

  /** Whether the batch was registered for review (false where registration refused it; the reason is said
   * beside the review queue). Within a producer's hand-over (`attempt.within`) it nests in it. */
  async function handleQueueOperationBatch(batch: OperationBatch, options: { importContext?: ImportContext; precondition?: BatchPrecondition } = {}): Promise<boolean> {
    const registered = await registerBatch(batch, {
      ...(options.importContext ? { importContext: options.importContext } : {}),
      ...(options.precondition ? { precondition: options.precondition } : {})
    });
    return "key" in registered;
  }

  /** Requeue a stored record with its author re-derived host-side (DEL-16-03).
   * Returns the refusal, if any, for display beside the stored record. */
  async function handleRequeueRetainedRecord(intent: unknown, index: number): Promise<string | null> {
    // One rule (`storedRecordRequeue.ts`): the author read from the record, and no requeue of a support's hanger
    // selection, which is applied only from the hanger form or its sizing result. The unsaved-changes guard reads
    // the same rule to say which queued changes a save keeps to queue again.
    const result = requeueStoredRecord(intent, index);
    if ("refused" in result) { setBatchMessage(`Record could not be requeued: ${result.refused}`); return result.refused; }
    const registered = await registerBatch(result.batch);
    return "refused" in registered ? registered.refused : null;
  }

  /** Queue a batch and return its registration key, or null when it was not registered.
   * `reveal: false` (the run sheet, §5.1) leaves the section and focus where they are.
   * `precondition`, made only by the host's own code, is kept beside the registration in this session and asked at
   * the final Apply (`handleRunOperationBatch`); it is in no batch document, receipt, history or stored record. */
  /** The queue's other sink (C1): every batch joins the queue here and nowhere else, and the result says
   * which: the registration's key, or the reason it was refused (also said beside the review queue). It
   * inserts only inside a live hand-over: the producer's own, named explicitly (`within`, or the hand-over
   * the call runs within, `handOvers.ambient()`, read here before any await), or one this call begins at
   * the gate. Only a changed model, queue or project refuses a registration; a selection never does. */
  /** `consumes`: the registrations a derived batch is made of (the move, repair c): it registers only while `still()`
   * holds, and `take()` removes them in the same turn as it is appended, so they are consumed exactly once. */
  async function registerBatch(batch: OperationBatch, options: { reveal?: boolean; agentContext?: AgentContext; importContext?: ImportContext; precondition?: BatchPrecondition; within?: HandOverToken | null; consumes?: { still: () => boolean; take: () => void } } = {}): Promise<{ key: string } | { refused: string }> {
    const refuse = (reason: string) => { setBatchMessage(reason); return { refused: reason }; };
    // Offline intake (the only producer passing importContext) never registers a write of a support's hanger
    // selection, read by the batch's structure; the host's own features and an agent's proposals register as before.
    if (options.importContext && writesSupportHangerSelection(batch)) return refuse(SUPPORT_HANGER_WRITE_REFUSED_TEXT);
    const named = options.within ?? handOvers.current.ambient();
    const within = named && handOvers.current.live(named) ? named : null;
    const submitted = structuredClone(batch);
    // Prepared on the model as it is now: a batch never registers on a model that replaced it.
    const working = currentModel.current;
    if (!working) return refuse("Batch could not be queued: no model is open.");
    const revision = modelRevision.current;
    const generation = projectSessionGenerationRef.current;
    const queueEpoch = batchQueueEpoch.current;
    // A hand-over from the submission until the queue holds the batch (rule 2): the producer's own, or one
    // begun here at the gate (in this turn when the gate is open).
    const end = within ? null : handOvers.current.tryBegin() ?? await handOvers.current.begin();
    const changed = () => generation !== projectSessionGenerationRef.current || revision !== modelRevision.current || queueEpoch !== batchQueueEpoch.current;
    const changedReason = "Batch not queued: the model or the queue changed while it was being queued; prepare it again.";
    try {
      if (currentModel.current !== working || changed()) return refuse(changedReason);
      const basisModel = clonePreviewModel(working);
      const basisHash = await computeModelHash(basisModel);
      if (changed()) return refuse(changedReason);
      if (!basisHash) throw new Error("The current model hash is unavailable.");
      if (options.consumes && !options.consumes.still()) return refuse("Batch not queued: a change it would move left the queue while it was being queued; every change still queued stays queued.");
      const key = `operation-batch-${++batchSequence.current}`;
      // W-10: derived centrally from the batch contents, whatever its producer
      // (geometry builder, offline intake, requeue or a routed single intent).
      const requiresPreview = batchRequiresPreview(submitted);
      // The registered submission is immutable: runs resolve it by key and never
      // read a caller's entry contents.
      const registered = deepFreeze({ key, batch: submitted, basisModel, basisHash, basisRevision: revision, requiresPreview,
        ...(options.agentContext ? { agentContext: structuredClone(options.agentContext) } : {}),
        ...(options.importContext ? { importContext: structuredClone(options.importContext) } : {}) });
      batchRegistrations.current.set(key, { entry: registered, epoch: queueEpoch, ...(options.precondition ? { precondition: options.precondition } : {}) });
      if (options.agentContext) agentProposalStandingRef.current.set(key, {status:"pending_review",outcomeModelHash:null});
      setQueuedBatches((current) => [...current, registered]);
      options.consumes?.take();
      // D: the hand-over this registration ran within (the producer's, or its own begun at the gate) added its change.
      handOvers.current.credit((within ?? end)!);
      setBatchMessage("Batch queued for validation and explicit application.");
      if (options.reveal !== false) {
        setActiveSection("operations");
        setOperationTab("review");
        setToolkitFocus({ testId: "", elementId: "batch-review" });
      }
      sessionEvents.emit({ type: "queued", batchId: submitted.batch_id, key, basisRevision: revision, basisHash: basisHash.value });
      return { key };
    } catch (error) {
      return refuse(`Batch could not be queued: ${nativeFailureText(error)}`);
    } finally {
      end?.();
    }
  }
  /** `registerBatch`, for the callers that read only the key (null where it was refused, and said). */
  async function registerOperationBatch(batch: OperationBatch, options: Parameters<typeof registerBatch>[1] = {}): Promise<string | null> {
    const result = await registerBatch(batch, options);
    return "key" in result ? result.key : null;
  }

  // DEL-07-11 REQ-002: Apply entire batch's outcome is returned to its entry (a validation's is its own record, null).
  async function handleRunOperationBatch(requested: QueuedBatch, apply: true): Promise<ApplyOutcome>;
  async function handleRunOperationBatch(requested: QueuedBatch, apply: false): Promise<null>;
  async function handleRunOperationBatch(requested: QueuedBatch, apply: boolean): Promise<ApplyOutcome | null>;
  async function handleRunOperationBatch(requested: QueuedBatch, apply: boolean): Promise<ApplyOutcome | null> {
    const said = (outcome: ApplyOutcome) => (apply ? outcome : null);
    // Overtaken (Agent 0's second ruling, 2): a retired entry's own notice is the statement; a cleared one is gone; one
    // the Save as New rename kept live was overtaken by the project's change.
    // W-10: only the registered, immutable submission runs, resolved by key;
    // the caller's entry contents (batch, flags, basis) are ignored.
    const registration = batchRegistrations.current.get(String(requested?.key));
    // Read from the registry, never from rendered state: a Clear withdraws every registration and moves the queue's
    // epoch; a model publication deletes a stale one and retires its entry; the rename keeps it live on a new basis.
    const clearsAtPress = clearCount.current;
    const overtaken = (key: string): ApplyOutcome => {
      const live = batchRegistrations.current.get(key);
      if (live && live.epoch === batchQueueEpoch.current) {
        // Round two, should-fix 4: a publication moves the model's revision at once and retires stale registrations only
        // when its render runs (retireStaleBatchRegistrations). In between, a registration on the old basis is classed as
        // that retirement will class it: kept live only where a rename rebases it, otherwise retired.
        if (live.entry.basisRevision === modelRevision.current) return { kind: "overtaken", by: "renamed" };
        const rebase = renameRebase.current && renameRebase.current.to === currentModel.current ? renameRebase.current : null;
        return rebase && rebase.keep.has(key) ? { kind: "overtaken", by: "renamed" } : { kind: "overtaken", by: "retired" };
      }
      const withdrawn = registration ? registration.epoch !== batchQueueEpoch.current : !queuedBatchesLive.current.some((candidate) => candidate.key === key && candidate.retired);
      if (!withdrawn) return { kind: "overtaken", by: "retired" };
      // B4: withdrawn by a Clear only where one ran since the press; otherwise by a project's open or creation, a change
      // of the model.
      return clearCount.current !== clearsAtPress ? { kind: "overtaken", by: "cleared", control: lastClear.current } : { kind: "overtaken", by: "model" };
    };
    const registered = () => batchRegistrations.current.get(registration!.entry.key) === registration && registration!.epoch === batchQueueEpoch.current;
    if (!registration || !registered()) {
      setBatchMessage(`Batch ${String(requested?.batch?.batch_id ?? requested?.key ?? "unknown")} is not registered in the review queue; it was not run.`);
      return said(overtaken(String(requested?.key)));
    }
    const entry = registration.entry;
    if (operationRequest.current.busy) return said({ kind: "busy" });
    if (entry.basisRevision !== modelRevision.current) return said(overtaken(entry.key));
    // The gate follows the registered batch's operations, with the same
    // predicate as the Apply button, and the preview must be of this exact
    // batch content (its canonical fingerprint at validation).
    const gated = apply && batchRequiresPreview(entry.batch);
    const refusePreview = () => setBatchMessage(`Batch ${entry.batch.batch_id} was not applied. ${PREVIEW_REQUIRED_REASON(entry.batch)}`);
    // The preview gate is said on the entry as today (its "Validate it on the current model first" line).
    const gatedOutcome: ApplyOutcome = { kind: "precondition", reason: PREVIEW_REQUIRED_REASON(entry.batch) };
    if (gated && (!registration.validated || !previewSatisfied(entry, registration.validated.outcome, modelRevision.current))) {
      refusePreview();
      return said(gatedOutcome);
    }
    const revision = modelRevision.current;
    // P1's results sentence is said only where the session held solve results before the apply (Agent 0).
    const resultsHeld = result !== null;
    const request = ++operationRequest.current.sequence;
    if (apply) agentApplyingRef.current.add(entry.key);
    operationRequest.current.busy = true;
    const stillCurrent = () => operationRequest.current.sequence === request && modelRevision.current === revision;
    // §3.6 step 3: a run that ends with neither an outcome nor a retirement or
    // withdrawal of its registration (both emit their own event) is abandoned.
    const abandon = (reason: string): ApplyOutcome | null => {
      if (registered()) sessionEvents.emit({ type: "abandoned", batchId: entry.batch.batch_id, key: entry.key, reason });
      return said(overtaken(entry.key));
    };
    // The session's own discards, thrown to its catch: a withdrawal is overtaken, any other a failure to run.
    const withdrawn = "The batch was withdrawn from the review queue";
    setOperationBusy(true);
    setBatchMessage(null);
    try {
      if (!currentModel.current) { abandon("The session holds no model."); return said({ kind: "failed", failure: "The session holds no model." }); }
      const fingerprint = await canonicalSha256Hex(entry.batch);
      if (!stillCurrent()) return abandon("The request was superseded before the batch ran.");
      if (!registered()) throw new Error("The batch was withdrawn from the review queue; it was not run.");
      if (gated && fingerprint !== registration.validated?.fingerprint) {
        refusePreview();
        return said(gatedOutcome);
      }
      const initialHash = await computeModelHash(currentModel.current);
      if (!stillCurrent()) return abandon("The request was superseded before the batch ran.");
      if (!initialHash || initialHash.value !== entry.basisHash.value) throw new Error("The model changed. Prepare a new batch.");
      // The host's own precondition, asked only at the final Apply, immediately before the host is asked to apply.
      // The run's standing is read again after it answers; a refusal applies nothing and leaves the batch queued.
      if (apply && registration.precondition) {
        const refusal = await checkBatchPrecondition(registration.precondition);
        if (!stillCurrent()) return abandon("The request was superseded before the batch ran.");
        if (!registered()) throw new Error("The batch was withdrawn from the review queue; it was not run.");
        if (refusal !== null) {
          setBatchMessage(`Batch ${entry.batch.batch_id} was not applied. ${refusal}`);
          setQueuedBatches((current) => withApplyRefusal(current, entry.key, { kind: "precondition", reason: refusal }));
          return said({ kind: "precondition", reason: refusal });
        }
      }
      const outcome = await (apply ? applyOperationBatch : validateOperationBatch)(entry.basisModel, entry.batch, entry.basisHash, { act: true });
      if (!stillCurrent() || !currentModel.current) return abandon("The request was superseded while the batch ran; its result was discarded.");
      const currentHash = await computeModelHash(currentModel.current);
      if (!stillCurrent()) return abandon("The request was superseded while the batch ran; its result was discarded.");
      if (
        currentHash?.value !== initialHash.value ||
        outcome.initial_model_hash?.value !== initialHash.value ||
        outcome.batch_id !== entry.batch.batch_id
      ) {
        throw new Error("The batch result does not match the original model basis; it was discarded.");
      }
      if (!apply && (outcome.acceptance || outcome.applied_model || outcome.validation.application_status === "applied_to_session_model")) {
        throw new Error("Validation returned an application result; it was discarded.");
      }
      if (!registered()) throw new Error("The batch was withdrawn from the review queue; its result was discarded.");
      if (!apply) registration.validated = { fingerprint, outcome };
      // A validation, or an apply that did not apply, is shown at once. An
      // applied outcome is published only with its model, below, so a failed
      // preparation keeps the earlier preview and its Apply gate.
      if (!apply || outcome.validation.application_status !== "applied_to_session_model") {
        setBatchOutcomes((current) => ({ ...current, [entry.key]: outcome }));
        setQueuedBatches((current) => withApplyRefusal(current, entry.key, null));
        const passed = outcome.validation.batch_validation_status === "passed" && outcome.simulation_disposition !== "rolled_back_no_model_published";
        sessionEvents.emit({ type: passed ? "validated" : "refused", batchId: entry.batch.batch_id, key: entry.key, outcome });
        // The step the engine stopped at (it stops at its first refused step), by the label its operation carries; none
        // for a refusal of the batch as a whole (Agent 0's second ruling, 1).
        const stopped = outcome.operation_outcomes.find((step) => step.simulation_status === "blocked");
        const operation = stopped ? entry.batch.operations[stopped.index] : undefined;
        return said({
          kind: "refused",
          findings: findingsBySteps(outcome.diagnostics, outcome.operation_outcomes),
          step: stopped ? { number: stopped.index + 1, label: operation?.change?.field_label || stopped.target_ref } : null,
          ranStep: outcome.operation_outcomes.some((step) => step.simulation_status === "validated_on_temporary_state")
        });
      }
      if (!outcome.applied_model || !outcome.acceptance || outcome.simulation_disposition !== "committed_as_one_batch") {
        throw new Error("The batch did not return a complete application receipt; the model was not changed.");
      }
      // Prepare: every value the publication needs, computed before any state
      // changes. A failure here leaves the history, receipts, review context,
      // applied operations, registration and queue as they were.
      const appliedModel = outcome.applied_model;
      const agentStanding = agentProposalStandingRef.current.get(entry.key);
      const agentAppliedHash = outcome.applied_model_backend_hash ? { ...entry.basisHash, value: outcome.applied_model_backend_hash } : null;
      const publication = prepareModelPublication(appliedModel);
      const checkpoint: SessionModelCheckpoint = {
        checkpoint_id: `undo-${entry.key}`,
        operation_id: entry.batch.batch_id,
        model: clonePreviewModel(entry.basisModel),
        selection: selection ?? defaultSelection(entry.basisModel)
      };
      const batchReceipt = { batch: entry.batch, outcome, ...(entry.agentContext ? {agentContext:entry.agentContext} : {}), ...(entry.importContext ? {importContext:entry.importContext} : {}) };
      const reviewContext = structuredClone(entry.batch.operations);
      const appliedReceiptId = `applied-${entry.key}`;
      const appliedFields: Omit<AppliedOperationReceipt, "receipt_id" | "sequence"> = {
        operation_id: entry.batch.batch_id,
        change_id: entry.batch.batch_id,
        target_object_type: "Model",
        target_ref: entry.basisModel.project.id,
        field_path: "batch",
        before: entry.basisHash.value,
        after: outcome.applied_model_backend_hash ?? "not_reported",
        application_route: outcome.application_route === "local_wasm_engine" ? "local_wasm_engine" : "tauri_backend_apply",
        applied_model_hash: outcome.applied_model_backend_hash ?? "not_reported",
        acceptance: outcome.acceptance!,
        diagnostics: outcome.diagnostics,
        professional_boundary: outcome.professional_boundary
      };
      const prunedSelection = prunedSelectionForPublication(appliedModel);
      const appliedSolveJob = sessionHistoryChangedSolveJob("batch", entry.batch.batch_id);
      // Run sheet S2: the session event listeners' staged transition (§3.6).
      const publishEvents = sessionEvents.stage({ type: "checkpoint", operationId: entry.batch.batch_id, appliedModel, operationOutcomes: outcome.operation_outcomes });

      // Publish: one synchronous block of state setters and session-owned ref
      // writes; nothing here throws.
      setBatchOutcomes((current) => ({ ...current, [entry.key]: outcome }));
      setUndoStack((current) => [checkpoint, ...current].slice(0, 25));
      setRedoStack([]);
      setBatchReceipts((current) => [...current, batchReceipt]);
      setRetainedReviewContext((current) => [...current, ...reviewContext]);
      setAppliedOperations((current) => [...current, { receipt_id: appliedReceiptId, sequence: current.length + 1, ...appliedFields }]);
      publishModel(publication);
      if (agentStanding) { agentStanding.status = "applied"; agentStanding.outcomeModelHash = agentAppliedHash; }
      commitSelectionState(prunedSelection, appliedModel);
      batchRegistrations.current.delete(entry.key);
      setQueuedBatches((current) => current.filter((candidate) => candidate.key !== entry.key));
      publishEvents();
      clearComputedModelState(appliedSolveJob);
      setProposal(null);
      setSelectedReviewTarget(null);
      const appliedMessage = "Batch applied once. Previous solve results were cleared; one undo checkpoint is available.";
      setBatchMessage(appliedMessage);

      // Notify: external callbacks, each caught and reported; the published
      // batch is not rolled back.
      let notice: string | null = null;
      try {
        retireViewportBoxGesture();
      } catch (error) {
        notice = `The viewport did not retire its box gesture: ${nativeFailureText(error)}`;
        setBatchMessage(`${appliedMessage} ${notice}`);
      }
      return said({ kind: "applied", warnings: warningsOf(outcome.diagnostics), info: infoOf(outcome.diagnostics), resultsCleared: resultsHeld, notice });
    } catch (error) {
      if (stillCurrent()) setBatchMessage(editFailureLine("batch", "Batch request failed", error));
      if (nativeFailureText(error).includes(withdrawn) || !stillCurrent()) return said(overtaken(entry.key));
      return said(failedOutcome(error));
    } finally {
      agentApplyingRef.current.delete(entry.key);
      if (operationRequest.current.sequence === request) {
        operationRequest.current.busy = false;
        setOperationBusy(false);
      }
    }
  }

  // DEL-07-11 REQ-002: the viewport's Add, its outcome returned to the Route review (a review, or what Add came to).
  async function handleAddDraftReview(
    submission: DraftSubmission,
    generation: number
  ): Promise<AddDraftResult> {
    if (!model || operationRequest.current.busy) return { kind: "busy" };
    const revision = modelRevision.current;
    const epoch = requestEpochRef.current;
    const request = ++operationRequest.current.sequence;
    operationRequest.current.busy = true;
    const basisModel = clonePreviewModel(model);
    const frozenSubmission = structuredClone(submission);
    const stillCurrent = () =>
      operationRequest.current.sequence === request &&
      modelRevision.current === revision &&
      requestEpochRef.current === epoch;
    setOperationBusy(true);
    // B4: a Clear only where one ran since the press; otherwise the model or the draft's context changed.
    const clearsAtPress = clearCount.current;
    const overtakenAdd = (): ApplyOutcome => clearCount.current !== clearsAtPress ? { kind: "overtaken", by: "cleared", control: lastClear.current } : { kind: "overtaken", by: "model" };
    try {
      const basisHash = await computeModelHash(basisModel);
      if (!stillCurrent()) return overtakenAdd();
      if (!basisHash) return { kind: "failed", failure: "The model's hash could not be computed." };
      const outcome = frozenSubmission.kind === "single"
        ? await validateModelOperation(basisModel, frozenSubmission.intent, basisHash)
        : await validateOperationBatch(basisModel, frozenSubmission.batch, basisHash, { act: true });
      if (!stillCurrent() || !currentModel.current) return overtakenAdd();
      const currentHash = await computeModelHash(currentModel.current);
      if (!stillCurrent()) return overtakenAdd();
      if (!currentHash) return { kind: "failed", failure: "The model's hash could not be computed." };
      if (currentHash.value !== basisHash.value) return { kind: "overtaken", by: "model" };
      if (!validationMatchesSubmission(frozenSubmission, outcome)) {
        // The engine refused the draft (a blocking finding), or returned a validation that does not match it.
        const steps = "operation_outcomes" in outcome ? outcome.operation_outcomes : [];
        const findings = findingsBySteps(outcome.diagnostics, steps);
        if (findings.some((item) => item.severity !== "info" && item.severity !== "warning") || outcome.validation.diff_preview_status !== "generated") {
          const stopped = steps.find((step) => step.simulation_status === "blocked");
          return { kind: "refused", findings, step: stopped ? { number: stopped.index + 1, label: stopped.target_ref } : null, ranStep: steps.some((step) => step.simulation_status === "validated_on_temporary_state") };
        }
        return { kind: "failed", failure: "Draft validation did not produce a clean, matching diff." };
      }
      const review: FrozenDraftReview = {
        reviewId: `viewport-draft-review-${++directDraftReviewSequence.current}`,
        generation,
        basisRevision: revision,
        basisEpoch: epoch,
        basisHash,
        submission: frozenSubmission,
        outcome
      };
      directDraftReviews.current.clear();
      directDraftReviews.current.set(review.reviewId, review);
      reviewClears.current.clear();
      reviewClears.current.set(review.reviewId, clearsAtPress);
      return { kind: "reviewed", review: structuredClone(review) };
    } catch (error) {
      return stillCurrent() ? failedOutcome(error) : overtakenAdd();
    } finally {
      if (operationRequest.current.sequence === request) {
        operationRequest.current.busy = false;
        setOperationBusy(false);
      }
    }
  }

  // DEL-07-11 REQ-002: the viewport's Apply, its outcome returned to the Route review.
  async function handleApplyDraftReview(review: FrozenDraftReview): Promise<ApplyOutcome> {
    if (!model || operationRequest.current.busy) return { kind: "busy" };
    // Overtaken: by a Clear, named by its control (Agent 0), only where one ran since the review was made at Add (B4; round
    // one's second reader, SF1); otherwise by a change of the model (the viewport says V7).
    const clearsAtReview = reviewClears.current.get(review.reviewId) ?? clearCount.current;
    const revisionAtPress = modelRevision.current;
    const overtakenApply = (): ApplyOutcome => modelRevision.current === revisionAtPress && clearCount.current !== clearsAtReview
      ? { kind: "overtaken", by: "cleared", control: lastClear.current }
      : { kind: "overtaken", by: "model" };
    const registered = directDraftReviews.current.get(review.reviewId);
    if (
      !registered ||
      registered.basisRevision !== modelRevision.current ||
      registered.basisEpoch !== requestEpochRef.current ||
      registered.basisHash.value !== review.basisHash.value ||
      !sameSubmission(registered.submission, review.submission) ||
      !validationMatchesSubmission(registered.submission, registered.outcome)
    ) return registered && registered.basisRevision !== modelRevision.current ? { kind: "overtaken", by: "model" } : overtakenApply();
    const resultsHeld = result !== null;
    // A (round four): the viewport's Review and Apply (a single node or a drawn route) is work in hand from its press
    // until the model holds the change or it is refused, as the direct Apply (L1): one account.
    const accounted = handOvers.current.account();

    const revision = modelRevision.current;
    const epoch = requestEpochRef.current;
    const request = ++operationRequest.current.sequence;
    operationRequest.current.busy = true;
    // The review stays registered until its model is published (`publishModel`
    // clears every draft review), so a failure before publication can be retried.
    const basisModel = clonePreviewModel(model);
    const frozenSubmission = structuredClone(registered.submission);
    const stillCurrent = () =>
      operationRequest.current.sequence === request &&
      modelRevision.current === revision &&
      requestEpochRef.current === epoch;
    setOperationBusy(true);
    // A result that did not apply: the engine's refusal where it refused; else a result that does not match what was
    // sent, a failure to run (the model is unchanged either way).
    const notPublished = (result: { validation: { application_status: string }; diagnostics: OperationOutcomeDiagnostic[]; operation_outcomes?: Array<{ index: number; target_ref: string; simulation_status: string; diagnostics?: OperationOutcomeDiagnostic[] }> }): ApplyOutcome => {
      const findings = findingsBySteps(result.diagnostics, result.operation_outcomes ?? []);
      if (result.validation.application_status !== "applied_to_session_model") {
        const steps = result.operation_outcomes ?? [];
        const stopped = steps.find((step) => step.simulation_status === "blocked");
        return { kind: "refused", findings, step: stopped ? { number: stopped.index + 1, label: stopped.target_ref } : null, ranStep: steps.some((step) => step.simulation_status === "validated_on_temporary_state") };
      }
      return { kind: "failed", failure: "The applied result does not match the reviewed draft; it was discarded." };
    };
    try {
      const currentHash = await computeModelHash(basisModel);
      if (!stillCurrent()) return overtakenApply();
      // B3: a hash not computed is a failure to run, as at Add; nothing has been published.
      if (!currentHash) return { kind: "failed", failure: "The model's hash could not be computed." };
      if (currentHash.value !== registered.basisHash.value) return { kind: "overtaken", by: "model" };
      if (frozenSubmission.kind === "batch") {
        const outcome = await applyOperationBatch(basisModel, frozenSubmission.batch, registered.basisHash);
        if (!stillCurrent() || !currentModel.current) return overtakenApply();
        const afterWaitHash = await computeModelHash(currentModel.current);
        if (!stillCurrent()) return overtakenApply();
        if (!afterWaitHash) return { kind: "failed", failure: "The model's hash could not be computed." };
        if (afterWaitHash.value !== registered.basisHash.value) return { kind: "overtaken", by: "model" };
        if (!applyResultMatchesSubmission(frozenSubmission, outcome, registered.basisHash)) return notPublished(outcome);
        const [appliedHash, batchHash] = await Promise.all([
          computeModelHash(outcome.applied_model!),
          canonicalSha256Hex(frozenSubmission.batch)
        ]);
        if (!stillCurrent()) return overtakenApply();
        if (appliedHash?.value !== outcome.applied_model_backend_hash || `sha256:${batchHash}` !== outcome.batch_hash) {
          return { kind: "failed", failure: "The applied result does not match the reviewed draft; it was discarded." };
        }
        // Prepare: every value the publication needs, computed before any state
        // changes. A failure here leaves the model, history, receipts, review
        // context, applied operations and the registered review as they were.
        const appliedModel = outcome.applied_model!;
        const publication = prepareModelPublication(appliedModel);
        const checkpoint: SessionModelCheckpoint = {
          checkpoint_id: `undo-${review.reviewId}`,
          operation_id: frozenSubmission.batch.batch_id,
          model: basisModel,
          selection: selection ?? defaultSelection(basisModel)
        };
        const batchReceipt = { batch: frozenSubmission.batch, outcome };
        const reviewContext = structuredClone(frozenSubmission.batch.operations);
        const appliedFields: Omit<AppliedOperationReceipt, "receipt_id" | "sequence"> = {
          operation_id: frozenSubmission.batch.batch_id,
          change_id: frozenSubmission.batch.batch_id,
          target_object_type: "Model",
          target_ref: basisModel.project.id,
          field_path: "batch",
          before: registered.basisHash.value,
          after: outcome.applied_model_backend_hash ?? "not_reported",
          application_route: outcome.application_route === "local_wasm_engine" ? "local_wasm_engine" : "tauri_backend_apply",
          applied_model_hash: outcome.applied_model_backend_hash ?? "not_reported",
          acceptance: outcome.acceptance!,
          diagnostics: outcome.diagnostics,
          professional_boundary: outcome.professional_boundary
        };
        const endpoint = frozenSubmission.batch.operations.at(-1)?.change.after;
        const endpointId = endpoint ? (JSON.parse(endpoint) as { to?: string }).to : null;
        const appliedSelection = singletonSelection(
          endpointId ? { type: "node", id: endpointId } : defaultSelection(appliedModel),
          orderedSelectionRef.current
        );
        const appliedSolveJob = sessionHistoryChangedSolveJob("batch", frozenSubmission.batch.batch_id);
        const publishEvents = sessionEvents.stage({ type: "checkpoint", operationId: checkpoint.operation_id });

        // Publish: one synchronous block of state setters and session-owned ref
        // writes; nothing here throws.
        setUndoStack((current) => [checkpoint, ...current].slice(0, 25));
        setRedoStack([]);
        publishEvents();
        setBatchReceipts((current) => [...current, batchReceipt]);
        setRetainedReviewContext((current) => [...current, ...reviewContext]);
        setAppliedOperations((current) => [...current, { receipt_id: `applied-${review.reviewId}`, sequence: current.length + 1, ...appliedFields }]);
        publishModel(publication, review.reviewId);
        commitSelectionState(appliedSelection, appliedModel);
        clearComputedModelState(appliedSolveJob);
        // Said at the Route review (the Review panel keeps no line about a change it does not list).
        // Notify: external callbacks, each caught and reported; the published
        // batch is not rolled back.
        const viewportFailure = retireViewportBoxGestureAfterPublication();
        return { kind: "applied", warnings: warningsOf(outcome.diagnostics), info: infoOf(outcome.diagnostics), resultsCleared: resultsHeld, notice: viewportFailure };
      }

      const intent = frozenSubmission.intent;
      const outcome = await applyModelOperation(basisModel, intent, registered.basisHash);
      if (!stillCurrent() || !currentModel.current) return overtakenApply();
      const afterWaitHash = await computeModelHash(currentModel.current);
      if (!stillCurrent()) return overtakenApply();
      if (!afterWaitHash) return { kind: "failed", failure: "The model's hash could not be computed." };
      if (afterWaitHash.value !== registered.basisHash.value) return { kind: "overtaken", by: "model" };
      if (!applyResultMatchesSubmission(frozenSubmission, outcome, registered.basisHash)) return notPublished(outcome);
      const appliedHash = await computeModelHash(outcome.applied_model!);
      if (!stillCurrent()) return overtakenApply();
      if (appliedHash?.value !== outcome.applied_model_backend_hash) return { kind: "failed", failure: "The applied result does not match the reviewed draft; it was discarded." };
      // Prepare: as for the batch above.
      const appliedModel = outcome.applied_model!;
      const publication = prepareModelPublication(appliedModel);
      const receipt: AppliedOperationReceipt = {
        receipt_id: `applied-${review.reviewId}`,
        sequence: appliedOperations.length + 1,
        operation_id: outcome.operation_id,
        change_id: outcome.change_id,
        target_object_type: outcome.target_object_type,
        target_ref: outcome.target_ref,
        field_path: intent.change.field_path,
        before: intent.change.before,
        after: intent.change.after,
        application_route: outcome.application_route,
        applied_model_hash: outcome.applied_model_backend_hash ?? "not_reported",
        acceptance: outcome.acceptance,
        diagnostics: outcome.diagnostics,
        professional_boundary: outcome.professional_boundary
      };
      const reviewContext = structuredClone(intent);
      const checkpoint: SessionModelCheckpoint = {
        checkpoint_id: `undo-${review.reviewId}`,
        operation_id: outcome.operation_id,
        model: basisModel,
        selection: selection ?? defaultSelection(basisModel)
      };
      const appliedSelection = singletonSelection(
        selectionForOperationOutcome(outcome) ?? defaultSelection(appliedModel),
        orderedSelectionRef.current
      );
      const appliedSolveJob = modelChangedSolveJob(outcome);
      const publishEvents = sessionEvents.stage({ type: "checkpoint", operationId: checkpoint.operation_id });

      // Publish: one synchronous block of state setters and session-owned ref
      // writes; nothing here throws.
      setAppliedOperations((current) => [receipt, ...current]);
      setRetainedReviewContext((current) => [...current, reviewContext]);
      setUndoStack((current) => [checkpoint, ...current].slice(0, 25));
      setRedoStack([]);
      publishEvents();
      publishModel(publication, review.reviewId);
      commitSelectionState(appliedSelection, appliedModel);
      clearComputedModelState(appliedSolveJob);
      // Said at the Route review (the Review panel keeps no line about a change it does not list).
      // Notify: external callbacks, each caught and reported; the published
      // operation is not rolled back.
      const viewportFailure = retireViewportBoxGestureAfterPublication();
      return { kind: "applied", warnings: warningsOf(outcome.diagnostics), info: infoOf(outcome.diagnostics), resultsCleared: resultsHeld, notice: viewportFailure };
    } catch (error) {
      return stillCurrent() ? failedOutcome(error) : overtakenApply();
    } finally {
      accounted();
      if (operationRequest.current.sequence === request) {
        operationRequest.current.busy = false;
        setOperationBusy(false);
      }
    }
  }

  async function handleValidateIntent(intent: EditorOperationIntent) {
    if (!model || operationRequest.current.busy) return;
    const revision = modelRevision.current;
    const request = ++operationRequest.current.sequence;
    operationRequest.current.busy = true;
    const stillCurrent = () => operationRequest.current.sequence === request && modelRevision.current === revision;
    setOperationBusy(true);
    setOperationMessage(null);
    try {
      const outcome = await validateModelOperation(model, intent, modelHash);
      if (!stillCurrent()) return;
      setOperationOutcomes((current) => ({ ...current, [intentKey(intent)]: outcome }));
    } catch (error) {
      if (stillCurrent()) setOperationMessage(editFailureLine("operation", "Operation validation failed to run", error));
    } finally {
      if (operationRequest.current.sequence === request) {
        operationRequest.current.busy = false;
        setOperationBusy(false);
      }
    }
  }

  // DEL-07-11 REQ-002: the outcome of a person's Apply (the property inspector, a table cell, a queued row), returned to
  // the control that was pressed and said there; the Review panel keeps no line about it.
  async function handleApplyIntent(intent: EditorOperationIntent, ownedOutcome?: { current?: Readonly<OperationOutcome> }): Promise<ApplyOutcome> {
    if (!model || operationRequest.current.busy) return { kind: "busy" };
    // W-10, O6: an operation that requires preview (a reconnect, a bend
    // insertion) is never applied without one; route it to batch review.
    if (operationRequiresPreview(intent?.change?.change_kind)) {
      const reconnect = intent.change.change_kind === "reconnect_pipe_run";
      // Repair e (D F4): said after the queueing has returned, and as what it did: R9, on the row (outcomeWords.ts
      // routedToBatchReview, which names batch review's panel as shown).
      const queued = await handleQueueOperationBatch({ batch_id: `${reconnect ? "reconnect" : "preview"}-${intentKey(intent)}`, operations: [structuredClone(intent)] });
      // A queued row's change is one the Review panel lists: its top keeps the line, in the row's words.
      setOperationMessage(routedToBatchReview(intent.change.change_kind, queued));
      return { kind: "routed", changeKind: intent.change.change_kind, queued };
    }
    const revision = modelRevision.current;
    const request = ++operationRequest.current.sequence;
    operationRequest.current.busy = true;
    const stillCurrent = () => operationRequest.current.sequence === request && modelRevision.current === revision;
    const resultsHeld = result !== null;
    // Overtaken: by a Clear (the model unchanged; the control that ran is named) only where one ran since the press
    // (B4); otherwise by a change of the model.
    const clearsAtPress = clearCount.current;
    const overtakenNow = (): ApplyOutcome => modelRevision.current === revision && clearCount.current !== clearsAtPress
      ? { kind: "overtaken", by: "cleared", control: lastClear.current }
      : { kind: "overtaken", by: "model" };
    // The Review panel keeps a line only about a change it lists (Agent 0): a queued row's own Apply. The Inspector's
    // and a cell's are said at their control alone.
    const listed = editorIntents.some((queued) => intentKey(queued) === intentKey(intent));
    const panelSays = (message: string) => { if (listed) setOperationMessage(message); };
    setOperationBusy(true);
    // L1: a direct Apply is one more producer of work in hand, from the press until the model holds the change or
    // it is refused: no replacing command starts meanwhile and Quit asks to keep waiting (`workInHand`). Every route
    // to it (the panel's Apply, Apply next, the inspector, a table or tree cell) passes here.
    const accounted = handOvers.current.account();
    try {
      const initialHash = await computeModelHash(model);
      if (!stillCurrent()) return overtakenNow();
      if (!initialHash) return { kind: "failed", failure: "The model's hash could not be computed." };
      const outcome = await applyModelOperation(model, intent, initialHash);
      if (!stillCurrent() || !currentModel.current) return overtakenNow();
      const currentHash = await computeModelHash(currentModel.current);
      // The hash computation is asynchronous too; generation must still match
      // after it resolves before any outcome, receipt or checkpoint is published.
      if (!stillCurrent()) return overtakenNow();
      // B4: a hash not computed is a failure to run (nothing has been published); another hash, the model changed.
      if (!currentHash) return { kind: "failed", failure: "The model's hash could not be computed." };
      if (currentHash.value !== initialHash.value) return { kind: "overtaken", by: "model" };
      // An outcome that did not apply is shown at once. An applied outcome is
      // published only with its model, below, so a failed preparation keeps
      // the earlier outcome.
      if (outcome.validation.application_status !== "applied_to_session_model" || !outcome.applied_model) {
        setOperationOutcomes((current) => ({ ...current, [intentKey(intent)]: outcome }));
        // Internal owned result only; this is not acknowledgement of a React publication.
        if (ownedOutcome) ownedOutcome.current = outcome;
        panelSays(`Operation ${outcome.operation_id} was not applied (${outcome.validation.application_status}); see its diagnostics.`);
        return { kind: "refused", findings: findingsOf(outcome.diagnostics), step: null, ranStep: false };
      }
      // Prepare: every value the publication needs, computed before any state
      // changes. A failure here leaves the model, history, receipts, review
      // context, applied operations, queued intents and earlier outcome as they were.
      const appliedModel = outcome.applied_model;
      const publication = prepareModelPublication(appliedModel);
      const receipt: AppliedOperationReceipt = {
        receipt_id: `applied-${appliedOperations.length + 1}-${intentKey(intent)}`,
        sequence: appliedOperations.length + 1,
        operation_id: outcome.operation_id,
        change_id: outcome.change_id,
        target_object_type: outcome.target_object_type,
        target_ref: outcome.target_ref,
        field_path: intent.change.field_path,
        before: intent.change.before,
        after: intent.change.after,
        application_route: outcome.application_route,
        applied_model_hash: outcome.applied_model_backend_hash ?? "not_reported",
        acceptance: outcome.acceptance,
        diagnostics: outcome.diagnostics,
        professional_boundary: outcome.professional_boundary
      };
      const reviewContext = structuredClone(intent);
      const checkpoint: SessionModelCheckpoint = {
        checkpoint_id: `undo-${appliedOperations.length + 1}-${intentKey(intent)}`,
        operation_id: outcome.operation_id,
        model: clonePreviewModel(model),
        selection: selection ?? defaultSelection(model)
      };
      const authoredSelection = selectionForOperationOutcome(outcome);
      // Explicit creation deliberately focuses the authored entity. Ordinary
      // edits and deletion preserve ordered membership and prune only refs the
      // accepted model no longer contains.
      const appliedSelection = authoredSelection && /^(create_|insert_|connect_)/.test(outcome.change_kind)
        ? singletonSelection(authoredSelection, orderedSelectionRef.current)
        : prunedSelectionForPublication(appliedModel);
      const appliedIntentKey = intentKey(intent);
      const appliedSolveJob = modelChangedSolveJob(outcome);
      const publishEvents = sessionEvents.stage({ type: "checkpoint", operationId: checkpoint.operation_id });

      // Publish: one synchronous block of state setters and session-owned ref
      // writes; nothing here throws.
      setOperationOutcomes((current) => ({ ...current, [appliedIntentKey]: outcome }));
      setAppliedOperations((current) => [receipt, ...current]);
      setRetainedReviewContext((current) => [...current, reviewContext]);
      setUndoStack((current) => [checkpoint, ...current].slice(0, 25));
      setRedoStack([]);
      publishEvents();
      publishModel(publication);
      commitSelectionState(appliedSelection, appliedModel);
      setEditorIntents((current) => current.filter((queued) => intentKey(queued) !== appliedIntentKey));
      // Earlier solve output no longer describes the edited model document;
      // keeping it visible would overstate what was computed.
      setResult(null);
      setAnalysisRun(null);
      setInputManifest(null);
      setRuleCheckAggregate(null);
      setProposal(null);
      setSelectedReviewTarget(null);
      setSolveJob(appliedSolveJob);
      // Said at the control that was pressed, where it stays on screen (Agent 0); the Review panel keeps a line only
      // about a change it lists.
      const appliedMessage =
        `Applied ${outcome.operation_id} to the session model; previous solve results were cleared. Run a new solve, then save the project to store the edited model locally.`;
      // Notify: external callbacks, each caught and reported; the published
      // operation is not rolled back. A caller's owned outcome may be an accessor.
      let notice = retireViewportBoxGestureAfterPublication();
      if (ownedOutcome) {
        try {
          // Internal owned result only; this is not acknowledgement of a React publication.
          ownedOutcome.current = outcome;
        } catch (error) {
          notice = [notice, `The caller did not receive the applied outcome: ${nativeFailureText(error)}`].filter(Boolean).join(" ");
        }
      }
      panelSays(notice ? `${appliedMessage} ${notice}` : appliedMessage);
      return { kind: "applied", warnings: warningsOf(outcome.diagnostics), info: infoOf(outcome.diagnostics), resultsCleared: resultsHeld, notice, receipt: receipt.receipt_id };
    } catch (error) {
      if (!stillCurrent()) return overtakenNow();
      // A queued row's line on the panel, with the edit's own sentence as its title (DEL-07-07's B5) where it is the
      // window's state; a change the panel does not list is said at its control alone.
      if (listed) setOperationMessage(editFailureLine("operation", "Operation apply failed to run", error));
      return failedOutcome(error);
    } finally {
      accounted();
      if (operationRequest.current.sequence === request) {
        operationRequest.current.busy = false;
        setOperationBusy(false);
      }
    }
  }

  // DEL-16-03, Commit: a person's own edit in a live desktop editor, applied where it is made. Nothing here takes an
  // intent or a batch from anyone. The application root binds each editor's own pure builder (its typed input, a
  // declared input guard and its role) through `editorBinding`, which the session returns outside `operations` and
  // outside everything the context provider is given; the bound callback takes the editor's typed values only, and
  // the batch is built inside, on the live model, by the bound builder, then stamped as the person's by the binding.
  // Form 1, `commit(input)`, is one step for an immediate edit. Form 2, `preview(input)` then `commit(handle)`, is for
  // an action whose dialog shows the engine's preview first; its single-use handle is invalidated by any change of
  // model or project and consumed by its commit. The engine validates and previews the stamped batch, and applies
  // that same batch on the same basis: one checkpoint, one batch receipt and one applied-operation record, as for an
  // applied queued batch. A refusal changes nothing; every result is a detached frozen copy.
  type EditorRefusal = import("../../services/operationAuthorship").EditorRefusal;
  type EditorCommitResult = import("../../services/operationAuthorship").EditorCommitResult;
  type EditorPreviewResult = import("../../services/operationAuthorship").EditorPreviewResult;
  type EditorPreviewHandle = import("../../services/operationAuthorship").EditorPreviewHandle;
  type EditorBuilder<I> = import("../../services/operationAuthorship").EditorBuilder<I>;
  type EngineFinding = OperationBatchOutcome["diagnostics"][number];
  type EditorBindingRecord = Readonly<{ builder: EditorBuilder<never>; form: "commit" | "dialog" }>;
  type EditorPreviewRecord = {
    readonly binding: EditorBindingRecord; readonly batch: OperationBatch; readonly fingerprint: string; readonly basisHash: ModelHashEvidence;
    readonly revision: number; readonly generation: number; readonly outcome: OperationBatchOutcome; consumed: boolean;
  };
  type EditorCheckedBatch = Readonly<{ batch: OperationBatch; fingerprint: string; basisModel: PreviewModel; basisHash: ModelHashEvidence; validation: OperationBatchOutcome }>;
  const editorPreviews = useRef(new WeakMap<object, EditorPreviewRecord>());
  const editorBuildSequence = useRef(0);
  const editorCommitSequence = useRef(0);
  // P8: a value of this mount in each minted commit id, so a checkpoint id is not reused by a later mount whose
  // counter restarted.
  const [editorMount] = useState(() => globalThis.crypto.randomUUID());
  const EDITOR_SUPERSEDED = "The model or the project changed while this edit was checked, so nothing was applied. Enter it again.";
  const editorFindings = (findings: readonly EngineFinding[]) =>
    findings.map((item) => ({ code: String(item.code), severity: String(item.severity), message: String(item.message), affected_refs: [...(item.affected_refs ?? [])].map(String) }));
  const editorRefusal = (reason: string, outcome: OperationBatchOutcome | null = null): EditorRefusal => deepFreeze({ status: "refused" as const, reason,
    findings: outcome ? editorFindings([...(outcome.diagnostics ?? []), ...(outcome.operation_outcomes ?? []).flatMap((step) => step.diagnostics ?? [])]) : [] });
  const blockingFindings = (outcome: OperationBatchOutcome) =>
    [...(outcome.diagnostics ?? []), ...(outcome.operation_outcomes ?? []).flatMap((step) => step.diagnostics ?? [])].filter((item) => item.severity === "blocking");
  /** The engine's own reason for a refusal: its blocking findings' messages, in order, without repeats. */
  function engineRefusalReason(outcome: OperationBatchOutcome): string {
    const blocking = blockingFindings(outcome);
    const findings = blocking.length ? blocking : [...(outcome.diagnostics ?? []), ...(outcome.operation_outcomes ?? []).flatMap((step) => step.diagnostics ?? [])];
    const messages = [...new Set(findings.map((item) => item.message).filter(Boolean))];
    return messages.length ? `${messages.join(" ")} Nothing was applied.` : `The engine did not apply this change (${outcome.validation.application_status}). Nothing was applied.`;
  }

  /** P2: what the person previewed is what is applied. The reply holds one step per submitted operation, in order,
   * each naming that operation (index, id, change, target, kind) with a successful disposition and no blocking
   * finding, as the viewport route checks (routeDraft.ts `validationMatchesSubmission`). The reason, or null. */
  function editorStepsMismatch(outcome: OperationBatchOutcome, batch: OperationBatch): string | null {
    const steps = Array.isArray(outcome.operation_outcomes) ? outcome.operation_outcomes : [];
    if (steps.length !== batch.operations.length) return `The engine's reply holds ${steps.length} operation steps for the ${batch.operations.length} submitted, so nothing was applied.`;
    for (const [index, operation] of batch.operations.entries()) {
      const step = steps[index];
      if (!step || step.index !== index || step.operation_id !== operation.operation_id || step.change_id !== operation.change.change_id ||
        step.target_object_type !== operation.target.object_type || step.target_ref !== operation.target.ref || step.change_kind !== operation.change.change_kind) {
        return `The engine's reply does not match submitted operation ${index + 1} at its place, so nothing was applied.`;
      }
      if (step.simulation_status !== "validated_on_temporary_state") return `The engine did not validate submitted operation ${index + 1}, so nothing was applied.`;
      if ((step.diagnostics ?? []).some((item) => item.severity === "blocking")) return `The engine reported a blocking finding on submitted operation ${index + 1}, so nothing was applied.`;
      // Q2: the step's own validation passed and its preview, which the person is shown, is generated, not empty,
      // and is a change of the submitted operation.
      // A check that does not apply to a change is reported "not_run" by the applier (lib.rs, the checker's initial
      // state); any other value but "passed" (blocked, blocked_stale) is a failed check.
      const checks = step.validation;
      const passedOrNotRun = (value: unknown) => value === "passed" || value === "not_run";
      if (!checks || checks.schema_validation !== "passed" || !passedOrNotRun(checks.reference_validation) || !passedOrNotRun(checks.unit_validation)
        || !passedOrNotRun(checks.before_state_validation) || checks.diff_preview_status !== "generated") {
        return `The engine's reply does not show submitted operation ${index + 1} as validated with its preview, so nothing was applied.`;
      }
      const rows = Array.isArray(step.diff_preview) ? step.diff_preview : [];
      if (rows.length === 0) return `The engine's reply shows no change for submitted operation ${index + 1}, so nothing was applied.`;
      if (!editorDiffShowsOperation(rows, operation)) return `The change the engine shows for submitted operation ${index + 1} is not the change that would be applied, so nothing was applied.`;
    }
    return null;
  }
  const EDITOR_DIFF_FIELDS = ["entity_ref", "object_type", "field_path", "before", "after", "unit", "dimension", "change_kind"] as const;
  type EditorDiffRow = Record<(typeof EDITOR_DIFF_FIELDS)[number], string>;
  /** Q2: what the person is shown for one step is the submitted operation, decided by the operation's change kind,
   * never by how many rows the reply holds (a reply for a one-row edit that adds a row is refused).
   * - The engine-expanded kinds, whose rows the engine derives (operation_applier: bend_authoring.rs
   *   `insert_at_corner`, geometry_operations.rs split and transform, pipe_reconnect.rs, library_apply.rs): every row
   *   complete with non-empty text, and the rows each kind must show (below).
   * - Every other kind: its first row equal, field for field, to the operation, as the viewport route compares its
   *   own (routeDraft.ts `diffPreviewMatchesIntent`). The applier adds derived rows after it in three cases only, and
   *   only those rows are admitted after it: a Section's field edit, the Element section rows of the pipes bound to
   *   it (lib.rs, section_bindings.rs `propagate`); an assign or detach of a section, its own Element section row
   *   (lib.rs `section_bindings::assign`); a pipe's deletion, the Line rows of the lines that named it
   *   (model_data_authoring.rs `remove_pipe_from_lines`). */
  function editorDiffShowsOperation(rows: readonly unknown[], operation: OperationBatch["operations"][number]): boolean {
    const record = (row: unknown): row is EditorDiffRow => row !== null && typeof row === "object" && !Array.isArray(row)
      && EDITOR_DIFF_FIELDS.every((field) => typeof (row as Record<string, unknown>)[field] === "string");
    if (rows.length === 0 || !rows.every(record)) return false;
    const typed = rows as readonly EditorDiffRow[];
    const { change_kind: kind } = operation.change;
    const ownRow = (row: EditorDiffRow) => row.entity_ref === operation.target.ref && row.object_type === operation.target.object_type && row.change_kind === kind;
    const filled = typed.every((row) => EDITOR_DIFF_FIELDS.every((field) => row[field] !== ""));
    switch (kind) {
      case "insert_bend_at_corner":
      case "split_pipe_run":
        return filled && typed.some(ownRow);
      case "reconnect_pipe_run":
        return filled && typed.length === 1 && ownRow(typed[0]) && typed[0].field_path === "pipe_segments" && typed[0].before === operation.change.before;
      case "apply_library_record":
        return filled && typed.every(ownRow);
      case "transform_pipe_run":
        // A translate moves only nodes and a copy creates new ids, so the target need not name a row.
        return filled && typed.every((row) => row.change_kind === "transform_pipe_run" && (row.object_type === "Node" || row.object_type === "Element"));
    }
    const [first, ...derived] = typed;
    const exact = first.entity_ref === operation.target.ref && first.object_type === operation.target.object_type && first.field_path === operation.change.field_path
      && first.before === operation.change.before && first.after === operation.change.after && first.unit === operation.change.unit
      && first.dimension === operation.change.dimension && first.change_kind === kind;
    if (!exact) return false;
    return derived.every((row) => {
      const sectionRow = row.object_type === "Element" && row.field_path === "section" && row.change_kind === "set_field";
      if (operation.target.object_type === "Section" && kind === "set_field") return sectionRow;
      if (kind === "assign_section" || kind === "detach_section") return sectionRow && row.entity_ref === operation.target.ref;
      if (kind === "delete_pipe_run") return row.object_type === "Line" && row.field_path === "lines" && row.change_kind === "update_line";
      return false;
    });
  }
  /** Equal JSON values, whatever their keys' order, compared directly (as routeDraft.ts `jsonValuesEqual`). */
  function editorSameJson(left: unknown, right: unknown): boolean {
    if (left === right) return true;
    if (Array.isArray(left) || Array.isArray(right)) {
      return Array.isArray(left) && Array.isArray(right) && left.length === right.length && left.every((value, index) => editorSameJson(value, right[index]));
    }
    const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null && !Array.isArray(value);
    if (!isRecord(left) || !isRecord(right)) return false;
    const leftKeys = Object.keys(left).sort(), rightKeys = Object.keys(right).sort();
    return leftKeys.length === rightKeys.length && leftKeys.every((key, index) => key === rightKeys[index] && editorSameJson(left[key], right[key]));
  }

  /** The session's own operation request for an editor's edit: refused at once, with nothing toggled, counted or
   * cloned, while another request runs or no model is held (A10). The basis is captured here, at entry. */
  function beginEditorRequest(): EditorRefusal | Readonly<{ basisModel: PreviewModel; revision: number; generation: number; stillCurrent: () => boolean; release: () => void }> {
    if (!sessionMounted.current) return editorRefusal("This workspace is closed, so nothing was applied.");
    if (!currentModel.current) return editorRefusal("No model is open, so nothing was applied.");
    if (operationRequest.current.busy) return editorRefusal("Another change is still being checked or applied, so nothing was applied. Commit again when it finishes.");
    const revision = modelRevision.current;
    const generation = projectSessionGenerationRef.current;
    const basisModel = clonePreviewModel(currentModel.current);
    const request = ++operationRequest.current.sequence;
    operationRequest.current.busy = true;
    setOperationBusy(true);
    // P3: the session's mounted state is part of currentness, so a callback outliving its workspace lands nowhere.
    const stillCurrent = () => sessionMounted.current && operationRequest.current.sequence === request && modelRevision.current === revision && projectSessionGenerationRef.current === generation;
    const release = () => {
      if (operationRequest.current.sequence === request) {
        operationRequest.current.busy = false;
        setOperationBusy(false);
      }
    };
    return { basisModel, revision, generation, stillCurrent, release };
  }

  /** Builds the editor's edit on the captured model, stamps it, and has the engine validate and preview it on that
   * basis. The reply must be this batch's validate-only preview: its id, its basis hash, its batch hash (the
   * session's own fingerprint), a generated preview and the validate-only disposition (A5). Currentness is checked
   * after every await. */
  async function buildAndValidateEditorEdit(binding: EditorBindingRecord, input: unknown, basisModel: PreviewModel, stillCurrent: () => boolean): Promise<EditorRefusal | EditorCheckedBatch> {
    const sequence = ++editorBuildSequence.current;
    let built: unknown;
    try {
      built = await binding.builder.build(clonePreviewModel(basisModel), input as never, Object.freeze({ sequence, batchId: `${binding.builder.name}-${sequence}` }));
    } catch (error) {
      return stillCurrent() ? editorRefusal(`The editor could not build this change: ${editorFailureText(error)}. Nothing was applied.`) : editorRefusal(EDITOR_SUPERSEDED);
    }
    if (!stillCurrent()) return editorRefusal(EDITOR_SUPERSEDED);
    const stamped = stampEditorCommit(built, binding.builder.role);
    if ("refused" in stamped) return editorRefusal(`${binding.builder.name}: ${stamped.refused}`);
    const batch = deepFreeze(structuredClone(stamped.batch));
    if (binding.form === "commit" && batchRequiresPreview(batch)) return editorRefusal(`Nothing was applied. ${PREVIEW_REQUIRED_REASON(batch)}`);
    const [basisHash, fingerprint] = await Promise.all([computeModelHash(basisModel), canonicalSha256Hex(batch)]);
    if (!stillCurrent()) return editorRefusal(EDITOR_SUPERSEDED);
    if (!basisHash) return editorRefusal("The current model hash is unavailable, so nothing was applied.");
    const validation = await validateOperationBatch(basisModel, batch, basisHash, { act: true });
    if (!stillCurrent()) return editorRefusal(EDITOR_SUPERSEDED);
    if (validation.mode !== "validate_only") return editorRefusal("The engine's check came back in another mode than validate-only, so nothing was applied.");
    if (validation.batch_id !== batch.batch_id) return editorRefusal("The engine's check names another batch, so nothing was applied.");
    if (validation.initial_model_hash?.value !== basisHash.value) return editorRefusal("The engine's check was made on another model, so nothing was applied.");
    if (validation.batch_hash !== `sha256:${fingerprint}`) return editorRefusal("The engine's check is of other content than this change, so nothing was applied.");
    if (validation.applied_model || validation.acceptance || validation.validation.application_status === "applied_to_session_model") {
      return editorRefusal("The engine's check returned an application result, so it was discarded and nothing was applied.");
    }
    // Q2: a check applies nothing and its schema validation passed.
    if (validation.validation.application_status !== "not_applied") return editorRefusal("The engine's check does not report the change as not applied, so nothing was applied.", validation);
    if (validation.validation.schema_validation !== "passed") return editorRefusal("The engine's check did not pass schema validation, so nothing was applied.", validation);
    if (validation.validation.batch_validation_status !== "passed" || blockingFindings(validation).length > 0) return editorRefusal(engineRefusalReason(validation), validation);
    if (validation.validation.diff_preview_status !== "generated") return editorRefusal("The engine generated no preview of this change, so nothing was applied.", validation);
    if (validation.simulation_disposition !== "validation_only_discarded") return editorRefusal("The engine's check did not end as a discarded validation, so nothing was applied.", validation);
    const steps = editorStepsMismatch(validation, batch);
    if (steps) return editorRefusal(steps, validation);
    return { batch, fingerprint, basisModel, basisHash, validation };
  }

  /** Applies a checked batch on its basis and publishes it as one checkpoint. Refusals before publication change
   * nothing; once the model and history are published, the session's own clears complete and a listener's failure
   * comes back as the notice on a committed result (A9). */
  async function applyAndPublishEditorBatch(checked: EditorCheckedBatch, stillCurrent: () => boolean, onPublished: () => void): Promise<EditorCommitResult> {
    // A (round four): an editor's own commit is work in hand from here until the model holds it or it is refused.
    const accounted = handOvers.current.account();
    try {
    const { batch, fingerprint, basisModel, basisHash } = checked;
    // P3: currentness immediately before the engine is asked to apply.
    if (!stillCurrent()) return editorRefusal(EDITOR_SUPERSEDED);
    const outcome = await applyOperationBatch(basisModel, batch, basisHash);
    if (!stillCurrent() || !currentModel.current) return editorRefusal(EDITOR_SUPERSEDED);
    const currentHash = await computeModelHash(currentModel.current);
    if (!stillCurrent()) return editorRefusal(EDITOR_SUPERSEDED);
    if (currentHash?.value !== basisHash.value) return editorRefusal(EDITOR_SUPERSEDED);
    if (outcome.mode !== "apply") return editorRefusal("The engine's application came back in another mode, so nothing was applied.");
    if (outcome.batch_id !== batch.batch_id) return editorRefusal("The engine's application names another batch, so nothing was applied.");
    if (outcome.initial_model_hash?.value !== basisHash.value) return editorRefusal("The engine's application was made on another model, so nothing was applied.");
    if (outcome.batch_hash !== `sha256:${fingerprint}`) return editorRefusal("The engine applied other content than this change, so it was discarded and nothing was applied.");
    if (outcome.validation.application_status !== "applied_to_session_model") return editorRefusal(engineRefusalReason(outcome), outcome);
    if (outcome.validation.batch_validation_status !== "passed" || blockingFindings(outcome).length > 0) return editorRefusal(engineRefusalReason(outcome), outcome);
    if (!outcome.applied_model || !outcome.acceptance || outcome.simulation_disposition !== "committed_as_one_batch") {
      return editorRefusal("The engine did not return a complete application receipt, so nothing was applied.", outcome);
    }
    // Q2: the receipt is the one for this change: schema validation passed, its preview generated, the operations it
    // names are the submitted ones, and its acceptance is complete (as the viewport route's `completeAcceptance`).
    if (outcome.validation.schema_validation !== "passed" || outcome.validation.diff_preview_status !== "generated") {
      return editorRefusal("The engine's application did not pass schema validation with its preview, so nothing was applied.", outcome);
    }
    if (!editorSameJson(outcome.submitted_operations, batch.operations)) return editorRefusal("The engine's application names other operations than this change, so nothing was applied.", outcome);
    const acceptance = outcome.acceptance as Record<string, unknown>;
    if (acceptance.acceptance_basis !== "user_initiated_apply_in_local_session" || acceptance.acceptance_is_professional_approval !== false
      || acceptance.persistence_status !== "session_state_only_not_yet_saved") {
      return editorRefusal("The engine did not return a complete application receipt, so nothing was applied.", outcome);
    }
    const appliedSteps = editorStepsMismatch(outcome, batch);
    if (appliedSteps) return editorRefusal(appliedSteps, outcome);
    if (typeof outcome.applied_model_backend_hash !== "string" || !outcome.applied_model_backend_hash) return editorRefusal("The engine reported no hash of the applied model, so nothing was applied.", outcome);
    const appliedHash = await computeModelHash(outcome.applied_model);
    if (!stillCurrent()) return editorRefusal(EDITOR_SUPERSEDED);
    if (!appliedHash?.value) return editorRefusal("The applied model's hash could not be computed, so nothing was applied.", outcome);
    if (appliedHash.value !== outcome.applied_model_backend_hash) return editorRefusal("The applied model does not match the hash the engine reported, so nothing was applied.", outcome);

    // Prepare: every value the publication needs, as for an applied queued batch (`handleRunOperationBatch`),
    // computed before any state changes; the session keeps its own copies, none of them handed out.
    const key = `editor-commit-${editorMount}-${++editorCommitSequence.current}`;
    const kept = structuredClone(outcome);
    const appliedModel = kept.applied_model!;
    const publication = prepareModelPublication(appliedModel);
    const liveSelection = orderedSelectionRef.current;
    const checkpoint: SessionModelCheckpoint = {
      checkpoint_id: `undo-${key}`,
      operation_id: key,
      submitted_id: batch.batch_id,
      model: clonePreviewModel(basisModel),
      selection: primarySelection(liveSelection, defaultSelection(basisModel))
    };
    const keptBatch = structuredClone(batch) as OperationBatch;
    const batchReceipt = { batch: keptBatch, outcome: kept };
    const reviewContext = structuredClone(keptBatch.operations);
    const appliedFields: Omit<AppliedOperationReceipt, "receipt_id" | "sequence"> = {
      operation_id: batch.batch_id,
      change_id: batch.batch_id,
      target_object_type: "Model",
      target_ref: basisModel.project.id,
      field_path: "batch",
      before: basisHash.value,
      after: kept.applied_model_backend_hash ?? "not_reported",
      application_route: kept.application_route === "local_wasm_engine" ? "local_wasm_engine" : "tauri_backend_apply",
      applied_model_hash: kept.applied_model_backend_hash ?? "not_reported",
      acceptance: kept.acceptance!,
      diagnostics: kept.diagnostics,
      professional_boundary: kept.professional_boundary
    };
    // A12: a commit that creates, inserts or connects focuses what it created (the last such step), as the single
    // change Apply does; any other commit keeps the selection, pruned to the applied model. P7: only an entity the
    // applied model holds is focused (a bend inserted at a corner removes the corner node it names; a later step of
    // the batch may delete what an earlier one created); otherwise the selection is pruned.
    const created = [...kept.operation_outcomes].reverse().find((step) => /^(create_|insert_|connect_)/.test(step.change_kind));
    const createdRef = created ? selectionForOperationOutcome(created as unknown as OperationOutcome) : null;
    const appliedIndex = modelIndexFor(appliedModel, projectSessionGenerationRef.current, uiModelRevisionRef.current + 1);
    const appliedSelection = createdRef && appliedIndex.entities.has(entityKey(createdRef))
      ? singletonSelection(createdRef, liveSelection) : prunedSelectionForPublication(appliedModel);
    const appliedSolveJob = sessionHistoryChangedSolveJob("batch", batch.batch_id);
    let notice: string | null = null;
    let publishEvents: () => void;
    try {
      // P5: the event's payload is detached; no listener receives an object the session keeps.
      publishEvents = sessionEvents.stage({ type: "checkpoint", operationId: key, submittedId: batch.batch_id, appliedModel: clonePreviewModel(appliedModel),
        operationOutcomes: structuredClone(kept.operation_outcomes) });
    } catch (error) {
      return editorRefusal(`A view of the session could not take this change, so nothing was applied: ${editorFailureText(error)}`);
    }
    // P6: read from the held values' own refs, written where each is set.
    const held = editorHeld.current;
    const resultsCleared = [held.result, held.analysisRun, held.inputManifest, held.ruleCheckAggregate, held.historicalRun].some((value) => value !== null);

    // Publish: one synchronous block of state setters and session-owned ref writes. P5: once the history is
    // written the change is committed; a throw from a step after it (a subscriber during the model write, the
    // selection, a view of the session) becomes a notice, and every later step, each clear included, still runs.
    // The report-source sequence contains its own subscribers, so a subscriber's throw does not reach the model
    // write; these guards keep the commit whole whatever else a later step throws.
    const notices: string[] = [];
    const contained = (what: string, step: () => void) => {
      try { step(); } catch (error) { notices.push(`${what}: ${editorFailureText(error)}`); }
    };
    setUndoStack((current) => [checkpoint, ...current].slice(0, 25));
    setRedoStack([]);
    setBatchReceipts((current) => [...current, batchReceipt]);
    setRetainedReviewContext((current) => [...current, ...reviewContext]);
    setAppliedOperations((current) => [...current, { receipt_id: `applied-${key}`, sequence: current.length + 1, ...appliedFields }]);
    contained("The workspace did not finish showing this change", () => publishModel(publication));
    onPublished();
    contained("The selection did not follow this change", () => commitSelectionState(appliedSelection, appliedModel));
    contained("A view of the session did not take this change", publishEvents);
    // The clears of `clearComputedModelState`, each contained, so one failing clear leaves none of the others undone.
    const clears: Array<() => void> = [invalidateReportPackageComputedState, () => ruleRevisionGate.current.invalidate(), () => setHistoricalRun(null),
      () => setResult(null), () => setAnalysisRun(null), () => setInputManifest(null), () => setRuleCheckAggregate(null), () => setProposal(null),
      () => setSelectedReviewTarget(null), () => setSolveJob(appliedSolveJob)];
    for (const clear of clears) contained("A held result was not cleared", clear);
    if (notices.length) notice = notices.join(" ");

    // Notify: the viewport's failure comes back beside the commit; the published change is not rolled back.
    let viewportFailure: string | null;
    try {
      viewportFailure = retireViewportBoxGestureAfterPublication();
    } catch (error) {
      // Q3: the shared helper's own wording can throw; the commit stands and says so.
      viewportFailure = `The viewport did not retire its box gesture: ${editorFailureText(error)}`;
    }
    if (viewportFailure) notice = `${notice ? `${notice} ` : ""}${viewportFailure}`;
    return deepFreeze({ status: "committed" as const, checkpointId: checkpoint.checkpoint_id, historyName: batch.batch_id, resultsCleared, notice });
    } finally {
      accounted();
    }
  }

  /** An editor's check that failed to run; refused because this window can no longer write, the short form (DEL-07-07). */
  const editorCheckFailure = (error: unknown) =>
    isRawBodyRefusal(editorFailureText(error)) ? EDIT_CANNOT_WRITE : `The change could not be checked: ${editorFailureText(error)}. Nothing was applied.`;

  /** Form 1: the one-step commit of an immediate edit. */
  async function commitEditorInput(binding: EditorBindingRecord, input: unknown): Promise<EditorCommitResult> {
    // Q5 (v): a retired workspace refuses before the input is read.
    if (!sessionMounted.current) return editorRefusal("This workspace is closed, so nothing was applied.");
    const owned = ownEditorInput(binding.builder.input, input);
    if ("refused" in owned) return editorRefusal(`${binding.builder.name}: ${owned.refused}`);
    const request = beginEditorRequest();
    if ("status" in request) return request;
    try {
      const checked = await buildAndValidateEditorEdit(binding, owned.input, request.basisModel, request.stillCurrent);
      if ("status" in checked) return checked;
      if (!request.stillCurrent()) return editorRefusal(EDITOR_SUPERSEDED);
      return await applyAndPublishEditorBatch(checked, request.stillCurrent, () => {});
    } catch (error) {
      return editorRefusal(request.stillCurrent() ? editorCheckFailure(error) : EDITOR_SUPERSEDED);
    } finally {
      request.release();
    }
  }

  /** Form 2, first step: the engine's validate-only preview for a dialog to show, and the single-use handle its
   * confirm presents. Nothing is applied. */
  async function previewEditorInput(binding: EditorBindingRecord, input: unknown): Promise<EditorPreviewResult> {
    // Q5 (v): a retired workspace refuses before the input is read.
    if (!sessionMounted.current) return editorRefusal("This workspace is closed, so nothing was applied.");
    const owned = ownEditorInput(binding.builder.input, input);
    if ("refused" in owned) return editorRefusal(`${binding.builder.name}: ${owned.refused}`);
    const request = beginEditorRequest();
    if ("status" in request) return request;
    try {
      const checked = await buildAndValidateEditorEdit(binding, owned.input, request.basisModel, request.stillCurrent);
      if ("status" in checked) return checked;
      if (!request.stillCurrent()) return editorRefusal(EDITOR_SUPERSEDED);
      const handle: EditorPreviewHandle = Object.freeze({ handle: "editor-preview" as const });
      editorPreviews.current.set(handle, { binding, batch: checked.batch, fingerprint: checked.fingerprint, basisHash: checked.basisHash,
        revision: request.revision, generation: request.generation, outcome: deepFreeze(structuredClone(checked.validation)), consumed: false });
      const extent = deepFreeze({
        historyName: checked.batch.batch_id,
        steps: checked.validation.operation_outcomes.map((step) => ({ operationId: step.operation_id, changeKind: step.change_kind, targetType: step.target_object_type,
          targetRef: step.target_ref, diff: structuredClone(step.diff_preview) as unknown as Record<string, unknown>[] })),
        findings: editorFindings([...(checked.validation.diagnostics ?? []), ...checked.validation.operation_outcomes.flatMap((step) => step.diagnostics ?? [])])
      });
      return deepFreeze({ status: "previewed" as const, handle, extent });
    } catch (error) {
      return editorRefusal(request.stillCurrent() ? editorCheckFailure(error) : EDITOR_SUPERSEDED);
    } finally {
      request.release();
    }
  }

  /** Form 2, second step: the dialog's confirm. Only a handle this binding's preview minted, not yet committed, on
   * the current project and model revision, is applied; every other is refused by name before the request (A10). */
  async function commitEditorPreview(binding: EditorBindingRecord, handle: unknown): Promise<EditorCommitResult> {
    if (!sessionMounted.current) return editorRefusal("This workspace is closed, so nothing was applied.");
    const record = handle !== null && typeof handle === "object" ? editorPreviews.current.get(handle) : undefined;
    if (!record) return editorRefusal("This is not a preview this session showed, so nothing was applied. Show the preview again.");
    if (record.binding !== binding) return editorRefusal("This preview was shown by another editor, so nothing was applied.");
    if (record.consumed) return editorRefusal("This preview was already committed, so nothing was applied.");
    if (record.generation !== projectSessionGenerationRef.current) return editorRefusal("This preview is of another project, so nothing was applied.");
    if (record.revision !== modelRevision.current) return editorRefusal("This preview is of an earlier model, so nothing was applied. Show the preview again.");
    const request = beginEditorRequest();
    if ("status" in request) return request;
    try {
      const basisHash = await computeModelHash(request.basisModel);
      if (!request.stillCurrent()) return editorRefusal(EDITOR_SUPERSEDED);
      if (basisHash?.value !== record.basisHash.value) return editorRefusal("This preview is of an earlier model, so nothing was applied. Show the preview again.");
      const entry: QueuedBatch = { key: "editor-preview", batch: record.batch, basisModel: request.basisModel, basisHash: record.basisHash, basisRevision: record.revision, requiresPreview: true };
      if (!previewSatisfied(entry, record.outcome, modelRevision.current)) return editorRefusal(`Nothing was applied. ${PREVIEW_REQUIRED_REASON(record.batch)}`);
      return await applyAndPublishEditorBatch({ batch: record.batch, fingerprint: record.fingerprint, basisModel: request.basisModel, basisHash: record.basisHash, validation: record.outcome },
        request.stillCurrent, () => { record.consumed = true; });
    } catch (error) {
      return editorRefusal(request.stillCurrent() ? (isRawBodyRefusal(editorFailureText(error)) ? EDIT_CANNOT_WRITE : `The change could not be applied: ${editorFailureText(error)}. Nothing was applied.`) : EDITOR_SUPERSEDED);
    } finally {
      request.release();
    }
  }

  // The binder, stable for the session's life; its callbacks reach this render's entries through a ref.
  // No editor is bound to this until the first wiring slice's independent readers have cleared the round 3 repairs
  // to the binding and the Undo and Redo repair (issue 575) is on main.
  const editorEntries = useRef({ commitEditorInput, previewEditorInput, commitEditorPreview });
  editorEntries.current = { commitEditorInput, previewEditorInput, commitEditorPreview };
  const editorBinding = useRef<null | Readonly<{
    bindCommit: <I>(builder: EditorBuilder<I>) => (input: I) => Promise<EditorCommitResult>;
    bindDialog: <I>(builder: EditorBuilder<I>) => Readonly<{ preview: (input: I) => Promise<EditorPreviewResult>; commit: (handle: EditorPreviewHandle) => Promise<EditorCommitResult> }>;
  }>>(null);
  if (!editorBinding.current) {
    const bind = (builder: unknown, form: "commit" | "dialog"): EditorBindingRecord => {
      const refused = editorBuilderRefusal(builder);
      if (refused) throw new Error(`EDITOR-BIND-REFUSED: ${refused}`);
      const declared = builder as EditorBuilder<never>;
      return Object.freeze({ builder: Object.freeze({ name: declared.name, role: declared.role, input: Object.freeze({ members: Object.freeze([...declared.input.members]), check: declared.input.check }), build: declared.build }), form });
    };
    editorBinding.current = Object.freeze({
      bindCommit: <I,>(builder: EditorBuilder<I>) => {
        const binding = bind(builder, "commit");
        return (input: I) => editorEntries.current.commitEditorInput(binding, input);
      },
      bindDialog: <I,>(builder: EditorBuilder<I>) => {
        const binding = bind(builder, "dialog");
        return Object.freeze({
          preview: (input: I) => editorEntries.current.previewEditorInput(binding, input),
          commit: (handle: EditorPreviewHandle) => editorEntries.current.commitEditorPreview(binding, handle)
        });
      }
    });
  }

  function handleUndoSessionModelEdit() {
    stepSessionHistory("undo");
  }

  function handleRedoSessionModelEdit() {
    stepSessionHistory("redo");
  }

  // A failure's text that cannot itself throw: a thrown value with no
  // conversion to text is given fixed words.
  function describableFailureText(error: unknown): string {
    try {
      return nativeFailureText(error);
    } catch {
      return "the failure could not be described";
    }
  }

  // Undo and redo move one checkpoint between the stacks with the model it
  // restores, ordered Prepare, Publish, Notify like an apply. Neither throws:
  // a failure is reported in the operation message.
  function stepSessionHistory(action: "undo" | "redo") {
    const source = action === "undo" ? undoStack : redoStack;
    if (operationRequest.current.busy || !model || !selection || source.length === 0) return;
    const [checkpoint, ...remaining] = source;
    // The name a person reads: a commit's checkpoint is identified by the session's own id, and named by what was submitted.
    const checkpointName = checkpoint.submitted_id ?? checkpoint.operation_id;

    // Prepare: every value the publication needs, computed before any state
    // changes. A failure leaves the model and both stacks as they were, so the
    // step can be retried.
    let prepared: Readonly<{
      restoredModel: PreviewModel;
      publication: ModelPublication;
      reverse: SessionModelCheckpoint;
      restoredSelection: OrderedSelectionState;
      solveJob: SolveJobAuditState;
      publishEvents: () => void;
    }>;
    try {
      const restoredModel = clonePreviewModel(checkpoint.model);
      prepared = {
        restoredModel,
        publication: prepareModelPublication(restoredModel),
        reverse: {
          checkpoint_id: `${action === "undo" ? "redo" : "undo"}-${checkpoint.checkpoint_id}`,
          operation_id: checkpoint.operation_id,
          ...(checkpoint.submitted_id === undefined ? {} : { submitted_id: checkpoint.submitted_id }),
          model: clonePreviewModel(model),
          selection
        },
        restoredSelection: singletonSelection(checkpoint.selection, orderedSelectionRef.current),
        solveJob: sessionHistoryChangedSolveJob(action, checkpointName),
        publishEvents: sessionEvents.stage({ type: action === "undo" ? "undone" : "redone", operationId: checkpoint.operation_id })
      };
    } catch (error) {
      const failure = `${action === "undo" ? "Undo" : "Redo"} failed to run: ${nativeFailureText(error)}`;
      setOperationMessage(failure);
      setHistoryFailure(failure);
      return;
    }

    // Publish: one synchronous block of state setters and session-owned ref
    // writes. Only the event listeners' staged publishes can throw; that
    // failure is kept and reported, and the model, the selection and the
    // cleared computed state are still published with the moved stacks.
    if (action === "undo") {
      setUndoStack(remaining);
      setRedoStack((current) => [prepared.reverse, ...current].slice(0, 25));
    } else {
      setRedoStack(remaining);
      setUndoStack((current) => [prepared.reverse, ...current].slice(0, 25));
    }
    let listenerFailure: string | null = null;
    try {
      prepared.publishEvents();
    } catch (error) {
      const failure = describableFailureText(error);
      listenerFailure = `A part of the workspace did not record this step: ${failure}${/[.!?]$/.test(failure) ? "" : "."}`;
    }
    publishModel(prepared.publication);
    commitSelectionState(prepared.restoredSelection, prepared.restoredModel);
    clearComputedModelState(prepared.solveJob);
    const stepped = `${action === "undo" ? "Undid" : "Redid"} ${checkpointName}`;
    const steppedMessage =
      `${stepped} in the local session; previous solve results were cleared. Save is still required to persist the current session model.`
      + (listenerFailure ? ` ${listenerFailure}` : "");
    setOperationMessage(steppedMessage);
    if (listenerFailure) setHistoryFailure(`${stepped}. ${listenerFailure}`);

    // Notify: external callbacks, each caught and reported; the step is not
    // rolled back.
    const viewportFailure = retireViewportBoxGestureAfterPublication();
    if (viewportFailure) {
      setOperationMessage(`${steppedMessage} ${viewportFailure}`);
      setHistoryFailure(`${stepped}. ${listenerFailure ? `${listenerFailure} ` : ""}${viewportFailure}`);
    }
  }

  function clearComputedModelState(nextSolveJob: SolveJobAuditState) {
    invalidateReportPackageComputedState();
    ruleRevisionGate.current.invalidate();
    setHistoricalRun(null);
    setResult(null);
    setAnalysisRun(null);
    setInputManifest(null);
    setRuleCheckAggregate(null);
    setProposal(null);
    setSelectedReviewTarget(null);
    setSolveJob(nextSolveJob);
  }

  function handleReportCompositionChange(value: ReportComposition | null) {
    reportCompositionRef.current = value;
    setReportComposition(value);
    invalidateReportPackageComputedState();
  }

  function invalidateReportPackageComputedState() {
    reportPackageRequestGenerationRef.current += 1;
    reportPackageBusyGenerationRef.current = null;
    setReportPackageBusy(false);
    setReportPackageRedaction(null);
    setReportPackageRoute(null);
  }

  const latestIntegrityObservation = useRef(0);
  function recordPersistenceObservation(envelope: LocalProjectEnvelope, modelHash: ModelHashEvidence | null,
    envelopeHash: ProjectEnvelopeHashEvidence | null, source: "save" | "create", generation: number,
    observation: number, responseValid: boolean, payloadRef: string, retainedHistoricalCarrier = false) {
    if (!canPublishPersistenceObservation(generation, projectSessionGenerationRef.current, observation, latestIntegrityObservation.current)) return;
    latestIntegrityObservation.current = observation;
    const observedAt = new Date().toISOString();
    setModelHashIntegrity({ ...deriveModelHashIntegrity(envelope.model_hash ?? null, modelHash, payloadRef, source, observedAt, responseValid),
      claim_standing: retainedHistoricalCarrier ? "retained_historical_carrier" : "canonical_payload" });
    setProjectEnvelopeHashIntegrity(deriveProjectEnvelopeHashIntegrity(envelope.project_envelope_hash ?? null, envelopeHash, payloadRef, source, observedAt, responseValid));
  }

  // What the running project operation is (for the words of the quit-while-busy question, b), and who is
  // told when it ends.
  const projectOperationKind = useRef<ProjectOperationKind>("operation");
  const projectOperationEnded = useRef(new Set<() => void>());
  /** The project operation: held from a command's first await to its last. It continues the command that began (at its
   * prompt or its first act) and begins nothing (DEL-07-11 REQ-011, Agent 0: acquiring it never clears the statement). */
  function acquireProjectOperation(kind: ProjectOperationKind = "operation"): symbol | null {
    if (projectOperationOwner.current !== null) return null;
    const owner = Symbol("project operation");
    projectOperationOwner.current = owner;
    projectOperationKind.current = kind;
    setProjectBusy(true);
    return owner;
  }

  function releaseProjectOperation(owner: symbol) {
    if (projectOperationOwner.current !== owner) return;
    projectOperationOwner.current = null;
    setProjectBusy(false);
    handOvers.current.gateChanged();
    for (const listener of [...projectOperationEnded.current]) listener();
  }

  /** HELP_HUMAN rulings (2026-10-10): the app never silently replaces a stored
   * project. Every write goes out unconfirmed. Save Local Project of the
   * session's own stored project carries its base (the stored envelope hash it
   * last opened or saved), which the store admits as a save in place while that
   * is still the stored revision. A refusal (`PROJECT-ID-EXISTS`, or
   * `PROJECT-BASE-MOVED` when another window or process saved that id since)
   * asks the user: Replace (retry, confirmed), Save as a new project, or
   * Cancel, the default. */
  async function writeWithReplaceConfirmation(
    kind: "create" | "save",
    requestModel: PreviewModel,
    write: (confirmedRevision: string | null) => Promise<WrittenProjectEnvelope>
  ): Promise<StoredProjectWrite> {
    const refusalCode = (error: unknown) => /^(?:Error: )?(PROJECT-ID-EXISTS|PROJECT-BASE-MOVED): /.exec(String(error))?.[1];
    let stale = false;
    // DEL-02-05 REQ-028: no project write is sent while a solve runs. Checked directly before each dispatch,
    // in the same turn, so a solve started while the write was prepared or the prompt was open stops it; and
    // before each of the ingress's re-sends after a headroom refusal (the `write`'s `stillCurrent`), which
    // retires the request: nothing more is sent, and the headroom refusals before it reached no store.
    const dispatch = async (confirmedRevision: string | null): Promise<StoredProjectWrite> => {
      if (solveIsRunning()) return { outcome: "solve-running", error: null };
      try {
        // The attempt's send time, for a copy's or a new blank's check (Agent 0, decisions 10).
        writeSentAt.current = Date.now();
        return { outcome: "written", envelope: await write(confirmedRevision) };
      } catch (error) {
        if (error instanceof IngressRequestRetiredError) return { outcome: "solve-running", error };
        throw error;
      }
    };
    try {
      return await dispatch(null);
    } catch (error) {
      const code = refusalCode(error);
      if (!code) throw error;
      stale = code === "PROJECT-BASE-MOVED";
    }
    for (;;) {
      const existing = await findLocalProject(requestModel.project.id);
      if (!existing) return await dispatch(null);
      const choice = await new Promise<ReplaceProjectChoice>((resolve) => {
        const release = holdModal();
        // Captured before the workspace turns inert, which drops its focus.
        const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        // Said before the person chooses: Save as a new project withdraws a generated plan bound to this model.
        // Compared by registration key (C4); a batch_id is only what the dialog shows.
        const withdraws = () => queuedBatchesLive.current.filter((entry) => !entry.retired && bindsSourceModelHash(entry.batch));
        const show = (shown: readonly QueuedBatch[]) => setReplaceProjectPrompt({
          kind, existing, stale, opener, note: replaceRemovesStoredProposal(requestModel),
          saveAsNewWithdraws: shown.map((entry) => entry.batch.batch_id),
          choose: (picked) => {
            // A backstop to the gate (rule 2): Save as a new project is taken only for the withdrawals the
            // dialog showed; with another to say, the dialog says it and stays open.
            const now = withdraws();
            const shownKeys = new Set(shown.map((entry) => entry.key));
            if (picked === "save-as-new" && now.some((entry) => !shownKeys.has(entry.key))) { show(now); return; }
            release(); setReplaceProjectPrompt(null); resolve(picked);
          }
        });
        // One question at a time (a): the operation's own question takes the window; a quit-while-busy question
        // waiting on this same operation closes as Keep waiting.
        dismissQuitWhileBusy();
        show(withdraws());
      });
      if (choice === "cancel") return { outcome: "kept", existing };
      if (choice === "save-as-new") return { outcome: "save-as-new", model: await withUnusedProjectId(requestModel) };
      // Replace confirms the revision the prompt showed. If another writer saved
      // the project while the prompt was open, the store refuses and the user is
      // asked again about the revision now stored.
      try {
        return await dispatch(existing.revision);
      } catch (error) {
        if (refusalCode(error) !== "PROJECT-BASE-MOVED") throw error;
        stale = true;
      }
    }
  }

  /** Issue 519: what the Replace prompt adds while the session holds the open project's stored proposal
   * that was not admitted: a Replace writes the session's own proposal over it. */
  function replaceRemovesStoredProposal(requestModel: PreviewModel): string | undefined {
    const unadmitted = unadmittedStoredProposal.current;
    return unadmitted && unadmitted.projectId === requestModel.project.id && unadmitted.generation === projectSessionGenerationRef.current
      ? REPLACE_REMOVES_STORED_PROPOSAL : undefined;
  }

  /** The same document under a project id the store does not hold. Only
   * `project.id` changes, so the model hash changes with it. */
  async function withUnusedProjectId(source: PreviewModel): Promise<PreviewModel> {
    const token = new Date().toISOString().replace(/[^0-9TZ]/g, "").toLowerCase();
    const base = `${source.project.id}:copy-${token}`;
    let candidate = base;
    for (let suffix = 2; await findLocalProject(candidate); suffix += 1) candidate = `${base}-${suffix}`;
    const renamed = structuredClone(source);
    renamed.project.id = candidate;
    return renamed;
  }

  /** "Save as a new project" chosen at a storage conflict: the copy to write, decided before it is written
   * (C3, C4). `keep` and `withdraw` are registration keys of the live batches: the copy carries those it
   * keeps; a batch bound to the source model's hash is withdrawn (labelled by its batch_id). `stake` is
   * what was at stake when the copy was chosen: work entered after it keeps the session on its source. */
  type CopyRequest = Readonly<{ source: PreviewModel; renamed: PreviewModel; renamedHash: ModelHashEvidence; keep: ReadonlySet<string>; withdraw: readonly { key: string; label: string }[]; stake: WorkStake }>;
  /** Prepares the copy under the operation that owns the session; null (said) when it cannot be: its
   * model hash cannot be computed (a null hash never selects anything for withdrawal), or the working model
   * or project changed meanwhile (a selection never stops it). Nothing in the session changes here. */
  /** `speak`: how a refusal is said; a save's own `say` (so that a guarded command's Save first carries it, B13). */
  async function prepareCopy(owner: StatusOwner, source: PreviewModel, renamed: PreviewModel, kind: "save" | "create", stillPrepared: () => boolean, speak: (operation: ProjectOperation, outcome: ProjectOutcome) => void = (op, outcome) => publish(owner, op, outcome)): Promise<CopyRequest | null> {
    const refused = kind === "save" ? "Not saved as a new project" : "Not created as a new project";
    let renamedHash: ModelHashEvidence | null = null;
    try {
      renamedHash = await computeModelHash(renamed);
    } catch {
      renamedHash = null;
    }
    if (!renamedHash) {
      speak(`${kind}_as_new_failed`, ownNotDone(`${refused}: the copy's model hash could not be computed, so nothing was written and this command changed nothing. Save again.`));
      return null;
    }
    if (!stillPrepared()) {
      speak(`${kind}_superseded`, ownNotDone(`${refused}: the working model changed while the copy was being prepared, so nothing was written and this command changed nothing. Save again.`));
      return null;
    }
    const live = queuedBatchesLive.current.filter((entry) => !entry.retired);
    return {
      source, renamed, renamedHash,
      keep: new Set(live.filter((entry) => !bindsSourceModelHash(entry.batch)).map((entry) => entry.key)),
      withdraw: live.filter((entry) => bindsSourceModelHash(entry.batch)).map((entry) => ({ key: entry.key, label: entry.batch.batch_id })),
      stake: captureStake()
    };
  }
  /** A copy written but not adopted (C3): it stands in the store, and the session stays on its source. */
  /** DEL-07-11 REQ-011: a copy written and not taken up is a done that raises a notice; one whose reply could not be
   * verified is unconfirmed. */
  function copyNotAdoptedMessage(name: string, id: string, why: "entered" | "changed" | "unconfirmed", failure: string | null = null): ProjectOutcome {
    if (why === "entered" || why === "changed") {
      const message = why === "entered"
        ? `Saved a copy as a new local project, "${name}" (${id}), but this session did not switch to it: work was entered while it was written. The working model and that work were kept here; File > Open Local Project… lists the copy.`
        : `Saved a copy as a new local project, "${name}" (${id}), but this session did not switch to it: the working model changed while it was written, and the copy holds the model as it was. The working model was kept here; File > Open Local Project… lists the copy.`;
      return done(message, copyNotSwitched(name, why, message, id));
    }
    // The ninth commit (Agent 0): on the raw-body refusal, the native sentence alone; the copy's id behind Details.
    if (isRawBodyRefusal(failure)) return unconfirmed(failure!, alsoBehind(copyUnconfirmed(name, { message: failure!, failure, sentAt: writeSentAt.current }), id));
    // The commit 10 repair (both readers): the service's sentence and its code stay with the statement; the copy's check
    // is by its name and save time, since the source and the copy share their name (Agent 0).
    const message = `A copy was sent to be saved as a new local project, "${name}" (${id}), but its reply could not be verified, so this session did not switch to it. The store may hold this copy; the working model was kept. ${checkSentence(name, writeSentAt.current)}`;
    return unconfirmed(message, copyUnconfirmed(name, { message, failure, sentAt: writeSentAt.current }));
  }

  /** The copy's verified write is adopted (C3): the session becomes the copy, the batches it kept are
   * re-registered on it and the ones it withdrew are retired, by registration key (C4). */
  function adoptSavedAsNewModel(copy: CopyRequest) {
    const renamed = copy.renamed;
    const previous = currentModel.current;
    // The copy is the session's project now: a library-reference check in flight for the
    // old id publishes nothing, and the copy's own checks begin.
    setActiveLibraryRefProject(renamed.project.id);
    // The kept batches are the same work on the same document: they are re-registered on the renamed
    // model when its revision retires the old basis (`retireStaleBatchRegistrations`); the others retire.
    renameRebase.current = { to: renamed, hash: copy.renamedHash, keep: copy.keep };
    commitModel(renamed);
    // Issue 519 / C3: the unadmitted stored proposal is the source project's, in its store; the session's project is
    // now the copy, which does not carry it, so the notice ends here (a copy not adopted leaves it standing).
    unadmittedStoredProposal.current = null;
    // The same work under a new id: a decision taken before the rename still holds.
    if (previous) renamedModels.current.set(renamed, previous);
    storedBaseRef.current = null;
    preserveAndPruneSelection(renamed);
    // Undo checkpoints hold the old identity; Save as new starts a fresh history. Everything the
    // person entered stays: the queue, the stored records and the run sheet's rows, drafts and
    // applied entries (the sheet takes the new id). The run solved under the old identity is not
    // the copy's, and is dropped below.
    setUndoStack([]);
    sessionEvents.emit({ type: "history-reset", projectId: renamed.project.id, ...(previous ? { renamedFrom: previous.project.id } : {}) });
    setRedoStack([]);
    setProjectSummary(null);
    setProjectEnvelopeHash(null);
    setResult(null);
    setAnalysisRun(null);
    setInputManifest(null);
    setRuleCheckAggregate(null);
    setSolveJob(initialSolveJob());
  }

  /** A New Blank whose create landed after the model on screen changed is stored but
   * not opened; the session keeps the changed model and the stored blank is kept. */
  const NEW_BLANK_SUPERSEDED = "NEW-BLANK-SUPERSEDED";
  const newBlankSupersededMessage = (stored: PreviewModel["project"], workEntered = false) => workEntered
    ? `${NEW_BLANK_SUPERSEDED}: the new blank project "${stored.name}" (${stored.id}) was created but not opened, because work was entered while it was being created. This session keeps the working model and that work. The blank is stored locally: File > Open Local Project… lists it.`
    : `${NEW_BLANK_SUPERSEDED}: the new blank project "${stored.name}" (${stored.id}) was created but not opened, because the model changed while it was being created. This session keeps the changed model. The blank is stored locally: File > Open Local Project… lists it.`;

  async function handleCreateProject() {
    return createProject(null);
  }

  /** `saveAsNew`: the renamed document after the user chose Save as a new
   * project. The session already holds it; the run solved under the old
   * identity is not written under the new one. */
  /** `begun`: the command this write continues (the copy at a storage conflict); otherwise it begins here. */
  async function createProject(copy: CopyRequest | null, heldOwner: symbol | null = null, begun: StatusOwner | null = null) {
    if (!currentModel.current) return;
    // A project write while a solve runs would store no result (the solve's start cleared it): refused
    // before anything is sent, in every mode.
    // Refused once this command holds the session (DEL-07-11 REQ-011: it then owns the status it refuses on; while
    // another project operation runs, nothing starts, as every project command).
    const owner = heldOwner ?? acquireProjectOperation("create");
    if (!owner) return;
    const status = begun ?? beginCommand();
    const request = status.request;
    if (solveIsRunning()) {
      publish(status, copy ? "create_as_new_failed" : "create_failed", ownNotDone(PROJECT_SAVE_SOLVE_RUNNING));
      if (!heldOwner) releaseProjectOperation(owner);
      return;
    }
    // DEL-07-11 REQ-011 (Agent 0): the command says it is in progress, in the open's form, until its outcome replaces it.
    publish(status, "saving", progress(`Saving ${(copy ? copy.renamed : currentModel.current!).project.name}…`));
    let epoch = requestEpochRef.current;
    // C3, as saveProject: a copy is written while the session holds its source and adopted only on its
    // own verified reply.
    let adopted = false;
    const held = () => (copy ? (adopted ? copy.renamed : copy.source) : null);
    const stillCurrent = () => request === projectRequest.current &&
      (copy ? currentModel.current === held() : epoch === requestEpochRef.current);
    // The working model and its revision as last published, together (never the rendered model with the
    // live revision): a save in the same turn as an apply, an undo or a redo writes the model it names.
    const requestModel = copy ? copy.renamed : currentModel.current!;
    const dropRun = copy !== null;
    const generation = projectSessionGenerationRef.current;
    let requestRevision = uiModelRevisionRef.current;
    // A copy is written for the project session that chose it: an Apply, Undo or Redo while it is written does
    // not end that, so the write is read to its end and the copy's adoption check says why it was not taken up (D F2).
    const sameProjectSession = () => generation === projectSessionGenerationRef.current &&
      (copy ? true : currentModel.current?.project.id === requestModel.project.id);
    // A failure of this write is said while no other project operation or project session followed it; a
    // selection, an Apply or an edit meanwhile does not silence it (D F3).
    const mayReport = () => request === projectRequest.current && generation === projectSessionGenerationRef.current;
    // Whether the write returned a reply (repair e): a failure after it is of the reply's verification, not the write.
    let replied = false;
    // Whether this write's outcome was recorded (`projectSaveLanded`): a later failure does not overwrite it.
    let recorded = false;
    // The registrations this write sent, for an ending read after it failed.
    let sentIds: ReadonlySet<string> = new Set();
    const retainedRun = dropRun ? null : retainedReferencePersistence(requestModel);
    const requestHistoricalRun = dropRun ? null : historicalRun?.designation === "historical_saved_run" ? historicalRun : retainedRun?.history ?? null;
    let pendingObservation: { envelope: LocalProjectEnvelope; ordinal: number } | null = null;
    // DEL-02-05 REQ-028: the base this write retired where it is dispatched, and how many of its writes were sent,
    // so that a write known to have written nothing puts that base back (putBackRetiredBase).
    let retiredBase: string | null = null;
    let writesSent = 0;
    // Before the write, as a save (saveProject): a selection made while it is prepared does not stop it; a
    // changed model or project session does, and says so.
    const preparedCurrent = () => request === projectRequest.current && sameProjectSession() &&
      currentModel.current === (copy ? copy.source : requestModel);
    const notPrepared = () => {
      publish(status, "create_superseded", ownNotDone("Not created: the working model changed while the save was being prepared; nothing was written. Save again."));
    };
    try {
      // A hand-over in progress ends before the queue is taken (rule 2): the write carries what it
      // delivers. None begins meanwhile: this operation holds the gate.
      await handOvers.current.idle();
      // The queue as it stands now, from the cells as last set; the queue this write carries is taken
      // from the same values it writes.
      // A withdrawn batch is no queued work: no write carries its members, so the write and its sentence
      // agree. A rename's withdrawals are known when it is adopted, before its revision retires them.
      const carriedBatches = copy ? queuedBatchesLive.current.filter((entry) => !entry.retired && copy.keep.has(entry.key)) : writtenBatches();
      const combinedContext = structuredClone([...retainedReviewContextLive.current, ...editorIntentsLive.current, ...carriedBatches.flatMap((entry) => entry.batch.operations)]);
      const carried = carriedQueueRecords(editorIntentsLive.current, carriedBatches);
      const writtenIds = new Set(liveRegistrations(editorIntentsLive.current, carriedBatches).map((registration) => registration.id));
      const withdrawnLabels = copy ? copy.withdraw.map((item) => item.label) : [];
      const actualRequestModelHash = await computeModelHash(requestModel);
      // C finding 4, as saveProject.
      if (!actualRequestModelHash) return hashRefused(copy ? "Not created as a new project" : "Not created", copy !== null, status, copy ? "create_as_new_failed" : "create_failed");
      const snapshotModelHash = requestHistoricalRun ? requestHistoricalRun.modelHash : actualRequestModelHash;
      // C1 slice 5: the session's native result and record are persisted from the job handle (the
      // native host stores today's forms and computes the envelope hash); nothing row-scale is sent
      // or returned. A full result (taken or restored) is written as before. As before C1, each of
      // the result and record falls back to the session's own when the retained reference run holds
      // none (a reference inspected with no result).
      const native = requestHistoricalRun || dropRun || retainedRun ? null : nativePersistenceRequestFor(result, analysisRun);
      const persisted = native || requestHistoricalRun || dropRun || (retainedRun?.result != null && retainedRun.analysisRun != null) ? null : persistableRun();
      // C1 slice 6's save continuity: a saved run reopened into native custody is re-saved from its
      // restored handle (the native host writes it as stored and computes both hashes); nothing whole
      // crosses, at any size.
      const restored = requestHistoricalRun?.restored ?? null;
      const snapshotResult = requestHistoricalRun ? (restored ? null : requestHistoricalRun.rawMechanicsResult as MechanicsResult | null) : retainedRun?.result ?? (dropRun || native ? null : persisted!.result);
      const snapshotAnalysisRun = requestHistoricalRun ? (restored ? null : requestHistoricalRun.rawAnalysisRun as AnalysisRunEnvelope | null) : retainedRun?.analysisRun ?? (dropRun || native ? null : persisted!.analysisRun);
      if (!preparedCurrent()) return notPrepared();
      const computedEnvelopeHash = native || restored ? null : await computeProjectEnvelopeHash({
        model: requestModel,
        editor_intents: combinedContext,
        proposal,
        selected_review_target: selectedReviewTarget,
        mechanics_result: snapshotResult,
        analysis_run: snapshotAnalysisRun,
        model_hash: snapshotModelHash
      });
      const envelopeHash = requestHistoricalRun && computedEnvelopeHash?.value === requestHistoricalRun.envelopePayloadHash
        ? requestHistoricalRun.envelopeHash : computedEnvelopeHash;
      if (!preparedCurrent()) return notPrepared();
      // DEL-02-05 REQ-028: the stored run this session holds for the project, named when the model changed since.
      const sentRevision = requestRevision;
      const heldRun = heldRunFor(requestModel, sentRevision);
      const named = heldRun ? { heldRun } : {};
      // DEL-02-05 REQ-028: the ingress re-sends a headroom refusal only while no solve runs.
      const ingress = { stillCurrent: () => !solveIsRunning() };
      // Repair b, as saveProject: a create over the open stored project retires its base where it is dispatched.
      retiredBase = retireStoredBase(copy ? null : requestModel.project.id);
      const written = await writeWithReplaceConfirmation("create", requestModel, (confirmedRevision) => (writesSent += 1, restored
        ? saveRestoredLocalProject(restored, restoredEnvelopeBasis(requestHistoricalRun!), {
          mode: "create", model: requestModel, editorIntents: combinedContext, proposal, selectedReviewTarget,
          modelHash: snapshotModelHash, confirmedRevision, expectedBase: null, ...named
        }, ingress).then((reply) => adoptNativeSave(reply, requestModel, combinedContext))
        : native
        ? saveNativeLocalProject(native, {
          mode: "create", model: requestModel, editorIntents: combinedContext, proposal, selectedReviewTarget,
          modelHash: snapshotModelHash, confirmedRevision, expectedBase: null, ...named
        }, ingress).then((reply) => adoptNativeSave(reply, requestModel, combinedContext))
        : createLocalProject(
          requestModel,
          combinedContext,
          proposal,
          selectedReviewTarget,
          snapshotResult,
          snapshotAnalysisRun,
          snapshotModelHash,
          envelopeHash,
          confirmedRevision,
          heldRun,
          ingress
        )));
      if (written.outcome === "solve-running") {
        putBackRetiredBase(requestModel.project.id, retiredBase, generation, writesSent, written.error);
        publish(status, copy ? "create_as_new_failed" : "create_failed", ownNotDone(PROJECT_SAVE_SOLVE_RUNNING));
        return;
      }
      if (written.outcome === "kept") {
        publish(status, "create_kept_stored_project", cancelled(keptStoredProjectMessage(written.existing), keptStored(written.existing.project_name, keptStoredProjectMessage(written.existing))));
        return;
      }
      if (written.outcome === "save-as-new") {
        const prepared = await prepareCopy(status, copy ? copy.source : requestModel, written.model, "create", preparedCurrent);
        if (prepared) await createProject(prepared, owner, status);
        return;
      }
      const created = written.envelope;
      replied = true;
      if (!created || typeof created !== "object") throw new Error("PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the store returned no readable reply");
      // What the store now holds for the project (DEL-02-05 REQ-028), whatever becomes of the reply's verification.
      recordStoredRunOf(created, requestModel, sentRevision);
      const writeObservation = ++persistedWriteObservation.current;
      if (!sameProjectSession()) return;
      pendingObservation = { envelope: created, ordinal: writeObservation };
      // Issue 519: the notice as the write found it, for its sentence. A create never keeps a stored
      // proposal: over the open project it replaced the whole stored project (a Replace the person
      // chose), under another id it is a copy without it. The notice ends with the write's commit,
      // even if the session has moved on before the reply is adopted.
      const unadmitted = unadmittedStoredProposal.current;
      if (unadmitted?.projectId === created.summary.project_id) unadmittedStoredProposal.current = null;
      // The integrity cells describe the stored envelope this write committed (a copy's, once adopted).
      if (!copy) {
        setModelHashIntegrity(null);
        setProjectEnvelopeHashIntegrity(null);
      }
      // A native save's reply names the stored model by its natively computed hash and carries the
      // envelope hash computed over what was stored; the webview holds no result to hash.
      const returnedModelHash = created.native ? storedModelHashEvidence(created.native, requestModel) : await computeModelHash(created.model);
      if (!sameProjectSession()) return;
      // A reopened saved run's re-save: the stored claim is checked against the evidence computed over
      // what was stored (as the legacy session recomputed it), which the reply names by its payload hash.
      // A fresh native save's claim is the store's: it is read as evidence over its digest, never
      // compared with itself.
      const recomputedReturnedEnvelopeHash = created.native ? (created.native.restored ? projectEnvelopeHashEvidence(requestModel, created.native.restored.envelope_payload_hash) : freshNativeEnvelopeEvidence(created.native, requestModel)) : await computeProjectEnvelopeHash({
        model: created.model,
        editor_intents: created.editor_intents,
        proposal: created.proposal,
        selected_review_target: created.selected_review_target,
        mechanics_result: created.mechanics_result,
        analysis_run: created.analysis_run,
        model_hash: created.model_hash
      });
      if (!sameProjectSession()) return;
      const responseModelChanged = returnedModelHash?.value !== actualRequestModelHash?.value;
      const verifiedResponse = Boolean(actualRequestModelHash && returnedModelHash &&
        created.model.project.id === requestModel.project.id &&
        created.summary.project_id === requestModel.project.id &&
        persistenceHashesMatch(created, returnedModelHash, recomputedReturnedEnvelopeHash, !responseModelChanged ? requestHistoricalRun?.modelHash ?? null : null) &&
        !responseModelChanged);
      // What this write's reply showed of what it sent (`thisWriteConfirmed`, for the words), and whether it is this
      // write's own (`replyIsOfThisWrite`): a create in place records, observes and says "Created" only of its own reply.
      const confirmed = thisWriteConfirmed(created, combinedContext, verifiedResponse,
        requestHistoricalRun?.restored ? restoredEnvelopeBasis(requestHistoricalRun).payload_sha256 ?? null : null, carried.length);
      // The two envelope hashes this window computed (Agent 0, after reader I): over what this write sent, and over what
      // its reply returns. The native store's writes that hold a result compute neither (the reply's is the store's digest).
      const sentComputed = computedEnvelopeHash;
      const replyComputed = created.native ? null : recomputedReturnedEnvelopeHash;
      const ownReply = replyIsOfThisWrite(sentComputed, replyComputed, verifiedResponse, confirmed);
      if (!copy) recordPersistenceObservation(created, returnedModelHash, recomputedReturnedEnvelopeHash, "create", generation, writeObservation, ownReply, requestModel.project.id, Boolean(ownReply && requestHistoricalRun && !responseModelChanged));
      pendingObservation = null;
      const identityMismatch = created.model.project.id !== requestModel.project.id || created.summary.project_id !== requestModel.project.id;
      if (copy && (identityMismatch || responseModelChanged)) {
        // The store committed something under the copy's id that its reply does not confirm: the copy is not
        // taken up, and the window says so (and what the store holds), never only that the write failed.
        projectSaveLanded.current = { projectId: copy.source.project.id, base: null, model: copy.source, verified: false, written: writtenIds, withdrawn: withdrawnLabels, adopted: false, notTakenUp: copyAsked(copy, "unconfirmed") };
        recorded = true;
        publish(status, "create_as_new_not_adopted", copyNotAdoptedMessage(copy.renamed.project.name, copy.renamed.project.id, "unconfirmed", copyReplyReason(identityMismatch, responseModelChanged, verifiedResponse)));
        return;
      }
      if (identityMismatch || responseModelChanged) {
        // The write returned, and the store may hold it: its reply could not be verified (repair e).
        if (!mayReport()) return;
        publish(status, "create_reply_unverified", replyUnverifiedOutcome("create", identityMismatch
          ? REPLY_IDENTITY_MISMATCH
          : REPLY_MODEL_DIFFERS));
        return;
      }
      if (!copy && !verifiedResponse) {
        // C (round four): dispatched and not verified: "Created" is said only of a dispatched and verified write.
        if (!mayReport()) return;
        publish(status, "create_reply_unverified", replyUnverifiedOutcome("create", REPLY_HASHES_UNVERIFIED));
        return;
      }
      if (!copy && !ownReply) {
        // Verified, but not this write's own (another revision's reply): the third class, as an unverified reply.
        if (!mayReport()) return;
        publish(status, "create_reply_unverified", replyNotOwnOutcome("create"));
        return;
      }
      const savedQueue = savedQueueOf(carried);
      if (copy) {
        // C3, as saveProject.
        // The one adoption check (C2): work entered since the copy was chosen, a hand-over, or a submission waiting.
        const entered = enteredSince(copy.stake);
        // An Apply, Undo or Redo while the copy was written (D F2): the copy holds the source, not the model now open.
        const moved = currentModel.current !== copy.source;
        if (!ownReply || !sameProjectSession() || entered || moved) {
          // What happened, the reply first: "Saved a copy" is said only of a copy whose reply is its own (C; Agent 0:
          // `replyIsOfThisWrite` over the copy's own computed hashes).
          const why = !ownReply ? "unconfirmed" : entered ? "entered" : moved ? "changed" : "unconfirmed";
          projectSaveLanded.current = { projectId: copy.source.project.id, base: null, model: copy.source, verified: false, written: writtenIds, withdrawn: withdrawnLabels, adopted: false, notTakenUp: copyAsked(copy, why) };
          recorded = true;
          publish(status, "create_as_new_not_adopted", copyNotAdoptedMessage(copy.renamed.project.name, copy.renamed.project.id, why, why === "unconfirmed" ? copyReplyReason(false, false, verifiedResponse) : null));
          return;
        }
        adoptSavedAsNewModel(copy);
        adopted = true;
        requestRevision = uiModelRevisionRef.current;
        setModelHashIntegrity(null);
        setProjectEnvelopeHashIntegrity(null);
        recordPersistenceObservation(created, returnedModelHash, recomputedReturnedEnvelopeHash, "create", generation, writeObservation, ownReply, requestModel.project.id, false);
      }
      // As in saveProject: recorded only from a reply of this write (`replyIsOfThisWrite`; the base was retired where the
      // write was dispatched). The helper compares the hashes this window computed, never the claim sent.
      if (replyIsOfThisWrite(sentComputed, replyComputed, verifiedResponse, confirmed) && created.summary.project_id === requestModel.project.id) recordStoredBase(created);
      // Failed/missing later requests do not retire an actual same-session
      // write. Only a newer verified fulfillment may supersede this observation;
      // current-only metadata/model/history adoption keeps its stricter gate.
      const verifiedBasis = verifiedWriteBasis(ownReply, generation, projectSessionGenerationRef.current,
        writeObservation, latestVerifiedWriteObservation.current, responseModelChanged ? -1 : requestRevision, returnedModelHash, "create");
      if (verifiedBasis) {
        latestVerifiedWriteObservation.current = writeObservation;
        savedBasisSequence.current += 1;
        setSavedModelBasis(verifiedBasis);
      }
      // As in saveProject: an edit that lands while this verified write (or its history read) is in
      // flight, with no other project operation after it, leaves the session bound to the project.
      const keepStoredBinding = () => {
        if (!(verifiedBasis && request === projectRequest.current && sameProjectSession())) return;
        setProjectSummary(created.summary);
        // Issue 519: what this write did to the stored proposal stays true whatever came after it, and so
        // does what it wrote of the queue: a write is never left unsaid because a selection superseded its
        // interface. It takes the status while this command owns it (a notice, or a close refused while the
        // write ran, does not change that: the refusal's statement stays beside it).
        const outcome = writtenStoredProposalSentence(unadmitted, { projectId: requestModel.project.id, generation, kept: false, replacedWhole: true });
        const work = savedWorkSentence(savedQueue, unappliedWork(), withdrawnLabels);
        settleLate(status, "create", done(`${created.summary.message}${outcome}${work}`), `${outcome}${work}`);
      };
      if (!stillCurrent()) { keepStoredBinding(); return; }
      const returnedHistory = requestHistoricalRun
        ? created.native?.restored ? historyAfterRestoredSave(requestHistoricalRun, created.native) : await buildHistoricalRunContext(created)
        : null;
      if (!stillCurrent()) { keepStoredBinding(); return; }
      if (requestHistoricalRun) {
        setHistoricalRun((current) => current === requestHistoricalRun ? returnedHistory : current);
      }
      setProjectSummary(created.summary);
      setProposal(created.proposal ?? null);
      setSelectedReviewTarget(created.selected_review_target ?? null);
      setProjectEnvelopeHash(created.project_envelope_hash ?? null);
      setModelDocumentVersion(created.model_document_version ?? null);
      publish(status, "create", done(`${created.summary.message}${writtenStoredProposalSentence(unadmitted, { projectId: requestModel.project.id, generation, kept: false, replacedWhole: true })}${savedWorkSentence(savedQueue, unappliedWork(), withdrawnLabels)}`));
      void autosave.afterProjectSaved(created.summary.project_id, returnedModelHash?.value ?? null);
    } catch (error) {
      if (pendingObservation && sameProjectSession() &&
        pendingObservation.envelope?.model?.project?.id === requestModel.project.id &&
        pendingObservation.envelope?.summary?.project_id === requestModel.project.id) {
        recordPersistenceObservation(pendingObservation.envelope, null, null, "create", generation,
          pendingObservation.ordinal, false, requestModel.project.id);
      }
      // Round one, B3: begun after the window could no longer write, the create wrote nothing.
      const certain = recorded ? null : certainSaveRefusal(error, requestModel.project.id, ...(copy ? [copy.renamed.project.id] : []));
      if (certain) {
        putBackRetiredBase(requestModel.project.id, retiredBase, generation, writesSent, error);
        if (!mayReport()) return;
        publish(status, copy ? "create_as_new_failed" : "create_failed", certain);
        return;
      }
      // After the write was dispatched, its reply could not be read or verified: the store may hold it (C).
      if (afterDispatch(replied, error) && !recorded) {
        noteSaveUnconfirmed(error, requestModel.project.id);
        if (!mayReport()) return;
        publish(status, copy ? "create_as_new_not_adopted" : "create_reply_unverified", copy ? copyNotAdoptedMessage(copy.renamed.project.name, copy.renamed.project.id, "unconfirmed", plainFailureText(error)) : replyUnverifiedOutcome("create", plainFailureText(error)));
        return;
      }
      putBackRetiredBase(requestModel.project.id, retiredBase, generation, writesSent, error);
      if (!mayReport()) return;
      // The failure in the product's plain form, as the open says it (DEL-02-05 REQ-011): no thrown object's class name.
      const failure = plainFailureText(error);
      const message = failure ? `Create failed: ${failure}` : "Create failed.";
      publish(status, "create_failed", notDone(message, saveFailed(failure, message)));
    } finally {
      if (!heldOwner) releaseProjectOperation(owner);
    }
  }

  /** W-17 §3: New (the Project page) and `file.new-blank` open the one "New blank project"
   * dialog: the starting model (`initialKind` selected, the ordinary blank by default) and the
   * project units. Create builds the chosen kind with the chosen map; Cancel creates nothing. */
  function requestBlankProject(initialKind: BlankProjectKind = "local") {
    // A project operation in flight refuses a blank, as the create itself would.
    if (projectSessionBusy()) return;
    // DEL-07-11 REQ-011: New Blank begins here, at its first act; its guard, its units dialog and its create continue it.
    const status = beginCommand();
    // Rule 2: a change on its way into the review queue (handed over, or waiting at the gate) makes the session busy.
    if (workOnItsWay()) {
      publish(status, "create_hand_over", ownNotDone(unsavedChangesRefusal("hand-over", "Not created")));
      return;
    }
    // Captured before the workspace turns inert, which drops its focus. A command chosen from
    // an in-app menu came from a menu item that unmounts when the menu closes: focus returns
    // to that menu's trigger (File), which stays.
    const focused = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const menuTrigger = focused?.closest(".app-menu")?.querySelector<HTMLElement>(":scope > .app-menu-trigger") ?? null;
    const opener = menuTrigger ?? focused;
    // `decided`: what was at stake when the person decided; the blank is opened only if no work
    // has been entered since.
    // `savedFirst`: the guard's Save first returned confirmed before the units were asked (PR 689's final repair).
    const askUnits = (decided: WorkStake, savedFirst = false) => {
      const close = () => { projectUnitsDialogOpenRef.current = false; setBlankProjectUnitsRequest(null); };
      projectUnitsDialogOpenRef.current = true;
      setBlankProjectUnitsRequest({
        kind: initialKind,
        opener,
        // DEL-07-11 REQ-011: the person's Cancel is said.
        cancel: () => { close(); publish(status, "create_blank_cancelled", cancelled(NEW_BLANK_CANCELLED)); },
        create: (units, chosenKind = initialKind) => {
          close();
          void (chosenKind === "load_state" ? handleCreateBlankLoadStateProject(units, decided, status, savedFirst) : handleCreateBlankProject(units, decided, status, savedFirst));
        }
      });
    };
    // A new blank replaces the working model: with unsaved edits it asks first.
    if (!replacingNeedsConfirmation()) {
      askUnits(captureStake());
      return;
    }
    guardedCommand.current = status;
    void confirmReplacingEdits({
      action: initialKind === "load_state" ? "Creating a new blank load/reference model" : "Creating a new blank project",
      verb: "create it"
    }).finally(() => { guardedCommand.current = null; }).then(({ outcome, stake, detail, opened, held, written, copy, savedFirst }) => {
      if (outcome !== "proceed") {
        sayRefusal(status, "create_blank_kept_edits", "Not created", { outcome, detail, held, opened, written, copy }, "new-blank");
        return;
      }
      if (projectSessionBusy()) return;
      askUnits(stake, savedFirst === true);
    });
  }

  /** Creates the blank at once with `units` (SI when omitted); the UI reaches it through requestBlankProject. */
  async function handleCreateBlankProject(units: ProjectUnitMap = SI_PROJECT_UNITS, decided?: WorkStake, begun: StatusOwner | null = null, savedFirst = false) {
    return createBlankProjectFrom(() => buildBlankLocalModelDocument(new Date(), units), "Created blank local model document without fixture entities or external file copies.", decided, begun, savedFirst);
  }

  /** T1 WP3: a blank load/reference-state document (B7b: the current model version with the exact
   * pressure contract, no engineering content) through the same create path as New Blank. */
  async function handleCreateBlankLoadStateProject(units: ProjectUnitMap = SI_PROJECT_UNITS, decided?: WorkStake, begun: StatusOwner | null = null, savedFirst = false) {
    return createBlankProjectFrom(() => buildBlankLoadStateModelDocument(new Date(), units), `Created blank local load/reference-state model ${MODEL_SCHEMA_VERSION} document without fixture entities, engineering values or external file copies.`, decided, begun, savedFirst);
  }

  /** `begun`: New Blank's command, begun when it was chosen; a create called directly begins here. */
  /** `savedFirst`: New Blank's guard saved the project first, that save having returned confirmed (PR 689's final repair). */
  async function createBlankProjectFrom(buildBlankModel: () => PreviewModel, createdMessage: string, decidedStake?: WorkStake, begun: StatusOwner | null = null, savedFirst = false) {
    const decided = decidedStake ?? captureStake();
    const owner = acquireProjectOperation("create");
    if (!owner) return;
    const status = begun ?? beginCommand();
    const request = status.request;
    let modelEpoch = modelCommitEpochRef.current;
    const stillCurrent = () => request === projectRequest.current && modelEpoch === modelCommitEpochRef.current;
    // A landed create superseded by a model change (not by another project
    // operation, which owns the status line) is named, never dropped silently.
    // `stored` is the project the create wrote (after any PROJECT-ID-EXISTS suffix).
    const superseded = (stored: PreviewModel["project"], workEntered = false) => {
      const message = newBlankSupersededMessage(stored, workEntered);
      publish(status, "create_blank_superseded", done(message, blankNotOpened(stored.name, workEntered, NEW_BLANK_SUPERSEDED, message, stored.id)));
    };
    // The blank the create was asked for, named in its ending (C).
    let attemptedBlank: { name: string; id: string } | null = null;
    let replied = false;
    // The envelope hash computed over what the blank's create sent (`replyIsOfThisWrite`).
    let blankSentComputed: ProjectEnvelopeHashEvidence | null = null;
    try {
      let blankModel = buildBlankModel();
      // DEL-07-11 REQ-011 (Agent 0): the command says it is in progress, in the open's form, until its outcome replaces it.
      publish(status, "creating", progress(`Creating ${blankModel.project.name}…`));
      const blankId = blankModel.project.id;
      let blankModelHash: ModelHashEvidence | null;
      let created: LocalProjectEnvelope;
      for (let attempt = 2; ; attempt += 1) {
        blankModelHash = await computeModelHash(blankModel);
        // B (round four): every dispatch of a save or create refuses an empty hash, the blank's included.
        if (!blankModelHash) return hashRefused("Not created", false, status, "create_blank_failed", "Choose New Blank again.");
        const computedBlankEnvelopeHash = await computeProjectEnvelopeHash({
          model: blankModel,
          editor_intents: [],
          proposal: null,
          selected_review_target: null,
          mechanics_result: null,
          analysis_run: null,
          model_hash: blankModelHash
        });
        try {
          attemptedBlank = blankModel.project;
          blankSentComputed = computedBlankEnvelopeHash;
          writeSentAt.current = Date.now();
          created = await createLocalProject(blankModel, [], null, null, null, null, blankModelHash, computedBlankEnvelopeHash);
          replied = true;
          break;
        } catch (error) {
          // A new blank has no identity of its own to keep. If its time-stamped
          // id is already stored, it takes a suffixed id; the stored project is
          // never replaced (HELP_HUMAN ruling 2026-10-10).
          // R2 (round two, Gemini's nit 2): the refusal's code read where it puts it.
          if (failureCode(String(error)) !== "PROJECT-ID-EXISTS" || attempt > 20) throw error;
          blankModel = { ...blankModel, project: { ...blankModel.project, id: `${blankId}-${attempt}` } };
        }
      }
      const returnedHash = await computeModelHash(created.model);
      const returnedEnvelopeHash = await computeProjectEnvelopeHash({
        model: created.model, editor_intents: created.editor_intents,
        proposal: created.proposal, selected_review_target: created.selected_review_target,
        mechanics_result: created.mechanics_result, analysis_run: created.analysis_run,
        model_hash: created.model_hash
      });
      // The reply is read before anything is said of the blank (round four, Agent 0): "was created" and "is stored
      // locally" are said only of a reply that verified; otherwise the unverified create's words, however it ended.
      const verifiedBlankResponse = Boolean(blankModelHash && returnedHash &&
        created.model.project.id === blankModel.project.id &&
        created.summary.project_id === blankModel.project.id &&
        persistenceHashesMatch(created, returnedHash, returnedEnvelopeHash) &&
        returnedHash.value === blankModelHash.value);
      // Whether the verified reply is this create's own (`replyIsOfThisWrite`, reader G2; Agent 0): only then is the blank
      // taken up, said to be created or stored, and recorded as the stored base.
      const blankConfirmed = thisWriteConfirmed(created, [], verifiedBlankResponse, null, 0);
      const blankOwnReply = replyIsOfThisWrite(blankSentComputed, returnedEnvelopeHash, verifiedBlankResponse, blankConfirmed);
      // B and C (round four): a blank whose create reply does not verify, or is not its own, is neither taken up nor
      // recorded as a stored base; it may stand in the store, and the window says so, by the id it asked for (never the
      // reply's).
      const sayBlankUnverified = () => {
        if (request !== projectRequest.current) return;
        if (verifiedBlankResponse) {
          publish(status, "create_blank_reply_unverified", blankUnconfirmedOutcome(blankReplyNotOwn(blankModel.project), blankModel.project.name, null));
          return;
        }
        const reason = created.model?.project?.id !== blankModel.project.id || created.summary?.project_id !== blankModel.project.id
          ? REPLY_IDENTITY_MISMATCH
          : returnedHash?.value !== blankModelHash?.value
          ? REPLY_MODEL_DIFFERS
          : REPLY_HASHES_UNVERIFIED;
        publish(status, "create_blank_reply_unverified", blankUnconfirmedOutcome(blankReplyUnverified(blankModel.project, reason), blankModel.project.name, reason));
      };
      // Superseded (the model changed, or work was entered while the blank was created): it is not opened, and what is
      // said of the blank follows its reply.
      if (!stillCurrent()) { if (blankOwnReply) superseded(blankModel.project); else sayBlankUnverified(); return; }
      // Work entered while the blank was created (a run sheet value, a queued change) is not given up.
      if (enteredSince(decided)) { if (blankOwnReply) superseded(blankModel.project, true); else sayBlankUnverified(); return; }
      if (!blankOwnReply) { sayBlankUnverified(); return; }
      const createdSummary = {
        ...created.summary,
        message: createdMessage
      };
      // The create commits here. A create that fails leaves the open project's
      // rule revision gate and integrity cells as they were.
      ruleRevisionGate.current.invalidate();
      setModelHashIntegrity(null);
      setProjectEnvelopeHashIntegrity(null);
      advanceProjectSession(created.model.project.id, status);
      // Issue 519: the blank holds no stored proposal; the open project's notice ends here.
      unadmittedStoredProposal.current = null;
      // DEL-02-05 REQ-028: nor a stored run.
      heldStoredRun.current = null;
      recordPersistenceObservation(created, returnedHash, returnedEnvelopeHash, "create", projectSessionGenerationRef.current, ++persistedWriteObservation.current, blankOwnReply, blankModel.project.id);
      // A successful New Blank starts the first-open shell context. Failed or
      // superseded creates never reach this commit boundary or change chrome.
      routingInspectorRestore.current = null;
      pageReturnFocusRef.current = null;
      setArmedCreationTool(null);
      setToolkitFocus(null);
      setOpenMenu(null);
      setActiveSection(null);
      setStageSurface(null);
      setStageViewMemory(EMPTY_STAGE_VIEW_MEMORY);
      setTreeCollapsed(window.innerWidth < 1280);
      setInspectorCollapsed(true);
      setReviewDetailsOpen(false);
      setIssuesDrawerOpen(false);
      setOperationTab("review");
      commitModel(created.model);
      // Recorded only from a reply of this write (`replyIsOfThisWrite`, reader G2).
      if (replyIsOfThisWrite(blankSentComputed, returnedEnvelopeHash, verifiedBlankResponse, blankConfirmed)) recordStoredBase(created);
      if (blankOwnReply) setSavedModelBasis({ generation: projectSessionGenerationRef.current, revision: uiModelRevisionRef.current, hash: returnedHash!.value, source: "create" });
      setSelection(defaultSelection(created.model));
      modelEpoch = modelCommitEpochRef.current;
      setUndoStack([]);
      sessionEvents.emit({ type: "history-reset", projectId: created.model.project.id });
      setRedoStack([]);
      setAppliedOperations([]);
      withdrawBatchRegistrations();
      setQueuedBatches([]);
      setBatchOutcomes({});
      setBatchReceipts([]);
      setBatchMessage(null);
      setOperationOutcomes({});
      setOperationMessage(null);
      setResult(null);
      setAnalysisRun(null);
      setInputManifest(null);
      setRuleCheckAggregate(null);
      setProposal(null);
      setRetainedReviewContext(created.editor_intents ?? []);
      setEditorIntents([]);
      setSelectedReviewTarget(null);
      setSolveJob(blankProjectCreatedSolveJob(created.model));
      setProjectSummary(createdSummary);
      setProjectEnvelopeHash(created.project_envelope_hash ?? null);
      setModelHash(created.model_hash ?? blankModelHash);
      setModelDocumentVersion(created.model_document_version ?? null);
      publish(status, "create_blank", done(createdSummary.message));
    } catch (error) {
      // The commit 10 repair (both readers; reproduced): gated on the request, as `sayBlankUnverified` is, never on the
      // model's epoch. The blank is not taken up on this path, so a model changed meanwhile changes nothing said, and the
      // command never stays "Creating…" with nothing said.
      if (request !== projectRequest.current) return;
      // Round one, B3: begun after the window could no longer write, the blank was not created; the id it asked for stays
      // behind Details beside the service's sentence (round two's B3, REQ-011), as the unconfirmed form keeps it. Where
      // its guard saved the project first, that save having returned confirmed, it says so (PR 689's final repair, item 1).
      if (isRawBodyRefusal(nativeFailureText(error)) && refusalIsCertain(error)) {
        const sentence = plainFailureText(error) ?? nativeFailureText(error);
        const asked = attemptedBlank ?? { name: "the new blank project", id: "" };
        const form = savedFirst ? blankCertainProjectSaved(sentence) : certainNotWritten(sentence);
        publish(status, "create_blank_failed", notDone(sentence, alsoBehind(form, ...(asked.id ? [asked.id] : []))));
        return;
      }
      // C: after the create returned, its reply could not be read: the store may hold the blank.
      if (afterDispatch(replied, error)) {
        const asked = attemptedBlank ?? { name: "the new blank project", id: "" };
        // The ninth commit (Agent 0): on the raw-body refusal, the native sentence alone; the blank's id behind Details.
        const raw = isRawBodyRefusal(nativeFailureText(error)) ? plainFailureText(error) : null;
        publish(status, "create_blank_reply_unverified", raw
          ? unconfirmed(raw, alsoBehind(blankUnconfirmed(asked.name, { message: raw, failure: raw, sentAt: writeSentAt.current }), ...(asked.id ? [asked.id] : [])))
          : blankUnconfirmedOutcome(blankReplyUnverified(asked, nativeFailureText(error)), asked.name, nativeFailureText(error)));
        return;
      }
      const message = `Blank create failed: ${nativeFailureText(error)}`;
      publish(status, "create_blank_failed", notDone(message, blankFailed(nativeFailureText(error), message)));
    } finally {
      releaseProjectOperation(owner);
    }
  }

  async function handleOpenProject(projectId: string | null = null, projectName: string | null = null) {
    // Another project operation or prompt owns the session: nothing starts.
    if (projectSessionBusy()) return;
    // DEL-07-11 REQ-011: the command begins at its first act; its guard's Save first continues it.
    const status = beginCommand();
    const what = projectName ?? projectId ?? "the most recent local project";
    // An open replaces the working model: with unsaved edits it asks first.
    // Without work at stake the open starts at once, as before (no prompt, no wait).
    guardedCommand.current = status;
    const decision = replacingNeedsConfirmation() ? await confirmReplacingEdits({
      action: projectId ? `Opening the saved project ${projectName ?? projectId}` : "Opening the most recent local project",
      verb: "open it"
    }).finally(() => { guardedCommand.current = null; }) : { outcome: "proceed" as const, stake: captureStake() };
    guardedCommand.current = null;
    if (decision.outcome !== "proceed") {
      sayRefusal(status, "open_kept_edits", "Not opened", { ...decision, outcome: decision.outcome }, "open-project");
      return;
    }
    const owner = acquireProjectOperation("open");
    if (!owner) return;
    const request = status.request;
    let epoch = requestEpochRef.current;
    const stillCurrent = () => request === projectRequest.current && epoch === requestEpochRef.current;
    let recovery: StoredDocumentExportTarget | null = null;
    // An open that does not adopt says so: a later project operation owns the status line, but a
    // model change, a selection or work entered while the project was read leaves the open's own.
    /** Set once the open is done (its "Opened" published): what failed after it is a notice, not the open's refusal. */
    let afterOpen: Parameters<typeof afterDone>[0] | null = null;
    const notAdopted = () => {
      publish(status, "open_superseded", ownNotDone(enteredSince(decision.stake) ? workEnteredRefusal("Not opened", `${what} was being read`)
        : `Not opened: the session changed while ${what} was being read. The working model was kept.`));
    };
    // Said at once: reading a saved project with a solved run back from the store takes seconds.
    publish(status, "opening", progress(`Opening ${what}…`));
    setOpeningProject(projectId);
    try {
      const stored = await openStoredProject(projectId);
      // C1 slice 6: a run reopened into native custody is released by every path that does not adopt it.
      const restoredRun = stored?.native?.stored_run.state === "restored" ? stored.native.stored_run : null;
      if (!stillCurrent()) { void disposeRestoredRun(restoredRun); notAdopted(); return; }
      if (!stored) {
        const message = projectId ? `No local project snapshot found for ${projectId}.` : "No local project snapshot found.";
        publish(status, "open_missing", notDone(message, projectNotFound(message, projectId)));
        return;
      }
      const opened = stored.envelope;
      const refusedRun = stored.native?.stored_run.state === "refused" ? stored.native.stored_run : null;
      let restoredHistory: HistoricalRunContext | null;
      // A restored run whose verdict, summary or recovery could not be read is withheld as a refused
      // one is: its handle released, the model opened for editing, the stored run kept.
      let unreadRun: string | null = null;
      try {
        restoredHistory = stored.native ? await buildNativeHistoricalRunContext(stored.native) : await buildHistoricalRunContext(opened);
      } catch (error) {
        void disposeRestoredRun(restoredRun);
        if (!(error instanceof StoredRunReadFailed) || !restoredRun) throw error;
        restoredHistory = null;
        unreadRun = describeStoredRunReadFailed(opened.model.project.id, error);
      }
      // Work entered while the project was read (a queued change, a run sheet value or a cell being
      // typed, a model edit) is not given up for it: nothing is adopted and what was read is released.
      if (!stillCurrent() || enteredSince(decision.stake)) { void disposeRestoredRun(restoredRun); notAdopted(); return; }
      unopenedStoredRun.current = refusedRun ? { projectId: opened.model.project.id, code: STORED_RESULT_RESTORE_REFUSED }
        : unreadRun ? { projectId: opened.model.project.id, code: STORED_RESULT_READ_FAILED } : null;
      // Issue 519: a stored proposal enters the session only if it has the members its readers read.
      const storedProposal = opened.proposal == null ? null : admitStoredProposal(opened.proposal);
      // Stored editor intents that are not a list (a damaged store) are not adopted as review context.
      const storedIntents = readStoredEditorIntents(opened.editor_intents);
      // The open commits here. An open that finds nothing, fails or is
      // superseded leaves the open project's rule revision gate and integrity
      // cells as they were.
      ruleRevisionGate.current.invalidate();
      setModelHashIntegrity(null);
      setProjectEnvelopeHashIntegrity(null);
      advanceProjectSession(opened.model.project.id, status);
      commitModel(opened.model);
      recordStoredBase(opened);
      const openedGeneration = projectSessionGenerationRef.current;
      const openedRevision = uiModelRevisionRef.current;
      // DEL-02-05 REQ-028: the stored run this open adopts is the one the session holds, by its stored source's name.
      // A name is taken only for a run this session has held: one it adopted and read at an open, or one its own
      // save stored. A restored run that could not be read is released, not adopted, so no name is taken for it.
      heldStoredRun.current = !unreadRun && restoredRun?.source.kind === "saved_project_run" && restoredRun.source.record_sha256
        ? { projectId: opened.model.project.id, name: { result_sha256: restoredRun.source.result_sha256, record_sha256: restoredRun.source.record_sha256 }, revision: openedRevision } : null;
      const openedBasisSequence = ++savedBasisSequence.current;
      const observationOwner = { request, generation: openedGeneration, projectId: opened.model.project.id, basisSequence: openedBasisSequence };
      const stillOwnsOpenedObservation = () => ownsOpenPersistenceObservation(observationOwner, {
        request: projectRequest.current, generation: projectSessionGenerationRef.current,
        projectId: currentModel.current?.project.id, basisSequence: savedBasisSequence.current
      });
      setSelection(defaultSelection(opened.model));
      epoch = requestEpochRef.current;
      setUndoStack([]);
      sessionEvents.emit({ type: "history-reset", projectId: opened.model.project.id });
      setRedoStack([]);
      setAppliedOperations([]);
      withdrawBatchRegistrations();
      setQueuedBatches([]);
      setBatchOutcomes({});
      setBatchReceipts([]);
      setBatchMessage(null);
      setOperationOutcomes({});
      setOperationMessage(null);
      setHistoricalRun(restoredHistory);
      setResult(null);
      setAnalysisRun(null);
      // Persisted analysis-run refs do not include the exact current-session
      // manifest payload needed to recompute its hash. A new solve is required
      // before report-package save can become ready.
      setInputManifest(null);
      setRuleCheckAggregate(null);
      setProposal(storedProposal?.admitted ? storedProposal.proposal : null);
      unadmittedStoredProposal.current = storedProposal && !storedProposal.admitted
        ? { projectId: opened.model.project.id, generation: openedGeneration, notice: storedProposal.notice } : null;
      setRetainedReviewContext(storedIntents.intents);
      setEditorIntents([]);
      setSelectedReviewTarget(opened.selected_review_target ?? null);
      setSolveJob(initialSolveJob());
      setProjectSummary(opened.summary);
      setUnopenedRunSummary(refusedRun || unreadRun || opened.stored_result_withheld ? opened.summary : null);
      // DEL-07-11 REQ-011: the withheld run's sentence, said again when the Results item is pressed while it is withheld.
      withheldRunSentence.current = opened.stored_result_withheld ? describeStoredResultWithheld(opened.stored_result_withheld) : refusedRun ? refusedRun.message : unreadRun;
      // N1 to N3 (Agent 0): the withheld run's notice, by what withheld it; the service's sentence behind Details.
      withheldRunSaid.current = !withheldRunSentence.current ? null
        : opened.stored_result_withheld ? withheldRun("too-large", opened.stored_result_withheld.code, withheldRunSentence.current, storedResultWithheldSizes(opened.stored_result_withheld))
        : refusedRun ? withheldRun("refused", STORED_RESULT_RESTORE_REFUSED, withheldRunSentence.current)
        : withheldRun("unread", STORED_RESULT_READ_FAILED, withheldRunSentence.current);
      setProjectEnvelopeHash(opened.project_envelope_hash ?? null);
      setModelDocumentVersion(opened.model_document_version ?? null);
      // W-13 §5.3: the validator's warnings show at project load (blocking
      // findings were refused by the store).
      // RT-U4: a saved run above the display limit was withheld natively; the person is told.
      const withheldRunText = opened.stored_result_withheld ? ` ${describeStoredResultWithheld(opened.stored_result_withheld)}` : refusedRun ? ` ${refusedRun.message}` : unreadRun ? ` ${unreadRun}` : "";
      const unadmitted = `${storedProposal && !storedProposal.admitted ? ` ${storedProposalSentence(storedProposal.notice, "open")}` : ""}${storedIntents.readable ? "" : ` ${storedEditorIntentsSentence()}`}`;
      // DEL-07-11 REQ-011: an open that withholds its stored run is done and raises a notice.
      const openedMessage = `${opened.summary.message}${withheldRunText}${unadmitted}${modelFileWarningSuffix(modelDocumentSlotValidation(opened.model).warnings)}`;
      publish(status, projectId ? "open_by_id" : "open", done(openedMessage, withheldRunSaid.current ? alsoBehind(withheldRunSaid.current, openedMessage) : null));
      // The open is done from here: a throw after it is told as a notice, never as "Not opened" (the wording piece's
      // fourth defect, Agent 0): which hash failed names its sentence.
      afterOpen = "project-model";
      setActiveSection(restoredHistory ? "results" : null);
      const libraryWarnings = await libraryReferenceWarnings(opened.model);
      if (libraryWarnings && stillCurrent()) addToStatus(status, libraryWarnings);
      const recomputedHash = await computeModelHash(opened.model);
      afterOpen = "project-stored";
      if (recomputedHash && openedGeneration === projectSessionGenerationRef.current && openedBasisSequence === savedBasisSequence.current) {
        setSavedModelBasis({ generation: openedGeneration, revision: openedRevision, hash: recomputedHash.value, source: "open" });
      }
      // D5 §3: the opened project's autosaves are offered once it has opened.
      void autosave.afterStoredProjectOpened(opened.model.project.id, recomputedHash?.value ?? null);
      if (!stillOwnsOpenedObservation()) return;
      setModelHashIntegrity(deriveModelHashIntegrity(opened.model_hash ?? null, recomputedHash, opened.model.project.id));
      // A withheld or refused saved run is not here to hash: the envelope cannot be recomputed. A run
      // held natively was hashed there, over the stored values (C1 slice 6), and stays so when a later
      // read of it failed: the read changed nothing stored.
      const nativeEnvelope = stored.native ? (restoredRun ? restoredRun.findings.envelope_payload_hash : refusedRun ? null : undefined) : undefined;
      const recomputedEnvelopeHash = opened.stored_result_withheld || nativeEnvelope === null ? null : nativeEnvelope !== undefined ? projectEnvelopeHashEvidence(opened.model, nativeEnvelope) : await computeProjectEnvelopeHash({
        model: opened.model,
        editor_intents: opened.editor_intents ?? [],
        proposal: opened.proposal ?? null,
        selected_review_target: opened.selected_review_target ?? null,
        mechanics_result: opened.mechanics_result ?? null,
        analysis_run: opened.analysis_run ?? null,
        model_hash: opened.model_hash ?? null
      });
      if (!stillOwnsOpenedObservation()) return;
      setProjectEnvelopeHashIntegrity(
        deriveProjectEnvelopeHashIntegrity(
          opened.project_envelope_hash ?? null,
          recomputedEnvelopeHash,
          opened.model.project.id
        )
      );
    } catch (error) {
      if (afterOpen) { tellAfterDone(afterOpen, plainFailureText(error)); return; }
      if (!stillCurrent()) { notAdopted(); return; }
      const failure = plainFailureText(error);
      const message = failure ? `Open failed: ${failure}` : "Open failed.";
      publish(status, "open_failed", notDone(message, failed(failure, couldNot("the project", "read"), message)));
      // W-17: a stored project refused for lacking project.units is offered the
      // recovery export (desktop store only); nothing was adopted.
      if (error instanceof StoredProjectUnitsRefusal && isTauriRuntime()) {
        recovery = { projectId: error.projectId, stateId: null, description: storedProjectDescription(error.projectId), refusal: error.message };
      }
    } finally {
      releaseProjectOperation(owner);
      setOpeningProject((current) => current === projectId ? null : current);
    }
    if (recovery) {
      requestStoredDocumentExport(recovery, publish);
    }
  }

  /** File > Open Model Document…: adopt a model document file from disk as the
   * session's model, unchanged. It starts unsaved, as the bundled demo does; New
   * Local Project saves it as a project. A refusal leaves the session as it was. */
  /** `begun`: the command this open continues (Import MBF's Adopt, begun when its dialog opened); otherwise it begins here. */
  async function handleOpenModelDocument(source: ModelDocumentSource = MODEL_DOCUMENT_FILE_SOURCE, begun: StatusOwner | null = null) {
    // Another project operation or prompt owns the session: nothing starts.
    if (projectSessionBusy()) return;
    // DEL-07-11 REQ-011: the command begins at its first act; its guard's Save first continues it.
    const status = begun ?? beginCommand();
    // DEL-07-11 REQ-011: an MBF import that does not adopt is said in the import's words and operations, by its
    // operation's command (`PROJECT_OPERATION_COMMAND`); an open, or an autosave's, in the open's.
    const imports = source.operation === "import_mbf";
    const refused = imports ? "Not imported" : "Not opened";
    const ending = imports
      ? { keptEdits: "import_mbf_kept_edits", superseded: "import_mbf_superseded", refused: "import_mbf_refused", failed: "import_mbf_failed" } as const
      : { keptEdits: "open_model_kept_edits", superseded: "open_model_superseded", refused: "open_model_refused", failed: "open_model_failed" } as const;
    // An open replaces the working model: with unsaved edits it asks first.
    guardedCommand.current = status;
    const decision = replacingNeedsConfirmation()
      ? await confirmReplacingEdits({ action: source.action, verb: "open it" }).finally(() => { guardedCommand.current = null; })
      : { outcome: "proceed" as const, stake: captureStake() };
    guardedCommand.current = null;
    if (decision.outcome !== "proceed") {
      sayRefusal(status, ending.keptEdits, refused, { ...decision, outcome: decision.outcome }, imports ? "import" : source.operation === "open_autosave" ? "open-autosave" : "open-document");
      return;
    }
    const owner = acquireProjectOperation("open");
    if (!owner) return;
    const request = status.request;
    const epoch = requestEpochRef.current;
    const stillCurrent = () => request === projectRequest.current && epoch === requestEpochRef.current;
    // A read that is not adopted says so (a later project operation owns the status line).
    /** Set once the open is done (its "Opened" published): what failed after it is a notice, not the open's refusal. */
    let afterOpen: Parameters<typeof afterDone>[0] | null = null;
    const notAdopted = () => {
      publish(status, ending.superseded, ownNotDone(enteredSince(decision.stake) ? workEnteredRefusal(refused, "the document was being read")
        : `${refused}: the session changed while the document was being read. The working model was kept.`));
    };
    try {
      const opened = await source.read();
      // DEL-07-11 REQ-011: the person's cancel of the file chooser is said. (An MBF import's read is "cancelled" when the
      // session moved on, which is not the person's choice; it stays unsaid.)
      if (opened.outcome === "cancelled") {
        if (source.operation === "open_model" && stillCurrent()) publish(status, "open_model_cancelled", cancelled(OPEN_MODEL_DOCUMENT_CANCELLED));
        return;
      }
      if (!stillCurrent()) { notAdopted(); return; }
      if (opened.outcome === "refused") {
        const message = modelFileRefusalMessage(opened.file_name, opened.diagnostics, source.operation);
        // Round three's S4 (Agent 0, decisions 24): an import whose file changed or went after its review says so in our
        // words, with how to choose the file again; any other refusal takes rule 3.
        const byCode = source.operation === "import_mbf" ? importRefusedByCode(opened.diagnostics, message) : null;
        publish(status, ending.refused, notDone(message, byCode ?? fromDiagnostics(opened.file_name || null, opened.diagnostics, message)));
        return;
      }
      const document = opened.document;
      // Last guard behind the shape check: a document the desktop cannot index
      // is refused here rather than unmounting the workspace after adoption.
      try {
        buildModelIndex(document, 0, 0);
      } catch (error) {
        const diagnostics = [{ code: MODEL_FILE_SHAPE, path: "", message: `The desktop could not index the document: ${String(error)}.` }];
        const message = modelFileRefusalMessage(opened.file_name, diagnostics, source.operation);
        publish(status, ending.refused, notDone(message, fromDiagnostics(opened.file_name || null, diagnostics, message)));
        return;
      }
      // Work entered while the document was read is not given up for it.
      if (enteredSince(decision.stake)) { notAdopted(); return; }
      ruleRevisionGate.current.invalidate();
      setModelHashIntegrity(null);
      setProjectEnvelopeHashIntegrity(null);
      advanceProjectSession(document.project.id, status);
      commitModel(document);
      storedBaseRef.current = null;
      // A document from a file (or an autosave or MBF): no store holds its records, and the session holds no stored run.
      unopenedStoredRun.current = null;
      heldStoredRun.current = null;
      unadmittedStoredProposal.current = null;
      const generation = projectSessionGenerationRef.current;
      const revision = uiModelRevisionRef.current;
      const sequence = ++savedBasisSequence.current;
      setSavedModelBasis({ generation, revision, hash: null, source: "loaded-source" });
      setSelection(defaultSelection(document));
      setUndoStack([]);
      sessionEvents.emit({ type: "history-reset", projectId: document.project.id });
      setRedoStack([]);
      setAppliedOperations([]);
      withdrawBatchRegistrations();
      setQueuedBatches([]);
      setBatchOutcomes({});
      setBatchReceipts([]);
      setBatchMessage(null);
      setOperationOutcomes({});
      setOperationMessage(null);
      setHistoricalRun(null);
      setResult(null);
      setAnalysisRun(null);
      setInputManifest(null);
      setRuleCheckAggregate(null);
      setProposal(null);
      setRetainedReviewContext([]);
      setEditorIntents([]);
      setSelectedReviewTarget(null);
      setSolveJob(initialSolveJob());
      setProjectSummary(null);
      setProjectEnvelopeHash(null);
      setModelDocumentVersion(null);
      publish(status, source.operation, done(`${source.opened(opened)} Not saved as a local project yet.${modelFileWarningSuffix(opened.warnings)}`));
      // Done from here: a throw after it is told as a notice, never as "Not opened" or "Not imported" (Agent 0).
      afterOpen = imports ? "import" : source.operation === "open_autosave" ? "autosave" : "document";
      setActiveSection(null);
      const libraryWarnings = await libraryReferenceWarnings(document);
      if (libraryWarnings && stillCurrent()) addToStatus(status, libraryWarnings);
      const hash = await computeModelHash(document);
      if (generation === projectSessionGenerationRef.current && sequence === savedBasisSequence.current) {
        setSavedModelBasis({ generation, revision, hash: hash?.value ?? null, source: "loaded-source" });
      }
    } catch (error) {
      if (afterOpen) { tellAfterDone(afterOpen, plainFailureText(error)); return; }
      if (!stillCurrent()) return;
      // The commit 10 repair (second reader's should-fix 4): an MBF import's failure is named as the import the person chose.
      // Each names the command the person chose (Agent 0, decisions 10: "Opening the autosave failed: …").
      const message = `${imports ? "Import MBF failed" : source.operation === "open_autosave" ? "Opening the autosave failed" : "Open model document failed"}: ${String(error)}`;
      // B26 and B28 (Agent 0): what could not be read, or the MBF file that could not be imported.
      publish(status, ending.failed, notDone(message, imports ? importFailed(source.fileName ?? null, String(error), message)
        : failed(String(error), couldNot(source.operation === "open_autosave" ? "the autosave" : "the model document", "read"), message)));
    } finally {
      releaseProjectOperation(owner);
    }
  }

  /** File > Save Model Document… (DEL-15-01 W-6a): asks for the explicit
   * local-private intent first. Available whenever a model is open, on either
   * route; it needs no solve. Nothing happens while another project operation
   * or modal is open. */
  function requestSaveModelDocument() {
    const saveModel = modelDocumentSaveBasisRef.current.model;
    if (!saveModel) return;
    if (replacePromptOpenRef.current || projectUnitsDialogOpenRef.current || modelDocumentSaveDialogOpenRef.current || handoffSaveDialogOpenRef.current || userReleaseDialogOpenRef.current || mbfExportDialogOpenRef.current || mbfImportDialogOpenRef.current || projectOperationOwner.current !== null) return;
    // DEL-07-11 REQ-011: the prompt's opening is the command's begin; its Cancel and its save continue it.
    const status = beginCommand();
    // Captured before the workspace turns inert, which drops its focus.
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const close = () => { modelDocumentSaveDialogOpenRef.current = false; setModelDocumentSaveRequest(null); };
    modelDocumentSaveDialogOpenRef.current = true;
    setModelDocumentSaveRequest({
      projectName: saveModel.project.name,
      opener,
      // DEL-07-11 REQ-011: the person's Cancel is said, in the chooser's cancelled sentence.
      cancel: () => { close(); publish(status, "save_model_document_cancelled", cancelled(MODEL_DOCUMENT_SAVE_CANCELLED)); },
      save: (explicitLocalPrivateIntent) => {
        close();
        void handleSaveModelDocument(explicitLocalPrivateIntent, status);
      }
    });
  }

  /** File > Export MBF… and the Exports section's Model batch file panel (DEL-17-04 Design
   * `desktop-mbf-export-import.md` §3.1, slice 4b.2b): opens the export dialog on the session's model and its hash,
   * with the barrier's native review and save (`mbfExportCancel.ts`), or, in the browser-only route, no review (the
   * dialog declines it with `MBF-REVIEW-NATIVE-ONLY` before anything reaches the barrier). It needs no solve, and it
   * reads no result: the export carries none, so no result the session holds (or its route, standing or hold) gates
   * it (4b.2b's follow-up; `caepipe-mbf` is not in `OUTPUT_SURFACES`). Nothing happens while another project
   * operation or modal is open. */
  async function requestExportMbf() {
    const { model: exportModel, modelHash: exportHash } = modelDocumentSaveBasisRef.current;
    if (!exportModel || projectSessionBusy()) return;
    // DEL-07-11 REQ-011 (Agent 0): the dialog's opening is the command's begin, and so is each save attempt in it
    // (`attempt`, its own ownership): a retry's begin clears the earlier attempt's statement, and an earlier attempt's
    // late outcome no longer owns the status.
    const status = beginCommand();
    let attempt = status;
    if (!exportHash) return void publish(status, "export_mbf_refused", ownNotDone(`${MODEL_DOC_SAVE_HASH_PENDING}: The session's model hash is not computed yet; try Export MBF… again once it is shown.`));
    // Captured before the workspace turns inert, which drops its focus.
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const generation = projectSessionGenerationRef.current;
    const sessionMovedOn = () => !ownsStatus(status) || generation !== projectSessionGenerationRef.current
      || modelDocumentSaveBasisRef.current.model !== exportModel
      || modelDocumentSaveBasisRef.current.modelHash?.value !== exportHash.value || projectSessionBusy();
    let libraries: Awaited<ReturnType<typeof resolveLibraryDispositions>>;
    try {
      libraries = await resolveLibraryDispositions(exportModel);
    } catch (error) {
      if (sessionMovedOn()) return;
      const failure = String(error instanceof Error ? error.message : error);
      const message = `Export MBF… could not read the model's library references: ${failure}`;
      return void publish(status, "export_mbf_failed", notDone(message, failed(failure, couldNot("the model's library references", "read"), message)));
    }
    if (sessionMovedOn()) return;
    // A save that was already writing when the request was retired is reported here, by its own outcome, and
    // attributed to this request's project and session: after a new project session it is named as an earlier
    // session's export, never as the current project's. DEL-07-11 REQ-011 (Agent 0): it sets the status only while this
    // command still owns it; once a newer command has started, its sentence is a notice, never over the newer status.
    const projectName = exportModel.project.name;
    const retirement = mbfExportRetirement.openRequest((closed) => {
      const earlierSession = generation !== projectSessionGenerationRef.current;
      const words = closedSaveStatusLine(closed, { projectName, earlierSession });
      const report = (operation: ProjectOperation, outcome: ProjectOutcome) => publish(writing, operation, outcome, null, null, "superseded-export");
      // DEL-07-11 REQ-011: the kind from the closed save's outcome; a folder update that may not be durable raises a notice.
      switch (closed.kind) {
        case "finishing": report("export_mbf_finishing", progress(words)); break;
        // N8 (Agent 0) for a folder update that may not be durable; otherwise said whole (N13) where a newer command took
        // the status.
        case "saved": report("export_mbf_saved_after_close", done(words, closed.outcome.durability !== "durable" ? notSafelyOnDisk("mbf", closed.outcome.mbf.file_name, words) : null)); break;
        case "unknown": {
          // The commit 10 repair (second reader's should-fix 4): no added "look for the file where you chose to save it", which
          // presumes a chooser was used; the first line's folder advice is conditional (B42).
          const message = words;
          report("export_mbf_outcome_unknown_after_close", unconfirmed(message, exportUnconfirmed(closed.diagnostics[0]?.code ?? null, message, closed.diagnostics.map((item) => item.message))));
          break;
        }
        case "failed": report("export_mbf_failed_after_close", notDone(words, fromDiagnostics("the export", closed.diagnostics.map((item) => ({ ...item, message: mbfSaveRefusalText(item) })), words))); break;
      }
    }, () => {
      // An attempt that began and ended with nothing written (the close retired it before its commit, or its chooser
      // was cancelled natively) is said as the cancel, through its own ownership (reader C).
      publish(writing, "export_mbf_cancelled", cancelled(EXPORT_MBF_CANCELLED));
    });
    // DEL-07-11 REQ-011 (Agent 0): the last save attempt's ending stands. A dialog closed with no attempt, with an attempt
    // begun and not yet writing (its preparation), or whose last attempt was the chooser cancelled, wrote nothing in its
    // last attempt and is said as cancelled; one whose last attempt was refused has said so (not done stands); one saved
    // has said so; one still writing at the close is reported by the retirement above, by its own outcome, and as the
    // cancel if it wrote nothing. `writing`: the attempt whose save the retirement reports.
    let lastAttempt: "none" | "begun" | "writing" | MbfSaveAttempt["outcome"] = "none";
    let writing = status;
    const close = () => {
      retirement.release(); mbfExportDialogOpenRef.current = false; setMbfExportRequest(null);
      if (lastAttempt === "none" || lastAttempt === "begun" || lastAttempt === "cancelled") publish(attempt, "export_mbf_cancelled", cancelled(EXPORT_MBF_CANCELLED));
    };
    mbfExportDialogOpenRef.current = true;
    setMbfExportRequest({
      model: exportModel,
      modelHash: exportHash,
      projectName,
      opener,
      close,
      retire: retirement.retire,
      reviewMbfExport: isTauriRuntime() ? reviewMbfExport : null,
      // DEL-07-11 REQ-011 (Agent 0): a save attempt that ends inside the dialog is said, in the dialog's own sentences.
      // Each attempt is a begin made inside the open dialog: a refusal the dialog holds (a quit refused while it is
      // open) is kept apart from it and stays, shown when the dialog closes, however it closes; the attempt's own
      // earlier statement is cleared as at every begin.
      begin: () => {
        attempt = beginCommand(false, true);
        lastAttempt = "begun";
      },
      ended: (ending) => {
        lastAttempt = ending.outcome;
        switch (ending.outcome) {
          case "saved": publish(attempt, "export_mbf_saved", done(ending.sentence, ending.durable ? null : notSafelyOnDisk("mbf", ending.fileName, ending.sentence))); break;
          case "refused": publish(attempt, "export_mbf_refused", notDone(ending.sentence, fromDiagnostics("the export", ending.items, ending.sentence))); break;
          case "unknown": {
            const message = ending.sentence;
            publish(attempt, "export_mbf_outcome_unknown", unconfirmed(message, exportUnconfirmed(ending.items[0]?.code ?? null, message, ending.service)));
            break;
          }
          // Said when the dialog closes, unless a later attempt says otherwise.
          case "cancelled": break;
        }
      },
      saveMbfExport: (args, stillCurrent) => {
        lastAttempt = "writing";
        writing = attempt;
        const started = saveMbfExport(args, stillCurrent);
        retirement.trackSave(started);
        return started;
      },
      libraries
    });
  }

  /** File > Import MBF…'s document source (DEL-17-04 §4.1 step 5, §4.8.7): a `ModelDocumentSource` for the maintained
   * Open transaction. `read()` is the native Adopt through the barrier, a check of the reply's bounded identities
   * against the captured ones, then the one `checkNativeOutcome` (shape check and the wasm validator). It captures only
   * the bounded identities and status summary, never the review, model or file bytes. */
  function mbfImportSource(capture: MbfAdoptCapture, stillCurrent: () => boolean): ModelDocumentSource {
    return {
      action: "Importing a model batch file",
      operation: "import_mbf",
      read: async () => {
        let started;
        try {
          started = await adoptMbfImport({ sourceId: capture.sourceId, declaration: capture.declaration, reviewSha256: capture.reviewSha256 }, stillCurrent);
        } catch (error) {
          return { outcome: "refused", file_name: capture.fileName, diagnostics: [importFailureDiagnostic(error)] };
        }
        if (!started.current()) return { outcome: "cancelled" };
        const reply = started.outcome;
        if (reply.outcome === "refused") return { outcome: "refused", file_name: reply.file_name || capture.fileName, diagnostics: productDiagnostics(reply.diagnostics) };
        if (reply.reviewSha256 !== capture.reviewSha256 || reply.modelSha256 !== capture.modelSha256) {
          return { outcome: "refused", file_name: capture.fileName, diagnostics: [{ code: MBF_IMPORT_REVIEW_STALE, path: "", message: importCodeText(MBF_IMPORT_REVIEW_STALE) }] };
        }
        return checkNativeOutcome(reply);
      },
      opened: () => importedStatusLine(capture),
      fileName: capture.fileName
    };
  }

  /** File > Import MBF… (DEL-17-04 Design `desktop-mbf-export-import.md` §4.1): mounts the import dialog with the
   * barrier's native starts. It does nothing while another project operation or modal holds the session, and in the
   * browser-only route it is refused `MBF-IMPORT-NATIVE-ONLY` before anything is sent. A review touches nothing in the
   * session; Adopt releases the modal hold and adopts through `handleOpenModelDocument`, whose unsaved-changes guard,
   * currentness, index guard and commit are Open's own. */
  function requestImportMbf() {
    if (projectSessionBusy()) return;
    // DEL-07-11 REQ-011: the dialog's opening is Import MBF's begin; its close, its refusals and its Adopt continue it.
    const status = beginCommand();
    if (!isTauriRuntime()) {
      publish(status, "import_mbf_refused", ownNotDone(`${MBF_IMPORT_NATIVE_ONLY}: ${importCodeText(MBF_IMPORT_NATIVE_ONLY)}`));
      return;
    }
    // Captured before the workspace turns inert, which drops its focus.
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const generation = projectSessionGenerationRef.current;
    let handedOff = false;
    let open = true;
    const { retire } = mbfImportRetirement.openRequest(generation);
    const stillCurrent = () => open && generation === projectSessionGenerationRef.current;
    const releaseHold = () => {
      open = false;
      mbfImportDialogOpenRef.current = false;
      setMbfImportRequest(null);
    };
    mbfImportDialogOpenRef.current = true;
    setMbfImportRequest({
      opener,
      close: () => {
        releaseHold();
        if (handedOff) return;
        retire();
        // DEL-07-11 REQ-011: closed before Adopt is a cancel, said.
        publish(status, "import_mbf_cancelled", cancelled(IMPORT_MBF_CANCELLED));
      },
      open: () => openMbfImport(stillCurrent),
      review: (args, current) => reviewMbfImport(args, () => stillCurrent() && (current?.() ?? true)),
      designate: (args, current) => designateMbfImportSource(args, () => stillCurrent() && (current?.() ?? true)),
      adopt: (capture) => {
        if (handedOff) return;
        handedOff = true;
        releaseHold();
        if (projectSessionBusy()) {
          publish(status, "import_mbf_refused", ownNotDone(MBF_IMPORT_BUSY_MESSAGE));
          retire();
          return;
        }
        const adoptGeneration = projectSessionGenerationRef.current;
        const source = mbfImportSource(capture, () => adoptGeneration === projectSessionGenerationRef.current);
        void handleOpenModelDocument(source, status).finally(retire);
      }
    });
  }

  /** W-17 recovery export (`storedDocumentExport.ts`): offers to save a stored
   * document the open refused for lacking `project.units` to a file, exactly as
   * stored, behind the Save Model Document dialog's explicit intent. Nothing is
   * adopted; `report` gets the outcome's status line. False when another
   * operation or modal owns the session (nothing is offered then). */
  function requestStoredDocumentExport(target: StoredDocumentExportTarget, report: StatusReport): boolean {
    if (projectSessionBusy()) return false;
    // DEL-07-11 REQ-011: the prompt's opening is the command's begin; its Cancel and its save continue it.
    const status = beginCommand();
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const close = () => { modelDocumentSaveDialogOpenRef.current = false; setModelDocumentSaveRequest(null); };
    modelDocumentSaveDialogOpenRef.current = true;
    setModelDocumentSaveRequest({
      projectName: target.projectId,
      opener,
      // DEL-07-11 REQ-011: the person's Cancel is said, in the chooser's cancelled sentence, where the export reports.
      cancel: () => { close(); report(status, "export_stored_document_cancelled", cancelled(storedDocumentExportMessage(target, { outcome: "cancelled" }))); },
      recovery: { description: target.description, refusal: target.refusal },
      save: (explicitLocalPrivateIntent) => {
        close();
        void handleStoredDocumentExport(target, explicitLocalPrivateIntent, report, status);
      }
    });
    return true;
  }

  async function handleStoredDocumentExport(target: StoredDocumentExportTarget, explicitLocalPrivateIntent: boolean, report: StatusReport, status: StatusOwner) {
    const owner = acquireProjectOperation("export");
    if (!owner) return;
    // DEL-07-11 REQ-011 (Agent 0): the command says it is in progress, in the open's form, until its outcome replaces it.
    report(status, "export_stored_document_saving", progress(`Saving ${target.description}…`));
    try {
      const outcome = await saveStoredModelDocumentFile(target, explicitLocalPrivateIntent);
      const words = storedDocumentExportMessage(target, outcome);
      // DEL-07-11 REQ-011: the kind from the outcome; a saved file whose durability is uncertain raises a notice (N7).
      switch (outcome.outcome) {
        case "saved": report(status, "export_stored_document", done(words, outcome.durability !== "durable" ? notSafelyOnDisk("stored-document", outcome.file_name, words) : null)); break;
        case "cancelled": report(status, "export_stored_document_cancelled", cancelled(words)); break;
        // Round three's S2 (Agent 0, decisions 24): an invalid receipt is a file that may have been written: unconfirmed, as
        // the model document's own invalid receipt is (`modelDocumentSaveRefused`), on the band and in History.
        case "refused": report(status, outcome.diagnostics.some((item) => item.code === MODEL_DOC_SAVE_RECEIPT_INVALID) ? "export_stored_document_unconfirmed" : "export_stored_document_refused",
          (outcome.diagnostics.some((item) => item.code === MODEL_DOC_SAVE_RECEIPT_INVALID) ? unconfirmed : notDone)(words, fromDiagnostics("the stored model", outcome.diagnostics, words))); break;
      }
    } catch (error) {
      // The commit 10 repair (second reader's finding 4; Agent 0's words): refused INGRESS-RAW-BODY-REQUIRED, the file may
      // have been written by the first send; not confirmed, its message the native refusal's own sentence.
      // Round one, B3: begun after the window could no longer write, no file was written; the export's target stays behind
      // Details beside the service's sentence (round two's B3, REQ-011), as the unconfirmed form keeps it.
      if (isRawBodyRefusal(nativeFailureText(error)) && refusalIsCertain(error)) {
        const sentence = plainFailureText(error) ?? nativeFailureText(error);
        report(status, "export_stored_document_failed", notDone(sentence, alsoBehind(certainNotWritten(sentence), target.description)));
        return;
      }
      if (isRawBodyRefusal(nativeFailureText(error))) {
        // Word for word (R1), and the export keeps its target, the stored project's id or the saved state's label (round
        // two's finding 4), behind Details beside the native sentence.
        const sentence = plainFailureText(error) ?? nativeFailureText(error);
        report(status, "export_stored_document_unconfirmed", unconfirmed(sentence, alsoBehind(writerUnconfirmed("stored-document", sentence), target.description)));
        return;
      }
      const message = storedDocumentExportFailureMessage(target, error);
      report(status, "export_stored_document_failed", notDone(message, failed(nativeFailureText(error), couldNot("the stored model", "written to a file"), message)));
    } finally {
      releaseProjectOperation(owner);
    }
  }

  /** Saves the session's model document under the dialog's intent. Reads the
   * session and changes only the status line: the model, its hash, the results
   * and the solve standing are untouched. */
  async function handleSaveModelDocument(explicitLocalPrivateIntent: boolean, status: StatusOwner) {
    const { model: saveModel, modelHash: saveHash } = modelDocumentSaveBasisRef.current;
    if (!saveModel) return;
    const owner = acquireProjectOperation("export");
    if (!owner) return;
    // DEL-07-11 REQ-011 (Agent 0): the command says it is in progress, in the open's form, until its outcome replaces it.
    publish(status, "save_model_document_saving", progress(`Saving ${saveModel.project.name}…`));
    try {
      const libraries = await resolveLibraryDispositions(saveModel);
      const prepared = await prepareModelDocumentSave({ model: saveModel, modelHash: saveHash, explicitLocalPrivateIntent, libraries });
      if (prepared.status === "refused") {
        publish(status, "save_model_document_refused", modelDocumentSaveRefused(prepared.diagnostics));
        return;
      }
      const outcome = await saveModelDocumentFile(prepared.args);
      const said = modelDocumentSaveMessage(outcome);
      publish(status, outcome.outcome === "saved" ? "save_model_document"
        : outcome.outcome === "cancelled" ? "save_model_document_cancelled" : said.kind === "unconfirmed" ? "save_model_document_unconfirmed" : "save_model_document_refused", said);
    } catch (error) {
      const ended = modelDocumentSaveFailed(error);
      publish(status, ended.kind === "unconfirmed" ? "save_model_document_unconfirmed" : "save_model_document_failed", ended);
    } finally {
      releaseProjectOperation(owner);
    }
  }

  /** File > Save Handoff… (DEL-15-01 W-6b): finds the basis (the project's saved
   * state of this model, or a new `handoff_basis` state to confirm) and asks for
   * the explicit local-private intent. Desktop only (states live in the native
   * store); it needs no solve. Nothing happens while another project operation
   * or modal is open. */
  async function requestSaveHandoff() {
    const { model: saveModel, modelHash: saveHash } = modelDocumentSaveBasisRef.current;
    if (!saveModel || projectSessionBusy()) return;
    // DEL-07-11 REQ-011: Save Handoff begins here; its dialog, its save-first and its package continue it.
    const status = beginCommand();
    const refuse = (code: string, message: string) => {
      publish(status, "save_handoff_refused", handoffSaveRefused([{ code, path: "", message }]));
    };
    if (!isTauriRuntime()) return refuse(HANDOFF_SAVE_DESKTOP_ONLY, "Saving a handoff package needs the desktop app: its basis is a saved model state in the local store.");
    if (!saveHash) return refuse(MODEL_DOC_SAVE_HASH_PENDING, "The session's model hash is not computed yet; try again once it is shown.");
    // Captured before the workspace turns inert, which drops its focus.
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    // The session moved on while the states were listed (a newer project
    // command started, the model or its hash changed, or an operation or prompt
    // owns the session): the listing's outcome, success or failure, is dropped,
    // so it cannot overwrite a newer status line or open a dialog over it.
    const saveHashValue = saveHash.value;
    const sessionMovedOn = () => !ownsStatus(status)
      || modelDocumentSaveBasisRef.current.model !== saveModel
      || modelDocumentSaveBasisRef.current.modelHash?.value !== saveHashValue || projectSessionBusy();
    let basis: HandoffBasis;
    try {
      // The basis is chosen among the readable saved states; a row the store
      // cannot read (W-12) is never a basis.
      basis = handoffBasis((await listModelStates(saveModel.project.id, { act: true })).states, saveModel.project.id, saveHashValue);
    } catch (error) {
      if (sessionMovedOn()) return;
      publish(status, "save_handoff_failed", handoffSaveFailed(error, "", "read-states"));
      return;
    }
    // Nothing is asked of a session that moved on.
    if (sessionMovedOn()) return;
    const close = () => { handoffSaveDialogOpenRef.current = false; setHandoffSaveRequest(null); };
    handoffSaveDialogOpenRef.current = true;
    setHandoffSaveRequest({
      projectName: saveModel.project.name,
      basis,
      opener,
      // DEL-07-11 REQ-011: the person's Cancel is said, in the chooser's cancelled sentence.
      cancel: () => { close(); publish(status, "save_handoff_cancelled", cancelled(HANDOFF_SAVE_CANCELLED)); },
      save: (choice) => {
        close();
        void handleSaveHandoff(choice, basis, saveModel, status);
      }
    });
  }

  /** Saves the handoff under the dialog's answers. A new basis state is saved
   * through W-12 S1's store first (after Save Local Project's flow when the
   * session is not that stored project), then the package is published; a
   * state left by a refused or cancelled publication stays and is reused.
   * Changes only the status line (and, for a new state, the History list). */
  async function handleSaveHandoff(choice: HandoffSaveChoice, basis: HandoffBasis, dialogModel: PreviewModel, status: StatusOwner) {
    let saveModel = modelDocumentSaveBasisRef.current.model;
    let saveHash = modelDocumentSaveBasisRef.current.modelHash;
    /** B36 (Agent 0, accepted as drafted): `why`, the band's reason, from the words module. */
    const refuse = (message: string, operation: ProjectOperation, why: Parameters<typeof handoffNotWritten>[0], carried: Said | null = null) => {
      const full = `Save handoff refused: ${message}`;
      publish(status, operation, notDone(full, handoffNotWritten(why, full, carried?.code ?? null, carried ? carried.details : [])));
    };
    if (!saveModel || saveModel !== dialogModel) return refuse("the working model changed while the dialog was open; nothing was saved.", "save_handoff_superseded", "dialog-changed");
    let stateId = basis.kind === "existing" ? basis.state.state_id : null;
    let parentStateId = history.basisStateId;
    // Round two's B1: whether this command saved the project first, that save having returned confirmed.
    let projectSavedFirst = false;
    if (stateId === null && !isStoredProjectFor(saveModel.project.id)) {
      publish(status, "save_handoff_saving_project", progress("A handoff basis state needs its project's stored copy: saving the local project first."));
      // The save-first continues this command (Save Local Project's flow under its ownership), and begins nothing.
      const landed = await saveLocalProjectFirst(true, status);
      // DEL-07-11 REQ-011 (Agent 0): a save-first that ended cancelled (its Replace prompt's Cancel) or not confirmed
      // leads the handoff's one statement, in its own sentence and kind, and the handoff's own not-done follows in its
      // existing words: the save was not confirmed (or was cancelled), so the handoff was not saved.
      const said = projectSaveSaid.current;
      if (said && (said.kind === "cancelled" || said.kind === "unconfirmed")) {
        const handoff = landed?.adopted === false
          ? "Save handoff refused: this window holds no confirmed stored copy of the project, so the handoff's basis state and package were not saved."
          : "Save handoff refused: no basis state and no package were saved.";
        const message = `${said.message} ${handoff}`;
        // The person cancelled the save's Replace, not the handoff: the handoff not saved is its outcome, a statement (Agent 0).
        // B37c: the Replace cancelled; B37s: the save not confirmed, with what the handoff did not do (rule 5).
        publish(status, "save_handoff_needs_project", said.kind === "cancelled"
          ? notDone(message, said.said ? handoffAfterKept(said.said, message) : ownRefusal(message))
          // The commit 10 repair (second reader's should-fix 1): the handoff's own sentence stays behind Details too.
          : unconfirmed(message, said.kind === "unconfirmed" ? alsoBehind(withDidNot(said.said, "handoff"), message) : ownRefusal(message)));
        return;
      }
      if (!landed) {
        // B13 on the handoff's path (Agent 0): the save-first's own refusal, carried.
        const saveRefusal = projectSaveSaid.current?.kind === "not-done" ? projectSaveSaid.current : null;
        return refuse("the local project was not saved, so no basis state and no package were saved.", "save_handoff_needs_project",
          "save-not-made",
          saveRefusal ? carryingSave(saveRefusal) : null);
      }
      // A copy written and not taken up by this window (C3; reader K): said from the landed save's record, as Save Model
      // State and Record Run say it (`copyNotTakenUpSentence`), never as a save that could not be confirmed.
      if (landed.adopted === false) return refuse(copyNotTakenUpSentence("handoff", landed.notTakenUp), "save_handoff_needs_project", { copy: copyNotTakenUpSentence("handoff", landed.notTakenUp) });
      // The save returned but left no confirmed stored copy (its reply did not verify): not said "not saved" (repair e).
      if (!isStoredProjectFor(landed.projectId)) return refuse("the save of the local project could not be confirmed, so no basis state and no package were saved.", "save_handoff_needs_project", "save-unconfirmed");
      if (currentModel.current !== landed.model) return refuse("the working model changed while the local project was saved; nothing else was saved.", "save_handoff_superseded", "saved-changed");
      // After "Save as a new project" the working model is the renamed copy.
      if (landed.projectId !== saveModel.project.id) parentStateId = null;
      saveModel = landed.model;
      saveHash = null;
      projectSavedFirst = true;
    }
    // Taken in the same turn as the prerequisite save's landing (nothing waits between), so no other project operation
    // runs between that save and this package: the state and package are written from the model the person chose.
    const owner = acquireProjectOperation("export");
    if (!owner) return refuse("another project operation is in progress; try again when it finishes.", "save_handoff_busy", "busy");
    // DEL-07-11 REQ-011 (Agent 0): the command says it is in progress, in the open's form, until its outcome replaces it.
    publish(status, "save_handoff_saving", progress(`Saving ${saveModel.project.name}…`));
    let basisNote = "";
    let basisKept: string | null = null;
    try {
      if (saveHash === null) saveHash = await computeModelHash(saveModel);
      const libraries = await resolveLibraryDispositions(saveModel);
      const prepared = await prepareModelDocumentSave({
        model: saveModel, modelHash: saveHash, explicitLocalPrivateIntent: choice.explicitLocalPrivateIntent, libraries, route: HANDOFF_SAVE_ROUTE
      });
      if (prepared.status === "refused") {
        publish(status, "save_handoff_refused", handoffSaveRefused(prepared.diagnostics));
        return;
      }
      if (stateId === null) {
        // The handoff's two writes are told as two (round two's finding 3): the basis state's own failure is its own.
        let saved: Awaited<ReturnType<typeof saveModelState>>;
        try {
          saved = await saveModelState({
            expectedBase: storedBaseRef.current!.value!,
            model: saveModel,
            kind: "handoff_basis",
            parentStateId,
            labels: { state_name: choice.newStateName ?? "", tags: [], notes: [], assumptions: [] }
          });
        } catch (error) {
          const ended = handoffBasisFailed(error, projectSavedFirst);
          publish(status, ended.kind === "unconfirmed" ? "save_handoff_unconfirmed" : "save_handoff_failed", ended);
          return;
        }
        // Round three's S3 (Agent 0, decisions 24): the basis state's reply is read inside the basis write's own handling,
        // so a reply that came back and cannot be read is told as the basis, which may have been saved.
        try {
          const read = saved.state.state_id;
          if (typeof read !== "string" || read === "") throw new TypeError(`the basis state's reply names no state id (${typeof read})`);
          stateId = read;
          basisNote = saved.outcome === "saved"
            ? `Saved model state ${modelStateDescription(saved.state)} as the handoff basis; it stays saved.`
            : `This model was already saved as state ${modelStateDescription(saved.state)}; that state is the basis.`;
          // S1: a basis state this command saved, by its name, for the package's refusal or the chooser's cancel.
          if (saved.outcome === "saved") basisKept = saved.state.state_name || read;
        } catch (error) {
          void history.refreshStates(saveModel.project.id);
          publish(status, "save_handoff_unconfirmed", handoffBasisUnreadable(error));
          return;
        }
        void history.refreshStates(saveModel.project.id);
      }
      const outcome = await saveHandoffPackage({ ...prepared.args, basisStateId: stateId, packageLabel: choice.packageLabel });
      const said = handoffSaveMessage(outcome, basisNote, basisKept);
      publish(status, outcome.outcome === "saved" ? "save_handoff"
        : outcome.outcome === "cancelled" ? "save_handoff_cancelled" : said.kind === "unconfirmed" ? "save_handoff_unconfirmed" : "save_handoff_refused", said);
      // S1: the chooser cancelled after the basis state was saved. The cancel takes no statement (AC-010); the write that did
      // happen is told as a notice of a write the command made, which goes at the next command.
      if (outcome.outcome === "cancelled" && basisKept !== null) {
        const notice = basisKeptNotice(basisKept, basisNote);
        publishProjectNotice(notice.line, notice, null, "basis-kept");
      }
    } catch (error) {
      const ended = handoffSaveFailed(error, basisNote ? ` ${basisNote}` : "", "write", basisKept, projectSavedFirst);
      publish(status, ended.kind === "unconfirmed" ? "save_handoff_unconfirmed" : "save_handoff_failed", ended);
    } finally {
      releaseProjectOperation(owner);
    }
  }

  /** The session is the stored project `projectId`, with a stored base. */
  function isStoredProjectFor(projectId: string): boolean {
    return storedBaseRef.current?.projectId === projectId && Boolean(storedBaseRef.current.value);
  }

  async function handleSaveProject() {
    return saveProject(null);
  }

  /** `saveAsNew`: the renamed document after the user chose Save as a new
   * project. The session already holds it; the run solved under the old
   * identity is not written under the new one. */
  /** Save Local Project, or (`copy`) the write of a copy the person chose as "Save as a new project" at a
   * storage conflict, under the operation the conflicting save already owns (`heldOwner`, C2). */
  /** `progressSaid`: the caller has already said this save is in progress in its own words (a handoff's save-first). */
  /** `begun`: the command this save continues (a guarded command's Save first, Save Handoff's save-first, the copy at a
   * storage conflict); otherwise Save Local Project begins here. */
  async function saveProject(copy: CopyRequest | null, heldOwner: symbol | null = null, progressSaid = false, begun: StatusOwner | null = null) {
    if (!currentModel.current) return;
    // As createProject: refused before anything is sent while a solve runs, in every mode.
    // Refused once this command holds the session (DEL-07-11 REQ-011: it then owns the status it refuses on; while
    // another project operation runs, nothing starts, as every project command).
    const owner = heldOwner ?? acquireProjectOperation("save");
    if (!owner) return;
    const status = begun ?? beginCommand();
    const request = status.request;
    projectSaveSaid.current = null;
    const say = (operation: ProjectOperation, outcome: ProjectOutcome, details: string | null = null, backupOf: number | null = null) => {
      if (outcome.kind !== "progress") projectSaveSaid.current = outcome;
      return publish(status, operation, outcome, details, backupOf);
    };
    if (solveIsRunning()) {
      say(copy ? "save_as_new_failed" : "save_failed", ownNotDone(PROJECT_SAVE_SOLVE_RUNNING));
      if (!heldOwner) releaseProjectOperation(owner);
      return;
    }
    // DEL-07-11 REQ-011 (Agent 0): the command says it is in progress, in the open's form, until its outcome replaces it.
    if (!progressSaid) say("saving", progress(`Saving ${(copy ? copy.renamed : currentModel.current!).project.name}…`));
    let epoch = requestEpochRef.current;
    // C3: a copy is written while the session still holds its source, and adopted only on the copy's own
    // verified reply; until then nothing in the session changes on its account.
    let adopted = false;
    const held = () => (copy ? (adopted ? copy.renamed : copy.source) : null);
    const stillCurrent = () => request === projectRequest.current &&
      (copy ? currentModel.current === held() : epoch === requestEpochRef.current);
    // The working model and its revision as last published, together (never the rendered model with the
    // live revision): a save in the same turn as an apply, an undo or a redo writes the model it names.
    const requestModel = copy ? copy.renamed : currentModel.current!;
    const dropRun = copy !== null;
    const generation = projectSessionGenerationRef.current;
    let requestRevision = uiModelRevisionRef.current;
    // A copy is written for the project session that chose it: an Apply, Undo or Redo while it is written does
    // not end that, so the write is read to its end and the copy's adoption check says why it was not taken up (D F2).
    const sameProjectSession = () => generation === projectSessionGenerationRef.current &&
      (copy ? true : currentModel.current?.project.id === requestModel.project.id);
    // A failure of this write is said while no other project operation or project session followed it; a
    // selection, an Apply or an edit meanwhile does not silence it (D F3).
    const mayReport = () => request === projectRequest.current && generation === projectSessionGenerationRef.current;
    // Whether the write returned a reply (repair e): a failure after it is of the reply's verification, not the write.
    let replied = false;
    // Whether this write's outcome was recorded (`projectSaveLanded`): a later failure does not overwrite it.
    let recorded = false;
    // The registrations this write sent, for an ending read after it failed.
    let sentIds: ReadonlySet<string> = new Set();
    const retainedRun = dropRun ? null : retainedReferencePersistence(requestModel);
    const requestHistoricalRun = dropRun ? null : historicalRun?.designation === "historical_saved_run" ? historicalRun : retainedRun?.history ?? null;
    let pendingObservation: { envelope: LocalProjectEnvelope; ordinal: number } | null = null;
    // DEL-02-05 REQ-028: the base this write retired where it is dispatched, and how many of its writes were sent,
    // so that a write known to have written nothing puts that base back (putBackRetiredBase).
    let retiredBase: string | null = null;
    let writesSent = 0;
    // Before the write, the save the person chose goes ahead while it would still write the working model of
    // this project session: a selection made while it is prepared (the model's hash takes a moment on a large
    // model) does not stop it. A changed model or project session does, and says so; a save is never dropped
    // without a word.
    const preparedCurrent = () => request === projectRequest.current && sameProjectSession() &&
      currentModel.current === (copy ? copy.source : requestModel);
    const notPrepared = () => {
      say("save_superseded", ownNotDone("Not saved: the working model changed while the save was being prepared; nothing was written. Save again."));
    };
    try {
      // A hand-over in progress ends before the queue is taken (rule 2): the write carries what it
      // delivers. None begins meanwhile: this operation holds the gate.
      await handOvers.current.idle();
      // The queue as it stands now, from the cells as last set; the queue this write carries is taken
      // from the same values it writes.
      // A withdrawn batch is no queued work: no write carries its members, so the write and its sentence
      // agree. A rename's withdrawals are known when it is adopted, before its revision retires them.
      const carriedBatches = copy ? queuedBatchesLive.current.filter((entry) => !entry.retired && copy.keep.has(entry.key)) : writtenBatches();
      const combinedContext = structuredClone([...retainedReviewContextLive.current, ...editorIntentsLive.current, ...carriedBatches.flatMap((entry) => entry.batch.operations)]);
      const carried = carriedQueueRecords(editorIntentsLive.current, carriedBatches);
      // C4/C5: the registrations this write carries, by the session's own keys.
      const writtenIds = new Set(liveRegistrations(editorIntentsLive.current, carriedBatches).map((registration) => registration.id));
      sentIds = writtenIds;
      const withdrawnLabels = copy ? copy.withdraw.map((item) => item.label) : [];
      const actualRequestModelHash = await computeModelHash(requestModel);
      // C finding 4: without the model's hash no reply can be verified, so nothing is written.
      if (!actualRequestModelHash) return hashRefused(copy ? "Not saved as a new project" : "Not saved", copy !== null, status, copy ? "save_as_new_failed" : "save_failed", "Save again.", say);
      const snapshotModelHash = requestHistoricalRun ? requestHistoricalRun.modelHash : actualRequestModelHash;
      // C1 slice 5: as Create (above), a native result and record are persisted from the job handle.
      const native = requestHistoricalRun || dropRun || retainedRun ? null : nativePersistenceRequestFor(result, analysisRun);
      const persisted = native || requestHistoricalRun || dropRun || (retainedRun?.result != null && retainedRun.analysisRun != null) ? null : persistableRun();
      // C1 slice 6's save continuity: as Create (above), a reopened saved run is re-saved from its
      // restored handle; nothing whole crosses, at any size.
      const restored = requestHistoricalRun?.restored ?? null;
      const snapshotResult = requestHistoricalRun ? (restored ? null : requestHistoricalRun.rawMechanicsResult as MechanicsResult | null) : retainedRun?.result ?? (dropRun || native ? null : persisted!.result);
      const snapshotAnalysisRun = requestHistoricalRun ? (restored ? null : requestHistoricalRun.rawAnalysisRun as AnalysisRunEnvelope | null) : retainedRun?.analysisRun ?? (dropRun || native ? null : persisted!.analysisRun);
      if (!dropRun) refuseDroppingUnopenedRun(requestModel, snapshotResult, native !== null || restored !== null);
      // Issue 519: a save in place while the open project's stored proposal was not admitted, and the
      // session holds no proposal of its own, keeps the stored proposal as stored: the store leaves its
      // text untouched and computes the envelope hash over it, so the session sends none for it. Only
      // the first write, against the revision the session opened, keeps it; a Replace after a moved
      // base, or a write after the project was removed, writes the session's own proposal (none), as
      // any Replace does.
      const unadmitted = unadmittedStoredProposal.current;
      const keepStoredProposal = !dropRun && proposal === null && unadmitted !== null &&
        unadmitted.projectId === requestModel.project.id && unadmitted.generation === generation;
      let writes = 0;
      let kept = false;
      // The history read from the stored envelope a browser-preview kept save wrote (no stored proposal
      // is held: only the evidence derived from it).
      let keptBrowserHistory: Awaited<ReturnType<typeof buildHistoricalRunContext>> | undefined;
      const keeping = (confirmedRevision: string | null) => {
        kept = keepStoredProposal && writes++ === 0 && confirmedRevision === null;
        return kept;
      };
      if (!preparedCurrent()) return notPrepared();
      const computedEnvelopeHash = native || restored ? null : await computeProjectEnvelopeHash({
        model: requestModel,
        editor_intents: combinedContext,
        proposal,
        selected_review_target: selectedReviewTarget,
        mechanics_result: snapshotResult,
        analysis_run: snapshotAnalysisRun,
        model_hash: snapshotModelHash
      });
      const envelopeHash = requestHistoricalRun && computedEnvelopeHash?.value === requestHistoricalRun.envelopePayloadHash
        ? requestHistoricalRun.envelopeHash : computedEnvelopeHash;
      if (!preparedCurrent()) return notPrepared();
      // The session's own stored project: a save in place from the revision it last opened or wrote. Retired here,
      // where the write is dispatched, and recorded again from this write's verified reply (repair b), or put back
      // where the write is known to have written nothing (`putBackRetiredBase`: never sent, or its first dispatch
      // refused by a stored-run code or retired while a solve runs). Every other ending (another refusal, a
      // failure, an unverified or mismatched reply, a cancelled conflict) leaves no base, so the next save asks
      // rather than naming a revision this window has not confirmed.
      const expectedBase = retireStoredBase(copy ? null : requestModel.project.id);
      const keepFor = (confirmedRevision: string | null) => keeping(confirmedRevision) ? { keepStoredProposal: true as const } : {};
      // DEL-02-05 REQ-028: the stored run this session holds for the project, named when the model changed since.
      const sentRevision = requestRevision;
      const heldRun = heldRunFor(requestModel, sentRevision);
      const named = heldRun ? { heldRun } : {};
      // DEL-02-05 REQ-028: the ingress re-sends a headroom refusal only while no solve runs.
      const ingress = { stillCurrent: () => !solveIsRunning() };
      retiredBase = expectedBase;
      const written = await writeWithReplaceConfirmation("save", requestModel, (confirmedRevision) => (writesSent += 1, restored
        ? saveRestoredLocalProject(restored, restoredEnvelopeBasis(requestHistoricalRun!), {
          mode: "save", model: requestModel, editorIntents: combinedContext, proposal, selectedReviewTarget,
          modelHash: snapshotModelHash, confirmedRevision, expectedBase, ...keepFor(confirmedRevision), ...named
        }, ingress).then((reply) => adoptNativeSave(reply, requestModel, combinedContext))
        : native
        ? saveNativeLocalProject(native, {
          mode: "save", model: requestModel, editorIntents: combinedContext, proposal, selectedReviewTarget,
          modelHash: snapshotModelHash, confirmedRevision, expectedBase, ...keepFor(confirmedRevision), ...named
        }, ingress).then((reply) => adoptNativeSave(reply, requestModel, combinedContext))
        : keeping(confirmedRevision)
        ? saveLocalProjectKeepingStoredProposal(requestModel, combinedContext, selectedReviewTarget, snapshotResult,
          snapshotAnalysisRun, snapshotModelHash, confirmedRevision, expectedBase, requestHistoricalRun ? {
            basis: { payloadHash: requestHistoricalRun.envelopePayloadHash, envelopeHash: requestHistoricalRun.envelopeHash },
            readHistory: async (storedEnvelope) => { keptBrowserHistory = await buildHistoricalRunContext(storedEnvelope); }
          } : null, heldRun, ingress)
        : saveLocalProject(
          requestModel,
          combinedContext,
          proposal,
          selectedReviewTarget,
          snapshotResult,
          snapshotAnalysisRun,
          snapshotModelHash,
          envelopeHash,
          confirmedRevision,
          // The base this write was dispatched from (retired above). Without one there is no base to check, and
          // the save asks.
          expectedBase,
          heldRun,
          ingress
        )));
      if (written.outcome === "solve-running") {
        putBackRetiredBase(requestModel.project.id, retiredBase, generation, writesSent, written.error);
        say(copy ? "save_as_new_failed" : "save_failed", ownNotDone(PROJECT_SAVE_SOLVE_RUNNING));
        return;
      }
      if (written.outcome === "kept") {
        say("save_kept_stored_project", cancelled(keptStoredProjectMessage(written.existing), keptStored(written.existing.project_name, keptStoredProjectMessage(written.existing))));
        return;
      }
      if (written.outcome === "save-as-new") {
        // The copy, under this same operation (C2): prepared, written while this session still holds its
        // source, and adopted only on its own verified reply (C3).
        const prepared = await prepareCopy(status, copy ? copy.source : requestModel, written.model, "save", preparedCurrent, say);
        if (prepared) await saveProject(prepared, owner, false, status);
        return;
      }
      const saved = written.envelope;
      replied = true;
      if (!saved || typeof saved !== "object") throw new Error("PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the store returned no readable reply");
      // What the store now holds for the project (DEL-02-05 REQ-028), whatever becomes of the reply's verification.
      recordStoredRunOf(saved, requestModel, sentRevision);
      const writeObservation = ++persistedWriteObservation.current;
      if (!sameProjectSession()) return;
      pendingObservation = { envelope: saved, ordinal: writeObservation };
      // Issue 519: a kept save leaves the stored proposal in the store, so its reply carries none; one
      // that carries a proposal is not read (the proposal never enters the session).
      if (kept && saved.proposal !== null) {
        throw new Error("PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: a save that kept the stored proposal returned a proposal; it is not read.");
      }
      // A plain save that kept the stored proposal (Option A): the store computed the envelope hash over
      // what it stores and the webview never receives the kept proposal, so nothing is recomputed here
      // (`hash_recompute_unavailable`); the reopen verifies the stored envelope whole. Its claim is
      // checked for form only, and only to accept the reply. The history's stored claim stands only
      // where the store's read-back shows the payload unchanged (an unchanged re-save keeps it).
      const plainKept = !saved.native && kept;
      const preservedHistoricalPayload = Boolean(plainKept && requestHistoricalRun && requestHistoricalRun.envelopePayloadHash !== null &&
        keptBrowserHistory && keptBrowserHistory.envelopePayloadHash === requestHistoricalRun.envelopePayloadHash);
      const keptClaimAccepted = plainKept && saved.proposal === null &&
        validPlainKeptEnvelopeClaim(saved.project_envelope_hash ?? null, requestModel, preservedHistoricalPayload ? requestHistoricalRun : null);
      // The unadmitted stored proposal describes the store: any write but a kept save rewrote the stored
      // project that held it, so the notice ends with the write's commit (the reply), verified or not. A copy
      // under another id leaves that project's proposal where it is.
      if (!kept && unadmittedStoredProposal.current?.projectId === saved.summary.project_id) unadmittedStoredProposal.current = null;
      // The integrity cells describe the stored envelope this write committed: retired while its bytes are
      // verified (a copy's, only once the session holds the copy).
      if (!copy) {
        setModelHashIntegrity(null);
        setProjectEnvelopeHashIntegrity(null);
      }
      const returnedModelHash = saved.native ? storedModelHashEvidence(saved.native, requestModel) : await computeModelHash(saved.model);
      if (!sameProjectSession()) return;
      // A reopened saved run's re-save: the stored claim is checked against the evidence computed over
      // what was stored (as the legacy session recomputed it), which the reply names by its payload hash.
      // A fresh native save's claim is read as evidence over its digest, never compared with itself.
      const recomputedReturnedEnvelopeHash = saved.native ? (saved.native.restored ? projectEnvelopeHashEvidence(requestModel, saved.native.restored.envelope_payload_hash) : freshNativeEnvelopeEvidence(saved.native, requestModel)) : plainKept ? null : await computeProjectEnvelopeHash({
        model: saved.model,
        editor_intents: saved.editor_intents,
        proposal: saved.proposal,
        selected_review_target: saved.selected_review_target,
        mechanics_result: saved.mechanics_result,
        analysis_run: saved.analysis_run,
        model_hash: saved.model_hash
      });
      if (!sameProjectSession()) return;
      const responseModelChanged = returnedModelHash?.value !== actualRequestModelHash?.value;
      // A plain kept save's claim stands in for the comparison only when it has the store's form (or is
      // the history's stored claim, kept on an unchanged re-save); it never enters the integrity record.
      // A preserved absent claim has no envelope half to compare: the model claim alone is checked, and
      // the integrity record stays `not_persisted`.
      const retainedModelHash = !responseModelChanged ? requestHistoricalRun?.modelHash ?? null : null;
      const hashesMatch = !plainKept
        ? persistenceHashesMatch(saved, returnedModelHash, recomputedReturnedEnvelopeHash, retainedModelHash)
        : keptClaimAccepted && (saved.project_envelope_hash
          ? persistenceHashesMatch(saved, returnedModelHash, saved.project_envelope_hash, retainedModelHash)
          : modelHashClaimMatches(saved, returnedModelHash, retainedModelHash));
      const verifiedResponse = Boolean(actualRequestModelHash && returnedModelHash &&
        saved.model.project.id === requestModel.project.id &&
        saved.summary.project_id === requestModel.project.id &&
        hashesMatch &&
        !responseModelChanged);
      // Whether this one write's reply shows the store holds what it sent (`thisWriteConfirmed`): the
      // ground on which a continuation (the guard's Save first) goes ahead, and the save's sentence; and whether the
      // reply is this write's own (`replyIsOfThisWrite`): a save in place backs up, observes, records and says "Saved"
      // only of its own reply (Agent 0, after the bounded reading).
      const confirmed = thisWriteConfirmed(saved, combinedContext, verifiedResponse,
        requestHistoricalRun?.restored ? restoredEnvelopeBasis(requestHistoricalRun).payload_sha256 ?? null : null, carried.length);
      // The two envelope hashes this window computed (Agent 0, after reader I): over what this write sent, and over what
      // its reply returns. Neither exists for the native store's writes that hold a result or a reopened run's re-save
      // there (the reply's is the store's digest), nor for a save that keeps the stored proposal (it sends no proposal and
      // its reply carries none).
      const sentComputed = kept ? null : computedEnvelopeHash;
      const replyComputed = saved.native || plainKept ? null : recomputedReturnedEnvelopeHash;
      const ownReply = replyIsOfThisWrite(sentComputed, replyComputed, verifiedResponse, confirmed);
      // Backup reads the verified saved model from native storage. It runs
      // independently of save completion and autosave cleanup; failures have
      // their own status and never change the save's result or session basis.
      if (ownReply && returnedModelHash) {
        void autosave.backupProjectSaved(saved.summary.project_id, returnedModelHash.value,
          () => sameProjectSession() && persistedWriteObservation.current === writeObservation, writeObservation, saved.model.project.name);
      }
      if (!copy) recordPersistenceObservation(saved, returnedModelHash, recomputedReturnedEnvelopeHash, "save", generation, writeObservation, ownReply, requestModel.project.id, Boolean(ownReply && requestHistoricalRun && !responseModelChanged));
      pendingObservation = null;
      const identityMismatch = saved.model.project.id !== requestModel.project.id || saved.summary.project_id !== requestModel.project.id;
      if (copy && (identityMismatch || responseModelChanged)) {
        // The store committed something under the copy's id that its reply does not confirm: the copy is not
        // taken up, and the window says so (and what the store holds), never only that the write failed.
        projectSaveLanded.current = { projectId: copy.source.project.id, base: null, model: copy.source, verified: false, written: writtenIds, withdrawn: withdrawnLabels, adopted: false, notTakenUp: copyAsked(copy, "unconfirmed") };
        recorded = true;
        say("save_as_new_not_adopted", copyNotAdoptedMessage(copy.renamed.project.name, copy.renamed.project.id, "unconfirmed", copyReplyReason(identityMismatch, responseModelChanged, verifiedResponse)));
        return;
      }
      if (identityMismatch || responseModelChanged) {
        // In place: the write returned, and the store may hold it. It is recorded as landed and unverifiable, so a
        // continuation says the save could not be confirmed (repair e); the base was retired at dispatch.
        projectSaveLanded.current = { projectId: requestModel.project.id, base: null, model: requestModel, verified: false, written: writtenIds, withdrawn: withdrawnLabels, unverifiable: true };
        recorded = true;
        if (!mayReport()) return;
        say("save_reply_unverified", replyUnverifiedOutcome("save", identityMismatch
          ? REPLY_IDENTITY_MISMATCH
          : REPLY_MODEL_DIFFERS));
        return;
      }
      if (!copy && !verifiedResponse) {
        // C (round four): dispatched and not verified (its hashes do not match what was sent): the store may hold it.
        // "Saved" is said only of a dispatched and verified write.
        projectSaveLanded.current = { projectId: requestModel.project.id, base: null, model: requestModel, verified: false, written: writtenIds, withdrawn: withdrawnLabels, unverifiable: true };
        recorded = true;
        if (!mayReport()) return;
        say("save_reply_unverified", replyUnverifiedOutcome("save", REPLY_HASHES_UNVERIFIED));
        return;
      }
      if (!copy && !ownReply) {
        // Verified, but not this write's own (another revision's reply; or, where the window computes neither envelope
        // hash, a reply that does not confirm the write): the third class, landed and unverifiable as an unverified reply, so a continuation
        // says the save could not be confirmed and the model keeps its edits.
        projectSaveLanded.current = { projectId: requestModel.project.id, base: null, model: requestModel, verified: false, written: writtenIds, withdrawn: withdrawnLabels, unverifiable: true };
        recorded = true;
        if (!mayReport()) return;
        say("save_reply_unverified", replyNotOwnOutcome("save"));
        return;
      }
      const savedQueue = savedQueueOf(carried);
      if (copy) {
        // C3: adopted only on the copy's own verified and confirmed reply, while the session still holds
        // the source and no work was entered since the copy was chosen; otherwise the copy stands in the
        // store and the session stays as it was.
        // The one adoption check (C2): work entered since the copy was chosen, a hand-over, or a submission waiting.
        const entered = enteredSince(copy.stake);
        // An Apply, Undo or Redo while the copy was written (D F2): the copy holds the source, not the model now open.
        const moved = currentModel.current !== copy.source;
        if (!ownReply || !sameProjectSession() || entered || moved) {
          // What happened, the reply first: "Saved a copy" is said only of a copy whose reply is its own (C; Agent 0:
          // `replyIsOfThisWrite` over the copy's own computed hashes).
          const why = !ownReply ? "unconfirmed" : entered ? "entered" : moved ? "changed" : "unconfirmed";
          projectSaveLanded.current = { projectId: copy.source.project.id, base: null, model: copy.source, verified: false, written: writtenIds, withdrawn: withdrawnLabels, adopted: false, notTakenUp: copyAsked(copy, why) };
          recorded = true;
          say("save_as_new_not_adopted", copyNotAdoptedMessage(copy.renamed.project.name, copy.renamed.project.id, why, why === "unconfirmed" ? copyReplyReason(false, false, verifiedResponse) : null));
          return;
        }
        adoptSavedAsNewModel(copy);
        adopted = true;
        requestRevision = uiModelRevisionRef.current;
        setModelHashIntegrity(null);
        setProjectEnvelopeHashIntegrity(null);
        recordPersistenceObservation(saved, returnedModelHash, recomputedReturnedEnvelopeHash, "save", generation, writeObservation, ownReply, requestModel.project.id, false);
      }
      // The stored base is the session's own stored project at the revision this write verified: taken only
      // from a verified reply (a kept save's claim only where accepted), never from one that was not. It describes
      // the store, so it follows the commit: a write in place that landed without a verified revision retires the
      // old base, which no longer names what the store holds (the next save asks). A copy leaves the source's. A
      // verified reply that is not of this write (readers G and G2: another revision's reply) is no base either: the
      // next save asks. The helper compares the hashes this window computed (none for a kept save), never the claim sent.
      if (replyIsOfThisWrite(sentComputed, replyComputed, verifiedResponse, confirmed) && saved.summary.project_id === requestModel.project.id && (!plainKept || keptClaimAccepted)) recordStoredBase(saved);
      // Failed/missing later requests do not retire an actual same-session
      // write. Only a newer verified fulfillment may supersede this observation;
      // current-only metadata/model/history adoption keeps its stricter gate.
      const verifiedBasis = verifiedWriteBasis(ownReply, generation, projectSessionGenerationRef.current,
        writeObservation, latestVerifiedWriteObservation.current, responseModelChanged ? -1 : requestRevision, returnedModelHash, "save");
      if (verifiedBasis) {
        latestVerifiedWriteObservation.current = writeObservation;
        savedBasisSequence.current += 1;
        setSavedModelBasis(verifiedBasis);
      }
      // The write is known to have landed: recorded here, before any return for a superseded interface,
      // so that a continuation (the guard's Save first, Save Model State's prerequisite save) decides
      // from the write itself (`saveContinuation`, C5), never from whether the interface was still current.
      projectSaveLanded.current = { projectId: saved.summary.project_id, base: !plainKept || keptClaimAccepted ? saved.project_envelope_hash?.value ?? null : null, model: requestModel, verified: Boolean(verifiedBasis) && confirmed, written: writtenIds, withdrawn: withdrawnLabels, ...(copy ? { adopted } : {}) };
      recorded = true;
      // An edit landed while this save was written and verified (or while its history was read), and
      // no other project operation followed: the write stands, so the session stays bound to the
      // stored project, and the newer working model (with its unsaved edits) is kept as it is.
      const keepStoredBinding = () => {
        if (!(verifiedBasis && request === projectRequest.current && sameProjectSession())) return;
        setProjectSummary(saved.summary);
        // Issue 519: what this write did to the stored proposal stays true whatever came after it, and so
        // does what it wrote of the queue: a write is never left unsaid because a selection superseded its
        // interface. It takes the status while this command owns it (a notice, or a close refused while the
        // write ran, does not change that: the refusal's statement stays beside it).
        const outcome = writtenStoredProposalSentence(unadmitted, { projectId: requestModel.project.id, generation, kept, replacedWhole: keepStoredProposal && !kept });
        const work = savedWorkSentence(savedQueue, unappliedWork(), withdrawnLabels);
        settleLate(status, "save", done(`${saved.summary.message}${outcome}${work}`), `${outcome}${work}`, writeObservation);
      };
      if (!stillCurrent()) { keepStoredBinding(); return; }
      // A kept save's history is read from the stored envelope as written (the browser preview's
      // store hands it to the reader); the reply, which carries no stored proposal, would not hash.
      const returnedHistory = requestHistoricalRun
        ? saved.native?.restored ? historyAfterRestoredSave(requestHistoricalRun, saved.native) : keptBrowserHistory !== undefined ? keptBrowserHistory : await buildHistoricalRunContext(saved)
        : null;
      if (!stillCurrent()) { keepStoredBinding(); return; }
      if (requestHistoricalRun) {
        // Preserve a fresh Current solve that completed while the native save
        // was pending. Only the still-owned Historical snapshot may refresh.
        setHistoricalRun((current) => current === requestHistoricalRun ? returnedHistory : current);
      }
      setProjectSummary(saved.summary);
      // Issue 519: a kept stored proposal stays in the store and out of the session; any other save
      // replaced it or wrote a copy that never held it, so the session no longer has one to keep.
      setProposal(kept ? null : saved.proposal ?? null);
      setSelectedReviewTarget(saved.selected_review_target ?? null);
      setProjectEnvelopeHash(saved.project_envelope_hash ?? null);
      setModelDocumentVersion(saved.model_document_version ?? null);
      // DEL-07-11 REQ-011: the backup line of this write (`autosave.backupProjectSaved`) belongs to this done: one statement.
      say("save", done(`${saved.summary.message}${writtenStoredProposalSentence(unadmitted, { projectId: requestModel.project.id, generation, kept, replacedWhole: keepStoredProposal && !kept })}${savedWorkSentence(savedQueue, unappliedWork(), withdrawnLabels)}`), null, writeObservation);
      void autosave.afterProjectSaved(saved.summary.project_id, returnedModelHash?.value ?? null);
    } catch (error) {
      if (pendingObservation && sameProjectSession() &&
        pendingObservation.envelope?.model?.project?.id === requestModel.project.id &&
        pendingObservation.envelope?.summary?.project_id === requestModel.project.id) {
        recordPersistenceObservation(pendingObservation.envelope, null, null, "save", generation,
          pendingObservation.ordinal, false, requestModel.project.id);
      }
      // Round one, B3: begun after the window could no longer write, the save wrote nothing (Save's exception aside).
      const certain = recorded ? null : certainSaveRefusal(error, requestModel.project.id, ...(copy ? [copy.renamed.project.id] : []));
      if (certain) {
        putBackRetiredBase(requestModel.project.id, retiredBase, generation, writesSent, error);
        if (!mayReport()) return;
        say(copy ? "save_as_new_failed" : "save_failed", certain);
        return;
      }
      // After the write was dispatched, its reply could not be read or verified: the store may hold it (C).
      if (afterDispatch(replied, error) && !recorded) {
        noteSaveUnconfirmed(error, requestModel.project.id);
        if (copy) {
          projectSaveLanded.current = { projectId: copy.source.project.id, base: null, model: copy.source, verified: false, written: sentIds, withdrawn: copy.withdraw.map((item) => item.label), adopted: false, notTakenUp: copyAsked(copy, "unconfirmed") };
          say("save_as_new_not_adopted", copyNotAdoptedMessage(copy.renamed.project.name, copy.renamed.project.id, "unconfirmed", plainFailureText(error)));
          return;
        }
        projectSaveLanded.current = { projectId: requestModel.project.id, base: null, model: requestModel, verified: false, written: sentIds, withdrawn: [], unverifiable: true };
        if (!mayReport()) return;
        say("save_reply_unverified", replyUnverifiedOutcome("save", plainFailureText(error)));
        return;
      }
      putBackRetiredBase(requestModel.project.id, retiredBase, generation, writesSent, error);
      if (!mayReport()) return;
      // The failure in the product's plain form, as the open says it (DEL-02-05 REQ-011): no thrown object's class name.
      const failure = plainFailureText(error);
      const message = failure ? `Save failed: ${failure}` : "Save failed.";
      // B1, B2 and B2c (Agent 0) by the refusal's code; rule 2 for another code; rule 4 without one.
      say("save_failed", notDone(message, saveFailed(failure, message)));
    } finally {
      // C2: the operation is held from the press to its last await, the copy's included (a copy runs
      // under the conflicting save's operation and does not release it).
      if (!heldOwner) releaseProjectOperation(owner);
    }
  }

  async function handleListProjects() {
    const owner = acquireProjectOperation("list");
    if (!owner) return;
    // DEL-07-11 REQ-011: a listing begins as every command, and one that succeeds leaves the status as it was.
    const status = beginCommand(true);
    try {
      const listed = await listLocalProjects();
      setProjectIndex(listed);
      publish(status, "list", done(
        `Listed ${listed.length} local project snapshot${listed.length === 1 ? "" : "s"} from the local store index.`
      ));
      // The listing is read on the Project page, under Saved projects, where each row opens its project.
      setActiveSection("project");
    } catch (error) {
      const message = `List failed: ${String(error)}`;
      publish(status, "list_failed", notDone(message, failed(String(error), couldNot("the local store", "read"), message)));
    } finally {
      releaseProjectOperation(owner);
    }
  }

  function handleSelectResult(resultId: string) {
    setSelectedReviewTarget({ target_type: "result", id: resultId });
    if (!result || !model) return;
    const select = (entityRef: string | undefined) => {
      const entitySelection = entityRef === undefined ? null : resolveEntitySelection(model, entityRef);
      if (entitySelection) handleSelectEntity(entitySelection);
    };
    if (!isNativeResult(result)) {
      select(result.results.find((candidate) => candidate.id === resultId)?.entity_ref);
      return;
    }
    // A native result's row by its id (`results.find`): a bounded native lookup. A reply for a
    // result that is no longer shown is discarded.
    const shown = result;
    void lookupNativeRows(shown, { ids: [resultId], match: "first" }).then((found) => {
      if (heldResultRef.current === shown && currentModel.current === model) select(found.ids[0]?.row.entity_ref);
    }, () => { /* The selection stands without moving to the entity. */ });
  }

  function handleSelectDiagnostic(diagnosticId: string) {
    setSelectedReviewTarget({ target_type: "diagnostic", id: diagnosticId });
    if (!model) return;
    const entitySelection = resolveDiagnosticEntitySelection({ model, result, knowledge, diagnosticId });
    if (entitySelection) {
      handleSelectEntity(entitySelection);
      return;
    }
    // A native result's rows named by the diagnostic: by bounded native lookup, first match in order.
    if (result && isNativeResult(result)) {
      const shown = result, refs = diagnosticResultRefs({ model, result, knowledge, diagnosticId });
      if (refs.length === 0) return;
      void lookupNativeRows(shown, { ids: refs, match: "first" }).then((found) => {
        if (heldResultRef.current !== shown || currentModel.current !== model) return;
        for (const row of found.ids) {
          const selection = row ? resolveEntitySelection(model, row.row.entity_ref) : null;
          if (selection) { handleSelectEntity(selection); return; }
        }
      }, () => { /* The diagnostic stays selected without moving to an entity. */ });
    }
  }

  function handleSelectEntity(
    entity: EntityRef,
    modifiers: SelectionModifiers & Readonly<{ range?: boolean }> = {},
    displayedOrder: readonly EntityKey[] = []
  ): OrderedSelectionState {
    const next = modifiers.range
      ? applyDisplayedRange(orderedSelectionRef.current, entity, displayedOrder)
      : applySelection(orderedSelectionRef.current, entity, modifiers);
    commitSelectionState(next);
    return orderedSelectionRef.current;
  }

  function handleBoxSelection(
    keys: readonly EntityKey[],
    modifiers: SelectionModifiers
  ): OrderedSelectionState {
    const next = applyBoxSelection(orderedSelectionRef.current, keys, modifiers);
    commitSelectionState(next);
    return next;
  }

  function invalidateDirectDraftContext() {
    requestEpochRef.current += 1;
    setRequestEpoch(requestEpochRef.current);
    directDraftReviews.current.clear();
  }

  function handleArmCreationTool(tool: CreationTool | null) {
    viewportViewCommandRef.current?.({ type: "cancel-box-selection" });
    if ((tool === "node" || tool === "pipe" || tool === "component") && routingInspectorRestore.current === null) {
      routingInspectorRestore.current = inspectorCollapsed;
    }
    setArmedCreationTool(tool);
    if (!tool) return;
    if (tool === "load") {
      setActiveSection("loads");
      return;
    }
    setActiveSection(null);
    revealModelStageCanvas();
    if (tool === "support") {
      openWorkspaceRail("inspector");
      if (selection) setPropertyTaskRequest({
        sequence: ++propertyTaskRequestSequenceRef.current,
        target: { ...selection },
        view: "properties",
        focusTestId: "create-support-id"
      });
    } else {
      exposeViewportForNarrowInteraction(`authoring-${tool}`);
      // Re-selecting an armed routing tool also reveals its inspector home.
      setInspectorCollapsed(false);
    }
  }

  function handleToolkitCommand(capability: ToolkitCapability) {
    if (!selection) return;
    const context = { selection, selectionCardinality: orderedSelectionRef.current.orderedKeys.length, canUndo: undoStack.length > 0, canRedo: redoStack.length > 0, busy: operationRequest.current.busy || operationBusy, windConfigured: Boolean(selection.type === "load" && model?.load_cases.find((load) => load.id === selection.id)?.equivalent_static?.wind) };
    if (!capabilityAvailability(capability, context).enabled) return;
    if (capability.history) {
      if (capability.history === "undo") handleUndoSessionModelEdit();
      else handleRedoSessionModelEdit();
      setToolkitFocus({ testId: "toolkit-entry" });
      return;
    }
    const route = capabilityRoute(capability, context);
    if (!route) return;
    viewportViewCommandRef.current?.({ type: "cancel-box-selection" });
    if ((route.tool === "node" || route.tool === "pipe" || route.tool === "component") && routingInspectorRestore.current === null) {
      routingInspectorRestore.current = inspectorCollapsed;
    }
    setArmedCreationTool(route.tool ?? null);
    if (route.tool && route.surface === "viewport") {
      exposeViewportForNarrowInteraction(`authoring-${route.tool}`);
      // Commit visibility with the focus request. A later auto-open effect is
      // too late for a browser to focus a control in the hidden inspector.
      if (route.tool === "node" || route.tool === "pipe" || route.tool === "component") setInspectorCollapsed(false);
    }
    if (route.surface === "operations") {
      const tabs: Record<string, string> = { "geometry-tools": "geometry", "boundary-authoring": "supports", "hanger-selection": "supports", "self-weight-plan": "weight", "offline-proposal-intake": "agent" };
      setOperationTab(tabs[route.elementId ?? ""] ?? "review");
    }
    if (route.surface === "inspector") {
      setPropertyTaskRequest({
        sequence: ++propertyTaskRequestSequenceRef.current,
        target: { ...selection },
        view: route.inspectorView ?? "properties",
        focusTestId: route.focusTestId,
        elementId: route.elementId
      });
      revealModelStageCanvas();
      openWorkspaceRail("inspector");
      setActiveSection(null);
    }
    else if (route.surface === "tree") { openWorkspaceRail("tree"); setActiveSection(null); }
    else if (route.surface === "viewport") { revealModelStageCanvas(); setActiveSection(null); }
    else setActiveSection(route.surface);
    if (route.surface !== "inspector") setToolkitFocus({ testId: route.focusTestId, elementId: route.elementId });
  }

  // "Within this run" (W-12 S3c): the load case and combination choice. It is
  // disabled with the stated reason, and refused, while another project operation
  // or prompt owns the session (the one-owner check and the modal holds), a solve
  // runs or a report package is being prepared. The choice is the
  // session's choice, revalidated against every Current run (resultsSessionState.ts);
  // a new choice clears the notice of a dropped one.
  const withinRunDisabledReason = withinRunBusyReason({ projectBusy, running, reportPackageBusy });
  const withinRunBusyRef = useRef<string | null>(null);
  withinRunBusyRef.current = withinRunDisabledReason;
  function handleSelectWithinRunBases(pair: WithinRunPair) {
    // The latest render's reason, the one owner and an active solve, read at the
    // call: a handler from an earlier render cannot choose while the session is busy.
    if (withinRunBusyRef.current || projectSessionBusy() || solveRunGate.current.current() !== null || reportPackageBusyGenerationRef.current !== null) return;
    setHeldWithinRunSelection({ left: pair.left, right: pair.right });
    setDroppedWithinRunBases(null);
  }

  // DEL-08-01 REQ-024, "Package and user release": the package's source is the rendered
  // report's (`renderableSolvedResult`): Current, or an exact-route result the rendered report
  // takes whatever its numerical standing. A pressure-free result that is not Current has none.
  const reportPackageSourceRef = useRef<SessionResult | null>(null);
  reportPackageSourceRef.current = renderableSolvedResult;
  /** Why a report-package request cannot be made now, or null. The native File menu's two
   * package commands are always enabled (the native shell state carries no package enablement),
   * so a request that cannot proceed says why instead of doing nothing silently. */
  function reportPackageRequestRefusal(): string | null {
    if (!model) return "Not saved: no model was open.";
    if (running) return "Not saved: a solve was running. Save the report package when it has finished.";
    if (reportPackageBusy || reportPackageBusyGenerationRef.current !== null) return "Not saved: a report package was already being saved.";
    if (!renderableSolvedResult && result) return packageStandingGround ? reportPackageNotSavedText(new ReportPackageStandingRefusal(packageStandingGround, null)) : REPORT_PACKAGE_NOT_CURRENT_ELIGIBLE;
    if (!renderableSolvedResult || !analysisRun || !inputManifest) {
      return REPORT_PACKAGE_NO_CURRENT_RESULT;
    }
    return null;
  }

  /** DEL-08-01 REQ-022 (issue 508): one package save's entry in the session's outcome list, on
   * the basis taken when the save began. It is begun when the request is sent (`sending` wraps
   * the guard that runs immediately before each send) and settled from the native reply or
   * rejection whatever has happened to the workspace since; a save that ends before anything was
   * sent is recorded as not sent (`notSent`, `failed`; `end` records a basis that retired). */
  function reportPackageOutput(kind: ReportPackageKind, basis: ReportOutputBasis) {
    const owner = reportOutputs.owner;
    let entry: number | null = null;
    let settled = false;
    const settle = (settlement: ReportPackageSettlement) => {
      if (settled) return;
      settled = true;
      if (entry === null) owner.record(kind, basis, settlement);
      else owner.settle(entry, settlement);
    };
    return {
      sending(current: boolean): boolean {
        if (current && entry === null) entry = owner.begin(kind, basis);
        return current;
      },
      settle,
      notSent: (reason: unknown) => settle(packageNotSentSettlement(reason)),
      failed(error: unknown) {
        if (error instanceof IngressRequestRetiredError) settle(packageRetiredSettlement(entry !== null));
        else if (error instanceof FullResultRefused && entry === null) settle(packageSizeRefusedSettlement(error.code, reportPackageSizeWords(error)));
        else settle(entry === null ? packageNotSentSettlement(error) : packageFailureSettlement(error));
      },
      end: () => settle(packageRetiredSettlement(entry !== null))
    };
  }

  /** The size refusal a package save's full copy would meet, known before anything is read: the
   * result's length from its native custody, then
   * the record's stored length from its native preview header, under the conditions `loadC2Full`
   * checks before its copy. Null where both fit (the save then proceeds as before). */
  function reportPackageSizeRefusal(target: SessionResult): FullResultRefused | null {
    if (!isNativeResult(target)) return null;
    const limit = RESULT_DETAIL_WEBVIEW_LIMIT_BYTES;
    const resultBytes = nativeCustody(target).resultBytes;
    if (resultBytes > limit) {
      return new FullResultRefused(RESULT_DETAIL_WEBVIEW_LIMIT, resultBytes, limit,
        `${RESULT_DETAIL_WEBVIEW_LIMIT} (result_bytes=${resultBytes}, limit_bytes=${limit}): the result is above the size the webview can hold whole.`, "result");
    }
    const run = analysisRunRef.current;
    if (!run || !isNativeAnalysisRun(run) || run.analysis_run.run_id !== target.run_id || !nativeRunInputs.current.get(run)) return null;
    const recordBytes = nativeRunPreview(run).record_bytes;
    if (recordBytes <= limit) return null;
    return new FullResultRefused(RESULT_DETAIL_WEBVIEW_LIMIT, recordBytes, limit,
      `${RESULT_DETAIL_WEBVIEW_LIMIT} (record_bytes=${recordBytes}, limit_bytes=${limit}): the run record is above the size the webview can hold whole.`, "record");
  }
  /** A package size refusal's words (the commands show the fact; the strip keeps the reading and the details). */
  const reportPackageSizeWords = (refusal: FullResultRefused) => fullResultRefusalWords(refusal, "the report package");

  async function handleSaveReportPackage() {
    const refusal = reportPackageRequestRefusal();
    if (refusal !== null) { setReportPackageRoute({ route: "not_requested", diagnostic: refusal }); return; }
    if (!model || !renderableSolvedResult || !analysisRun || !inputManifest || running || reportPackageBusy) return;
    // The entry's basis: the committed report source this press was made on.
    const outputBasis = reportOutputBasisOf(reportSource.sequence, model.project, projectSummary?.project_name, analysisRun.analysis_run.run_id);
    // A result or record too large for the full copy is refused here: nothing is read or chosen.
    const sizeRefusal = reportPackageSizeRefusal(renderableSolvedResult);
    if (sizeRefusal) {
      reportPackageOutput("report_package", outputBasis).failed(sizeRefusal);
      setReportPackageRedaction(null);
      setReportPackageRoute({ route: "redaction_blocked", diagnostic: reportPackageSizeWords(sizeRefusal).fact });
      return;
    }
    const generation = ++reportPackageRequestGenerationRef.current;
    const output = reportPackageOutput("report_package", outputBasis);
    const basis = {
      projectSessionGeneration: projectSessionGenerationRef.current,
      modelRevision: uiModelRevisionRef.current,
      model,
      result: renderableSolvedResult,
      isCurrentResult: renderableSolvedResult === currentSolvedResult,
      inputManifest,
      analysisRun,
      comparison,
      comparisonUnavailable,
      heldWithinRunSelection,
      projectSummary,
      ruleCheckAggregate,
      ruleCheckRun: ruleCheckReportRun,
      reportComposition,
      privateIntent: reportPackagePrivateIntent
    } as const;
    // Whether the held choice was dropped for the report run (set once that run is read):
    // the session then drops it too, by the same rule, which leaves the save current.
    let heldDroppedForRun = false;
    // Whether the report run was read and its comparison resolved. Before that, a concurrent
    // comparison read of this same result may already have dropped the held choice (to null),
    // so a refusal of the read itself is still this save's to state.
    let resolvedReportRun = false;
    // Refs, because the awaited build and preparation outlive this render's closure. Every
    // send guard is strict on the held choice (null only when this save found it dropped for
    // its run); `forError` also accepts null while the report run is unread.
    const isCurrent = (forError = false) =>
      reportPackageRequestGenerationRef.current === generation &&
      reportPackageBusyGenerationRef.current === generation &&
      projectSessionGenerationRef.current === basis.projectSessionGeneration &&
      uiModelRevisionRef.current === basis.modelRevision &&
      currentModel.current === basis.model &&
      reportPackageSourceRef.current === basis.result &&
      currentInputManifestRef.current === basis.inputManifest &&
      analysisBasisRef.current.value === basis.analysisRun &&
      ruleCheckAggregateRef.current === basis.ruleCheckAggregate &&
      ruleCheckReportRunRef.current === basis.ruleCheckRun &&
      reportCompositionRef.current === basis.reportComposition &&
      (heldWithinRunSelectionRef.current === basis.heldWithinRunSelection ||
        ((heldDroppedForRun || (forError && !resolvedReportRun)) && heldWithinRunSelectionRef.current === null));
    reportPackageBusyGenerationRef.current = generation;
    setReportPackageBusy(true);
    setReportPackageRoute(null);
    try {
      // The report package reads full rows (C2): a native result's bounded full copy and record.
      const reportRun = basis.result && isNativeResult(basis.result) ? await loadC2Full(basis.result, { record: true }) : { result: basis.result as MechanicsResult, analysisRun: basis.analysisRun as AnalysisRunEnvelope };
      // The within-run comparison the package carries (for Current results only, matching
      // `resultsSessionState.ts`). The session's is null on both members until a native result's
      // full copy is loaded (for its comparisons, or above by this save); then it is resolved
      // here, by the session's rules, from the report run this save already holds. No other full
      // copy is read and no full-copy gate is added: the request takes (comparison,
      // comparisonUnavailable) as plain inputs, so a package built from custody above the
      // webview's limit can supply them from custody (or omit them without a choice) without
      // passing through this seam.
      let packagedComparison = { comparison: basis.comparison, comparisonUnavailable: basis.comparisonUnavailable };
      if (basis.isCurrentResult && basis.comparison === null && basis.comparisonUnavailable === null) {
        const resolved = packagedComparisonForRun({
          result: reportRun.result,
          analysisRun: reportRun.analysisRun!,
          model: basis.inputManifest.manifest.model_basis.model_payload ?? null,
          held: basis.heldWithinRunSelection
        });
        heldDroppedForRun = resolved.heldDropped;
        packagedComparison = { comparison: resolved.packaged?.comparison ?? null, comparisonUnavailable: resolved.packaged?.unavailable ?? null };
      }
      resolvedReportRun = true;
      if (!isCurrent()) return;
      const request = await buildReportPackageRequest({
        model: basis.model,
        result: reportRun.result,
        analysisRun: reportRun.analysisRun!,
        inputManifest: basis.inputManifest,
        projectSummary: basis.projectSummary,
        comparison: packagedComparison.comparison,
        comparisonUnavailable: packagedComparison.comparisonUnavailable,
        ruleCheckAggregate: basis.ruleCheckAggregate,
        ruleCheckRun: basis.ruleCheckRun,
        reportComposition: basis.reportComposition
      });
      if (!isCurrent()) return;
      // The session's package state keeps the control result (`controlAndPrepareReportPackageSave`).
      const screened = await controlAndPrepareReportPackageSave(request, basis.privateIntent, basis.model, basis.inputManifest.manifest, {
        keep: setReportPackageRedaction,
        blocked: (diagnostic) => { output.notSent(diagnostic); setReportPackageRoute({ route: "redaction_blocked", diagnostic }); }
      });
      if (screened === null) return;
      const { prepared, exactSubmission } = screened;
      if (!isCurrent()) return;
      if (prepared.route !== "ready") {
        output.notSent(prepared.diagnostic);
        setReportPackageRoute(prepared);
        return;
      }
      const exactStillCurrent = () => {
        if (exactSubmission === null) return true;
        try { reportPackageExactSubmission(request); return true; } catch { return false; }
      };
      // The last guard runs inside the invocation, immediately before each send.
      const saved = await invokeReportPackageSave(prepared, () => output.sending(isCurrent() && exactStillCurrent()));
      // The outcome is kept whatever has happened to the workspace since the save began.
      if (saved.route === "tauri_report_package_save") output.settle(packageReceiptSettlement(saved.receipt));
      if (!isCurrent()) return;
      setReportPackageRoute(saved);
    } catch (error) {
      output.failed(error);
      // A basis retired before a send: nothing was sent, and the newer basis owns the state.
      if (error instanceof IngressRequestRetiredError || !isCurrent(true)) return;
      setReportPackageRedaction(null);
      setReportPackageRoute({
        route: "redaction_blocked",
        // The loader's size refusal (nothing was sent) in the commands' words; any other error as before.
        diagnostic: error instanceof FullResultRefused ? reportPackageSizeWords(error).fact : localPrivateSaveFailureText(error)
      });
    } finally {
      output.end();
      // Released whenever this save still holds the busy mark, even when its basis moved on
      // mid-save (as the shareable save does).
      if (reportPackageBusyGenerationRef.current === generation) {
        reportPackageBusyGenerationRef.current = null;
        setReportPackageBusy(false);
      }
    }
  }

  // File > Save Shareable Report Package… (W-18b, DEL-08-01 Design `report-user-release.md`
  // §2.2, §2.3 "Session"). The basis is the local-private save's without the comparison, the
  // project summary, the rule-check aggregate and run, and the private intent.
  type UserReleaseBasis = {
    projectSessionGeneration: number;
    modelRevision: number;
    model: PreviewModel;
    result: SessionResult;
    inputManifest: CurrentSessionInputManifestEvidence;
    analysisRun: SessionAnalysisRun;
    reportComposition: ReportComposition | null;
    /** The outcome entry's basis (issue 508): the committed report source the dialog opened on. */
    output: ReportOutputBasis;
  };
  const userReleaseBasisCurrent = (basis: UserReleaseBasis) =>
    projectSessionGenerationRef.current === basis.projectSessionGeneration &&
    uiModelRevisionRef.current === basis.modelRevision &&
    currentModel.current === basis.model &&
    reportPackageSourceRef.current === basis.result &&
    currentInputManifestRef.current === basis.inputManifest &&
    analysisBasisRef.current.value === basis.analysisRun &&
    reportCompositionRef.current === basis.reportComposition;
  /** Opens the user-release dialog for the current report. The dialog shows the early model
   * check's and the route-010 cell's refusal in place of the statement, and, before the
   * statement, the report frame's statements on the result's standing as the native host gives
   * them (DEL-08-01 REQ-024); where those cannot be obtained it refuses in place of the
   * statement. Nothing happens while another project operation or modal is open, a solve runs
   * or a package is being saved. */
  async function requestSaveShareableReportPackage() {
    const refusal = reportPackageRequestRefusal() ?? (projectSessionBusy() ? PROJECT_OPERATION_OPEN_REFUSAL : null);
    if (refusal !== null) { setReportPackageRoute({ route: "not_requested", diagnostic: refusal }); return; }
    if (!model || !renderableSolvedResult || !analysisRun || !inputManifest || running || reportPackageBusyGenerationRef.current !== null) return;
    if (projectSessionBusy()) return;
    // A result or record too large for the full copy is refused before the dialog: no statement is
    // asked for a save that cannot proceed.
    const sizeRefusal = reportPackageSizeRefusal(renderableSolvedResult);
    if (sizeRefusal) {
      reportPackageOutput("shareable_report_package",
        reportOutputBasisOf(reportSource.sequence, model.project, projectSummary?.project_name, analysisRun.analysis_run.run_id)).failed(sizeRefusal);
      setReportPackageRedaction(null);
      setReportPackageRoute({ route: "redaction_blocked", diagnostic: `${SHAREABLE_SAVE_NOT_WRITTEN} ${reportPackageSizeWords(sizeRefusal).fact}` });
      return;
    }
    // Captured before the workspace turns inert, which drops its focus.
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const basis: UserReleaseBasis = {
      projectSessionGeneration: projectSessionGenerationRef.current,
      modelRevision: uiModelRevisionRef.current,
      model,
      result: renderableSolvedResult,
      inputManifest,
      analysisRun,
      reportComposition,
      output: reportOutputBasisOf(reportSource.sequence, model.project, projectSummary?.project_name, analysisRun.analysis_run.run_id)
    };
    const modelDocumentSha256 = await canonicalSha256Hex(basis.model);
    // The words are the renderer's, from the native host; the webview composes none.
    const { reportFrameStatements } = await import("../report/reportFrameStatements");
    const frame = await reportFrameStatements(basis.result);
    // Nothing is asked of a session that moved on.
    if (!userReleaseBasisCurrent(basis) || projectSessionBusy() || reportPackageBusyGenerationRef.current !== null) return;
    const modelRefusal = userReleaseModelRefusal(basis.model, basis.inputManifest);
    const resultRefusal = userReleasedReportPackageUnavailableReason(basis.result, packageStandingGround);
    const close = () => { userReleaseDialogOpenRef.current = false; setUserReleaseRequest(null); };
    userReleaseDialogOpenRef.current = true;
    // A new shareable attempt begins: an earlier save's status, which may carry that save's
    // user release, must not read as this attempt's, whether it is confirmed or cancelled; and
    // no screened request of an earlier save stays in session state.
    setReportPackageRoute(null);
    setReportPackageRedaction(null);
    setUserReleaseRequest({
      projectName: basis.model.project.name,
      modelDocumentSha256,
      runId: basis.result.run_id,
      exactRoute: isExactReportSource(basis.result),
      frameStatements: frame.ok ? frame.statements : [],
      refusal: modelRefusal
        ? { kind: "library_or_rule_pack", reason: modelRefusal }
        : resultRefusal
          ? { kind: "result", reason: resultRefusal }
          : frame.ok ? null : { kind: "frame_statements", reason: frame.reason },
      opener,
      cancel: close,
      save: (confirmation) => {
        close();
        void handleSaveShareableReportPackage(confirmation, basis);
      }
    });
  }
  // A basis member that changes while the dialog is open closes it; the next attempt needs a
  // new confirmation (§2.3 "Session").
  useEffect(() => {
    if (!userReleaseDialogOpenRef.current) return;
    userReleaseDialogOpenRef.current = false;
    setUserReleaseRequest(null);
  }, [projectSessionGeneration, uiModelRevision, model, renderableSolvedResult, inputManifest, analysisRun, reportComposition]);

  /** The one save the dialog's confirmation starts, on route `DREP-PACKAGE-USER-RELEASE-010`.
   * Its status and evidence use the package's status line; nothing outlives the save. */
  async function handleSaveShareableReportPackage(confirmation: UserReleaseConfirmation, basis: UserReleaseBasis) {
    // The entry's basis was taken when the dialog opened, never at this confirmation.
    const output = reportPackageOutput("shareable_report_package", basis.output);
    if (running || reportPackageBusyGenerationRef.current !== null || !userReleaseBasisCurrent(basis)) {
      // The person confirmed this save: one that does not start says so.
      if (!userReleaseBasisCurrent(basis)) output.end();
      else output.notSent(running ? "a solve was running" : "a report package was already being saved");
      return;
    }
    const generation = ++reportPackageRequestGenerationRef.current;
    const isCurrent = () =>
      reportPackageRequestGenerationRef.current === generation &&
      reportPackageBusyGenerationRef.current === generation &&
      userReleaseBasisCurrent(basis);
    reportPackageBusyGenerationRef.current = generation;
    setReportPackageBusy(true);
    setReportPackageRoute(null);
    // Whether the native save was asked for: before it, nothing can have been written.
    let sent = false;
    try {
      // The package reads full rows (C2): a native result's bounded full copy. It builds and sends its
      // own run record, so the record is asked for: one above the webview's limit refuses the save
      // here, before the copy, rather than after the copy and the record's build.
      const full = isNativeResult(basis.result) ? (await loadC2Full(basis.result, { record: true })).result : (basis.result as MechanicsResult);
      if (!isCurrent()) return;
      const { prepared, request } = await prepareShareableSaveForSession({
        model: basis.model,
        result: full,
        inputManifest: basis.inputManifest,
        reportComposition: basis.reportComposition,
        confirmation
      });
      if (!isCurrent()) return;
      // REQ-019 "Selection": the screened request carries the user release record, so it stays
      // local to the preparation and the send; nothing of it is kept in session state.
      setReportPackageRedaction(null);
      if (prepared.route !== "ready") {
        output.notSent(prepared.diagnostic);
        setReportPackageRoute({ route: "redaction_blocked", diagnostic: `${SHAREABLE_SAVE_NOT_WRITTEN} ${prepared.diagnostic}` });
        return;
      }
      const exactStillCurrent = () => {
        if (prepared.args.exactResultText === undefined) return true;
        try { reportPackageExactSubmission(request); return true; } catch { return false; }
      };
      // The guard runs after the arguments are encoded and immediately before each send
      // (`invokeWithIngress`), so `sent` marks the bytes leaving, not the call.
      const saved = await invokeUserReleasedReportPackageSave(prepared, () => {
        const current = output.sending(isCurrent() && exactStillCurrent());
        if (current) sent = true;
        return current;
      });
      // The outcome is kept whatever has happened to the workspace since the save began.
      if (saved.route === "tauri_report_package_save") output.settle(packageReceiptSettlement(saved.receipt));
      if (!isCurrent()) return;
      setReportPackageRoute(saved);
    } catch (error) {
      output.failed(error);
      if (error instanceof IngressRequestRetiredError || !isCurrent()) return;
      setReportPackageRedaction(null);
      // The loader's size refusal comes before anything is sent: nothing was written and no release made.
      setReportPackageRoute({ route: "redaction_blocked", diagnostic: error instanceof FullResultRefused
        ? `${SHAREABLE_SAVE_NOT_WRITTEN} ${reportPackageSizeWords(error).fact}`
        : `${shareableSaveFailureStatement(error, sent)} ${formatPackageSaveError(error)}` });
    } finally {
      output.end();
      // Released whenever this save still holds the busy mark, even when its basis moved on (a
      // rule-check record landing mid-save retires it without invalidating the package state).
      if (reportPackageBusyGenerationRef.current === generation) {
        reportPackageBusyGenerationRef.current = null;
        setReportPackageBusy(false);
      }
    }
  }
  // Issue 508: a "not requested" reason says why a request could not proceed. It is shown while it
  // is still true: while the session, as it now is, would refuse a request for that same reason
  // (the refusal the two package commands compute, then the shareable command's "another project
  // operation or dialog" check). It goes, for good, once it is not: when the solve has ended
  // however it ended, a result has arrived, the save in progress has ended, or a different reason
  // applies. A change that leaves the same reason true leaves it shown.
  const notRequestedNow = reportPackageRoute?.route === "not_requested"
    ? reportPackageRequestRefusal() ?? (projectSessionBusy() ? PROJECT_OPERATION_OPEN_REFUSAL : null)
    : null;
  const notRequestedSpent = reportPackageRoute?.route === "not_requested" && reportPackageRoute.diagnostic !== notRequestedNow ? reportPackageRoute : null;
  useEffect(() => {
    if (notRequestedSpent) setReportPackageRoute((route) => (route === notRequestedSpent ? null : route));
  }, [notRequestedSpent, setReportPackageRoute]);
  const shownReportPackageRoute = notRequestedSpent ? null : reportPackageRoute;

  // B11 on-demand model checks (DEL-04-06 Design `on-demand-model-checks.md`):
  // the session's last run, shown in the Issues drawer. The checks read the
  // model as it stands and never change it.
  // In the app the solve's checks run natively under the memory pool, so a run
  // is asynchronous: a later request (or a new project session) supersedes it.
  const [modelCheckRun, setModelCheckRunState] = useState<ModelCheckRun | null>(null);
  // The last published run, read by handlers that may hold an earlier render's value.
  const modelCheckRunRef = useRef<ModelCheckRun | null>(null);
  function setModelCheckRun(run: ModelCheckRun | null) {
    modelCheckRunRef.current = run;
    setModelCheckRunState(run);
  }
  const [modelCheckBusy, setModelCheckBusy] = useState(false);
  // A Solve withheld by the checks asks, with a fresh token each time, for keyboard focus
  // on the Model checks outcome (`ModelChecksPanel`'s `focusRequest`).
  const [modelCheckFocusRequest, setModelCheckFocusRequest] = useState<object | null>(null);
  const modelCheckRequest = useRef(0);
  // Who started the newest model-check request: the person (Run model checks),
  // the re-check after an edit while Solve is withheld, or a Solve request (by its
  // run token). Only a Solve request's own end cancels a check, and only the
  // check that request started while it is still the newest.
  const latestModelCheck = useRef<{ request: number; owner: ModelCheckOwner } | null>(null);
  // The model value whose check a Solve request's Cancel ended: no automatic check
  // starts for it again until the model changes, a new project session starts or the
  // person (Run model checks, Solve) asks.
  const cancelledCheckModel = useRef<PreviewModel | null>(null);
  // The automatic check in progress: its model value, project session and request.
  const automaticCheck = useRef<{ model: PreviewModel; generation: number; request: number } | null>(null);
  // Whether the latest request is a native check still in progress.
  const nativeModelCheckInFlight = useRef(false);
  // A new project session retires a run in progress and the last run's list
  // (Codex review r2 of #1665): neither describes the new session's model.
  // A native check in progress is cancelled, so its worker's grant is
  // released (Codex review r3).
  useEffect(() => {
    modelCheckRequest.current += 1;
    if (nativeModelCheckInFlight.current) void cancelNativeModelChecks();
    nativeModelCheckInFlight.current = false;
    setModelCheckBusy(false);
    cancelledCheckModel.current = null;
    setModelCheckRun(null);
  }, [projectSessionGeneration]);
  // File > Export MBF… (DEL-17-04 §3.9.5): a review or save in progress belongs to the project session that started
  // it. Retiring that session (each new generation, a project replaced by one with the same id included) or
  // unmounting the workspace retires the export (`retireMbfExportSession`): a start not yet sent is never sent, every
  // run started so far is cancelled natively, and the next start waits for that cancel to be acknowledged. It does not
  // depend on any model check; the mount's retirement (above) covers a page load.
  // With an Export MBF… dialog request held, that request's retirement is this one (whichever of this and the dialog's
  // cleanup runs first sends it): one logical retirement either way (`mbfExportSession.ts`).
  useEffect(() => () => { mbfExportRetirement.sessionEnded(); }, [projectSessionGeneration]);
  // An open Export MBF… dialog belongs to its project session too: a new session closes it (its request has been
  // retired just above).
  useEffect(() => () => { mbfExportDialogOpenRef.current = false; setMbfExportRequest(null); }, [projectSessionGeneration]);
  // File > Import MBF…: a project session's end (each new generation, unmount included) retires the import, through
  // the held request's one retirement when there is one, and closes an open import dialog.
  useEffect(() => () => {
    if (mbfImportRetirement.sessionEnded(projectSessionGeneration)) {
      mbfImportDialogOpenRef.current = false;
      setMbfImportRequest(null);
    }
  }, [projectSessionGeneration]);
  /** One run of the model checks on `checked`: a later request or a new project
   * session retires it (null). A run `publish` declines is returned to no one and
   * not shown (the Solve command's check, once its solve is cancelled or its model
   * changed). */
  async function runModelChecksRequest(checked: PreviewModel, owner: ModelCheckOwner, publish: () => boolean = () => true): Promise<ModelCheckRun | null> {
    const request = ++modelCheckRequest.current;
    latestModelCheck.current = { request, owner };
    const generation = projectSessionGenerationRef.current;
    // Retired by a later request, a new project session or the workspace's unmount; the
    // native ingress sends nothing, and resends nothing, for a retired request.
    const current = () => sessionMounted.current && request === modelCheckRequest.current && generation === projectSessionGenerationRef.current;
    setModelCheckBusy(true);
    nativeModelCheckInFlight.current = isTauriRuntime();
    let run: ModelCheckRun;
    try {
      run = await runModelChecks(checked, () => libraryRefDiagnostics(currentLibraryRefFindings(checked)), { stillCurrent: current, ...(owner.kind === "person" || (owner.kind === "solve" && !owner.agent) ? { act: true } : {}) });
    } catch (error) {
      // A check that could not complete is read as the checks unavailable.
      run = modelChecksNotCompleted(checked, error);
    }
    if (!current()) return null;
    nativeModelCheckInFlight.current = false;
    setModelCheckBusy(false);
    if (!publish()) return null;
    // The automatic check's outcome is announced without taking focus from an editor.
    const published = { ...withStandingEvidence(run), focusSummary: owner.kind !== "recheck" };
    setModelCheckRun(published);
    return published;
  }

  /** Unavailable never overturns evidence already held for that model: for the same
   * unchanged model value, an established blocking finding or model-read refusal stands
   * until a completed check replaces it, and a refresh that cannot complete is shown as
   * not completed beside the standing findings. A check of another model value, or a
   * completed check, replaces the run. */
  function withStandingEvidence(run: ModelCheckRun): ModelCheckRun {
    const standing = modelCheckRunRef.current;
    if (run.solve.kind !== "unavailable" || !standing || standing.model !== run.model) return run;
    if (readSolveGate(standing.model, standing).kind !== "withheld") return run;
    return { ...standing, laterCheckNotCompleted: run.solve.reason };
  }

  async function handleRunModelChecks() {
    if (!model) return;
    setIssuesDrawerOpen(true);
    cancelledCheckModel.current = null;
    await runModelChecksRequest(model, { kind: "person" });
  }

  // The Solve command's gate as it reads now, for the controls that offer Solve.
  const solveGate = readSolveGate(model, modelCheckRun);
  // Issue 530 and DEL-07-06 AC-007 (Missing data): whenever the model opens or
  // changes (an applied operation, an undo, a redo, a new project session) without a
  // completed run of the checks for it, the checks run for it without being asked, so
  // their findings, the solve's input checks and missing inputs among them, are
  // current without a solve and a finding stays listed until a run stops reporting it.
  // Each run is `runModelChecksRequest`'s: a later change supersedes a check in
  // progress as a later request does, nothing waits on it, and a native check runs
  // under the memory pool's admission as before. A run that could not run
  // (`checks_unavailable`) is not repeated until the model changes, nor is a check a
  // Solve request's Cancel ended (DEL-07-07 REQ-008).
  useEffect(() => {
    // A model change ends a Solve request's check of the earlier value (before any re-check starts).
    const gateCheck = solveGateCheck.current;
    if (gateCheck && gateCheck.model !== model) endSolveGateCheck(gateCheck, "model_changed");
    if (cancelledCheckModel.current !== null && cancelledCheckModel.current !== model) cancelledCheckModel.current = null;
    // A run published (or cleared, by a new project session) after this render is read
    // in the render that shows it; this render's run no longer describes the session.
    if (modelCheckRunRef.current !== modelCheckRun) return;
    if (!model || cancelledCheckModel.current === model) return;
    if (solveGate.kind !== "unknown" || (solveGate.reason !== "model_changed" && solveGate.reason !== "not_checked")) return;
    const generation = projectSessionGenerationRef.current;
    const inFlight = automaticCheck.current;
    // One automatic check per model value and project session while it is the newest request.
    if (inFlight && inFlight.model === model && inFlight.generation === generation && inFlight.request === modelCheckRequest.current) return;
    const pending = runModelChecksRequest(model, { kind: "recheck" });
    const started = { model, generation, request: modelCheckRequest.current };
    automaticCheck.current = started;
    void pending.finally(() => { if (automaticCheck.current === started) automaticCheck.current = null; });
  }, [model, modelCheckRun, projectSessionGeneration]);

  // Single command sink for both the in-DOM menu bar (tested) and the native
  // macOS menu bar (Tauri shell only). View commands summon/dismiss workspace
  // sections and toggle the tree/inspector rails; the spatial core (tree |
  // viewport | inspector) is always present, so Insert commands arm the same
  // creation tools exposed in the command bar instead of acting as navigation.
  function runMenuCommand(command: MenuCommandId) {
    if (replacePromptOpenRef.current || projectUnitsDialogOpenRef.current || modelDocumentSaveDialogOpenRef.current || handoffSaveDialogOpenRef.current || userReleaseDialogOpenRef.current || mbfExportDialogOpenRef.current || mbfImportDialogOpenRef.current) return;
    setOpenMenu(null);
    switch (command) {
      case "file.new-local":
        void handleCreateProject();
        break;
      case "file.new-blank":
        requestBlankProject();
        break;
      case "file.open-model":
        void handleOpenModelDocument();
        break;
      case "file.open-local":
        void handleOpenProject();
        break;
      case "file.list-local":
        void handleListProjects();
        break;
      case "file.save-local":
        void handleSaveProject();
        break;
      case "file.save-model-document":
        requestSaveModelDocument();
        break;
      case "file.save-handoff":
        void requestSaveHandoff();
        break;
      case "file.export-mbf":
        void requestExportMbf();
        break;
      case "file.import-mbf":
        requestImportMbf();
        break;
      case "file.save-report-package":
        setActiveSection("report");
        void handleSaveReportPackage();
        break;
      case "file.save-shareable-report-package":
        setActiveSection("report");
        void requestSaveShareableReportPackage();
        break;
      case "edit.undo":
        handleUndoSessionModelEdit();
        break;
      case "edit.redo":
        handleRedoSessionModelEdit();
        break;
      case "view.issues":
        setIssuesDrawerOpen((open) => !open);
        break;
      case "view.close-panels":
        closeShellPage();
        break;
      case "view.tree":
        // The table pane collapses only where it is a drawer (Model view; Both view below 1280 px).
        if (shellNowRef.current.view === "model" || (shellNowRef.current.view === "both" && window.innerWidth < 1280)) toggleWorkspaceRail("tree");
        break;
      case "view.inspector":
        // As the toolbar's Inspector toggle: it acts in Both view only.
        if (shellNowRef.current.view === "both") toggleWorkspaceRail("inspector");
        break;
      case "insert.load":
        handleArmCreationTool("load");
        break;
      case "insert.node":
        handleArmCreationTool("node");
        break;
      case "insert.pipe":
        handleArmCreationTool("pipe");
        break;
      case "insert.support":
        handleArmCreationTool("support");
        break;
      case "insert.component":
        handleArmCreationTool("component");
        break;
      case "analyze.run":
        setActiveSection("solve");
        void handleRun();
        break;
      case "analyze.cancel":
        void handleCancelRun();
        break;
      case "analyze.rule-checks":
        setActiveSection("solve");
        break;
      case "analyze.check-model":
        void handleRunModelChecks();
        break;
      default: {
        const prefix = "view.section.";
        if (command.startsWith(prefix)) {
          const sectionId = command.slice(prefix.length) as WorkspaceSectionId;
          // Choosing the open page again closes it onto the stage underneath;
          // choosing the current stage surface again returns to the model tree, as before.
          setActiveSection((current) => current !== sectionId
            ? sectionId
            : isStageSurface(sectionId) ? null : sectionAfterPageClose(shellNowRef.current.stageSurface));
        } else if (command.startsWith("view.view.")) {
          chooseStageView(command.slice("view.view.".length) as ShellView);
        } else if (command.startsWith("view.stage.")) {
          enterStage(command.slice("view.stage.".length) as ShellStage);
        } else if (command.startsWith("view.theme.")) {
          const theme = command.slice("view.theme.".length) as UiThemePreference;
          setUiPreferences((current) => updateUiPreferences(current, { theme }));
        } else if (command.startsWith("view.density.")) {
          const density = command.slice("view.density.".length) as UiDensityPreference;
          setUiPreferences((current) => updateUiPreferences(current, { density }));
        }
        break;
      }
    }
  }

  const nativeRunPresence = runPresenceFromCells({ result, historicalRun, solveJob, hasQualifiedCurrentResult: currentSolvedResult !== null, numericalHealthHold });
  const nativeResultsEnabled = railStageState("results", nativeRunPresence).enabled;
  const nativeReviewEnabled = railStageState("review", nativeRunPresence).enabled;
  const nativeProjectName = projectSummary?.project_name ?? model?.project.name ?? null;
  useEffect(() => {
    if (!isTauriRuntime()) return;
    void syncNativeShellState({
      projectName: nativeProjectName,
      modelEdited,
      projectBusy,
      stage: shellNow.stage,
      view: stageViewNow,
      theme: uiPreferences.theme,
      density: uiPreferences.density,
      resultsStageEnabled: nativeResultsEnabled,
      reviewStageEnabled: nativeReviewEnabled,
      inspectorOpen: stageViewNow === "model" || (stageViewNow === "both" && !inspectorCollapsed),
      canUndo: undoStack.length > 0 && !operationBusy,
      canRedo: redoStack.length > 0 && !operationBusy,
      canRun: !running,
      canCancel: running
    }).catch((error: unknown) => console.warn("Native shell state sync failed", error));
  }, [Boolean(model), nativeProjectName, modelEdited, projectBusy, shellNow.stage, stageViewNow, uiPreferences.theme, uiPreferences.density,
    nativeResultsEnabled, nativeReviewEnabled, inspectorCollapsed, undoStack.length, redoStack.length, operationBusy, running]);

  // Latest-closure ref so native menu events (registered once) always dispatch
  // against current state rather than the first render. The Rust menu handler
  // injects this DOM event directly into the main webview; this avoids relying
  // on a frontend Tauri event subscription that is not available in the
  // packaged capability set.
  const runMenuCommandRef = useRef(runMenuCommand);
  runMenuCommandRef.current = runMenuCommand;
  useEffect(() => {
    const handleNativeMenuCommand = (event: Event) => {
      if (
        !(event instanceof CustomEvent) ||
        typeof event.detail !== "string" ||
        !isMenuCommandId(event.detail)
      ) {
        return;
      }
      runMenuCommandRef.current(event.detail);
    };
    window.addEventListener("openpipestress-native-menu-command", handleNativeMenuCommand);
    return () => {
      window.removeEventListener("openpipestress-native-menu-command", handleNativeMenuCommand);
    };
  }, []);

  // W-17 (HF-08; Codex r1): a window close or quit. The native host holds
  // every one and asks here (`src-tauri/src/close_guard.rs`); it never decides
  // from the synced dirty flag. Each attempt is acknowledged first, and the
  // user is asked only once the host accepted it: an accepted attempt has no
  // deadline, and a refused or failed one means the host closes on its own
  // deadline, so nothing is shown on a closing window. Then, for a new request:
  // - a dialog or prompt holds the window: nothing closes (the modal rule);
  //   the status line says to finish or cancel it first;
  // - a project operation is running: the user chooses between waiting and
  //   quitting without saving (never silently);
  // - otherwise the unsaved-changes prompt asks while the model has edits, and
  //   the request goes ahead at once without them.
  // A repeat while a request is being decided asks nothing more while a prompt
  // is showing; while the save chosen for it is still running, it offers the
  // same explicit choice. In the browser preview, the page's unload prompt
  // guards a reload or tab close.
  const nativeCloseFlow = useRef<number | null>(null);
  async function handleNativeCloseRequest({ requestId, attempt, kind }: NativeCloseRequest) {
    let accepted = false;
    try {
      accepted = await acknowledgeNativeCloseRequest(requestId, attempt);
    } catch (error: unknown) {
      console.warn("Close request acknowledgement failed", error);
    }
    if (!accepted) return;
    const refused = kind === "quit" ? "Not quit" : "Window not closed";
    const verb = kind === "quit" ? "quit" : "close the window";
    const answer = (proceed: boolean) =>
      resolveNativeCloseRequest(requestId, proceed).catch((error: unknown) => console.warn("Close request answer failed", error));
    // Any dialog or prompt holding the window, read after the busy prompt has
    // released its own hold: a dialog that opened behind it (a replace prompt
    // after a refused save) must be decided first (Codex r2 P2).
    const dialogOpen = () => replacePromptOpenRef.current || projectUnitsDialogOpenRef.current || modelDocumentSaveDialogOpenRef.current || handoffSaveDialogOpenRef.current || userReleaseDialogOpenRef.current || mbfExportDialogOpenRef.current || mbfImportDialogOpenRef.current;
    // DEL-07-11 REQ-011 (Agent 0), the one rule for every quit or close that did not go ahead: it begins a command of its
    // own (`beginCommand`) only when no command is in progress. While one is (its project operation runs, or a dialog or
    // prompt of its own is open: a save's Replace prompt, Save Model Document's, an export's), the refusal is published
    // under that command's ownership (`currentOwner`, issued by that command's begin), so that the running open, create or
    // save still adopts what it reads or writes (it reads the request to decide whether to adopt). The refusal is then a
    // statement of that command, and as every statement it STAYS through that command's later progress, done or cancel,
    // until its own Close or the next command's begin (Agent 0's second invariant; reader C): the command's outcome goes
    // to the status beside the name, never over the statement. An owner issued in an earlier project session (History's
    // Open State starts a new session without a begin) is never returned as current: the refusal then begins its own,
    // by the same rule (Agent 0, round three, reader E 2).
    const commandInProgress = () => projectOperationOwner.current !== null || dialogOpen();
    const liveOwner = () => {
      const owner = currentOwner.current;
      return owner && owner.generation === projectSessionGenerationRef.current ? owner : null;
    };
    const refusalOwnership = () => (commandInProgress() ? liveOwner() : null) ?? beginCommand();
    // A refusal published while a dialog or prompt is open is held by it (Agent 0): kept apart from the begins made inside
    // it (each Export MBF attempt), and shown when it closes, however it closes.
    const refuse = (operation: ProjectOperation, outcome: ProjectOutcome) => {
      publish(refusalOwnership(), operation, outcome);
      if (dialogOpen()) holdProjectStatement();
    };
    const keptForDialog = () => {
      refuse(kind === "quit" ? "quit_dialog_open" : "close_dialog_open", ownNotDone(`${refused}: a dialog is open. Finish or cancel it first; nothing was closed.`));
    };
    if (nativeCloseFlow.current === requestId) {
      if (replacePromptOpenRef.current) return;
      const choice = await confirmQuitWhileBusy(chosenSaveQuitRequest(verb));
      if (choice !== "quit" || nativeCloseFlow.current !== requestId) return;
      if (dialogOpen()) {
        keptForDialog();
        return;
      }
      nativeCloseFlow.current = null;
      await answer(true);
      return;
    }
    if (nativeCloseFlow.current !== null) {
      await answer(false);
      return;
    }
    nativeCloseFlow.current = requestId;
    let proceed = false;
    try {
      if (dialogOpen()) {
        keptForDialog();
      } else if (projectOperationOwner.current !== null) {
        // (b) The question is in words of what is running now, and closes as Keep waiting when it ends.
        const ended = () => { if (nativeCloseFlow.current === requestId) dismissQuitWhileBusy(); };
        projectOperationEnded.current.add(ended);
        let choice: QuitWhileBusyChoice = "wait";
        try {
          choice = await confirmQuitWhileBusy(projectOperationQuitRequest(projectOperationKind.current, verb, workInHand().waiting));
          proceed = choice === "quit";
        } finally {
          projectOperationEnded.current.delete(ended);
        }
        if (proceed && dialogOpen()) {
          proceed = false;
          keptForDialog();
        } else if (!proceed && projectOperationOwner.current !== null) {
          // DEL-07-11 REQ-011: the person's Keep waiting, while the operation runs, is cancelled, under the running
          // operation's ownership (`refusalOwnership`). A question the window dismissed while the operation runs (its own
          // Replace prompt took the window; the person chose nothing) says nothing: the later prompt's outcome is what is said.
          if (choice === "wait") publish(refusalOwnership(), kind === "quit" ? "quit_kept_waiting" : "close_kept_waiting", cancelled(`${refused}: the project operation is still running; nothing was closed.`));
        } else if (!proceed) {
          // A question closed because the operation ended (or answered as it ended) is not done, and starts afresh.
          refuse(kind === "quit" ? "quit_kept_waiting" : "close_kept_waiting", ownNotDone(`${refused}: the project operation ended; nothing was closed. ${kind === "quit" ? "Quit" : "Close the window"} again to be asked about what is at stake.`));
        }
      } else if (workInHand().handOver) {
        // Rule 2: a change still being added to the review queue makes the session busy. The question
        // closes as Keep waiting once the hand-over ends, whether the queue took the change or it was
        // refused or failed, so the message says only that it ended; asking again asks about what is at stake.
        void handOvers.current.idle().then(() => { if (nativeCloseFlow.current === requestId) dismissQuitWhileBusy(); });
        const choice = await confirmQuitWhileBusy(handOverQuitRequest(verb));
        proceed = choice === "quit";
        if (proceed && dialogOpen()) {
          proceed = false;
          keptForDialog();
        } else if (!proceed && workInHand().handOver) {
          // As above; a dismissal says nothing.
          if (choice === "wait") publish(refusalOwnership(), kind === "quit" ? "quit_kept_waiting" : "close_kept_waiting", cancelled(`${refused}: a change is still being added to the review queue or applied to the working model; nothing was closed.`));
        } else if (!proceed) {
          refuse(kind === "quit" ? "quit_kept_waiting" : "close_kept_waiting", ownNotDone(`${refused}: the change is no longer being added to the review queue or applied to the working model; nothing was closed. ${kind === "quit" ? "Quit" : "Close the window"} again to be asked about what is at stake.`));
        }
      } else {
        // No command is in progress: the quit or close is a command of its own, begun here; its guard's Save first continues it.
        const quitting = beginCommand();
        guardedCommand.current = quitting;
        const { outcome, detail, opened, held, written, copy } = await confirmReplacingEdits(kind === "quit"
          ? { action: "Quitting SWBPIPE", verb: "quit", consequence: "Quitting SWBPIPE closes the working model." }
          : { action: "Closing the window", verb: "close it", consequence: "Closing the window quits SWBPIPE and closes the working model." })
          .finally(() => { guardedCommand.current = null; });
        proceed = outcome === "proceed";
        if (outcome !== "proceed") {
          sayRefusal(quitting, kind === "quit" ? "quit_kept_edits" : "close_kept_edits", refused, { outcome, detail, held, opened, written, copy }, kind === "quit" ? "quit" : "close");
        }
      }
    } finally {
      if (nativeCloseFlow.current === requestId) {
        nativeCloseFlow.current = null;
        dismissQuitWhileBusy();
        await answer(proceed);
      }
    }
  }
  const nativeCloseRequestRef = useRef(handleNativeCloseRequest);
  nativeCloseRequestRef.current = handleNativeCloseRequest;
  useEffect(() => {
    const onCloseRequest = (event: Event) => {
      const request = event instanceof CustomEvent ? nativeCloseRequestFrom(event.detail) : null;
      if (request) void nativeCloseRequestRef.current(request);
    };
    const onBeforeUnload = (event: BeforeUnloadEvent) => {
      // The browser preview's project store is the page itself: while it holds a project saved
      // in this page, a reload would discard that only copy, so the page asks as for unsaved work.
      // Work in hand asks too, a change on its way into the queue included (rule 2; `replacingNeedsConfirmation` reads it).
      if (isTauriRuntime() || !(replacingNeedsConfirmation() || browserPreviewStoreHoldsProjects())) return;
      event.preventDefault();
      event.returnValue = "";
    };
    window.addEventListener(NATIVE_CLOSE_REQUEST_DOM_EVENT, onCloseRequest);
    window.addEventListener("beforeunload", onBeforeUnload);
    return () => {
      window.removeEventListener(NATIVE_CLOSE_REQUEST_DOM_EVENT, onCloseRequest);
      window.removeEventListener("beforeunload", onBeforeUnload);
    };
  }, []);

  // Bubble after local React handlers so drawers and the palette can consume
  // Escape, including when the unconsumed key originates outside the shell.
  useEffect(() => {
    function handleWorkspaceEscape(event: KeyboardEvent) {
      const shell = workspaceShellRef.current;
      if (!shell || event.key !== "Escape" || event.defaultPrevented) return;
      // Inspect the DOM home, including portalled routing controls, after child
      // controls have had their cancellation opportunity. Model stays docked.
      const target = event.target instanceof Node ? event.target : document.activeElement;
      const inspector = document.getElementById("shell-inspector");
      const surfaces = shell.querySelector(".shell-surfaces");
      if (shellNowRef.current.view === "both" && !shellNowRef.current.location.page &&
          target && inspector?.contains(target) && surfaces && !surfaces.classList.contains("inspector-collapsed")) {
        event.preventDefault();
        runMenuCommandRef.current("view.inspector");
        inspectorToggleRef.current?.focus();
        return;
      }
      viewportViewCommandRef.current?.({ type: "cancel-box-selection" });
      setOpenMenu(null);
      setArmedCreationTool(null);
      // ⎋ accelerates the open page's close control. It never leaves a stage.
      setActiveSection((current) => isStageSurface(current) ? current : sectionAfterPageClose(shellNowRef.current.stageSurface));
      setIssuesDrawerOpen(false);
      shell.querySelector<HTMLButtonElement>('[data-testid="workspace-select"]')?.focus();
    }
    window.addEventListener("keydown", handleWorkspaceEscape);
    return () => window.removeEventListener("keydown", handleWorkspaceEscape);
  }, []);

  // The shell's two splitters: the Both view's split (the table pane's share of
  // the surface) and the Model view's table drawer. Both are presentation
  // preferences; neither touches the model.
  function handleWorkspaceSplitterKeyDown(
    event: React.KeyboardEvent<HTMLButtonElement>,
    target: "both" | "drawer"
  ) {
    if (target === "both") {
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
      event.preventDefault();
      const delta = event.key === "ArrowLeft" ? -2 : 2;
      setUiPreferences((current) => updateUiPreferences(current, { bothSplitPct: current.bothSplitPct + delta }));
      return;
    }
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
    event.preventDefault();
    const delta = event.key === "ArrowUp" ? 16 : -16;
    setUiPreferences((current) => updateUiPreferences(current, { tableDrawerPx: current.tableDrawerPx + delta }));
  }

  function beginWorkspaceResize(
    event: React.PointerEvent<HTMLButtonElement>,
    target: "both" | "drawer"
  ) {
    event.preventDefault();
    activeResizeCleanupRef.current?.();
    const startX = event.clientX;
    const startY = event.clientY;
    const initial = uiPreferences;
    const surfaceWidth = workspaceBudgetRef.current?.getBoundingClientRect().width ?? 0;
    const move = (pointer: PointerEvent) => {
      const patch = target === "both"
        ? (surfaceWidth > 0 ? { bothSplitPct: initial.bothSplitPct + ((pointer.clientX - startX) / surfaceWidth) * 100 } : {})
        : { tableDrawerPx: initial.tableDrawerPx + startY - pointer.clientY };
      setUiPreferences((current) => updateUiPreferences(current, patch));
    };
    const finish = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", finish);
      window.removeEventListener("pointercancel", finish);
      if (activeResizeCleanupRef.current === finish) activeResizeCleanupRef.current = null;
    };
    activeResizeCleanupRef.current = finish;
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", finish);
    window.addEventListener("pointercancel", finish);
  }

  function handleNarrowDrawerKeyDown(
    event: React.KeyboardEvent<HTMLDivElement>,
    side: "tree" | "inspector"
  ) {
    if (event.defaultPrevented) return;
    if (side === "inspector" && event.key === "Escape" && shellNowRef.current.view !== "both") return;
    if (window.innerWidth >= 1280 || (side === "tree" ? treeCollapsed : inspectorCollapsed)) return;
    const pane = event.currentTarget;
    if (event.key === "Escape") {
      event.preventDefault();
      if (side === "inspector") routingInspectorRestore.current = null;
      closeWorkspaceRail(side, true);
      return;
    }
    if (event.key !== "Tab") return;
    const focusable = [...pane.querySelectorAll<HTMLElement>(
      'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [href], [tabindex]:not([tabindex="-1"])'
    )].filter((element) => !element.hidden && !element.closest("[hidden]"));
    if (focusable.length === 0) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }

  function closeWorkspaceRail(side: "tree" | "inspector", restoreFocus = false) {
    const toggle = side === "tree" ? treeToggleRef.current : inspectorToggleRef.current;
    const focused = document.activeElement;
    const pane = side === "tree" ? toggle?.closest(".workspace-pane") : document.getElementById("shell-inspector");
    // Move focus to the persistent opener only when the closing drawer owns
    // focus. A viewport command that closes an overlapping drawer keeps focus
    // on its already-visible initiating control.
    if (restoreFocus || (focused instanceof HTMLElement && pane?.contains(focused))) toggle?.focus();
    if (side === "tree") setTreeCollapsed(true);
    else setInspectorCollapsed(true);
  }

  function exposeViewportForNarrowInteraction(
    _interaction: ViewportExposureInteraction | `authoring-${CreationTool}`
  ) {
    if (window.innerWidth >= 1280) return;
    // Below 1280 px the table drawer is in flow and the inspector slides over
    // the canvas. Mounted children and drafts remain alive as exposure changes.
    // A page over the stage closes onto it; the stage itself is never left.
    closeWorkspaceRail("tree");
    closeWorkspaceRail("inspector");
    closeShellPage();
  }

  function openWorkspaceRail(side: "tree" | "inspector") {
    // Explicit navigation into a property editor supersedes routing's temporary
    // borrowing; its destination must stay open and retain the requested focus.
    if (side === "inspector" && routingPanelActive) routingInspectorRestore.current = null;
    const openingToggle = side === "tree" ? treeToggleRef.current : inspectorToggleRef.current;
    const invokedFromToggle = document.activeElement === openingToggle;
    if (window.innerWidth < 1280) {
      if (side === "tree" && !inspectorCollapsed) closeWorkspaceRail("inspector");
      if (side === "inspector" && !treeCollapsed) closeWorkspaceRail("tree");
      // A page would cover the pane being opened; close it onto its stage,
      // retaining its mounted draft state.
      closeShellPage();
    }
    if (side === "tree") setTreeCollapsed(false);
    else setInspectorCollapsed(false);
    if (invokedFromToggle) openingToggle?.focus();
  }

  function toggleWorkspaceRail(side: "tree" | "inspector") {
    if (side === "inspector" && routingPanelActive) routingInspectorRestore.current = null;
    const collapsed = side === "tree" ? treeCollapsed : inspectorCollapsed;
    if (collapsed) openWorkspaceRail(side);
    else closeWorkspaceRail(side);
  }

  // --- The shell's presentation handlers (slice B3). Each one writes chrome
  // cells only; `setActiveSection` stays the one navigation primitive.

  /** The toolbar's view switch, the View menu and ⌘1 ⌘2 ⌘3: the current stage's view. */
  function chooseStageView(view: ShellView) {
    const stage = shellNowRef.current.location.stage;
    setStageViewMemory((memory) => rememberStageView(memory, stage, view));
  }

  /** The rail and the View menu: enter a stage, unless the rail disables it. */
  function enterStage(stage: ShellStage) {
    if (!railStageState(stage, runPresenceFromCells({ result, historicalRun, solveJob, hasQualifiedCurrentResult: currentSolvedResult !== null, numericalHealthHold })).enabled) return;
    setActiveSection(sectionForStage(stage, shellNowRef.current.stageSurface));
  }

  function rememberShellFocus(event: React.SyntheticEvent<HTMLElement>) {
    if (shellNowRef.current.location.page || !(event.target instanceof Element)) return;
    const target = event.target.closest<HTMLElement>("button, a[href], input, select, textarea, [tabindex], [contenteditable]");
    if (target) pageReturnFocusRef.current = target;
  }

  /** A page's close control (⎋ accelerates it): back to the stage surface it was opened over. */
  function closeShellPage() {
    setActiveSection((current) => isStageSurface(current) ? current : sectionAfterPageClose(shellNowRef.current.stageSurface));
  }

  /**
   * A command that needs the canvas or the inspector is about to return to the
   * Model stage: if that stage was left in Table view, show it in Both view.
   */
  function revealModelStageCanvas() {
    setStageViewMemory((memory) => viewForStage(memory, "model") === "table" ? rememberStageView(memory, "model", "both") : memory);
  }

  // ⌘1 ⌘2 ⌘3 accelerate the view switch, ⌘I the Inspector toggle, and
  // ⌘Z / ⇧⌘Z the same model history handlers as the toolbar and menu.
  // Each key does what its visible control does, and nothing when that control is disabled.
  const shellKeyHandlers = {
    chooseStageView, toggleWorkspaceRail,
    canUndo: undoStack.length > 0 && !operationBusy,
    canRedo: redoStack.length > 0 && !operationBusy
  };
  const shellKeyHandlersRef = useRef(shellKeyHandlers);
  shellKeyHandlersRef.current = shellKeyHandlers;
  useEffect(() => {
    function handleShellAccelerator(event: KeyboardEvent) {
      if (replacePromptOpenRef.current || projectUnitsDialogOpenRef.current || modelDocumentSaveDialogOpenRef.current || handoffSaveDialogOpenRef.current || userReleaseDialogOpenRef.current || mbfExportDialogOpenRef.current || mbfImportDialogOpenRef.current) return;
      if ((!event.metaKey && !event.ctrlKey) || event.altKey || event.defaultPrevented) return;
      const key = event.key.toLowerCase();
      // ⇧⌘M runs the model checks (Analyze → Check Model). AppKit owns it in the
      // native runtime, where the menu item carries the same accelerator.
      if (key === "m" && event.shiftKey && !isTauriRuntime()) {
        event.preventDefault();
        runMenuCommandRef.current("analyze.check-model");
        return;
      }
      // ⌘S is File › Save Local Project. AppKit owns it in the native runtime,
      // where the menu item carries the same accelerator; either way it waits
      // while a modal holds the window (above, and runMenuCommand).
      if (key === "s" && !event.shiftKey) {
        if (isTauriRuntime()) return;
        event.preventDefault();
        runMenuCommandRef.current("file.save-local");
        return;
      }
      if (key === "z") {
        const target = event.target instanceof HTMLElement ? event.target : document.activeElement;
        if (target instanceof HTMLElement && (target.isContentEditable || target.closest('input, textarea, [contenteditable="true"], [contenteditable=""]'))) return;
        const handlers = shellKeyHandlersRef.current;
        if (event.shiftKey ? handlers.canRedo : handlers.canUndo) {
          event.preventDefault();
          runMenuCommandRef.current(event.shiftKey ? "edit.redo" : "edit.undo");
        }
        return;
      }
      // AppKit owns the remaining shell keys. History stays in the webview in
      // both runtimes so editable controls retain their normal text undo.
      if (isTauriRuntime() || event.shiftKey) return;
      const now = shellNowRef.current;
      if (key === "1" || key === "2" || key === "3") {
        const view = SHELL_VIEWS[Number(key) - 1];
        event.preventDefault();
        if (SHELL_STAGES.includes(now.location.stage) && (now.location.stage !== "review" || view === "table")) {
          shellKeyHandlersRef.current.chooseStageView(view);
        }
      } else if (key === "i") {
        event.preventDefault();
        if (now.view === "both") shellKeyHandlersRef.current.toggleWorkspaceRail("inspector");
      }
    }
    window.addEventListener("keydown", handleShellAccelerator);
    return () => window.removeEventListener("keydown", handleShellAccelerator);
  }, []);

  /** W-12 S1 Open State: the saved state's snapshot becomes the working model of
   * the same stored project, as an open does. It starts a new project session:
   * the undo and redo history is cleared, so undo never walks back into the
   * model the session held before; results, queued operations and the review
   * context go with it. The stored base is unchanged (the session is still that
   * stored project), and the saved basis is the state's model hash, so the
   * first edit makes a new, edited working model. */
  function adoptStateSnapshot(opened: ModelStateRead, snapshotHash: ModelHashEvidence, binding: ProjectBinding): Promise<string> {
    ruleRevisionGate.current.invalidate();
    setModelHashIntegrity(null);
    setProjectEnvelopeHashIntegrity(null);
    // Issue 519: the notice carried below is only one of the session generation being replaced.
    const priorGeneration = projectSessionGenerationRef.current;
    advanceProjectSession(opened.model.project.id);
    commitModel(opened.model);
    savedBasisSequence.current += 1;
    setSavedModelBasis({ generation: projectSessionGenerationRef.current, revision: uiModelRevisionRef.current, hash: snapshotHash.value, source: "open" });
    setSelection(defaultSelection(opened.model));
    setUndoStack([]);
    sessionEvents.emit({ type: "history-reset", projectId: opened.model.project.id });
    setRedoStack([]);
    setAppliedOperations([]);
    withdrawBatchRegistrations();
    setQueuedBatches([]);
    setBatchOutcomes({});
    setBatchReceipts([]);
    setBatchMessage(null);
    setOperationOutcomes({});
    setOperationMessage(null);
    setHistoricalRun(null);
    setResult(null);
    setAnalysisRun(null);
    setInputManifest(null);
    setRuleCheckAggregate(null);
    setProposal(null);
    setRetainedReviewContext([]);
    setEditorIntents([]);
    setSelectedReviewTarget(null);
    setSolveJob(initialSolveJob());
    setModelDocumentVersion(opened.model_document_version ?? null);
    // The session is the state's project. Its stored base is one this session
    // saw for that project, never one read afresh from the store (that would
    // hide another window's save from the stale-window check):
    // - the base the session holds now, when it is that project's (no save, or
    //   the guard's Save first saved it in place);
    // - otherwise the base captured before the guard, when that was the
    //   project's (the guard's Save first went to "Save as a new project");
    // - otherwise none: the session never saw a stored revision of it, so a
    //   save of it asks, as an opened model document's does.
    const stateProject = opened.model.project.id;
    // Issue 519: the open project's stored proposal that was not admitted goes with the base. The
    // session is still that stored project, so a save of it keeps the stored proposal; it is bound to
    // the new session generation. Where the session has no base of that project, it is not carried.
    let unadmitted = unadmittedStoredProposal.current;
    if (storedBaseRef.current?.projectId !== stateProject) {
      const bound = binding.base?.projectId === stateProject;
      storedBaseRef.current = bound ? binding.base : null;
      setProjectSummary(bound ? binding.summary : null);
      setProjectEnvelopeHash(bound ? binding.envelopeHash : null);
      unadmitted = bound ? binding.unadmittedProposal ?? null : null;
    }
    unadmittedStoredProposal.current = unadmitted !== null && unadmitted.projectId === stateProject && unadmitted.generation === priorGeneration
      && storedBaseRef.current?.projectId === stateProject
      ? { ...unadmitted, generation: projectSessionGenerationRef.current }
      : null;
    return libraryReferenceWarnings(opened.model);
  }

  function captureProjectBinding(): ProjectBinding {
    return { base: storedBaseRef.current, summary: projectSummary, envelopeHash: projectEnvelopeHash, unadmittedProposal: unadmittedStoredProposal.current };
  }

  /** Save Local Project's flow, reporting whether a save landed (the
   * unsaved-changes guard's "Save first"). */
  /** Another project operation, or any project prompt, owns the session. The
   * model-replacing commands, Open State and Save Model State start nothing then. */
  function projectSessionBusy(): boolean {
    return projectOperationOwner.current !== null || replacePromptOpenRef.current || projectUnitsDialogOpenRef.current
      || modelDocumentSaveDialogOpenRef.current || handoffSaveDialogOpenRef.current || userReleaseDialogOpenRef.current || mbfExportDialogOpenRef.current || mbfImportDialogOpenRef.current;
  }

  /** `begun`: the command whose save-first this is, which the save continues. */
  async function saveLocalProjectFirst(progressSaid = false, begun: StatusOwner | null = null): Promise<LandedProjectSave | null> {
    projectSaveLanded.current = null;
    // Cleared here as well as at the save's start: a save that returns before it starts (no model, the session busy)
    // never leaves an earlier save's outcome to be read as this one's.
    projectSaveSaid.current = null;
    await saveProject(null, null, progressSaid, begun);
    return projectSaveLanded.current;
  }

  const { unsavedChangesPrompt, replacingNeedsConfirmation, confirmReplacingEdits, enteredSince, workInHand, heldSettled, quitWhileBusyPrompt, confirmQuitWhileBusy, dismissQuitWhileBusy } = useUnsavedChangesGuard({
    modelEditedRef, holdModal, projectSessionBusy, saveLocalProject: async (stake) => saveContinuation(stake, await saveLocalProjectFirst(false, guardedCommand.current)), unappliedWork, captureStake,
    handOverInProgress: () => handOvers.current.active(),
    submissionWaiting: () => handOvers.current.waiting() > 0,
    heldTickets: () => handOvers.current.waitingTickets(),
    settleHeld: (tickets) => handOvers.current.settled(tickets),
    holdGate: () => {
      decidingRef.current += 1;
      let released = false;
      return () => { if (released) return; released = true; decidingRef.current -= 1; handOvers.current.gateChanged(); };
    }
  });
  /** A change on its way into the review queue, read through the one predicate (repair a). */
  const workOnItsWay = () => { const work = workInHand(); return work.handOver || work.waiting; };
  // The gate's conditions are read again after every render (a question closed, a dialog closed).
  useEffect(() => { handOvers.current.gateChanged(); });
  // The toolbar's note: the short form of whatever the prompt would ask about now (other than the
  // model's edits, which its "Edited" says), with the full sentences as its title and accessible text;
  // one source with the prompt. Computed when the toolbar renders, which it also does when the run
  // sheet's open editor changes (`subscribeEnteredWork`). A batch the rename withdrew is said while
  // its withdrawn entry is on screen. `cannotSave`: the window can no longer save, so the full text takes the prompt's
  // sentences for that state, and the withdrawn sentence names no preparing again (DEL-07-07, PR 689 round two).
  function atStakeNote(cannotSave = false): { short: string; full: string } | null {
    const work = unappliedWork();
    const withdrawn = queuedBatchesLive.current.filter((entry) => entry.retired === RENAME_WITHDRAWN_NOTICE).map((entry) => entry.batch.batch_id);
    const short = [atStakeShort(work), withdrawn.length ? `${withdrawn.length} batch${withdrawn.length === 1 ? "" : "es"} withdrawn` : ""].filter(Boolean).join(" · ");
    if (!short) return null;
    // No question is open: the toolbar's text names no Cancel (b).
    return { short, full: [...atStakeSentences(work, false, cannotSave), withdrawnSentence(withdrawn, cannotSave)].filter(Boolean).join(" ") };
  }
  const subscribeEnteredWork = (listener: () => void) => runSheetSubscribeRef.current(listener);
  const storedRunNotOpened = unopenedRunSummary !== null && unopenedRunSummary === projectSummary;
  /** DEL-07-11 REQ-011: the Results item pressed while the stored run is withheld says the sentence again, as the
   * band's notice, beside any statement (which it never removes). The project line said it at the open. */
  const showWithheldRun = () => {
    if (storedRunNotOpened && withheldRunSentence.current) publishProjectNotice(withheldRunSentence.current, withheldRunSaid.current ?? noticeFromService(withheldRunSentence.current), null, "withheld-run", false);
  };
  /** DEL-07-11 REQ-011: the band's notice while it is still true (`standingNotice`): a notice about a write whatever
   * session followed; one about a fact of its session only in it; the withheld run's only while the run is withheld. */
  // DEL-07-11 REQ-011 (Agent 0, the wording piece's first defect): the withheld run's notice is said on the Results item's
  // own condition: while the run is withheld AND the session holds no result of its own (a completed solve's, or a
  // reopened run's). Once a result is held, a save in place is no longer refused, so the notice would say what is false.
  const withheldRunStands = storedRunNotOpened && result === null && historicalRun === null;
  const projectNotice = standingNotice(projectStatus, projectSessionGeneration, withheldRunStands, modelEdited);

  // D5 slice 2: the autosave timer, its settings and status line, and the
  // recovery offer, whose Open runs the guard and adopts the record as Open
  // Model Document adopts a file.
  const autosave = useAutosave({
    native: isTauriRuntime(),
    modelEditedRef,
    saveBasisRef: modelDocumentSaveBasisRef,
    sessionGeneration: projectSessionGeneration,
    currentSessionGeneration: () => projectSessionGenerationRef.current,
    projectSessionBusy,
    holdModal,
    workingModel: () => currentModel.current ? { name: currentModel.current.project.name, edited: modelEditedRef.current, unapplied: unappliedWorkPhrase(unappliedWork()) } : null,
    openAutosave: (fileName, writtenAt) => handleOpenModelDocument(openAutosaveSource(fileName, writtenAt)),
    // DEL-02-05 REQ-035 under DEL-07-11 REQ-011: told as a notice where its line did not stand or its save no longer
    // stands as the status. Read once the project operation in progress has ended, so that the save that wrote it has
    // said its outcome (a backup can finish before its save's done is published). Whatever project session it returns
    // in, or the operation it waited on opened, it is told: a notice about a write is not ended by the session's change,
    // and its sentence names its project (Agent 0, round three, reader E 4, and repair 4).
    lateBackup: (line, said, of, lineStood) => {
      const tell = () => publishLateBackup(line, said, of, lineStood);
      if (projectOperationOwner.current === null) { tell(); return; }
      const ended = () => { projectOperationEnded.current.delete(ended); tell(); };
      projectOperationEnded.current.add(ended);
    }
  });

  const history = useModelStateHistory({
    model, currentModel, projectSessionGeneration, projectSessionGenerationRef, storedBaseRef,
    confirmReplacingEdits, enteredSince, heldSettled, keptWork: () => ({ edited: modelEditedRef.current, unapplied: unappliedWork() }), guardOutcome: guardOutcomeOf, afterRender,
    acquireProjectOperation, releaseProjectOperation,
    saveLocalProject: saveLocalProjectFirst, captureProjectBinding, adoptStateSnapshot, projectSessionBusy,
    requestStoredDocumentExport,
    runSlot: { result, analysisRun, inputManifest, restored: historicalRun?.designation === "historical_saved_run", loadFull: (target) => loadC2Full(target, { record: true }), nativeRequest: nativePersistenceRequestFor }
  });

  // Pure registration over the actual owner; no native owner/timer/process is
  // created until a later explicit panel action requests start/configuration.
  const agentOwnerRef = useRef<import("../../services/embeddedAgentSession").WorkspaceExecution | null>(null);
  // Each agent proposal's hand-over, keyed by the proposal's context object (C1's explicit nesting).
  const agentHandOvers = useRef(new WeakMap<object, HandOverToken>());
  agentOwnerRef.current = {
    // The hash is published only for the model revision it was computed for, read live from
    // the owner so a closure from an earlier render cannot pair an older hash with a newer
    // model. (Comparing uiModelRevision with modelRevision.current mixed two counters that
    // advance on different events; the [model] layout effect also advances the second, so
    // they differ from the first load on and the agent could never start.)
    snapshot: () => ({ model: currentModel.current, hash: currentHashOwned && modelHashOwner.current?.modelRevision === modelRevision.current && projectSessionGeneration === projectSessionGenerationRef.current ? modelHash : null,
      revision: modelRevision.current, generation: projectSessionGenerationRef.current,
      result: currentSolvedResultRef.current, standing: { eligible: numericallyEligible, health: numericalHealth, integrityBound } }),
    // The proposal's own hand-over, named by its context object (begun from submission, `BeginHandOver`).
    register: (batch, context) => registerOperationBatch(batch, { agentContext: context, within: agentHandOvers.current.get(context) ?? null }),
    proposal: (key) => agentProposalStandingRef.current.get(key) ?? null,
    solve: (mode) => handleRunWithAgentReceipt(mode ?? solverMode, mode !== undefined),
    withdraw: key => {
      const standing=agentProposalStandingRef.current.get(key);
      const registration=batchRegistrations.current.get(key);
      if(!registration || standing?.status!=="pending_review" || agentApplyingRef.current.has(key))return;
      batchRegistrations.current.delete(key);
      setQueuedBatches(current=>current.filter(entry=>entry.key!==key));
      sessionEvents.emit({type:"withdrawn",batchId:registration.entry.batch.batch_id,key});
    }
  };
  const agentSessionRef = useRef<EmbeddedAgentSession | null>(null);
  if (!agentSessionRef.current) agentSessionRef.current = new EmbeddedAgentSession({
    snapshot: () => agentOwnerRef.current!.snapshot(), register: (batch, context) => agentOwnerRef.current!.register(batch, context),
    proposal: (key) => agentOwnerRef.current!.proposal(key), solve: (mode) => agentOwnerRef.current!.solve(mode), withdraw: key => agentOwnerRef.current!.withdraw(key)
  }, undefined, async (context) => {
    const token = await handOvers.current.begin();
    agentHandOvers.current.set(context, token);
    return token;
  });
  useEffect(() => () => { void agentSessionRef.current?.close(); }, []);

  return {
    agent: agentSessionRef.current,
    // DEL-16-03, Commit: the binder of the desktop's editors. Only the application root takes it, and it is stripped
    // from what the context provider is given; this slice binds no editor to it. No editor is bound to this until the
    // first wiring slice's independent readers have cleared the round 3 repairs to the binding and the Undo and Redo
    // repair (issue 575) is on main.
    editorBinding: editorBinding.current!,
    model: {
      model,
      knowledge,
      modelHash,
      modelAssignment,
      activeModelIndex,
      projectSessionGeneration,
      uiModelRevision,
      modelRevision
    },
    selection: {
      selection,
      orderedSelection,
      orderedSelectionRef,
      hiddenEntityKeys, setHiddenEntityKeys,
      isolationSelectionKeys, setIsolationSelectionKeys,
      effectiveHiddenKeys: viewportVisibility.hiddenKeys,
      dimmedKeys: viewportVisibility.dimmedKeys,
      hiddenCount: viewportVisibility.hiddenCount,
      isolationActive: viewportVisibility.isolationActive,
      handleClearVisibility,
      selectedPipeRefs,
      treePublication,
      handleTreePublication,
      commitSelectionState,
      handleSelectEntity,
      handleBoxSelection
    },
    results: {
      /** DEL-08-01 REQ-022: the report source sequence (its owner and latest number) and the
       * session's report output outcomes (their owner and current entries). */
      reportSource: reportSource.owner,
      reportSourceSequence: reportSource.sequence,
      reportOutputs: reportOutputs.owner,
      /** DEL-08-01 REQ-022 (F1): the library-reference findings publication the report captures. */
      libraryRefFindingsState,
      reportOutputEntries: reportOutputs.entries,
      result,
      currentSolvedResult,
      renderableSolvedResult,
      numericallyEligible,
      numericalHealth,
      numericalHealthHold,
      historicalRun,
      analysisRun,
      inputManifest,
      ruleCheckAggregate,
      ruleCheckReportRun,
      ruleCheckRunBasis,
      dormantOutputBasis,
      comparison,
      comparisonUnavailable,
      packagedWithinRun,
      withinRun,
      droppedWithinRunBases,
      heldWithinRunSelection,
      withinRunDisabledReason,
      handleSelectWithinRunBases,
      proposal,
      selectedReviewTarget,
      solveJob,
      solveProof,
      running,
      /** The Solve command's gate as it reads now (`readSolveGate`). */
      solveGate,
      solverMode, setSolverMode,
      reportComposition, setReportComposition: handleReportCompositionChange,
      reportPackagePrivateIntent, setReportPackagePrivateIntent,
      reportPackageBusy,
      reportPackageRedaction,
      reportPackageRoute: shownReportPackageRoute,
      handleRun,
      /** A Solve request with the gate's outcome and the solve's receipt (`SolveRequestOutcome`). */
      handleSolveRequest,
      handleInspectBundledReference,
      handleCancelRun,
      handleRuleCheckAggregate,
      handleSelectResult,
      handleSelectDiagnostic,
      handleSaveReportPackage,
      requestSaveShareableReportPackage,
      userReleaseRequest,
      loadC2Full,
      /** A native result's C2 full copy when one is loaded (for rule-check ratios); else null. */
      fullResult: fullResultCopy && fullResultCopy.of === result ? fullResultCopy.copy : null
    },
    operations: {
      editorIntents,
      retainedReviewContext,
      operationOutcomes,
      appliedOperations,
      undoStack,
      redoStack,
      queuedBatches,
      batchOutcomes,
      batchReceipts,
      batchMessage,
      // Round one's B5: the native sentence behind the line's short form, only while the line is that short form.
      batchMessageTitle: batchMessage === EDIT_CANNOT_WRITE ? editLineTitles.batch : null,
      requestEpoch,
      getPreparationEpoch,
      directDraftCommitToken,
      operationBusy,
      operationMessage,
      operationMessageTitle: operationMessage === EDIT_CANNOT_WRITE ? editLineTitles.operation : null,
      historyFailure,
      operationEngineStatus,
      operationRequest,
      handleQueueEditorIntent,
      handleClearReviewQueue,
      handleQueueOperationBatch,
      handleRequeueRetainedRecord,
      registerOperationBatch,
      handleRunOperationBatch,
      handleDismissRetiredBatch,
      sessionEvents,
      handleAddDraftReview,
      handleApplyDraftReview,
      handleValidateIntent,
      handleApplyIntent,
      handleReviewQueuedIntentsAsBatch,
      movingToBatch,
      handleUndoSessionModelEdit,
      handleRedoSessionModelEdit,
      invalidateDirectDraftContext
    },
    project: {
      modelEdited,
      storageCapability,
      projectSummary,
      saveUnconfirmed,
      storedRunNotOpened,
      showWithheldRun,
      projectStatus,
      projectNotice,
      closeProjectStatement,
      closeProjectNotice,
      projectIndex,
      modelHashIntegrity,
      projectEnvelopeHash,
      projectEnvelopeHashIntegrity,
      modelDocumentVersion,
      projectMessage,
      projectMessageDetails,
      projectOperation,
      projectBusy,
      handleCreateProject,
      handleCreateBlankProject,
      handleCreateBlankLoadStateProject,
      requestBlankProject,
      blankProjectUnitsRequest,
      handleOpenProject,
      handleOpenModelDocument,
      handleSaveProject,
      handleListProjects,
      replaceProjectPrompt,
      unsavedChangesPrompt,
      runSheetWorkRef,
      atStakeNote,
      subscribeEnteredWork,
      handOvers: handOvers.current,
      runSheetSubscribeRef,
      openingProject,
      // D5 slice 2: autosave settings, status line and recovery offer.
      autosave,
      quitWhileBusyPrompt,
      // W-12 S1: the saved model states of the session's project (History panel).
      history,
      requestSaveModelDocument,
      modelDocumentSaveRequest,
      requestSaveHandoff,
      handoffSaveRequest,
      requestExportMbf,
      mbfExportRequest,
      requestImportMbf,
      mbfImportRequest
    },
    chrome: {
      uiPreferences, setUiPreferences,
      resolvedTheme,
      activeSection, setActiveSection,
      activatedExpensiveSections,
      propertyTaskRequest,
      openMenu, setOpenMenu,
      armedCreationTool,
      viewportViewCommandRef,
      workspaceShellRef,
      workspaceBudgetRef,
      treeCollapsed,
      inspectorCollapsed,
      treeToggleRef,
      inspectorToggleRef,
      operationTab, setOperationTab,
      reviewDetailsOpen, setReviewDetailsOpen,
      issuesDrawerOpen, setIssuesDrawerOpen,
      modelCheckRun,
      modelCheckBusy,
      modelCheckFocusRequest,
      handleRunModelChecks,
      stageSurface,
      stageViewMemory, setStageViewMemory,
      narrowWindow,
      chooseStageView,
      enterStage,
      closeShellPage,
      rememberShellFocus,
      recordR3JourneyEvent,
      handleArmCreationTool,
      handleToolkitCommand,
      runMenuCommand,
      handleWorkspaceSplitterKeyDown,
      beginWorkspaceResize,
      handleNarrowDrawerKeyDown,
      exposeViewportForNarrowInteraction,
      toggleWorkspaceRail
    }
  };
}

/** What the view receives: the six slices `useWorkspaceSession` returns. */
export type WorkspaceSession = Omit<ReturnType<typeof useWorkspaceSession>, "editorBinding">;
export type EditorBinding = ReturnType<typeof useWorkspaceSession>["editorBinding"];

/** What one Solve request through `results.handleSolveRequest` reports: the gate's outcome
 * (`SolveGateOutcome`; null where a solve already held the run, so the request did
 * nothing), the solve's receipt where a solved run was published, and the solve route's
 * outcome (`AgentSolveOutcome`, as the agent's solve would be told it). */
export type SolveRequestOutcome = Readonly<{ gate: SolveGateOutcome | null; receipt: AgentRunReceipt | undefined; solve: AgentSolveOutcome }>;

/** What the solve route reports when the Solve command's gate does not proceed; nothing was
 * started, nothing of the session was cleared and nothing is retried.
 * - `withheld`: the model was refused before any job (`rejected`, no job and no hash): the
 *   gate's own findings as the Model checks list holds them, the blocking findings its
 *   bounded report counted but did not list, and the reason the Solve command states.
 * - `cancelled`: the person cancelled while the request's model check ran.
 * - `superseded`: the check ended without a reading for this request (the model changed, a
 *   later check or the workspace's unmount retired it); a check or continuation that failed
 *   is reported as an error, since nothing superseded it. */
export function gateSolveOutcome(gate: Exclude<SolveGateOutcome, { kind: "proceed" }>, solverMode: AgentSolverMode): AgentSolveOutcome {
  if (gate.kind === "withheld") {
    const reading = gate.reading;
    return { kind: "rejected", jobId: null, modelHash: null, solverMode, health: "NOT_SOLVED",
      diagnostics: reading.diagnostics, notListed: reading.notListedBlocking, message: solveWithheldReason(reading) };
  }
  if (gate.kind === "cancelled") {
    return { kind: "failed", failure: "cancelled", message: "The solve was cancelled while the model checks it runs first were running; nothing was started.", modelHash: null, solverMode };
  }
  if (gate.reason === "check_failed") {
    return { kind: "failed", failure: "error", message: "The model checks the solve runs first did not complete; nothing was started.", modelHash: null, solverMode };
  }
  const why = gate.reason === "model_changed" ? "the model changed or another project or model was opened"
    : gate.reason === "check_retired" ? "a later model check replaced it"
    : "the workspace closed";
  return { kind: "failed", failure: "superseded", message: `The model checks the solve runs first ended without a reading (${why}); nothing was started.`, modelHash: null, solverMode };
}

/** Freeze a queued submission recursively (W-10): no caller can alter it after registration. */
function deepFreeze<T>(value: T): T {
  if (value && typeof value === "object" && !Object.isFrozen(value)) {
    Object.freeze(value);
    for (const child of Object.values(value as Record<string, unknown>)) deepFreeze(child);
  }
  return value;
}

/** W-10: one queued submission as the live registry holds it. */
/** The retired notice of a queued batch whose basis is no longer current (§3.6 step 1). */
export const RETIRED_BATCH_NOTICE = "Prepared on an earlier model and withdrawn. Prepare it again.";
/** A queued batch Save as a new project could not keep live: a generated plan bound to the old model's hash. */
export const RENAME_WITHDRAWN_NOTICE = "Prepared on the old project's model and withdrawn when the project was saved as a new project. Prepare it again.";
/** A generated plan names the model it was made from (`source_model_hash`); the engine refuses it on any other. */
function bindsSourceModelHash(batch: OperationBatch): boolean {
  return typeof (batch as { source_model_hash?: unknown }).source_model_hash === "string";
}

type BatchRegistration = {
  entry: QueuedBatch;
  epoch: number;
  validated?: { fingerprint: string; outcome: OperationBatchOutcome };
  /** The host's own precondition for applying this batch, kept only here in the session. */
  precondition?: BatchPrecondition;
};

/** A host-made check asked at the final Apply of a queued batch: null to go on, or the refusal text. */
export type BatchPrecondition = () => Promise<string | null>;
/** How long a precondition may take before the Apply is refused. */
export const PRECONDITION_TIMEOUT_MS = 10000;
/** The refusal when a precondition throws, answers with anything but null or a text, or does not answer in time. */
export const PRECONDITION_UNCHECKED_REASON = "Its precondition could not be checked.";

/** The precondition's answer within the session's bound (`PRECONDITION_TIMEOUT_MS`): null, its refusal text, or the
 * unchecked reason. The bound runs on a monotonic clock (performance.now) from when this helper is entered to when the
 * helper observes the precondition's answer. Work queued on the thread ahead of the precondition's invocation, or ahead
 * of the delivery of its answer, therefore counts against the bound, and an answer the precondition gives in time can
 * still be refused when the thread is then busy until the bound has passed. That is the conservative direction: the
 * bound can refuse an Apply that would have been admissible, never admit one that is not. An answer observed at or
 * after the bound is not accepted, whatever it says, and is the unchecked reason, whether or not the bound's timer has
 * run yet; a late refusal text is reported as the unchecked reason too, so that no answer after the bound is taken as
 * the precondition's. The timer refuses a precondition that never settles at the bound, so it cannot hold the caller.
 * Every outcome goes through `decide`, which takes the first and drops every later one.
 *
 * The bound and the clock are fixed here: the session cannot pass a longer bound or another clock. Tests reach the
 * same function with an injected bound and clock only through `checkBatchPreconditionWithinForTestsOnly`. */
export function checkBatchPrecondition(precondition: BatchPrecondition): Promise<string | null> {
  return checkBatchPreconditionWithin(precondition, PRECONDITION_TIMEOUT_MS, () => performance.now());
}

/** `checkBatchPrecondition` with its bound and clock given: for tests only, which must exercise the bound in
 * milliseconds and on a clock they move by hand. Production code calls `checkBatchPrecondition`. */
export const checkBatchPreconditionWithinForTestsOnly = (
  precondition: BatchPrecondition,
  timeoutMs: number,
  now: () => number = () => performance.now()
): Promise<string | null> => checkBatchPreconditionWithin(precondition, timeoutMs, now);

function checkBatchPreconditionWithin(
  precondition: BatchPrecondition,
  timeoutMs: number,
  now: () => number
): Promise<string | null> {
  const deadline = now() + timeoutMs;
  return new Promise<string | null>((resolve) => {
    let decided = false;
    const decide = (value: string | null) => {
      if (decided) return;
      decided = true;
      clearTimeout(timer);
      resolve(value);
    };
    const timer = setTimeout(() => decide(PRECONDITION_UNCHECKED_REASON), timeoutMs);
    const answered = (value: string | null) => decide(now() < deadline ? value : PRECONDITION_UNCHECKED_REASON);
    Promise.resolve()
      .then(() => precondition())
      .then(
        (result: unknown) => answered(result === null ? null : typeof result === "string" && result.trim() !== "" ? result : PRECONDITION_UNCHECKED_REASON),
        () => decide(PRECONDITION_UNCHECKED_REASON)
      );
  });
}

/** The queue with entry `key`'s last-apply refusal set, or cleared when `refusal` is null. */
function withApplyRefusal(entries: QueuedBatch[], key: string, refusal: NonNullable<QueuedBatch["lastApplyRefusal"]> | null): QueuedBatch[] {
  if (refusal === null && !entries.some((entry) => entry.key === key && entry.lastApplyRefusal)) return entries;
  return entries.map((entry) => {
    if (entry.key !== key) return entry;
    const { lastApplyRefusal: _cleared, ...rest } = entry;
    return refusal === null ? rest : { ...rest, lastApplyRefusal: refusal };
  });
}

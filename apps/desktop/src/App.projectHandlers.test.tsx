import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("./test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { App } from "./App";
import * as hashService from "./services/hashService";
import { loadBundledMechanicsReference, loadPreviewModel } from "./services/previewService";
import * as previewService from "./services/previewService";
import { createNativeMechanicsReplay, nativeMechanicsReplayPair, REPLAY_COMMANDS } from "./test/nativeMechanicsReplay";
import { applyModelOperation } from "./services/operationService";
import { designKnowledgeDiagnostics } from "./services/designKnowledge";
import { getLocalStorageCapability } from "./services/projectService";
import { confirmProjectUnits } from "./test-support/workspaceTestControls";
import { formatAutosaveTime } from "./features/autosave/autosaveRecovery";
import type {
  EditorOperationIntent,
  LocalProjectEnvelope,
  ModelHashEvidence,
  OperationOutcome,
  ProjectEnvelopeHashEvidence,
  PreviewModel,
} from "./types";

// Slice B2F (project-handler repairs). The setup below is copied from
// src/App.test.tsx, kept to what these cases need: the hoisted invoke mock,
// the Tauri core mock, the afterEach reset, `deferred`, `nativeMenuCommand`,
// an `inventedOpenEnvelope` equivalent, `openWorkspaceSection` and
// `runMechanicsButton`. Nothing is imported from the safety net.

// Slice B3: the status bar carries the chips of specification §5.4. A chip's face is
// "Domain · Label" from statusLabels.ts; the recorded token is its tooltip (and, on a
// click, its popover). These helpers hold both, where a pill's body used to show the token.
function expectStatusChip(testId: string, token: string, face: string) {
  const chip = screen.getByTestId(testId);
  expect(chip).toHaveAttribute("title", token);
  expect(chip).toHaveTextContent(face);
}

afterEach(() => {
  vi.restoreAllMocks();
  invokeMock.mockReset();
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((onResolve, onReject) => {
    resolve = onResolve;
    reject = onReject;
  });
  return { promise, reject, resolve };
}

function nativeMenuCommand(command: string) {
  window.dispatchEvent(new CustomEvent("openpipestress-native-menu-command", { detail: command }));
}

function setTauriRuntime(present: boolean) {
  if (present) (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  else delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
}

function inventedOpenEnvelope(model: PreviewModel): LocalProjectEnvelope {
  const openedModel = JSON.parse(JSON.stringify(model)) as PreviewModel;
  openedModel.project.id = "project:invented-handler-open";
  openedModel.project.name = "Invented handler open";
  return {
    summary: {
      project_id: openedModel.project.id,
      project_name: openedModel.project.name,
      database_path: "/invented/local/handler-open.sqlite",
      storage_mode: "local_sqlite",
      migration_status: "current",
      migration_framework: "application_service_separate_db_and_product_schema",
      store_schema_version: 1,
      store_schema_target_version: 1,
      migrations_applied_on_open: [],
      fts_indexed: true,
      copied_external_files: false,
      editor_intent_count: 0,
      proposal_count: 0,
      selected_review_target_count: 0,
      selected_review_target_ref: "none",
      persisted_mechanics_result_count: 0,
      persisted_analysis_run_count: 0,
      persisted_analysis_run_ref: "none",
      persisted_model_hash_count: 0,
      persisted_model_hash_ref: "none",
      persisted_project_envelope_hash_count: 0,
      persisted_project_envelope_hash_ref: "none",
      unit_round_trip_status: "not_checked_in_invented_test",
      unit_round_trip_checked_ref_count: 0,
      unit_round_trip_signature: "none",
      message: "Opened invented handler project.",
    },
    model: openedModel,
    editor_intents: [],
    proposal: null,
    selected_review_target: null,
    mechanics_result: null,
    analysis_run: null,
    model_hash: null,
    project_envelope_hash: null,
    model_document_version: null,
  };
}

// A stored model hash that cannot match the restored model, so the open
// records `mismatch_review_required` (deriveModelHashIntegrity).
function mismatchedModelHash(model: PreviewModel): ModelHashEvidence {
  return {
    algorithm: "sha256",
    canonicalization: "rfc8785_jcs",
    payload_scope: "model_payload",
    payload_ref: model.project.id,
    value: `sha256:${"f".repeat(64)}`,
    hash_status: "computed_local_preview",
  };
}

type AppWorkspaceSection = "solve" | "project" | "evidence";

function openWorkspaceSection(sectionId: AppWorkspaceSection) {
  let section = screen.queryByTestId(`workspace-section-${sectionId}`);
  if (!section || section.classList.contains("inactive")) {
    if (screen.queryByTestId("menu-view")) {
      fireEvent.click(screen.getByTestId("menu-view"));
      fireEvent.click(screen.getByTestId(`menu-item-view.section.${sectionId}`));
    } else {
      // The in-DOM menu bar is absent under the native runtime flag.
      act(() => nativeMenuCommand(`view.section.${sectionId}`));
    }
    section = screen.getByTestId(`workspace-section-${sectionId}`);
  }
  expect(section).not.toHaveClass("inactive");
  return section;
}

async function runMechanicsButton() {
  await screen.findByTestId("workspace-toolbar");
  return within(openWorkspaceSection("solve")).getByTestId("run-mechanics-preview");
}

// The Project page's header buttons; the File menu holds the rest of the project commands.
const PROJECT_CONTROL_IDS = ["project-new", "open-model-document", "project-save"];

function projectControls() {
  return PROJECT_CONTROL_IDS.map((id) => screen.getByTestId(id));
}

function issueCountShown(): number {
  const text = screen.getByTestId("issues-drawer-toggle").textContent ?? "";
  const match = /(\d+) Issues/.exec(text);
  if (!match) throw new Error(`Issue count not shown: ${text}`);
  return Number(match[1]);
}

function projectMessage() {
  return screen.getByTestId("local-project-message");
}

function modelHashLine() {
  return within(openWorkspaceSection("project")).getByTestId("project-validation-model-hash");
}

async function openProjectWithRecordedMismatch(model: PreviewModel) {
  const envelope = inventedOpenEnvelope(model);
  envelope.model_hash = mismatchedModelHash(envelope.model);
  invokeMock.mockImplementation((command: string) =>
    command === "open_local_project" ? Promise.resolve(envelope) : Promise.reject(new Error(`Unexpected command ${command}`)),
  );
  setTauriRuntime(true);
  act(() => nativeMenuCommand("file.open-local"));
  await waitFor(() => expect(projectMessage()).toHaveTextContent(envelope.summary.message));
  await waitFor(() => expect(modelHashLine()).toHaveTextContent("integrity=mismatch_review_required"));
  expect(screen.getByTestId(`tree-row-project-${encodeURIComponent(envelope.model.project.id)}`)).toBeInTheDocument();
  return envelope;
}

// A save response for the session's own model: the returned model is the
// requested one, so the save lands as an unchanged-model save.
function savedEnvelopeFor(model: PreviewModel, saveRequest: Record<string, unknown>, message: string): LocalProjectEnvelope {
  const base = inventedOpenEnvelope(model);
  return {
    ...base,
    ...(saveRequest as Partial<LocalProjectEnvelope>),
    // A correct store echoes the records it was sent: a create passes them flat (`editorIntents`).
    editor_intents: (saveRequest.editor_intents ?? saveRequest.editorIntents ?? base.editor_intents) as LocalProjectEnvelope["editor_intents"],
    model_hash: (saveRequest.model_hash ?? saveRequest.modelHash ?? null) as ModelHashEvidence | null,
    project_envelope_hash: (saveRequest.project_envelope_hash ?? saveRequest.projectEnvelopeHash ?? null) as ProjectEnvelopeHashEvidence | null,
    model: saveRequest.model as PreviewModel,
    summary: { ...base.summary, project_id: model.project.id, project_name: model.project.name, message },
  };
}

// The validation packet records the last project operation that landed.
function lastProjectOperation(): string {
  const project = openWorkspaceSection("project");
  const intent = within(project).getByTestId("project-validation-export-link-local-private-intent") as HTMLInputElement;
  if (!intent.checked) fireEvent.click(intent);
  const href = within(project).getByTestId("project-validation-export-link").getAttribute("href") ?? "";
  const packet = JSON.parse(decodeURIComponent(href.split(",", 2)[1])) as { summary: { last_operation: string } };
  return packet.summary.last_operation;
}

async function flushPendingWork() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

// C (round four): the words of a dispatched save whose reply names the requested model and project but whose hashes do not match.
const HASHES_UNVERIFIED = "The save's reply could not be verified: PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the reply's hashes do not match what was written. The store may hold this write; the next save asks before anything is replaced.";

describe("project handlers: open clears the previous project's operation diagnostics (B2F item 1)", () => {
  it("drops the earlier project's operation diagnostics from the issue count and the drawer when a project is opened", async () => {
    const model = await loadPreviewModel();
    const pendingApply = deferred<unknown>();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const baselineIssues = issueCountShown();

    fireEvent.click(screen.getByTestId("layout-mode-grid"));
    openNodeGridReview();
    fireEvent.change(reviewEditor("node:N-100-y"), { target: { value: "0.5" } });
    fireEvent.click(screen.getByTestId("queue-entity-grid-intents"));
    invokeMock.mockImplementation((command: string) =>
      command === "apply_model_operation" ? pendingApply.promise : Promise.reject(new Error(`Unexpected command ${command}`)),
    );
    setTauriRuntime(true);
    fireEvent.click(screen.getByTestId("apply-intent-editor-intent-1"));
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("apply_model_operation", expect.any(Object)));
    const request = invokeMock.mock.calls.find(([command]) => command === "apply_model_operation")![1] as {
      model: PreviewModel; intent: EditorOperationIntent; claimedModelHash: ModelHashEvidence;
    };
    setTauriRuntime(false);
    const outcome: OperationOutcome = await applyModelOperation(request.model, request.intent, request.claimedModelHash);
    outcome.diagnostics = [
      ...outcome.diagnostics,
      {
        id: "diag:invented-open-carryover",
        code: "INVENTED_OPEN_CARRYOVER",
        severity: "info",
        message: "Invented operation diagnostic recorded before another project is opened.",
        remediation: "none",
        affected_refs: [],
        source: "invented_test",
      },
    ];
    setTauriRuntime(true);
    await act(async () => {
      pendingApply.resolve(outcome);
      await pendingApply.promise;
    });
    await waitFor(() => expect(issueCountShown()).toBe(baselineIssues + 1));
    fireEvent.click(screen.getByTestId("issues-drawer-toggle"));
    const drawer = await screen.findByTestId("issues-home");
    expect(within(drawer).getByLabelText("Operation diagnostics")).toHaveTextContent("INVENTED_OPEN_CARRYOVER");

    const envelope = inventedOpenEnvelope(model);
    invokeMock.mockImplementation((command: string) =>
      command === "open_local_project" ? Promise.resolve(envelope) : Promise.reject(new Error(`Unexpected command ${command}`)),
    );
    act(() => nativeMenuCommand("file.open-local"));
    // The applied edit is unsaved: the open asks first (W-12 unsaved-changes guard); Discard is the open this case exercises.
    fireEvent.click(screen.getByTestId("unsaved-changes-discard"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent(envelope.summary.message));

    expect(within(screen.getByTestId("issues-home")).queryByLabelText("Operation diagnostics")).not.toBeInTheDocument();
    expect(screen.getByTestId("issues-home")).not.toHaveTextContent("INVENTED_OPEN_CARRYOVER");
    // The opened project (the demo under another id) is not the model the bundled design knowledge
    // is bound to, so the knowledge's findings, counted in the demo's baseline, are not its own (issue 529).
    const knowledgeFindings = designKnowledgeDiagnostics(await previewService.loadDesignKnowledge(), model).length;
    expect(knowledgeFindings).toBe(2);
    expect(issueCountShown()).toBe(baselineIssues - knowledgeFindings);
  });
});

describe("project handlers: listing does not release a busy state it does not own (B2F item 2)", () => {
  it("keeps the project controls disabled through a native list command while a save is pending, then lands the save", async () => {
    const model = await loadPreviewModel();
    const pendingSave = deferred<LocalProjectEnvelope>();
    let saveRequest: Record<string, unknown> | undefined;
    let listCalls = 0;
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command === "save_local_project") {
        saveRequest = args?.request;
        return pendingSave.promise;
      }
      if (command === "list_local_projects") {
        listCalls += 1;
        return Promise.resolve([]);
      }
      return Promise.reject(new Error(`Unexpected command ${command}`));
    });
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    setTauriRuntime(true);
    fireEvent.click(screen.getByTestId("project-save"));
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("save_local_project", expect.any(Object)));
    for (const control of projectControls()) expect(control).toBeDisabled();
    const messageBeforeList = projectMessage().textContent;

    act(() => nativeMenuCommand("file.list-local"));
    await flushPendingWork();
    await flushPendingWork();
    // The list must not have released the save's busy state, and must not
    // have published a result of its own over the pending save.
    for (const control of projectControls()) expect(control).toBeDisabled();
    expect(projectMessage()).not.toHaveTextContent("Listed 0 local project snapshots");
    expect(projectMessage().textContent).toBe(messageBeforeList);
    expect(listCalls).toBe(0);

    const saved = savedEnvelopeFor(model, saveRequest!, "Saved invented project while a list command was refused.");
    await act(async () => {
      pendingSave.resolve(saved);
      await pendingSave.promise;
    });
    await waitFor(() => expect(screen.getByTestId("project-save")).toBeEnabled());
    for (const control of projectControls()) expect(control).toBeEnabled();
    expect(projectMessage()).toHaveTextContent(saved.summary.message);
    expect(lastProjectOperation()).toBe("save");
  });

  it("blocks Save during List, then gives Save its own busy lifetime", async () => {
    const model = await loadPreviewModel();
    const pendingList = deferred<unknown[]>();
    const pendingSave = deferred<LocalProjectEnvelope>();
    let saveRequest: Record<string, unknown> | undefined;
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command === "list_local_projects") return pendingList.promise;
      if (command === "save_local_project") {
        saveRequest = args?.request;
        return pendingSave.promise;
      }
      return Promise.reject(new Error(`Unexpected command ${command}`));
    });
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    setTauriRuntime(true);
    act(() => nativeMenuCommand("file.list-local"));
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("list_local_projects"));
    for (const control of projectControls()) expect(control).toBeDisabled();

    act(() => nativeMenuCommand("file.save-local"));
    await flushPendingWork();
    expect(saveRequest).toBeUndefined();
    await act(async () => { pendingList.resolve([]); await pendingList.promise; });
    await waitFor(() => expect(screen.getByTestId("project-save")).toBeEnabled());
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(saveRequest).toBeDefined());
    for (const control of projectControls()) expect(control).toBeDisabled();

    const saved = savedEnvelopeFor(model, saveRequest!, "Saved invented project after an earlier list settled.");
    await act(async () => {
      pendingSave.resolve(saved);
      await pendingSave.promise;
    });
    await waitFor(() => expect(screen.getByTestId("project-save")).toBeEnabled());
    for (const control of projectControls()) expect(control).toBeEnabled();
    expect(projectMessage()).toHaveTextContent(saved.summary.message);
    expect(lastProjectOperation()).toBe("save");
  });
});

describe("project handlers: a failed or empty open leaves the open project as it was (B2F item 3)", () => {
  it("keeps a recorded model-hash mismatch when a later open finds nothing", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const envelope = await openProjectWithRecordedMismatch(model);

    invokeMock.mockImplementation((command: string) =>
      command === "open_local_project" ? Promise.resolve(null) : Promise.reject(new Error(`Unexpected command ${command}`)),
    );
    act(() => nativeMenuCommand("file.open-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("No local project snapshot found."));
    expect(modelHashLine()).toHaveTextContent("integrity=mismatch_review_required");
    expect(screen.getByTestId(`tree-row-project-${encodeURIComponent(envelope.model.project.id)}`)).toBeInTheDocument();
  });

  it("keeps a recorded model-hash mismatch when a later open fails", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const envelope = await openProjectWithRecordedMismatch(model);

    invokeMock.mockImplementation((command: string) =>
      command === "open_local_project"
        ? Promise.reject(new Error("Invented open failure"))
        : Promise.reject(new Error(`Unexpected command ${command}`)),
    );
    act(() => nativeMenuCommand("file.open-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Open failed: Invented open failure"));
    expect(modelHashLine()).toHaveTextContent("integrity=mismatch_review_required");
    expect(screen.getByTestId(`tree-row-project-${encodeURIComponent(envelope.model.project.id)}`)).toBeInTheDocument();
  });

  it("keeps a recorded model-hash mismatch when a blank create fails", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const envelope = await openProjectWithRecordedMismatch(model);

    invokeMock.mockImplementation((command: string) =>
      command === "create_local_project"
        ? Promise.reject(new Error("Invented blank create failure"))
        : Promise.reject(new Error(`Unexpected command ${command}`)),
    );
    act(() => nativeMenuCommand("file.new-blank"));
    confirmProjectUnits();
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Blank create failed: Error: Invented blank create failure"));
    expect(modelHashLine()).toHaveTextContent("integrity=mismatch_review_required");
    expect(screen.getByTestId(`tree-row-project-${encodeURIComponent(envelope.model.project.id)}`)).toBeInTheDocument();
  });

  it("lets an in-flight rule-check revision land when an open finds nothing", async () => {
    // Scoped IPC replay of the captured full UI model/result pair. This exercises
    // session/rule races, not a native UI or engineering qualification witness.
    const storage = await getLocalStorageCapability();
    const knowledge = await previewService.loadDesignKnowledge();
    // B7b: a solved, Current session is the preview-physics-2 pair (the exact route's
    // pressure-2 solve completes and is recorded, but is never Current; see
    // features/workspace/exactSessionSolve.session.test.tsx).
    const pair = nativeMechanicsReplayPair("sparse_interactive", { profile: "preview" });
    const replay = createNativeMechanicsReplay({ profile: "preview" });
    vi.spyOn(previewService, "loadPreviewModel").mockResolvedValue(pair.model);
    invokeMock.mockImplementation((command: string, args?: unknown, options?: unknown) => {
      if (command === "get_local_storage_capability") return Promise.resolve(storage);
      if (command === "load_design_knowledge") return Promise.resolve(knowledge);
      if (command === "sync_native_shell_state") return Promise.resolve(null);
      return replay.invoke(command, args, options);
    });
    setTauriRuntime(true);
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    fireEvent.click(await runMechanicsButton());
    await waitFor(() => expectStatusChip("status-pill-mechanics", "MECHANICS_SOLVED", "Solver · Mechanics solved"));

    // C1: a native result's revised record is the native analysis-run preview with the aggregate;
    // that command is held here (the actual Rust command answers it once released).
    const revisionGate = deferred<void>();
    let heldRevisions = 0;
    invokeMock.mockImplementation((command: string, args?: unknown, options?: unknown) => {
      if (command === "read_preview_mechanics_job_analysis_run_preview" && (args as { ruleCheckAggregate?: unknown } | undefined)?.ruleCheckAggregate) {
        heldRevisions += 1;
        return revisionGate.promise.then(() => replay.invoke(command, args, options));
      }
      if (command === "get_local_storage_capability") return Promise.resolve(storage);
      if (command === "load_design_knowledge") return Promise.resolve(knowledge);
      if (command === "sync_native_shell_state") return Promise.resolve(null);
      if (command === "get_unit_catalog") return Promise.reject(new Error("Invented catalog unavailable"));
      if (command === "open_local_project") return Promise.resolve(null);
      if (command === "run_rule_checks") {
        return Promise.resolve({
          document_kind: "openpipestress.rule_check.run",
          rule_pack_id: "invented_demo_rule_pack",
          grammar_version: "1.0.0",
          aggregate_status: "USER_RULE_FAILED",
          checks: [{
            check_id: "invented_in_flight_check",
            status: "USER_RULE_FAILED",
            acceptability_relation: "less_than_or_equal",
            bound_inputs: [],
            completeness_findings: [],
            evaluator_findings: [],
            diagnostic_codes: [],
          }],
          professional_boundary_notice:
            "Rule-check results remain engineering decision-support information requiring responsible-engineer review.",
        });
      }
      // The held result's custody and native reads stay with the replay.
      if (REPLAY_COMMANDS.includes(command)) return replay.invoke(command, args, options);
      return Promise.reject(new Error(`Unexpected command ${command}`));
    });
    setTauriRuntime(true);
    const solve = openWorkspaceSection("solve");
    // Rule checks read the held result by its handle: no full copy is loaded for them.
    fireEvent.click(await within(solve).findByTestId("rule-check-load-demo"));
    await within(solve).findByTestId("rule-check-binding-plan");
    fireEvent.click(within(solve).getByTestId("rule-check-run"));
    await waitFor(() => expect(heldRevisions).toBe(1));
    const evidence = openWorkspaceSection("evidence");
    expect(within(evidence).getByTestId("run-audit-status")).not.toHaveTextContent("USER_RULE_FAILED");

    act(() => nativeMenuCommand("file.open-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("No local project snapshot found."));
    await act(async () => {
      revisionGate.resolve();
      await revisionGate.promise;
    });
    await waitFor(() => expect(within(evidence).getByTestId("run-audit-status")).toHaveTextContent("USER_RULE_FAILED"));
  });
});

// Slice B2G. A stored envelope hash that cannot match the restored envelope,
// so the open records `mismatch_review_required` on the envelope cell too.
function mismatchedEnvelopeHash(model: PreviewModel): ProjectEnvelopeHashEvidence {
  return {
    algorithm: "sha256",
    canonicalization: "rfc8785_jcs",
    payload_scope: "project_envelope_payload",
    payload_excludes: "storage_summary_and_envelope_hash_carrier_fields",
    payload_ref: model.project.id,
    value: `sha256:${"e".repeat(64)}`,
    hash_status: "computed_local_preview",
  };
}

function envelopeHashLine() {
  return within(openWorkspaceSection("project")).getByTestId("project-validation-envelope-hash");
}

async function openProjectWithBothMismatchesRecorded(model: PreviewModel) {
  const envelope = inventedOpenEnvelope(model);
  envelope.model_hash = mismatchedModelHash(envelope.model);
  envelope.project_envelope_hash = mismatchedEnvelopeHash(envelope.model);
  invokeMock.mockImplementation((command: string) =>
    command === "open_local_project" ? Promise.resolve(envelope) : Promise.reject(new Error(`Unexpected command ${command}`)),
  );
  setTauriRuntime(true);
  act(() => nativeMenuCommand("file.open-local"));
  await waitFor(() => expect(projectMessage()).toHaveTextContent(envelope.summary.message));
  await waitFor(() => expect(modelHashLine()).toHaveTextContent("integrity=mismatch_review_required"));
  await waitFor(() => expect(envelopeHashLine()).toHaveTextContent("integrity=mismatch_review_required"));
  return envelope;
}

describe("project handlers: a failed save or create leaves the open project's integrity record (B2G)", () => {
  it("keeps both recorded mismatches when a save fails", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const envelope = await openProjectWithBothMismatchesRecorded(model);

    invokeMock.mockImplementation((command: string) =>
      command === "save_local_project"
        ? Promise.reject(new Error("Invented save failure"))
        : Promise.reject(new Error(`Unexpected command ${command}`)),
    );
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Save failed: Invented save failure"));
    expect(modelHashLine()).toHaveTextContent("integrity=mismatch_review_required");
    expect(envelopeHashLine()).toHaveTextContent("integrity=mismatch_review_required");
    expect(screen.getByTestId(`tree-row-project-${encodeURIComponent(envelope.model.project.id)}`)).toBeInTheDocument();
  });

  it("keeps both recorded mismatches when a create fails", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const envelope = await openProjectWithBothMismatchesRecorded(model);

    invokeMock.mockImplementation((command: string) =>
      command === "create_local_project"
        ? Promise.reject(new Error("Invented create failure"))
        : Promise.reject(new Error(`Unexpected command ${command}`)),
    );
    act(() => nativeMenuCommand("file.new-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Create failed: Invented create failure"));
    expect(modelHashLine()).toHaveTextContent("integrity=mismatch_review_required");
    expect(envelopeHashLine()).toHaveTextContent("integrity=mismatch_review_required");
    expect(screen.getByTestId(`tree-row-project-${encodeURIComponent(envelope.model.project.id)}`)).toBeInTheDocument();
  });

  it("blocks a later Open while pending Save fails and preserves both mismatches", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    await openProjectWithBothMismatchesRecorded(model);

    const pendingSave = deferred<LocalProjectEnvelope>();
    invokeMock.mockImplementation((command: string) => {
      if (command === "save_local_project") return pendingSave.promise;
      if (command === "open_local_project") return Promise.resolve(null);
      return Promise.reject(new Error(`Unexpected command ${command}`));
    });
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("save_local_project", expect.any(Object)));
    act(() => nativeMenuCommand("file.open-local"));
    await flushPendingWork();
    expect(invokeMock.mock.calls.filter(([command]) => command === "open_local_project")).toHaveLength(1);
    await act(async () => {
      pendingSave.reject(new Error("Invented late save failure"));
      await pendingSave.promise.catch(() => undefined);
    });
    await flushPendingWork();
    expect(modelHashLine()).toHaveTextContent("integrity=mismatch_review_required");
    expect(envelopeHashLine()).toHaveTextContent("integrity=mismatch_review_required");
  });

  it("re-derives verified-at-save observations when a save lands", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const envelope = await openProjectWithBothMismatchesRecorded(model);

    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) =>
      command === "save_local_project"
        ? Promise.resolve(savedEnvelopeFor(envelope.model, args!.request!, "Saved invented project over a recorded mismatch."))
        : Promise.reject(new Error(`Unexpected command ${command}`)),
    );
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Saved invented project over a recorded mismatch."));
    const observation = JSON.parse(decodeURIComponent((() => {
      const intent = screen.getByTestId("project-validation-export-link-local-private-intent") as HTMLInputElement;
      if (!intent.checked) fireEvent.click(intent);
      return screen.getByTestId("project-validation-export-link").getAttribute("href")!.split(",", 2)[1];
    })()));
    const auditIntent = screen.getByTestId("project-storage-export-link-local-private-intent") as HTMLInputElement;
    if (!auditIntent.checked) fireEvent.click(auditIntent);
    const audit = JSON.parse(decodeURIComponent(screen.getByTestId("project-storage-export-link").getAttribute("href")!.split(",", 2)[1]));
    expect(observation.model_hash_integrity.verification_source).toBe("save");
    expect(observation.model_hash_integrity.observed_at).toEqual(expect.any(String));
    expect(audit.model_hash_integrity).toEqual(observation.model_hash_integrity);
    expect(audit.project_envelope_hash_integrity).toEqual(observation.project_envelope_hash_integrity);
    expect(observation.summary.model_hash_status).toBe("model_hash_verified_at_save");
    expect(modelHashLine()).toHaveTextContent(observation.model_hash_integrity.observed_at);
    expect(screen.getByTestId("model-hash-integrity")).toHaveTextContent(observation.model_hash_integrity.observed_at);

    expect(modelHashLine()).toHaveTextContent("integrity=verified_match");
    expect(envelopeHashLine()).toHaveTextContent("integrity=verified_match");
  });
});

// Slice B2G, correction C1. A model edit advances the request epoch, so a save
// or create that was pending drops its response after its bytes were written.
// The open-time verification then no longer describes the stored bytes.
async function applyGridEditWhilePending() {
  queueGridEdit();
  await applyQueuedGridEdit();
}
// DEL-07-11 C1: a Queue press while a project operation runs waits at the gate until the operation has ended. An
// edit that lands during a pending write is therefore a change queued before the write and applied while it runs.
function queueGridEdit() {
  fireEvent.click(screen.getByTestId("layout-mode-grid"));
  openNodeGridReview();
  fireEvent.change(reviewEditor("node:N-100-y"), { target: { value: "0.5" } });
  fireEvent.click(screen.getByTestId("queue-entity-grid-intents"));
}
async function applyQueuedGridEdit() {
  // The operation engine runs in the browser route for this one call.
  setTauriRuntime(false);
  fireEvent.click(await screen.findByTestId("apply-intent-editor-intent-1", undefined, { timeout: 10000 }));
  await waitFor(() => expect(screen.getByTestId("operation-apply-summary")).toHaveTextContent("1 applied"), { timeout: 10000 });
  setTauriRuntime(true);
}
/** New Blank Project with a change queued: the unsaved-changes question first, answered without saving. */
async function discardQueuedForNewBlank() {
  fireEvent.click(await screen.findByTestId("unsaved-changes-discard"));
  // The units dialog opens once the question is answered.
  await screen.findByTestId("project-units-create");
}

describe("project handlers: a landed write records snapshot verification even when an edit drops model adoption (B3B)", () => {
  it("records both snapshot observations while retaining the newer edit after Save", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const envelope = await openProjectWithBothMismatchesRecorded(model);

    const pendingSave = deferred<LocalProjectEnvelope>();
    let saveRequest: Record<string, unknown> | undefined;
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command === "save_local_project") {
        saveRequest = args?.request;
        return pendingSave.promise;
      }
      return Promise.reject(new Error(`Unexpected command ${command}`));
    });
    queueGridEdit();
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("save_local_project", expect.any(Object)));
    await applyQueuedGridEdit();
    await act(async () => {
      pendingSave.resolve(savedEnvelopeFor(envelope.model, saveRequest!, "Saved invented project under a model edit."));
      await pendingSave.promise;
    });
    await flushPendingWork();
    expect(modelHashLine()).toHaveTextContent("integrity=verified_match");
    expect(envelopeHashLine()).toHaveTextContent("integrity=verified_match");
  });

  it("records both snapshot observations while retaining the newer edit after Create", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const envelope = await openProjectWithBothMismatchesRecorded(model);

    const pendingCreate = deferred<LocalProjectEnvelope>();
    let createRequest: Record<string, unknown> | undefined;
    // `create_local_project` takes its fields flat, not under `request`.
    invokeMock.mockImplementation((command: string, args?: Record<string, unknown>) => {
      if (command === "create_local_project") {
        createRequest = args;
        return pendingCreate.promise;
      }
      return Promise.reject(new Error(`Unexpected command ${command}`));
    });
    queueGridEdit();
    act(() => nativeMenuCommand("file.new-local"));
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("create_local_project", expect.any(Object)));
    await applyQueuedGridEdit();
    await act(async () => {
      pendingCreate.resolve(savedEnvelopeFor(envelope.model, createRequest!, "Created invented project under a model edit."));
      await pendingCreate.promise;
    });
    await flushPendingWork();
    expect(modelHashLine()).toHaveTextContent("integrity=verified_match");
    expect(envelopeHashLine()).toHaveTextContent("integrity=verified_match");
  });

  // Correction C2. A blank create writes a new project id, never the open
  // project's stored bytes, so its dropped response leaves the open project's
  // open-time record valid and in place. The supersession is named with the
  // stored blank and its recovery route (W-17 #1640, Agent 0); nothing is deleted.
  it("keeps both recorded mismatches when a model edit drops a pending blank create's response", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const envelope = await openProjectWithBothMismatchesRecorded(model);

    const pendingCreate = deferred<LocalProjectEnvelope>();
    let createRequest: Record<string, unknown> | undefined;
    invokeMock.mockImplementation((command: string, args?: Record<string, unknown>) => {
      if (command === "create_local_project") {
        createRequest = args;
        return pendingCreate.promise;
      }
      return Promise.reject(new Error(`Unexpected command ${command}`));
    });
    queueGridEdit();
    act(() => nativeMenuCommand("file.new-blank"));
    await discardQueuedForNewBlank();
    confirmProjectUnits();
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("create_local_project", expect.any(Object)));
    await applyQueuedGridEdit();
    // This reachable model edit supersedes Create; a second project command is now blocked.
    act(() => nativeMenuCommand("view.stage.loads"));
    act(() => nativeMenuCommand("view.view.table"));
    const workspace = screen.getByTestId("modeling-workspace");
    expect(workspace).toHaveAttribute("data-stage", "loads");
    expect(workspace).toHaveAttribute("data-view", "table");
    expect(screen.getByTestId("workspace-undo")).toBeEnabled();
    await act(async () => {
      const requestedBlank = createRequest!.model as PreviewModel;
      expect(requestedBlank.project.id).not.toBe(envelope.model.project.id);
      pendingCreate.resolve(savedEnvelopeFor(requestedBlank, createRequest!, "Created blank after the original model was edited."));
      await pendingCreate.promise;
    });
    await flushPendingWork();
    // The blank create's response was dropped: it is not opened, and the status
    // line names the stored blank and how to reach it. Only the create reached
    // the store, so the stored blank is kept.
    const storedBlank = (createRequest!.model as PreviewModel).project;
    expect(projectMessage()).toHaveTextContent(
      `NEW-BLANK-SUPERSEDED: the new blank project "${storedBlank.name}" (${storedBlank.id}) was created but not opened, because the model changed while it was being created. This session keeps the changed model. The blank is stored locally: File > Open Local Project… lists it.`);
    const commands = invokeMock.mock.calls.map(([command]) => String(command));
    const afterCreate = commands.slice(commands.indexOf("create_local_project") + 1);
    // Reads are not writes: the autosave settings read and listing (D5) match
    // "save" only through "autosave"; an autosave write or discard still counts.
    expect(afterCreate.filter((command) => /create|save|delete|remove|replace/.test(command) && !/^(get|list)_/.test(command))).toEqual([]);
    expect(modelHashLine()).toHaveTextContent("integrity=mismatch_review_required");
    expect(envelopeHashLine()).toHaveTextContent("integrity=mismatch_review_required");
    expect(workspace).toHaveAttribute("data-stage", "loads");
    expect(workspace).toHaveAttribute("data-view", "table");
    expect(screen.getByTestId("rail-stage-loads")).toHaveAttribute("aria-current", "page");
    expect(screen.getByTestId("toolbar-project-name")).toHaveTextContent(envelope.model.project.name);
    expect(reviewValue("node:N-100-y")).toBe("0.5");
    expect(screen.getByTestId("workspace-undo")).toBeEnabled();
    fireEvent.click(screen.getByTestId("workspace-undo"));
    expect(reviewValue("node:N-100-y")).toBe(String(envelope.model.nodes.find((node) => node.id === "node:N-100")!.position.y));
    expect(screen.getByTestId("workspace-redo")).toBeEnabled();
    fireEvent.click(screen.getByTestId("workspace-redo"));
    expect(reviewValue("node:N-100-y")).toBe("0.5");
    fireEvent.click(screen.getByTestId("layout-mode-tree"));
    expect(screen.getByTestId(`tree-row-project-${encodeURIComponent(envelope.model.project.id)}`)).toBeInTheDocument();
  });

  // W-17 #1640. Only a change to the model or project on screen supersedes a
  // pending blank: selecting an entity or typing into an unapplied form does not.
  async function pendingBlankCreate() {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const envelope = await openProjectWithRecordedMismatch(model);
    const pendingCreate = deferred<LocalProjectEnvelope>();
    let createRequest: Record<string, unknown> | undefined;
    invokeMock.mockImplementation((command: string, args?: Record<string, unknown>) => {
      if (command === "create_local_project") {
        createRequest = args;
        return pendingCreate.promise;
      }
      return Promise.reject(new Error(`Unexpected command ${command}`));
    });
    act(() => nativeMenuCommand("file.new-blank"));
    confirmProjectUnits();
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("create_local_project", expect.any(Object)));
    const land = async () => {
      const blank = createRequest!.model as PreviewModel;
      await act(async () => {
        pendingCreate.resolve(savedEnvelopeFor(blank, createRequest!, "Created invented blank."));
        await pendingCreate.promise;
      });
      await flushPendingWork();
      return blank;
    };
    return { envelope, land };
  }

  function expectBlankInstalled(blank: PreviewModel, previousId: string) {
    expect(projectMessage()).toHaveTextContent("Created blank local model document without fixture entities, engineering values or external file copies.");
    fireEvent.click(screen.getByTestId("layout-mode-tree"));
    const row = screen.getByTestId(`tree-row-project-${encodeURIComponent(blank.project.id)}`);
    // A clean install selects the new project.
    expect(row).toHaveAttribute("aria-selected", "true");
    expect(screen.queryByTestId(`tree-row-project-${encodeURIComponent(previousId)}`)).not.toBeInTheDocument();
    expect(screen.getByTestId("toolbar-project-name")).toHaveTextContent(blank.project.name);
  }

  it("installs a pending blank when an existing node is selected before the create returns", async () => {
    const { envelope, land } = await pendingBlankCreate();
    fireEvent.click(screen.getByTestId("layout-mode-tree"));
    fireEvent.click(screen.getByTestId(`tree-row-node-${encodeURIComponent("node:N-100")}`));
    expect(screen.getByTestId(`tree-row-node-${encodeURIComponent("node:N-100")}`)).toHaveAttribute("aria-selected", "true");
    const blank = await land();
    expectBlankInstalled(blank, envelope.model.project.id);
  });

  it("installs a pending blank when a node id is typed into an unapplied form before the create returns", async () => {
    const { envelope, land } = await pendingBlankCreate();
    fireEvent.click(screen.getByTestId("command-node"));
    fireEvent.change(screen.getByTestId("viewport-create-node-id"), { target: { value: "node:W4-A" } });
    expect(screen.getByTestId("viewport-create-node-id")).toHaveValue("node:W4-A");
    const blank = await land();
    expectBlankInstalled(blank, envelope.model.project.id);
    // The typed draft was never applied: the blank holds no node.
    expect(screen.queryByTestId(`tree-row-node-${encodeURIComponent("node:W4-A")}`)).not.toBeInTheDocument();
  });
});

// W-17 (Codex, reviews of #1640 and #1643). Save Handoff lists the project's
// model states before it asks anything. A listing the session outlived is
// dropped, success or failure: it cannot replace a newer status line or open
// its dialog over a newer command. A newer command is one that changed the
// model, or any project command started since (projectRequest), even one that
// left the model as it was.
describe("Save Handoff: a stale state-list response is dropped", () => {
  async function pendingStateList(options: { editFirst?: boolean } = {}) {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const envelope = await openProjectWithRecordedMismatch(model);
    const unitless = inventedOpenEnvelope(model);
    delete (unitless.model.project as { units?: unknown }).units;
    if (options.editFirst) {
      invokeMock.mockImplementation((command: string) => Promise.reject(new Error(`Unexpected command ${command}`)));
      await applyGridEditWhilePending();
      await flushPendingWork();
    }
    const pendingList = deferred<unknown>();
    const pendingCreate = deferred<LocalProjectEnvelope>();
    let createRequest: Record<string, unknown> | undefined;
    invokeMock.mockImplementation((command: string, args?: Record<string, unknown>) => {
      if (command === "list_model_states") return pendingList.promise;
      if (command === "create_local_project") {
        createRequest = args;
        return pendingCreate.promise;
      }
      if (command === "open_local_project") return Promise.resolve(unitless);
      if (command === "list_local_projects") return Promise.resolve([]);
      return Promise.reject(new Error(`Unexpected command ${command}`));
    });
    act(() => nativeMenuCommand("file.save-handoff"));
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("list_model_states", { projectId: envelope.model.project.id }));
    return { pendingList, pendingCreate, createRequest: () => createRequest };
  }

  it("keeps NEW-BLANK-SUPERSEDED when the earlier listing rejects after New Blank and an edit", async () => {
    const { pendingList, pendingCreate, createRequest } = await pendingStateList();
    queueGridEdit();
    act(() => nativeMenuCommand("file.new-blank"));
    await discardQueuedForNewBlank();
    confirmProjectUnits();
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("create_local_project", expect.any(Object)));
    await applyQueuedGridEdit();
    const blank = createRequest()!.model as PreviewModel;
    await act(async () => {
      pendingCreate.resolve(savedEnvelopeFor(blank, createRequest()!, "Created blank after the model was edited."));
      await pendingCreate.promise;
    });
    await flushPendingWork();
    const supersededMessage = `NEW-BLANK-SUPERSEDED: the new blank project "${blank.project.name}" (${blank.project.id}) was created but not opened`;
    expect(projectMessage()).toHaveTextContent(supersededMessage);
    expect(lastProjectOperation()).toBe("create_blank_superseded");
    await act(async () => {
      pendingList.reject(new Error("Invented stale state-list failure"));
      await pendingList.promise.catch(() => undefined);
    });
    await flushPendingWork();
    expect(projectMessage()).toHaveTextContent(supersededMessage);
    expect(projectMessage()).not.toHaveTextContent("Save handoff failed");
    expect(lastProjectOperation()).toBe("create_blank_superseded");
    expect(screen.queryByTestId("handoff-save-dialog")).not.toBeInTheDocument();
  });

  it("still names a current listing's failure", async () => {
    const { pendingList } = await pendingStateList();
    await act(async () => {
      pendingList.reject(new Error("Invented current state-list failure"));
      await pendingList.promise.catch(() => undefined);
    });
    await flushPendingWork();
    expect(projectMessage()).toHaveTextContent("Save handoff failed:");
    expect(projectMessage()).toHaveTextContent("Invented current state-list failure");
    expect(lastProjectOperation()).toBe("save_handoff_failed");
    expect(screen.queryByTestId("handoff-save-dialog")).not.toBeInTheDocument();
  });

  async function rejectList(pendingList: ReturnType<typeof deferred<unknown>>, message: string) {
    await act(async () => {
      pendingList.reject(new Error(message));
      await pendingList.promise.catch(() => undefined);
    });
    await flushPendingWork();
  }

  // Codex #1643 round 1: the open is refused and adopts nothing, so the model,
  // its hash and the busy state are as they were when the listing started.
  // DEL-07-11 REQ-011 (Agent 0): the recovery export's Cancel is said, as cancelled, in the product's sentence for it.
  it("keeps the recovery export's cancel when the earlier listing rejects after the recovery prompt is cancelled", async () => {
    const { pendingList } = await pendingStateList();
    act(() => nativeMenuCommand("file.open-local"));
    const dialog = await screen.findByTestId("model-document-save-dialog");
    fireEvent.click(within(dialog).getByTestId("model-document-save-cancel"));
    await waitFor(() => expect(screen.queryByTestId("model-document-save-dialog")).not.toBeInTheDocument());
    const cancelled = "Save of the stored project `project:invented-handler-open` cancelled; nothing was written.";
    expect(projectMessage()).toHaveTextContent(cancelled);
    await rejectList(pendingList, "Invented stale state-list failure");
    expect(projectMessage()).toHaveTextContent(cancelled);
    expect(projectMessage()).not.toHaveTextContent("Save handoff failed");
    expect(lastProjectOperation()).toBe("export_stored_document_cancelled");
  });

  it("keeps a completed List Local Projects result when the earlier listing rejects", async () => {
    const { pendingList } = await pendingStateList();
    act(() => nativeMenuCommand("file.list-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Listed 0 local project snapshots from the local store index."));
    await rejectList(pendingList, "Invented stale state-list failure");
    expect(projectMessage()).toHaveTextContent("Listed 0 local project snapshots from the local store index.");
    expect(lastProjectOperation()).toBe("list");
  });

  it("opens no Save Handoff dialog over a completed List Local Projects when the earlier listing resolves", async () => {
    const { pendingList } = await pendingStateList();
    act(() => nativeMenuCommand("file.list-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Listed 0 local project snapshots from the local store index."));
    await act(async () => {
      pendingList.resolve([]);
      await pendingList.promise;
    });
    await flushPendingWork();
    expect(screen.queryByTestId("handoff-save-dialog")).not.toBeInTheDocument();
    expect(projectMessage()).toHaveTextContent("Listed 0 local project snapshots from the local store index.");
    expect(lastProjectOperation()).toBe("list");
  });

  // An unsaved-edits refusal publishes without starting an operation: it advances
  // the project-command generation itself.
  it("keeps an unsaved-edits refusal when the earlier listing rejects", async () => {
    const { pendingList } = await pendingStateList({ editFirst: true });
    act(() => nativeMenuCommand("file.open-local"));
    fireEvent.click(await screen.findByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Not opened: the working model and its unsaved edits were kept."));
    await rejectList(pendingList, "Invented stale state-list failure");
    expect(projectMessage()).toHaveTextContent("Not opened: the working model and its unsaved edits were kept.");
    expect(lastProjectOperation()).toBe("open_kept_edits");
  });
});

// B3A: observable saved canonical model identity, through the shared command route.
describe("B3A saved-model marker", () => {
  it("marks an edit, save clears it, Undo differs from the saved snapshot and Redo returns clean", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
    await applyGridEditWhilePending();
    expect(screen.getByTestId("project-edited")).toHaveTextContent("Edited");
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command === "sync_native_shell_state") return Promise.resolve({});
      if (command === "save_local_project") return Promise.resolve(savedEnvelopeFor(model, args!.request!, "B3A saved"));
      return Promise.reject(new Error(command));
    });
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument());
    fireEvent.click(screen.getByTestId("workspace-undo"));
    await waitFor(() => expect(screen.getByTestId("project-edited")).toHaveTextContent("Edited"));
    fireEvent.click(screen.getByTestId("workspace-redo"));
    await waitFor(() => expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument());
  });

  it("keeps newer edits after a landed save and makes Undo to that persisted snapshot clean", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    await applyGridEditWhilePending();
    const pending = deferred<LocalProjectEnvelope>();
    let request: Record<string, unknown> | undefined;
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command === "sync_native_shell_state") return Promise.resolve({});
      if (command === "save_local_project") { request = args!.request; return pending.promise; }
      return Promise.reject(new Error(command));
    });
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(request).toBeDefined());
    fireEvent.click(screen.getByTestId("workspace-undo"));
    await act(async () => pending.resolve(savedEnvelopeFor(model, request!, "B3A landed")));
    await flushPendingWork();
    expect(screen.getByTestId("project-edited")).toHaveTextContent("Edited");
    fireEvent.click(screen.getByTestId("workspace-redo"));
    await waitFor(() => expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument());
  });
});


describe("B3A asynchronous canonical comparison", () => {
  it("ignores out-of-order hash completion and stays Edited while Undo hash is pending", async () => {
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    await applyGridEditWhilePending();
    await flushPendingWork();
    const original = hashService.computeModelHash;
    const pending: Array<{ model: PreviewModel; gate: ReturnType<typeof deferred<ModelHashEvidence | null>> }> = [];
    vi.spyOn(hashService, "computeModelHash").mockImplementation((model) => {
      const gate = deferred<ModelHashEvidence | null>(); pending.push({ model, gate }); return gate.promise;
    });
    fireEvent.click(screen.getByTestId("workspace-undo"));
    expect(screen.getByTestId("project-edited")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("workspace-redo"));
    expect(pending).toHaveLength(2);
    await act(async () => pending[1].gate.resolve(await original(pending[1].model)));
    expect(screen.getByTestId("project-edited")).toBeInTheDocument();
    await act(async () => pending[0].gate.resolve(await original(pending[0].model)));
    expect(screen.getByTestId("project-edited")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("workspace-undo"));
    expect(screen.getByTestId("project-edited")).toBeInTheDocument();
    await act(async () => pending[2].gate.resolve(await original(pending[2].model)));
    await waitFor(() => expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument());
  });

  it("retains the opened baseline through a pending hash, blocked later Open and an edit", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const opened = inventedOpenEnvelope(model);
    const original = hashService.computeModelHash;
    const gate = deferred<void>();
    let delayed = 0;
    vi.spyOn(hashService, "computeModelHash").mockImplementation(async (input) => {
      if (input.project.id === opened.model.project.id && delayed++ < 2) await gate.promise;
      return original(input);
    });
    invokeMock.mockImplementation((command: string) => command === "open_local_project" ? Promise.resolve(opened) : Promise.resolve({}));
    setTauriRuntime(true);
    act(() => nativeMenuCommand("file.open-local"));
    await waitFor(() => expect(screen.getByTestId("toolbar-project-name")).toHaveTextContent(opened.model.project.name));
    invokeMock.mockImplementation((command: string) => command === "open_local_project" ? Promise.resolve(null) : Promise.resolve({}));
    act(() => nativeMenuCommand("file.open-local"));
    await flushPendingWork();
    expect(invokeMock.mock.calls.filter(([command]) => command === "open_local_project")).toHaveLength(1);
    // C1: the Queue press waits at the gate while the open's verification runs; the change is queued once it ends.
    queueGridEdit();
    await flushPendingWork();
    expect(screen.queryByTestId("apply-intent-editor-intent-1")).not.toBeInTheDocument();
    await act(async () => gate.resolve());
    await flushPendingWork();
    await applyQueuedGridEdit();
    await flushPendingWork();
    // The runtime flag was set back after the apply with no render since: the native menu command opens the page.
    act(() => nativeMenuCommand("view.section.project"));
    expect(modelHashLine()).toHaveTextContent("integrity=not_persisted");
    expect(modelHashLine()).toHaveTextContent("source=open");
    expect(envelopeHashLine()).toHaveTextContent("source=open");
    expect(reviewValue("node:N-100-y")).toBe("0.5");
    expect(screen.getByTestId("project-edited")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("workspace-undo"));
    await waitFor(() => expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument());
  });

  it.each(["write failure", "wrong model hash", "wrong envelope hash", "wrong project identity"])("does not clear edits after %s", async (failure) => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    await applyGridEditWhilePending();
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command !== "save_local_project") return Promise.resolve({});
      if (failure === "write failure") return Promise.reject(new Error("Invented failed write"));
      const saved = savedEnvelopeFor(model, args!.request!, "Invalid response");
      if (failure === "wrong model hash") saved.model_hash = { ...saved.model_hash!, value: "sha256:wrong" };
      if (failure === "wrong envelope hash") saved.project_envelope_hash = { ...saved.project_envelope_hash!, value: "sha256:wrong" };
      if (failure === "wrong project identity") saved.summary.project_id = "project:wrong";
      return Promise.resolve(saved);
    });
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent(failure === "write failure" ? "Save failed:" : failure === "wrong project identity" ? "The save's reply could not be verified:" : HASHES_UNVERIFIED));
    expect(screen.getByTestId("project-edited")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("workspace-undo"));
    await waitFor(() => expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument());
  });
});

describe("B3A baseline ownership after asynchronous persistence", () => {
  it("blocks Save through delayed Open verification then saves the edited model", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const opened = inventedOpenEnvelope(model);
    const original = hashService.computeModelHash;
    const gate = deferred<void>();
    let delayed = 0;
    vi.spyOn(hashService, "computeModelHash").mockImplementation(async (input) => {
      if (input.project.id === opened.model.project.id && delayed++ < 2) await gate.promise;
      return original(input);
    });
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command === "open_local_project") return Promise.resolve(opened);
      if (command === "save_local_project") return Promise.resolve(savedEnvelopeFor(opened.model, args!.request!, "Newer verified save"));
      return Promise.resolve({});
    });
    setTauriRuntime(true);
    act(() => nativeMenuCommand("file.open-local"));
    await waitFor(() => expect(screen.getByTestId("toolbar-project-name")).toHaveTextContent(opened.model.project.name));
    // C1: the Queue press waits at the gate while the open's verification runs.
    queueGridEdit();
    act(() => nativeMenuCommand("file.save-local"));
    await flushPendingWork();
    expect(invokeMock.mock.calls.some(([command]) => command === "save_local_project")).toBe(false);
    await act(async () => gate.resolve());
    await flushPendingWork();
    await applyQueuedGridEdit();
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Newer verified save"));
    expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
    await act(async () => gate.resolve());
    await flushPendingWork();
    expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
    fireEvent.click(screen.getByTestId("workspace-undo"));
    await waitFor(() => expect(screen.getByTestId("project-edited")).toBeInTheDocument());
  });

  it("blocks same-ID replacement until Save releases, then preserves the reopened baseline", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    await applyGridEditWhilePending();
    const pending = deferred<LocalProjectEnvelope>();
    let request: Record<string, unknown> | undefined;
    const reopened = savedEnvelopeFor(model, { model }, "Same-ID reopened source");
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command === "save_local_project") { request = args!.request; return pending.promise; }
      if (command === "open_local_project") return Promise.resolve(reopened);
      return Promise.resolve({});
    });
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(request).toBeDefined());
    act(() => nativeMenuCommand("file.open-local"));
    await flushPendingWork();
    expect(invokeMock.mock.calls.some(([command]) => command === "open_local_project")).toBe(false);
    await act(async () => pending.resolve(savedEnvelopeFor(model, request!, "Landed save before replacement")));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Landed save before replacement"));
    act(() => nativeMenuCommand("file.open-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Same-ID reopened source"));
    await waitFor(() => expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument());
    expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
    expect(screen.getByTestId("workspace-undo")).toBeDisabled();
    expect(projectMessage()).toHaveTextContent("Same-ID reopened source");
  });
});

// PR 584 round 1, findings 1 and 2, and round 3: the Project page's line and rows say which
// stored project the session is bound to, whether this window has edited it, and when the store
// last saved it, through the session's own transitions. All data are invented.
describe("the Project page's stored-project binding", () => {
  const SAVED_AT = 1_790_000_000;
  const listing = (model: PreviewModel, updated = SAVED_AT) => [{
    project_id: model.project.id, project_name: model.project.name, storage_mode: "local_sqlite", created_at_unix: SAVED_AT, updated_at_unix: updated
  }];
  // Under the native runtime the page is opened as the native menu opens it.
  const projectPage = () => {
    if (screen.getByTestId("workspace-section-project").classList.contains("inactive")) act(() => nativeMenuCommand("view.section.project"));
    return within(screen.getByTestId("workspace-section-project")).getByTestId("project-page");
  };
  const savedLine = () => within(projectPage()).getByTestId("project-page-saved-line");

  it("keeps the stored binding when an edit lands during a first save: saved, edited in this window", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    setTauriRuntime(true);
    const pendingSave = deferred<LocalProjectEnvelope>();
    let saveRequest: Record<string, unknown> | undefined;
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command === "save_local_project") { saveRequest = args?.request; return pendingSave.promise; }
      if (command === "list_local_projects") return Promise.resolve(saveRequest ? listing(model) : []);
      return Promise.resolve({});
    });
    expect(savedLine()).toHaveTextContent(/^Not saved as a project\.$/);
    queueGridEdit();
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(saveRequest).toBeDefined());
    await applyQueuedGridEdit();
    await act(async () => {
      pendingSave.resolve(savedEnvelopeFor(model, saveRequest!, "Saved invented project under a first-save edit."));
      await pendingSave.promise;
    });
    await flushPendingWork();
    await waitFor(() => expect(savedLine()).toHaveTextContent(`Saved project; edited in this window. Latest in store: ${formatAutosaveTime(SAVED_AT * 1000)}.`));
    expect(within(projectPage()).getByTestId(`project-saved-open-${model.project.id}`)).toHaveTextContent("open now");
    expect(screen.getByTestId("project-edited")).toBeInTheDocument();
  });

  it("keeps the stored binding when an edit lands during Save as New Local Project: saved, edited in this window", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    setTauriRuntime(true);
    const pendingCreate = deferred<LocalProjectEnvelope>();
    let createRequest: Record<string, unknown> | undefined;
    // `create_local_project` takes its fields flat, not under `request`.
    invokeMock.mockImplementation((command: string, args?: Record<string, unknown>) => {
      if (command === "create_local_project") { createRequest = args; return pendingCreate.promise; }
      if (command === "list_local_projects") return Promise.resolve(createRequest ? listing(model) : []);
      return Promise.resolve({});
    });
    expect(savedLine()).toHaveTextContent(/^Not saved as a project\.$/);
    queueGridEdit();
    act(() => nativeMenuCommand("file.new-local"));
    await waitFor(() => expect(createRequest).toBeDefined());
    await applyQueuedGridEdit();
    await act(async () => {
      pendingCreate.resolve(savedEnvelopeFor(model, createRequest!, "Created invented project under a model edit."));
      await pendingCreate.promise;
    });
    await flushPendingWork();
    await waitFor(() => expect(savedLine()).toHaveTextContent(`Saved project; edited in this window. Latest in store: ${formatAutosaveTime(SAVED_AT * 1000)}.`));
    expect(within(projectPage()).getByTestId(`project-saved-open-${model.project.id}`)).toHaveTextContent("open now");
    expect(screen.getByTestId("project-edited")).toBeInTheDocument();
  });

  it("unbinds a model file opened over its stored project: not saved, and its stored row not open", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    setTauriRuntime(true);
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command === "save_local_project") return Promise.resolve(savedEnvelopeFor(model, args!.request!, "Saved invented project."));
      if (command === "list_local_projects") return Promise.resolve(listing(model));
      if (command === "open_model_document_file") {
        return Promise.resolve({ outcome: "opened", file_name: "same-id.json", byte_count: 1234, schema_status: "current", document: JSON.parse(JSON.stringify(model)) });
      }
      return Promise.resolve({});
    });
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Saved invented project."));
    await waitFor(() => expect(within(projectPage()).getByTestId(`project-saved-open-${model.project.id}`)).toHaveTextContent("open now"));
    act(() => nativeMenuCommand("file.open-model"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Opened model document same-id.json"));
    await waitFor(() => expect(savedLine()).toHaveTextContent(/^Not saved as a project\.$/));
    await waitFor(() => expect(within(projectPage()).getByTestId(`project-saved-open-${model.project.id}`)).not.toHaveTextContent("open now"));
  });

  it("names a second window's later save as the store's latest, apart from this window's own edits, on re-entering Project", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    setTauriRuntime(true);
    // This window saves revision 1 at T1; another window then saves revision 2 of the same project at T2.
    let updated = SAVED_AT;
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command === "save_local_project") return Promise.resolve(savedEnvelopeFor(model, args!.request!, "Saved invented revision 1."));
      if (command === "list_local_projects") return Promise.resolve(listing(model, updated));
      return Promise.resolve({});
    });
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Saved invented revision 1."));
    await waitFor(() => expect(savedLine()).toHaveTextContent(`Saved project; no edits in this window. Latest in store: ${formatAutosaveTime(SAVED_AT * 1000)}.`));
    act(() => nativeMenuCommand("view.section.loads"));
    await waitFor(() => expect(screen.getByTestId("workspace-section-project")).toHaveClass("inactive"));
    const later = SAVED_AT + 3_600;
    updated = later;
    await waitFor(() => expect(savedLine()).toHaveTextContent(`Saved project; no edits in this window. Latest in store: ${formatAutosaveTime(later * 1000)}.`));
    // The line does not say this window's revision 1 is the store's latest.
    expect(savedLine()).not.toHaveTextContent(/No changes since/);
    expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
  });

  it("never moves the Saved time on a refused save after a successful one; the line and the row agree", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    setTauriRuntime(true);
    let refuse = false;
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command === "save_local_project") {
        const saved = savedEnvelopeFor(model, args!.request!, refuse ? "Refused invented save." : "Saved invented project.");
        // The refused reply names another project: the session refuses it by name and the store is unchanged.
        if (refuse) saved.summary = { ...saved.summary, project_id: "project:invented-other" };
        return Promise.resolve(saved);
      }
      if (command === "list_local_projects") return Promise.resolve(listing(model));
      return Promise.resolve({});
    });
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Saved invented project."));
    const time = formatAutosaveTime(SAVED_AT * 1000);
    await waitFor(() => expect(savedLine()).toHaveTextContent(`Saved project; no edits in this window. Latest in store: ${time}.`));
    refuse = true;
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("The save's reply could not be verified: PROJECT-PERSISTENCE-RESPONSE-INTEGRITY"));
    await flushPendingWork();
    expect(savedLine()).toHaveTextContent(`Saved project; no edits in this window. Latest in store: ${time}.`);
    expect(within(projectPage()).getByTestId(`project-saved-open-${model.project.id}`)).toHaveTextContent(`saved ${time}`);
  });
});

describe("B3A persisted model comparison", () => {
  // DEL-02-05 CLM-003: the store never rewrites a model document, so a save
  // response whose model differs from the request is refused, never adopted.
  it("refuses a save response whose model differs from the request", async () => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    await applyGridEditWhilePending();
    invokeMock.mockImplementation(async (command: string, args?: { request?: Record<string, unknown> }) => {
      if (command !== "save_local_project") return {};
      const returned = savedEnvelopeFor(model, args!.request!, "Rewritten saved model");
      returned.model = { ...returned.model, schema_version: "0.4.0" };
      returned.model_hash = await hashService.computeModelHash(returned.model);
      returned.project_envelope_hash = await hashService.computeProjectEnvelopeHash({
        model: returned.model, editor_intents: returned.editor_intents, proposal: returned.proposal,
        selected_review_target: returned.selected_review_target, mechanics_result: returned.mechanics_result,
        analysis_run: returned.analysis_run, model_hash: returned.model_hash
      });
      return returned;
    });
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("The save's reply could not be verified:"));
    expect(projectMessage()).toHaveTextContent("the store never rewrites a model document");
    expect(screen.getByTestId("project-edited")).toBeInTheDocument();
  });
});

describe("B3A initial source ownership", () => {
  it("keeps untouched loading source unmarked and does not overwrite a newer save when its hash resolves", async () => {
    const model = await loadPreviewModel();
    const original = hashService.computeModelHash;
    const gate = deferred<void>();
    let calls = 0;
    vi.spyOn(hashService, "computeModelHash").mockImplementation(async (input) => {
      if (calls++ < 2) await gate.promise;
      return original(input);
    });
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
    await applyGridEditWhilePending();
    expect(screen.getByTestId("project-edited")).toBeInTheDocument();
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => command === "save_local_project"
      ? Promise.resolve(savedEnvelopeFor(model, args!.request!, "Saved ahead of initial hash")) : Promise.resolve({}));
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Saved ahead of initial hash"));
    expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
    await act(async () => gate.resolve());
    await flushPendingWork();
    expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
    fireEvent.click(screen.getByTestId("workspace-undo"));
    await waitFor(() => expect(screen.getByTestId("project-edited")).toBeInTheDocument());
    await waitFor(() => expect(invokeMock).toHaveBeenLastCalledWith("sync_native_shell_state", { state: expect.objectContaining({ modelEdited: true }) }));
  });
});


it("B3A keeps the model available when the initial canonical hash fails, without a clean saved claim", async () => {
  const original = hashService.computeModelHash;
  let calls = 0;
  vi.spyOn(hashService, "computeModelHash").mockImplementation((input) => calls++ < 2
    ? Promise.reject(new Error("Invented hash unavailable")) : original(input));
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  await flushPendingWork();
  expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
  expect(screen.getByTestId("toolbar-project-name")).not.toBeEmptyDOMElement();
  await applyGridEditWhilePending();
  expect(screen.getByTestId("project-edited")).toBeInTheDocument();
});


it("B3A verifies unchanged Historical save against its exact retained hash carrier, preserving Historical standing", async () => {
  const reference = await loadBundledMechanicsReference();
  const opened = inventedOpenEnvelope(reference.model);
  // Saved/reference evidence keeps its actual model and raw result identity.
  // The deliberately mismatched saved hash remains the oracle below.
  opened.model = structuredClone(reference.model);
  opened.summary.project_id = opened.model.project.id;
  opened.summary.project_name = opened.model.project.name;
  opened.summary.persisted_mechanics_result_count = 1;
  opened.mechanics_result = reference.source;
  opened.model_hash = mismatchedModelHash(opened.model);
  // Keep initial loading hashes distinct from the genuine saved reference's
  // model ID; no source model_ref or saved carrier is relabelled.
  vi.spyOn(previewService, "loadPreviewModel").mockResolvedValue(nativeMechanicsReplayPair().model);
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  const original = hashService.computeModelHash;
  const gate = deferred<void>();
  let openedHashes = 0;
  vi.spyOn(hashService, "computeModelHash").mockImplementation(async (input) => {
    if (input.project.id === opened.model.project.id) {
      openedHashes += 1;
      // Historical verification is first; delay the committed Open baseline
      // and live hash, so only the later verified save can clear the marker.
      if (openedHashes === 2 || openedHashes === 3) await gate.promise;
    }
    return original(input);
  });
  let saveRequest: Record<string, unknown> | undefined;
  invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
    if (command === "open_local_project") return Promise.resolve(opened);
    if (command === "save_local_project") {
      saveRequest = args!.request;
      return Promise.resolve(savedEnvelopeFor(opened.model, saveRequest!, "Historical carrier retained"));
    }
    return Promise.resolve({});
  });
  setTauriRuntime(true);
  act(() => nativeMenuCommand("file.open-local"));
  await screen.findByTestId("historical-run-context");
  expect(screen.getByTestId("project-edited")).toBeInTheDocument();
  act(() => nativeMenuCommand("file.save-local"));
  await flushPendingWork();
  expect(saveRequest).toBeUndefined();
  await act(async () => gate.resolve());
  await flushPendingWork();
  act(() => nativeMenuCommand("file.save-local"));
  await waitFor(() => expect(projectMessage()).toHaveTextContent("Historical carrier retained"));
  expect(modelHashLine()).toHaveTextContent("integrity=mismatch_review_required");
  expect(modelHashLine()).toHaveTextContent("claim_standing=retained_historical_carrier");
  expect(saveRequest!.model_hash).toEqual(opened.model_hash);
  expect(saveRequest!.model).toEqual(opened.model);
  expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
  expect(screen.getByTestId("historical-run-context")).toHaveTextContent("HISTORICAL_MODEL_HASH_MISMATCH");
  expect(screen.queryByTestId("status-pill-mechanics")).not.toBeInTheDocument();
  expect(screen.getByTestId("workspace-undo")).toBeDisabled();
  await act(async () => gate.resolve());
  await flushPendingWork();
  expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
});

// Independent-review P2: unsuccessful request initiation cannot retire a
// same-session write that subsequently lands. B3B blocks overlapping dispatch;
// the production helper tests retain reversed-completion coverage.
describe("B3A P2 landed-write observation", () => {
  it.each(["missing", "failed"])("blocks later %s Open until landed B, then retains snapshot integrity and Undo/Redo", async (openOutcome) => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const opened = await openProjectWithBothMismatchesRecorded(model);
    await applyGridEditWhilePending();
    const pending = deferred<LocalProjectEnvelope>();
    let request: Record<string, unknown> | undefined;
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command === "save_local_project") { request = args!.request; return pending.promise; }
      if (command === "open_local_project") return openOutcome === "missing" ? Promise.resolve(null) : Promise.reject(new Error("Invented later Open failure"));
      return Promise.resolve({});
    });
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(request).toBeDefined());
    expect((request!.model as PreviewModel).nodes[0].position.y).toBe(0.5);
    act(() => nativeMenuCommand("file.open-local"));
    const openMessage = openOutcome === "missing" ? "No local project snapshot found." : "Open failed: Invented later Open failure";
    await flushPendingWork();
    expect(invokeMock.mock.calls.filter(([command]) => command === "open_local_project")).toHaveLength(1);
    await act(async () => pending.resolve(savedEnvelopeFor(opened.model, request!, "Obsolete UI response, real landed B")));
    await waitFor(() => expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument());
    act(() => nativeMenuCommand("file.open-local"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent(openMessage));
    expect(modelHashLine()).toHaveTextContent("integrity=verified_match");
    expect(envelopeHashLine()).toHaveTextContent("integrity=verified_match");
    expect(reviewValue("node:N-100-y")).toBe("0.5");
    fireEvent.click(screen.getByTestId("workspace-undo"));
    await waitFor(() => expect(screen.getByTestId("project-edited")).toBeInTheDocument());
    expect(reviewValue("node:N-100-y")).toBe("0");
    fireEvent.click(screen.getByTestId("workspace-redo"));
    await waitFor(() => expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument());
    expect(reviewValue("node:N-100-y")).toBe("0.5");
  });

  it.each([true, false])("serializes Saves through verification and preserves canonical Undo/Redo (later response valid=%s)", async (laterValid) => {
    const model = await loadPreviewModel();
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    await applyGridEditWhilePending();
    const first = deferred<LocalProjectEnvelope>();
    const second = deferred<LocalProjectEnvelope>();
    const requests: Record<string, unknown>[] = [];
    invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
      if (command === "save_local_project") {
        requests.push(args!.request!);
        return requests.length === 1 ? first.promise : second.promise;
      }
      return Promise.resolve({});
    });
    act(() => nativeMenuCommand("file.save-local"));
    await waitFor(() => expect(requests).toHaveLength(1));
    fireEvent.click(screen.getByTestId("workspace-undo"));
    act(() => nativeMenuCommand("file.save-local"));
    await flushPendingWork();
    expect(requests).toHaveLength(1);
    const firstResponse = savedEnvelopeFor(model, requests[0], "First response B");
    const original = hashService.computeModelHash;
    const gate = deferred<void>();
    let firstVerifying = false;
    vi.spyOn(hashService, "computeModelHash").mockImplementation(async (input) => {
      if (input === firstResponse.model) { firstVerifying = true; await gate.promise; }
      return original(input);
    });
    try {
      await act(async () => first.resolve(firstResponse));
      await waitFor(() => expect(firstVerifying).toBe(true));
      act(() => nativeMenuCommand("file.save-local"));
      await flushPendingWork();
      expect(requests).toHaveLength(1);
      await act(async () => gate.resolve());
      await flushPendingWork();
      act(() => nativeMenuCommand("file.save-local"));
      await waitFor(() => expect(requests).toHaveLength(2));
      const secondResponse = savedEnvelopeFor(model, requests[1], "Second response A");
      if (!laterValid) secondResponse.model_hash = { ...secondResponse.model_hash!, value: "sha256:unverified-later-claim" };
      await act(async () => second.resolve(secondResponse));
      // C (round four): a reply whose hashes do not verify is never said as saved.
      await waitFor(() => expect(projectMessage()).toHaveTextContent(laterValid ? "Second response A" : HASHES_UNVERIFIED));
      if (laterValid) expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
      else expect(screen.getByTestId("project-edited")).toBeInTheDocument();
      await act(async () => gate.resolve());
      await flushPendingWork();
      if (laterValid) expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
      else expect(screen.getByTestId("project-edited")).toBeInTheDocument();
      expect(reviewValue("node:N-100-y")).toBe("0");
      fireEvent.click(screen.getByTestId("workspace-redo"));
      await waitFor(() => laterValid
        ? expect(screen.getByTestId("project-edited")).toBeInTheDocument()
        : expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument());
      expect(reviewValue("node:N-100-y")).toBe("0.5");
      fireEvent.click(screen.getByTestId("workspace-undo"));
      await waitFor(() => laterValid
        ? expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument()
        : expect(screen.getByTestId("project-edited")).toBeInTheDocument());
      expect(projectMessage()).toHaveTextContent(laterValid ? "Second response A" : HASHES_UNVERIFIED);
    } finally { await act(async () => gate.resolve()); }
  });
});


describe("B3B synchronous project ownership", () => {
  it("rejects all five native project commands in the same turn and while List owns busy", async () => {
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    const pending = deferred<[]>();
    invokeMock.mockImplementation((command: string) => command === "list_local_projects" ? pending.promise : Promise.resolve(null));
    setTauriRuntime(true);
    act(() => {
      nativeMenuCommand("file.list-local");
      for (const id of ["new-local", "new-blank", "open-local", "save-local", "list-local"]) nativeMenuCommand(`file.${id}`);
    });
    await flushPendingWork();
    expect(invokeMock.mock.calls.filter(([name]) => /^(create|open|save|list)_local_project/.test(name)).map(([name]) => name)).toEqual(["list_local_projects"]);
    expect(invokeMock).toHaveBeenCalledWith("sync_native_shell_state", { state: expect.objectContaining({ projectBusy: true }) });
    await act(async () => { pending.resolve([]); await pending.promise; });
    // The listing shows the Project page, which then reads the store itself: the last shell sync,
    // not the last command, says the project is no longer busy.
    await waitFor(() => expect(invokeMock.mock.calls.filter(([name]) => name === "sync_native_shell_state").at(-1)).toEqual(
      ["sync_native_shell_state", { state: expect.objectContaining({ projectBusy: false }) }]));
    expect(screen.getByTestId("workspace-section-project")).toBeVisible();
  });
});

it("B3B observes landed Save only when delayed verification completes", async () => {
  const model = await loadPreviewModel();
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  const pending = deferred<LocalProjectEnvelope>();
  let request: Record<string, unknown> | undefined;
  invokeMock.mockImplementation((command: string, args?: { request?: Record<string, unknown> }) => {
    if (command === "save_local_project") { request = args!.request; return pending.promise; }
    return Promise.resolve({});
  });
  setTauriRuntime(true);
  act(() => nativeMenuCommand("file.save-local"));
  await waitFor(() => expect(request).toBeDefined());
  const saved = savedEnvelopeFor(model, request!, "Observed delayed save");
  const gate = deferred<void>();
  const original = hashService.computeModelHash;
  let verifying = false;
  vi.spyOn(hashService, "computeModelHash").mockImplementation(async (input) => {
    if (input === saved.model) { verifying = true; await gate.promise; }
    return original(input);
  });
  vi.useFakeTimers({ toFake: ["Date"] });
  try {
    vi.setSystemTime(new Date("2026-09-20T10:00:00Z"));
    await act(async () => pending.resolve(saved));
    await waitFor(() => expect(verifying).toBe(true));
    act(() => nativeMenuCommand("file.open-local"));
    expect(invokeMock.mock.calls.some(([command]) => command === "open_local_project")).toBe(false);
    vi.setSystemTime(new Date("2026-09-20T11:00:00Z"));
    await act(async () => gate.resolve());
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Observed delayed save"));
    expect(modelHashLine()).toHaveTextContent("observed_at=2026-09-20T11:00:00.000Z");
    expect(envelopeHashLine()).toHaveTextContent("observed_at=2026-09-20T11:00:00.000Z");
  } finally { gate.resolve(); vi.useRealTimers(); }
});

it("B3B projects native busy state before a model has loaded", async () => {
  const loading = deferred<PreviewModel>();
  const listing = deferred<[]>();
  invokeMock.mockImplementation((command: string) => {
    if (command === "load_preview_model") return loading.promise;
    if (command === "list_local_projects") return listing.promise;
    return Promise.resolve({});
  });
  setTauriRuntime(true);
  render(<App />);
  await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("load_preview_model", undefined));
  act(() => nativeMenuCommand("file.list-local"));
  await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("sync_native_shell_state", { state: expect.objectContaining({ projectName: null, projectBusy: true }) }));
  act(() => nativeMenuCommand("file.new-blank"));
  expect(invokeMock.mock.calls.some(([command]) => command === "create_local_project")).toBe(false);
  await act(async () => { listing.resolve([]); await listing.promise; });
  await waitFor(() => expect(invokeMock).toHaveBeenLastCalledWith("sync_native_shell_state", { state: expect.objectContaining({ projectName: null, projectBusy: false }) }));
});

it.each([["Save", "file.save-local", "save_local_project", null], ["Save", "file.save-local", "save_local_project", undefined], ["Create", "file.new-local", "create_local_project", null], ["Create", "file.new-local", "create_local_project", undefined]] as const)("B3B handles malformed fulfilled %s response without a second catch error (%s, %s, %s)", async (label, menu, service, response) => {
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  invokeMock.mockImplementation((command: string) => command === service ? Promise.resolve(response) : Promise.resolve({}));
  setTauriRuntime(true);
  act(() => nativeMenuCommand(menu));
  // The command returned, so the store may hold the write: its reply could not be verified (DEL-07-11 repair e).
  await waitFor(() => expect(projectMessage()).toHaveTextContent(`The ${label.toLowerCase()}'s reply could not be verified: PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the store returned no readable reply`));
  await waitFor(() => expect(screen.getByTestId("project-save")).toBeEnabled());
  expect(modelHashLine()).toHaveTextContent("integrity=persistence_verification_not_run_this_session");
  expect(envelopeHashLine()).toHaveTextContent("integrity=persistence_verification_not_run_this_session");
});

// Existing review journeys explicitly enter the retained multi-change workflow.
function openNodeGridReview() {
  const summary = screen.getByTestId("node-grid-review-disclosure");
  if (summary.getAttribute("aria-expanded") !== "true") fireEvent.click(summary);
}

// The shared review table opens one cell editor at a time; retain any prior raw draft first.
function reviewEditor(cell: string): HTMLInputElement {
  const table = screen.getByTestId("engineering-table-review");
  const existing = table.querySelector<HTMLInputElement>("input");
  const split = cell.lastIndexOf("-"); const row = cell.slice(0, split); const column = cell.slice(split + 1);
  if (existing?.getAttribute("aria-label")?.startsWith(`${row} ${column.length === 1 ? column.toUpperCase() : column === "label" ? "Label" : "Provenance"}`)) return existing;
  const keep = table.querySelector<HTMLButtonElement>('[data-table-action="apply"]');
  if (keep) fireEvent.click(keep);
  fireEvent.doubleClick(screen.getByTestId(`review-cell-${cell}`));
  return table.querySelector<HTMLInputElement>("input")!;
}

function reviewValue(cell: string): string {
  const table = screen.getByTestId("engineering-table-review");
  const button = table.querySelector<HTMLButtonElement>(`[data-testid="review-cell-${cell}"]`);
  if (button) return button.textContent ?? "";
  const input = table.querySelector<HTMLInputElement>("input");
  if (!input) throw new Error(`Missing review cell ${cell}`);
  return input.value;
}

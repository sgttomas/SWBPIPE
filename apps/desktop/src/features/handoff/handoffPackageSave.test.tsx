import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createHash } from "node:crypto";
import { afterEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import demoModel from "../../../../../fixtures/product_preview/invented_demo_model.json";
import everySlotModel from "../../../../../fixtures/model_document/invented_every_slot_model.json";
import { App } from "../../App";
import { canonicalJsonString, computeModelHash, computeProjectEnvelopeHash } from "../../services/hashService";
import type { ModelStateSummary, StateLabels } from "../../services/modelStateService";
import type { LocalProjectEnvelope, ModelHashEvidence, PreviewModel } from "../../types";
import { isMenuCommandId } from "../workspace/menuCommands";
import { WindowCannotWriteRefusal } from "../../services/nativeIngress";
import { projectStatusWords } from "../workspace/projectOutcome";
import { fromDiagnostics, writerUnconfirmed } from "../workspace/outcomeWords";
import { MODEL_DOC_SAVE_INTENT_REQUIRED, prepareModelDocumentSave } from "../model-file/modelDocumentSave";
import {
  HANDOFF_NEW_STATE_LABEL,
  HANDOFF_PACKAGE_ROUTE_ID,
  HANDOFF_SAVE_DESKTOP_ONLY,
  HANDOFF_SAVE_INTENT_LABEL,
  HANDOFF_SAVE_RECEIPT_INVALID,
  HANDOFF_SAVE_ROUTE,
  defaultHandoffStateName,
  findBasisState,
  handoffBasis,
  handoffBasisFailed,
  handoffSaveFailed,
  handoffSaveMessage,
  readHandoffOutcome,
  saveHandoffPackage,
  type HandoffSaveArgs
} from "./handoffPackageSave";

// DEL-15-01 W-6b: File > Save Handoff…. The native command's own checks
// (admission, basis state, manifest, publication, verifier) are the Rust tests
// in src-tauri/src/handoff_package.rs; these are the webview's adapters, the
// intent and basis controls and the menu wiring.

afterEach(() => {
  vi.restoreAllMocks();
  invokeMock.mockReset();
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

const DEMO = demoModel as unknown as PreviewModel;

function setTauriRuntime() {
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
}

function nativeMenuCommand(command: string) {
  window.dispatchEvent(new CustomEvent("openpipestress-native-menu-command", { detail: command }));
}

async function hashOf(model: unknown): Promise<ModelHashEvidence> {
  return (await computeModelHash(model as PreviewModel))!;
}

function state(overrides: Partial<ModelStateSummary>): ModelStateSummary {
  return {
    state_name: "Invented state", tags: [], notes: [], assumptions: [],
    project_id: DEMO.project.id, state_id: "state:00000000000000000000000000000001", state_kind: "design_snapshot",
    created_at: "2026-10-24T10:00:00.000Z", parent_state_id: null, model_hash: "sha256:" + "0".repeat(64),
    record_hash: "record", labels_updated_at: "2026-10-24T10:00:00.000Z", child_state_ids: [], analysis_status: ["HUMAN_REVIEW_REQUIRED"],
    ...overrides
  };
}

describe("Save Handoff…: adapters", () => {
  it("names a new basis state \"Handoff <local date>\"", () => {
    expect(defaultHandoffStateName(new Date(2026, 9, 24, 23, 30))).toBe("Handoff 2026-10-24");
    expect(defaultHandoffStateName(new Date(2027, 0, 5))).toBe("Handoff 2027-01-05");
  });

  it("finds the project's saved state of exactly this model hash, else asks for a new one", async () => {
    const hash = (await hashOf(DEMO)).value;
    const states = [state({ model_hash: "sha256:" + "1".repeat(64) }), state({ state_id: "state:match", model_hash: hash, state_kind: "comparison_basis" }),
      state({ state_id: "state:other-project", project_id: "project:other", model_hash: hash })];
    expect(findBasisState(states, DEMO.project.id, hash)?.state_id).toBe("state:match");
    expect(handoffBasis(states, DEMO.project.id, hash)).toEqual({ kind: "existing", state: states[1] });
    expect(handoffBasis(states.slice(0, 1), DEMO.project.id, hash, new Date(2026, 9, 24))).toEqual({ kind: "new", defaultName: "Handoff 2026-10-24" });
    expect(findBasisState([states[2]], DEMO.project.id, hash)).toBeNull();
  });

  it("admits the model bytes as W-6a does, under the governed handoff route", async () => {
    const preparation = await prepareModelDocumentSave({ model: DEMO, modelHash: await hashOf(DEMO), explicitLocalPrivateIntent: true, route: HANDOFF_SAVE_ROUTE });
    if (preparation.status !== "ready") throw new Error("demo refused");
    expect(preparation.args.canonicalText).toBe(await canonicalJsonString(DEMO));
    expect(preparation.args.screening).toMatchObject({
      route_id: HANDOFF_PACKAGE_ROUTE_ID, export_context: "local_private", explicit_local_private_intent: true, lossless_required: true, exact_payload_match: true,
      payload_sha256: `sha256:${createHash("sha256").update(preparation.args.canonicalText).digest("hex")}`
    });
    expect(preparation.args.localFirstEvidence).toMatchObject({ route_id: HANDOFF_PACKAGE_ROUTE_ID, blocked: false, explicit_local_private_intent: true });
    const refused = await prepareModelDocumentSave({ model: DEMO, modelHash: await hashOf(DEMO), explicitLocalPrivateIntent: false, route: HANDOFF_SAVE_ROUTE });
    expect(refused.status === "refused" && refused.diagnostics.map((item) => [item.code, item.message])).toEqual([
      [MODEL_DOC_SAVE_INTENT_REQUIRED, `Saving the model document needs the explicit choice "${HANDOFF_SAVE_INTENT_LABEL}".`]
    ]);
    // A quarantined record refuses under this route too (W-6a's screening).
    const quarantined = structuredClone(everySlotModel) as unknown as Record<string, any>;
    quarantined.materials[0].provenance_record.review_status = "quarantined";
    const blocked = await prepareModelDocumentSave({ model: quarantined as unknown as PreviewModel, modelHash: await hashOf(quarantined), explicitLocalPrivateIntent: true, route: HANDOFF_SAVE_ROUTE });
    expect(blocked.status === "refused" && blocked.diagnostics.map((item) => [item.code, item.path])).toEqual([["PROTECTED_CONTENT_BLOCKED", "materials[0].provenance_record"]]);
  });

  it("reads the native outcome strictly and checks the receipt against the request", async () => {
    const hash = (await hashOf(DEMO)).value;
    const saved = { outcome: "saved", package_name: "invented.swbhandoff", model_hash: hash, export_hash: "sha256:" + "a".repeat(64),
      basis_state_id: "state:x", replaced_existing: false, durability: "durable", warnings: [] };
    expect(readHandoffOutcome(saved)).toEqual(saved);
    expect(readHandoffOutcome({ outcome: "cancelled" })).toEqual({ outcome: "cancelled" });
    for (const garbage of [null, { outcome: "saved" }, { ...saved, export_hash: "sha256:short" }, { ...saved, warnings: [{ code: 1 }] }]) {
      expect(readHandoffOutcome(garbage)).toMatchObject({ outcome: "refused", diagnostics: [{ code: HANDOFF_SAVE_RECEIPT_INVALID }] });
    }
    const args = { canonicalText: "{}", claimedModelHash: hash, basisStateId: "state:x", packageLabel: "Invented" } as unknown as HandoffSaveArgs;
    expect(await saveHandoffPackage(args)).toMatchObject({ outcome: "refused", diagnostics: [{ code: HANDOFF_SAVE_DESKTOP_ONLY }] });
    setTauriRuntime();
    invokeMock.mockResolvedValueOnce(saved).mockResolvedValueOnce({ ...saved, basis_state_id: "state:other" });
    expect(await saveHandoffPackage(args)).toEqual(saved);
    expect(await saveHandoffPackage(args)).toMatchObject({ outcome: "refused", diagnostics: [{ code: HANDOFF_SAVE_RECEIPT_INVALID }] });
  });

  // The wording piece's third defect (Agent 0): a package the native save wrote, whose receipt does not name the
  // session's model hash and basis state ("do not rely on it"), was said "Not saved". It is written without its reply
  // being confirmed.
  it("tells an invalid receipt as a save not confirmed, never as not saved", () => {
    const diagnostic = { code: HANDOFF_SAVE_RECEIPT_INVALID, path: "", message: "The saved package p.swbhandoff does not name the session's model hash and basis state; do not rely on it." };
    const outcome = handoffSaveMessage({ outcome: "refused", diagnostics: [diagnostic] });
    expect(outcome.kind).toBe("unconfirmed");
    expect(projectStatusWords({ operation: "save_handoff_unconfirmed", outcome } as never)).toBe("Save not confirmed");
    // Commits 17 and 18 (decisions 25 and 26): class (ii), the package may have been written; its own sentence behind Details.
    expect("said" in outcome && outcome.said).toMatchObject({ line: "the handoff package may have been written. If you chose a place for it, check there before saving it again.", code: HANDOFF_SAVE_RECEIPT_INVALID });
    expect("said" in outcome && outcome.said?.details.join(" ")).toContain(diagnostic.message);
  });

  // Commit 10 (the second reader's blocking 4; Agent 0's words): the package write refused INGRESS-RAW-BODY-REQUIRED may
  // have been published by its first send: "Save not confirmed", never "Not saved". A read of the saved states wrote
  // nothing and stays "could not be read".
  it("tells a package write refused INGRESS-RAW-BODY-REQUIRED as not confirmed, never as not saved", () => {
    const error = new Error("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_handoff_package`'s arguments as raw UTF-8 JSON bytes.");
    const outcome = handoffSaveFailed(error);
    expect(outcome.kind).toBe("unconfirmed");
    expect(projectStatusWords({ operation: "save_handoff_unconfirmed", outcome } as never)).toBe("Save not confirmed");
    expect("said" in outcome && outcome.said).toEqual(writerUnconfirmed("handoff", "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_handoff_package`'s arguments as raw UTF-8 JSON bytes."));
    expect(handoffSaveFailed(error, "", "read-states").kind).toBe("not-done");
  });

  // Round one, B3 (Agent 0's words): a package write begun after the window could no longer write wrote nothing. With a
  // basis state this command saved before, its name stays in the statement.
  it("tells a package write begun after the window knew as not written, the basis state it saved first named", () => {
    const sentence = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_handoff_package`'s arguments as raw UTF-8 JSON bytes.";
    const kept = handoffSaveFailed(new WindowCannotWriteRefusal(sentence, true), " Saved model state Basis A as the handoff basis; it stays saved.", "write", "Basis A");
    expect(kept.kind).toBe("not-done");
    expect(projectStatusWords({ operation: "save_handoff_failed", outcome: kept } as never)).toBe("Not saved");
    expect("said" in kept && kept.said).toMatchObject({
      line: "this window can no longer save or export the model, so the handoff package was not written. The basis state \"Basis A\" saved for it stays saved.",
      // The basis note stays behind Details, as the unconfirmed form keeps it (round two's B3).
      code: "INGRESS-RAW-BODY-REQUIRED", details: [sentence, "Saved model state Basis A as the handoff basis; it stays saved."]
    });
    const none = handoffSaveFailed(new WindowCannotWriteRefusal(sentence, true));
    expect("said" in none && none.said?.line).toBe("this window can no longer save or export the model, so this attempt wrote nothing.");
    // The basis write itself begun after the window knew: nothing of the handoff was written.
    const basis = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_model_state`'s arguments as raw UTF-8 JSON bytes.";
    const basisCertain = handoffBasisFailed(new WindowCannotWriteRefusal(basis, true));
    expect(basisCertain.kind).toBe("not-done");
    expect("said" in basisCertain && basisCertain.said?.line).toBe("this window can no longer save or export the model, so this attempt wrote nothing.");
    // The call that met the fault keeps its unconfirmed forms (the sixth form for the basis).
    expect(handoffSaveFailed(new WindowCannotWriteRefusal(sentence, false), "", "write", "Basis A").kind).toBe("unconfirmed");
    expect(handoffBasisFailed(new WindowCannotWriteRefusal(basis, false)).kind).toBe("unconfirmed");
  });

  // Round two's B1 (Agent 0's words): the handoff tells the whole command, a project it saved first included.
  it("tells a certain refusal after the project was saved first: the project only, or the project and the basis state", () => {
    const sentence = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_handoff_package`'s arguments as raw UTF-8 JSON bytes.";
    const basis = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_model_state`'s arguments as raw UTF-8 JSON bytes.";
    const projectOnly = handoffBasisFailed(new WindowCannotWriteRefusal(basis, true), true);
    expect("said" in projectOnly && projectOnly.said?.line).toBe("this window can no longer save or export the model, so the handoff package was not written. The project was saved first.");
    const packageAfterProject = handoffSaveFailed(new WindowCannotWriteRefusal(sentence, true), "", "write", null, true);
    expect("said" in packageAfterProject && packageAfterProject.said?.line).toBe("this window can no longer save or export the model, so the handoff package was not written. The project was saved first.");
    const both = handoffSaveFailed(new WindowCannotWriteRefusal(sentence, true), "", "write", "Basis A", true);
    expect(both.kind).toBe("not-done");
    expect("said" in both && both.said?.line).toBe("this window can no longer save or export the model, so the handoff package was not written. The project was saved first, and the basis state \"Basis A\" saved for it stays saved.");
    // With no project saved first, the forms of round one stand.
    const alone = handoffBasisFailed(new WindowCannotWriteRefusal(basis, true));
    expect("said" in alone && alone.said?.line).toBe("this window can no longer save or export the model, so this attempt wrote nothing.");
  });

  it("states every outcome on one status line", () => {
    const saved = { outcome: "saved" as const, package_name: "p.swbhandoff", model_hash: "sha256:m", export_hash: "sha256:e", basis_state_id: "state:s",
      replaced_existing: true, durability: "durable", warnings: [{ code: "MODEL-LIBRARY-REF-UNRESOLVED", path: "materials[0].provenance_record.library_ref", message: "m" }] };
    expect(handoffSaveMessage(saved).message).toBe("Saved handoff package p.swbhandoff (model hash sha256:m; export hash sha256:e; basis state state:s). Warnings: MODEL-LIBRARY-REF-UNRESOLVED at materials[0].provenance_record.library_ref.");
    expect(handoffSaveMessage({ ...saved, warnings: [], durability: "saved_durability_uncertain" }).message).toContain("durability is uncertain");
    expect(handoffSaveMessage({ outcome: "cancelled" }, "Saved model state \"H\" (state:s) as the handoff basis; it stays saved.").message)
      .toBe("Save handoff cancelled; nothing was written. Saved model state \"H\" (state:s) as the handoff basis; it stays saved.");
    expect(handoffSaveMessage({ outcome: "refused", diagnostics: [{ code: "HANDOFF-UNIT-UNDERIVABLE", path: "project.units.stress", message: "m" }] }).message)
      .toBe("Save handoff refused: HANDOFF-UNIT-UNDERIVABLE at project.units.stress: m");
  });
});

type SaveStateRequest = { project_id: string; expected_base: string; model_hash: string; state_kind: string; parent_state_id: string | null; labels: StateLabels };

/** A fake of the native commands the flow uses: the store's states, Save Local
 * Project, Save Model State and the handoff save. */
function nativeHost(options: { states?: ModelStateSummary[]; handoff?: (args: HandoffSaveArgs) => unknown } = {}) {
  // The store's envelope hash is the true hash of what it stored, computed as the store computes it, and a state is
  // saved only against that base: the session verifies the save's reply before it records a base (DEL-07-11 C3).
  const store = { states: [...(options.states ?? [])], projectStored: false, sequence: 0, committedEnvelopeHash: null as string | null };
  invokeMock.mockImplementation((command: string, raw?: Record<string, unknown>) => {
    const args = raw ?? {};
    switch (command) {
      case "sync_native_shell_state":
        return Promise.resolve(null);
      case "check_model_library_refs":
        return Promise.resolve([]);
      case "list_model_states":
        return Promise.resolve(store.states.filter((item) => item.project_id === args.projectId));
      case "find_local_project":
        return Promise.resolve(null);
      case "save_local_project": {
        const request = args.request as { model: PreviewModel; model_hash: ModelHashEvidence };
        store.projectStored = true;
        const envelope = { model: request.model, editor_intents: [], proposal: null, selected_review_target: null, mechanics_result: null, analysis_run: null, model_hash: request.model_hash };
        return computeProjectEnvelopeHash(envelope).then((hash) => {
          store.committedEnvelopeHash = hash!.value;
          return {
            ...envelope,
            summary: { project_id: request.model.project.id, project_name: request.model.project.name, message: "Saved current project model snapshot without external file copies." },
            project_envelope_hash: hash, model_document_version: null
          } as unknown as LocalProjectEnvelope;
        });
      }
      case "save_model_state": {
        const request = args.request as SaveStateRequest;
        if (!store.projectStored || request.expected_base !== store.committedEnvelopeHash) return Promise.reject(`MODEL-STATE-PROJECT-MISSING: project \`${request.project_id}\` has no stored local project.`);
        const created = state({ ...request.labels, state_id: `state:${String(++store.sequence).padStart(32, "0")}`, state_kind: request.state_kind as ModelStateSummary["state_kind"], model_hash: request.model_hash, parent_state_id: request.parent_state_id });
        store.states.unshift(created);
        return Promise.resolve({ outcome: "saved", state: created, message: "Saved." });
      }
      case "save_handoff_package": {
        const handoff = args as unknown as HandoffSaveArgs;
        return Promise.resolve(options.handoff ? options.handoff(handoff) : {
          outcome: "saved", package_name: "invented-demo-loop-01.swbhandoff", model_hash: handoff.claimedModelHash, export_hash: "sha256:" + "e".repeat(64),
          basis_state_id: handoff.basisStateId, replaced_existing: false, durability: "durable", warnings: []
        });
      }
      default:
        return Promise.reject(new Error(`Unexpected command ${command}`));
    }
  });
  return store;
}

const calls = (command: string) => invokeMock.mock.calls.filter(([name]) => name === command).map(([, args]) => args as Record<string, unknown>);
const writes = () => invokeMock.mock.calls.map(([name]) => name as string).filter((name) => ["save_local_project", "save_model_state", "save_handoff_package"].includes(name));
const projectMessage = () => screen.getByTestId("local-project-message");

async function renderApp() {
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  await screen.findByTestId(`tree-row-project-${encodeURIComponent(DEMO.project.id)}`);
}

describe("File > Save Handoff…", () => {
  it("is a File menu command whenever a model is open; the browser preview refuses it by name", async () => {
    expect(isMenuCommandId("file.save-handoff")).toBe(true);
    await renderApp();
    fireEvent.click(screen.getByTestId("menu-file"));
    const item = await screen.findByTestId("menu-item-file.save-handoff");
    expect(item).toHaveTextContent("Save Handoff…");
    expect(item).toBeEnabled();
    fireEvent.click(item);
    await waitFor(() => expect(projectMessage()).toHaveTextContent(`Save handoff refused: ${HANDOFF_SAVE_DESKTOP_ONLY}`));
    expect(screen.queryByTestId("handoff-save-dialog")).not.toBeInTheDocument();
  });

  it("with a saved state of this model: names it, asks for the explicit intent, then saves through the native command", async () => {
    await renderApp();
    setTauriRuntime();
    const hash = (await hashOf(DEMO)).value;
    const basis = state({ state_id: "state:invented-basis", model_hash: hash, state_name: "Invented basis" });
    nativeHost({ states: [basis] });
    act(() => nativeMenuCommand("file.save-handoff"));
    const dialog = await screen.findByTestId("handoff-save-dialog");
    expect(within(dialog).getByTestId("handoff-save-basis")).toHaveTextContent(`Basis state: "Invented basis" (state:invented-basis)`);
    expect(within(dialog).queryByTestId("handoff-save-state-confirm")).not.toBeInTheDocument();
    expect(within(dialog).getByText(HANDOFF_SAVE_INTENT_LABEL)).toBeInTheDocument();
    expect(within(dialog).getByTestId("handoff-save-intent")).not.toBeChecked();
    expect(within(dialog).getByTestId("handoff-save-label")).toHaveValue(DEMO.project.name);
    expect(within(dialog).getByTestId("handoff-save-confirm")).toBeDisabled();
    expect(document.activeElement).toBe(within(dialog).getByTestId("handoff-save-cancel"));
    expect(screen.getByTestId("desktop-preview-shell")).toHaveAttribute("inert");
    fireEvent.click(within(dialog).getByTestId("handoff-save-intent"));
    // An empty label holds the save back.
    fireEvent.change(within(dialog).getByTestId("handoff-save-label"), { target: { value: "  " } });
    expect(within(dialog).getByTestId("handoff-save-confirm")).toBeDisabled();
    fireEvent.change(within(dialog).getByTestId("handoff-save-label"), { target: { value: "Invented handoff label" } });
    fireEvent.click(within(dialog).getByTestId("handoff-save-confirm"));
    await waitFor(() => expect(projectMessage()).toHaveTextContent(
      `Saved handoff package invented-demo-loop-01.swbhandoff (model hash ${hash}; export hash sha256:${"e".repeat(64)}; basis state state:invented-basis).`
    ));
    expect(writes()).toEqual(["save_handoff_package"]);
    const sent = calls("save_handoff_package")[0] as unknown as HandoffSaveArgs;
    expect(sent.canonicalText).toBe(await canonicalJsonString(DEMO));
    expect(sent.claimedModelHash).toBe(hash);
    expect(sent.basisStateId).toBe("state:invented-basis");
    expect(sent.packageLabel).toBe("Invented handoff label");
    expect(sent.screening.route_id).toBe(HANDOFF_PACKAGE_ROUTE_ID);
    expect(sent.localFirstEvidence.route_id).toBe(HANDOFF_PACKAGE_ROUTE_ID);
  });

  // Round three's S1 and S3 (Agent 0, decisions 24; Astra's handoff-after-basis and handoff-basis-receipt probes): each of
  // the handoff's two writes told as itself.
  async function saveWithNewBasis(name: string) {
    act(() => nativeMenuCommand("file.save-handoff"));
    const dialog = await screen.findByTestId("handoff-save-dialog");
    fireEvent.click(within(dialog).getByTestId("handoff-save-intent"));
    fireEvent.click(within(dialog).getByTestId("handoff-save-state-confirm"));
    fireEvent.change(within(dialog).getByTestId("handoff-save-state-name"), { target: { value: name } });
    fireEvent.click(within(dialog).getByTestId("handoff-save-confirm"));
  }
  it("S1: the package refused after its basis state was saved: \"Not saved\", the package not written and the basis state kept", async () => {
    const diag = { code: "HANDOFF-PUBLISH-FAILED", path: "", message: "The staging folder could not be created (Permission denied (os error 13)); nothing was written." };
    const store = nativeHost({ handoff: () => ({ outcome: "refused", diagnostics: [diag] }) });
    await renderApp();
    setTauriRuntime();
    await saveWithNewBasis("Cooling loop basis");
    await waitFor(() => expect(screen.getByTestId("project-outcome-band-code")).toHaveTextContent(diag.code));
    expect(screen.getByTestId("project-outcome-band-lead")).toHaveTextContent(/^Not saved$/);
    expect(screen.getByTestId("project-outcome-band-message").textContent).toBe('the handoff package was not written; the basis state "Cooling loop basis" saved for it stays saved.');
    expect(store.states.map((item) => item.state_name)).toContain("Cooling loop basis");
    // The native sentence, word for word, behind Details.
    expect(screen.getByTestId("project-outcome-band-details").textContent).toContain(`${diag.code}: ${diag.message}`);
  });
  // Commit 17 (Agent 0, decision 25, A; wording/c17-handoff-refusal-table.md): the package's refusals by class, with a new
  // basis state and with an existing one. Codes from the table: (i) HANDOFF-PUBLISH-FAILED, (ii) HANDOFF-DESTINATION-CHANGED
  // (the swap not undone: the new package is at the destination), (iii) HANDOFF-BASIS-STATE-MISSING.
  const CLASS_I = { code: "HANDOFF-PUBLISH-FAILED", path: "", message: "The staging folder could not be created (Permission denied (os error 13)); nothing was written." };
  const CLASS_II = { code: "HANDOFF-DESTINATION-CHANGED", path: "", message: "`Loop.swbhandoff` changed while the package was written (it is no longer the handoff package that was there); nothing was replaced. Save again. The folder that was there is now Loop.swbhandoff.staging-1; the new package is `Loop.swbhandoff`. Check both before deleting either." };
  // Commit 18 (decision 26): the memory refusal before the chooser is (ii) too; the words are true with no place chosen.
  const CLASS_II_BEFORE_CHOOSER = { code: "STORE-READ-MEMORY-UNAVAILABLE", path: "", message: "The memory pool refused the response to Save Handoff (invented). Nothing was written." };
  const CLASS_III = { code: "HANDOFF-BASIS-STATE-MISSING", path: "", message: "Project `project:invented-demo-loop-01` has no saved state `state:00000000000000000000000000000001`; the handoff needs its saved basis state." };
  async function saveWithExistingBasis() {
    const hash = (await hashOf(DEMO)).value;
    return state({ state_id: "state:invented-basis", model_hash: hash, state_name: "Invented basis" });
  }
  async function confirmExisting() {
    act(() => nativeMenuCommand("file.save-handoff"));
    const dialog = await screen.findByTestId("handoff-save-dialog");
    fireEvent.click(within(dialog).getByTestId("handoff-save-intent"));
    fireEvent.click(within(dialog).getByTestId("handoff-save-confirm"));
  }
  it.each([
    ["(i), a new basis", CLASS_I, true, "Not saved", 'the handoff package was not written; the basis state "Cooling loop basis" saved for it stays saved.'],
    ["(i), an existing basis", CLASS_I, false, "Not saved", "the staging folder could not be created (Permission denied (os error 13)); nothing was written."],
    ["(ii), a new basis", CLASS_II, true, "Save not confirmed", 'the handoff package may have been written. If you chose a place for it, check there before saving it again. The basis state "Cooling loop basis" saved for it stays saved.'],
    ["(ii), an existing basis", CLASS_II, false, "Save not confirmed", "the handoff package may have been written. If you chose a place for it, check there before saving it again."],
    ["(ii), the memory refused before the chooser, a new basis", CLASS_II_BEFORE_CHOOSER, true, "Save not confirmed", 'the handoff package may have been written. If you chose a place for it, check there before saving it again. The basis state "Cooling loop basis" saved for it stays saved.'],
    ["(ii), the memory refused before the chooser, an existing basis", CLASS_II_BEFORE_CHOOSER, false, "Save not confirmed", "the handoff package may have been written. If you chose a place for it, check there before saving it again."],
    ["(iii), a new basis", CLASS_III, true, "Not saved", "project project:invented-demo-loop-01 has no saved state state:00000000000000000000000000000001; the handoff needs its saved basis state."]
  ] as const)("the package refused, class %s: the first line by what the native sentence establishes", async (_label, diag, fresh, lead, line) => {
    if (fresh) nativeHost({ handoff: () => ({ outcome: "refused", diagnostics: [diag] }) });
    else nativeHost({ states: [await saveWithExistingBasis()], handoff: () => ({ outcome: "refused", diagnostics: [diag] }) });
    await renderApp();
    setTauriRuntime();
    if (fresh) await saveWithNewBasis("Cooling loop basis"); else await confirmExisting();
    await waitFor(() => expect(screen.getByTestId("project-outcome-band-code")).toHaveTextContent(diag.code));
    expect(screen.getByTestId("project-outcome-band-lead")).toHaveTextContent(new RegExp(`^${lead}$`));
    expect(screen.getByTestId("project-outcome-band-message").textContent).toBe(line);
    const details = screen.getByTestId("project-outcome-band-details").textContent ?? "";
    expect(details).toContain(`${diag.code}: ${diag.message}`);
    // (iii): nothing of ours about the basis state staying, anywhere in the statement.
    if (diag === CLASS_III) {
      expect(details).not.toContain("stays saved");
      expect(projectMessage().textContent).not.toContain("stays saved");
    }
  });

  it("S3: the basis state's reply unreadable: \"Save not confirmed\", told as the basis, and no package sent", async () => {
    const store = nativeHost();
    const native = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (command: string, args: unknown) => {
      const reply = await native(command, args);
      return command === "save_model_state" ? {} : reply;
    });
    await renderApp();
    setTauriRuntime();
    await saveWithNewBasis("Cooling loop basis");
    await waitFor(() => expect(screen.getByTestId("project-outcome-band-lead")).toHaveTextContent(/^Save not confirmed$/));
    expect(screen.getByTestId("project-outcome-band-message").textContent).toBe("the handoff's basis state may or may not have been saved, and its package was not written.");
    expect(store.states.map((item) => item.state_name)).toContain("Cooling loop basis");
    expect(calls("save_handoff_package")).toHaveLength(0);
    expect(screen.getByTestId("project-outcome-band-details").textContent).toContain("its saved states are listed under Model History on the Project page.");
  });

  it("without one: the new handoff_basis state is confirmed in the dialog, saved through S1's flow first, then the package", async () => {
    await renderApp();
    setTauriRuntime();
    const store = nativeHost({ handoff: () => ({ outcome: "cancelled" }) });
    act(() => nativeMenuCommand("file.save-handoff"));
    const dialog = await screen.findByTestId("handoff-save-dialog");
    expect(within(dialog).getByTestId("handoff-save-basis")).toHaveTextContent("This model is not a saved model state yet.");
    expect(within(dialog).getByTestId("handoff-save-state-name")).toHaveValue(defaultHandoffStateName());
    expect(within(dialog).getByText(HANDOFF_NEW_STATE_LABEL)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByTestId("handoff-save-intent"));
    // The intent alone is not enough: the new state is confirmed by its own control.
    expect(within(dialog).getByTestId("handoff-save-confirm")).toBeDisabled();
    fireEvent.click(within(dialog).getByTestId("handoff-save-state-confirm"));
    fireEvent.change(within(dialog).getByTestId("handoff-save-state-name"), { target: { value: "" } });
    expect(within(dialog).getByTestId("handoff-save-confirm")).toBeDisabled();
    fireEvent.change(within(dialog).getByTestId("handoff-save-state-name"), { target: { value: "Handoff invented" } });
    fireEvent.click(within(dialog).getByTestId("handoff-save-confirm"));
    // Round three's S1: the Project page's line is the notice's, never "nothing was written" beside a basis state saved.
    await waitFor(() => expect(projectMessage()).toHaveTextContent(
      'The handoff package was not saved. The basis state "Handoff invented" saved for it stays saved.'
    ));
    expect(projectMessage().textContent).not.toContain("nothing was written");
    // Commit 17 (D): the notice's Details hold the basis state's own sentence, never the cancel's "nothing was written".
    expect(screen.getByTestId("project-notice-band-details").textContent ?? "").not.toContain("nothing was written");
    // Round three's S1 (Agent 0, decisions 24): the chooser's cancel takes no statement (AC-010), and the basis state this
    // command saved is told as a notice of its write.
    expect(screen.getByTestId("toolbar-project-status")).toHaveTextContent(/^Not saved: cancelled$/);
    expect(screen.queryByTestId("project-outcome-band")).toBeNull();
    expect(screen.getByTestId("project-notice-band-message")).toHaveTextContent('The handoff package was not saved. The basis state "Handoff invented" saved for it stays saved.');
    // The project row first (S1's flow), then the state, then the package.
    expect(writes()).toEqual(["save_local_project", "save_model_state", "save_handoff_package"]);
    const request = calls("save_model_state")[0].request as SaveStateRequest;
    expect(request).toMatchObject({ project_id: DEMO.project.id, expected_base: store.committedEnvelopeHash, state_kind: "handoff_basis", model_hash: (await hashOf(DEMO)).value });
    expect(store.committedEnvelopeHash).toMatch(/^sha256:[0-9a-f]{64}$/);
    expect(request.labels).toEqual({ state_name: "Handoff invented", tags: [], notes: [], assumptions: [] });
    expect((calls("save_handoff_package")[0] as unknown as HandoffSaveArgs).basisStateId).toBe(store.states[0].state_id);
    // The state left by the cancelled publication is the basis of the next save.
    act(() => nativeMenuCommand("file.save-handoff"));
    const again = await screen.findByTestId("handoff-save-dialog");
    expect(within(again).getByTestId("handoff-save-basis")).toHaveTextContent(`Basis state: "Handoff invented"`);
  });

  it("Cancel and Escape send nothing", async () => {
    await renderApp();
    setTauriRuntime();
    nativeHost();
    act(() => nativeMenuCommand("file.save-handoff"));
    fireEvent.click(within(await screen.findByTestId("handoff-save-dialog")).getByTestId("handoff-save-cancel"));
    expect(screen.queryByTestId("handoff-save-dialog")).not.toBeInTheDocument();
    act(() => nativeMenuCommand("file.save-handoff"));
    await screen.findByTestId("handoff-save-dialog");
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByTestId("handoff-save-dialog")).not.toBeInTheDocument());
    expect(writes()).toEqual([]);
  });
});

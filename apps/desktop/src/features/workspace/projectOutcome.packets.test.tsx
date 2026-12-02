// DEL-07-11 REQ-011, and what the four downloaded review packets hold of it (Agent 0's term 2 for the said cancels):
// every packet that carries `last_operation` (the storage audit, the validation preflight, the export review manifest
// and the report packet's persistence evidence) is read as the person downloads it (the panel's link's JSON), after
// a cancel the window now says and while a Save Handoff saves its project first. The storage audit also carries the
// project message, and it is read with its operation, so that the two agree. The mounted application over the run
// sheet's invented fixture and a native host the test sets (`guardHarness`); each packet is built by its own panel from
// the session's values at that moment. The export review and the report packet are built over the bundled reference
// run, as their other tests build them, because their links are offered only for a result. All data are invented.
//
// What it holds:
// - after Open Model Document's chooser is cancelled: last_operation "open_model_cancelled" in the storage audit, the
//   validation preflight and the export review (the report packet's public-report route redacts it: "[REDACTED]"), and the
//   storage audit's project_message "Open model document cancelled; nothing was opened.";
// - after the Save Model Document dialog's Cancel: "save_model_document_cancelled", with "Save model document
//   cancelled; nothing was written.";
// - while a Save Handoff saves its project first: "save_handoff_saving_project", with "A handoff basis state needs its
//   project's stored copy: saving the local project first.";
// - the validation preflight's operation_status rows (create, open, save) read "available" after each of these, as
//   after any operation other than a create, an open or a save that completed.
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { ReactElement } from "react";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { guardHarness } from "../../test-support/guardHarness";
import { ProjectStorageAuditPanel } from "../project-storage/ProjectStorageAuditPanel";
import { ProjectValidationPanel } from "../project-validation/ProjectValidationPanel";
import { ExportReviewPanel } from "../export-review/ExportReviewPanel";
import { ReportPanel } from "../report/ReportPanel";
import { DisplayUnitsProvider } from "../display-units";
import { loadBundledMechanicsReference, loadDesignKnowledge } from "../../services/previewService";
import { buildAnalysisRunV03, modelLoadBasisRefs } from "../../services/analysisRunCompatibility";
import { canonicalSha256HexCheckedV1 } from "../../services/hashService";

const g = guardHarness(invokeMock);
const { h } = g;

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const decode = (href: string | null): Json => JSON.parse(decodeURIComponent(href!.split(",", 2)[1]));

/** The bundled reference run, as the report and export review's own tests build it (their links need a result). */
async function referenceRun() {
  const reference = await loadBundledMechanicsReference(), model = reference.model, result = reference.source;
  const manifest = { model_basis: { model_ref: model.project.id, model_payload: model }, solver_basis: { solver_name: result.producer!.component_name, solver_version: result.producer!.component_version, solver_build_ref: "test:reference-inspection-not-native-invocation" } };
  const basis = { manifest, manifest_ref: { object_type: "InputManifest", ref: "test:reference-analysis" }, manifest_sha256: await canonicalSha256HexCheckedV1(manifest) };
  return { model, result, analysisRun: await buildAnalysisRunV03(result, basis, undefined, modelLoadBasisRefs(model)) };
}

/** Each of the four packets as its panel's link offers it, from the session as it stands. */
async function packets() {
  const { project, model } = h.session;
  const working = model.model!;
  const knowledge = await loadDesignKnowledge();
  const reference = await referenceRun();
  const read = (element: ReactElement, testId: string) => {
    const view = render(<DisplayUnitsProvider>{element}</DisplayUnitsProvider>);
    // As the person downloads it: with the local-private choice made where the link asks for one.
    const intent = within(view.container).queryByTestId(`${testId}-local-private-intent`) as HTMLInputElement | null;
    if (intent && !intent.checked) fireEvent.click(intent);
    const link = within(view.container).getByTestId(testId);
    const packet = decode(link.getAttribute("href"));
    view.unmount();
    return packet;
  };
  const storage = read(<ProjectStorageAuditPanel model={working} storageCapability={project.storageCapability} projectSummary={project.projectSummary} projectIndex={project.projectIndex}
    projectMessage={project.projectMessage} projectMessageDetails={project.projectMessageDetails} projectOperation={project.projectOperation} editorIntents={[]} proposal={null} />, "project-storage-export-link");
  const validation = read(<ProjectValidationPanel model={working} storageCapability={project.storageCapability} projectSummary={project.projectSummary} projectOperation={project.projectOperation}
    editorIntents={[]} proposal={null} modelHash={model.modelHash} modelHashIntegrity={null} projectEnvelopeHash={null} projectEnvelopeHashIntegrity={null} modelDocumentVersion={null} />, "project-validation-export-link");
  const exportReview = read(<ExportReviewPanel model={reference.model} knowledge={knowledge} result={reference.result} analysisRun={reference.analysisRun} comparison={null} editorIntents={[]}
    projectOperation={project.projectOperation} projectSummary={null} proposal={null} selectedReviewTarget={null} storageCapability={project.storageCapability} />, "export-review-link");
  const report = read(<ReportPanel model={reference.model} knowledge={knowledge} result={reference.result} analysisRun={reference.analysisRun} comparison={null} editorIntents={[]}
    projectOperation={project.projectOperation} projectSummary={null} proposal={null} selectedReviewTarget={null} storageCapability={project.storageCapability} />, "report-export-link");
  return { storage, validation, exportReview, report };
}

/** Every `last_operation` a packet carries, wherever it sits. */
function lastOperations(packet: Json): string[] {
  const found: string[] = [];
  const walk = (value: Json) => {
    if (!value || typeof value !== "object") return;
    for (const [key, inner] of Object.entries(value)) {
      if (key === "last_operation") found.push(inner as string);
      else walk(inner);
    }
  };
  walk(packet);
  return found;
}

async function expectPackets(operation: string, message: string) {
  const { storage, validation, exportReview, report } = await packets();
  for (const [name, packet] of Object.entries({ storage, validation, exportReview })) {
    const operations = lastOperations(packet);
    expect(operations.length, `${name} carries last_operation`).toBeGreaterThan(0);
    expect(new Set(operations), name).toEqual(new Set([operation]));
  }
  // The report packet's link is the public-report route: its export control withholds the operation's name.
  expect(new Set(lastOperations(report))).toEqual(new Set(["[REDACTED]"]));
  expect(storage.project_message).toBe(message);
  // The preflight's service operations: a create, an open or a save is "last_operation_completed" only under its own
  // name; after any other it reads "available".
  const rows = Object.fromEntries((validation.service_operations as Json[]).map((row) => [row.operation, row.operation_status]));
  expect(rows).toMatchObject({ create: "available", open: "available", save: "available" });
}

describe("the four downloaded packets after a said cancel and during a handoff's save-first (DEL-07-11 REQ-011)", () => {
  it("after Open Model Document's chooser is cancelled: open_model_cancelled, beside its sentence", async () => {
    await g.render();
    g.native(true);
    g.menu("file.open-model");
    await waitFor(() => expect(h.session.project.projectOperation).toBe("open_model_cancelled"));
    expect(g.projectMessage()).toBe("Open model document cancelled; nothing was opened.");
    await expectPackets("open_model_cancelled", "Open model document cancelled; nothing was opened.");
  }, 60_000);

  it("after the Save Model Document dialog's Cancel: save_model_document_cancelled, beside its sentence", async () => {
    await g.render();
    g.menu("file.save-model-document");
    fireEvent.click(await screen.findByTestId("model-document-save-cancel"));
    await waitFor(() => expect(h.session.project.projectOperation).toBe("save_model_document_cancelled"));
    await expectPackets("save_model_document_cancelled", "Save model document cancelled; nothing was written.");
  }, 60_000);

  it("while a Save Handoff saves its project first: save_handoff_saving_project, beside its progress sentence", async () => {
    await g.render();
    g.native(true);
    h.host.pendingSave = g.deferred();
    g.menu("file.save-handoff");
    const dialog = await screen.findByTestId("handoff-save-dialog");
    const stateName = within(dialog).queryByTestId("handoff-save-state-name");
    if (stateName) {
      fireEvent.change(stateName, { target: { value: "Invented basis" } });
      fireEvent.click(within(dialog).getByTestId("handoff-save-state-confirm"));
    }
    fireEvent.click(within(dialog).getByTestId("handoff-save-intent"));
    fireEvent.click(within(dialog).getByTestId("handoff-save-confirm"));
    await waitFor(() => expect(h.session.project.projectOperation).toBe("save_handoff_saving_project"));
    await expectPackets("save_handoff_saving_project", "A handoff basis state needs its project's stored copy: saving the local project first.");
    await act(async () => { h.host.pendingSave!.resolve(undefined); });
    cleanup();
  }, 60_000);
});

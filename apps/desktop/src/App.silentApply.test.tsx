// DEL-07-11 REQ-002 and AC-011 (the silent Apply), through the whole App: with the Review changes tab never opened (its
// section not even mounted), the Inspector's Apply of a value the engine refuses (C-110's SIF user value 0, as journey 36
// enters it) is said by the Inspector's own Apply, in Agent 0's words, the engine's finding behind Details; what was
// entered stays; focus is not on the body; and the Review changes tab is still not mounted, nor brought into view. The
// demonstration model; the shared wasm engine refuses it.
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import * as operationService from "./services/operationService";
import { changeFormControl, chooseCompactOption, chooseVirtualTarget } from "./test-support/workspaceTestControls";

afterEach(() => { cleanup(); vi.restoreAllMocks(); });

const inspector = () => screen.getByTestId("property-inspector");

async function sifTask(value: string) {
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  const tree = screen.getByLabelText("Model tree");
  const row = await within(tree).findByTestId(`tree-row-component-${encodeURIComponent("component:C-110")}`);
  fireEvent.click(row);
  fireEvent.click(within(inspector()).getByRole("tab", { name: /^Task$/ }));
  fireEvent.click(within(inspector()).getByTestId("inspector-start-task"));
  changeFormControl(within(inspector()).getByTestId("editor-intent-field"), { target: { value: "modifiers.sif_user_value.value" } });
  fireEvent.change(within(inspector()).getByTestId("editor-intent-value"), { target: { value } });
  expect(screen.queryByTestId("operation-apply-panel")).toBeNull();
  // A person's click focuses the button it presses; jsdom's does not.
  const apply = within(inspector()).getByTestId("apply-editor-intent-inline");
  act(() => apply.focus());
  fireEvent.click(apply);
}

it("an engine refusal is said by the Inspector's Apply with the Review changes tab never mounted", async () => {
  await sifTask("0");
  const region = await within(inspector()).findByTestId("inspector-apply-outcome", {}, { timeout: 20_000 });
  expect(region.querySelector("[role=alert]")).not.toBeNull();
  expect(within(region).getByTestId("inspector-apply-outcome-line")).toHaveTextContent(/^Not applied: the engine refused the change to SIF user value\./);
  expect(within(region).getByTestId("inspector-apply-outcome-code")).toHaveTextContent("OP-VALUE-NOT-POSITIVE");
  expect(within(region).getByTestId("inspector-apply-outcome-details")).toHaveTextContent("modifiers.sif_user_value.value");
  expect(within(inspector()).getByTestId("editor-intent-value")).toHaveValue("0");
  expect(document.activeElement).toBe(within(inspector()).getByTestId("apply-editor-intent-inline"));
  // Said here only: the Review changes tab is not mounted, so nothing of it is in view.
  expect(screen.queryByTestId("operation-apply-panel")).toBeNull();
  expect(screen.queryByTestId("operation-apply-message")).toBeNull();
});

it("a failure to run is said by the Inspector's Apply, not on a tab that is not mounted (3511/3512)", async () => {
  vi.spyOn(operationService, "applyModelOperation").mockRejectedValueOnce(new Error("invented engine failure"));
  await sifTask("2");
  await waitFor(() => expect(within(inspector()).getByTestId("inspector-apply-outcome-line"))
    .toHaveTextContent("Not applied: SWBPIPE could not run this change, and the model is unchanged. Apply again."), { timeout: 20_000 });
  expect(within(inspector()).getByTestId("editor-intent-value")).toHaveValue("2");
  saidAt("inspector-apply-outcome", within(inspector()).getByTestId("apply-editor-intent-inline"));
});

// Round one, nit 3: a queued row's, a batch entry's and a receipt's outcome belong to the project they were said in. The
// two panels are keyed by the project session, as the other panels that hold per-project state are, so a project's
// open or creation starts them afresh (read from App.tsx's wiring, as guardDirectApply.test.tsx reads the cell's route).
it("round one, nit 3: Batch review and Apply Operations start afresh with each project session", () => {
  const source = readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "App.tsx"), "utf8");
  expect(source).toMatch(/<BatchReviewPanel\s+key=\{`batch-review:\$\{projectSessionGeneration\}`\}/);
  expect(source).toMatch(/<OperationApplyPanel\s+key=\{`operation-apply:\$\{projectSessionGeneration\}`\}/);
});


// Round two's readers: an Inspector Apply's real engine reply, held until the test releases it.
function holdNextReply(alter: (reply: never) => never = (reply) => reply) {
  const real = operationService.applyModelOperation;
  let reachedNow!: () => void;
  let release!: () => void;
  const reached = new Promise<void>((resolve) => { reachedNow = resolve; });
  const held = new Promise<void>((resolve) => { release = resolve; });
  vi.spyOn(operationService, "applyModelOperation").mockImplementationOnce(async (...args) => {
    const actual = await real(...args);
    reachedNow();
    await held;
    return alter(actual as never);
  });
  return { reached, release: () => act(async () => { release(); }) };
}

it("round two, A1: a reply that arrives after a later press here has applied does not overwrite that press's outcome", async () => {
  const first = holdNextReply();
  await sifTask("0");
  await first.reached;
  // Clear pending changes and batches releases the busy state, so a retry can be pressed before the first reply.
  fireEvent.click(screen.getByTestId("rail-stage-model"));
  fireEvent.click(screen.getByTestId("workspace-review"));
  if (screen.getByTestId("operation-tab-review").getAttribute("aria-pressed") !== "true") fireEvent.click(screen.getByTestId("operation-tab-review"));
  fireEvent.click(screen.getByTestId("clear-pending-batches"));
  fireEvent.change(within(inspector()).getByTestId("editor-intent-value"), { target: { value: "1.88" } });
  fireEvent.click(within(inspector()).getByTestId("apply-editor-intent-inline"));
  await waitFor(() => expect(screen.getByTestId("inspector-task-empty")).toBeInTheDocument(), { timeout: 10000 });
  expect(screen.getByTestId("session-history-chip")).toHaveTextContent("1 undo");
  await first.release();
  // The retry applied 1.88 and closed the task; the first press's refusal arrives later and says nothing over it.
  expect(screen.queryByTestId("inspector-apply-outcome")).toBeNull();
  expect(screen.getByTestId("inspector-task-empty")).toBeInTheDocument();
  expect(screen.getByTestId("session-history-chip")).toHaveTextContent("1 undo");
});

it("round two, A2: the real engine's refusal of SIF 0 is said by the Inspector's Apply after the Property was changed while it was pending", async () => {
  const model = JSON.parse(readFileSync(path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../../fixtures/product_preview/invented_demo_model.json"), "utf8"));
  const sif = String(model.components.find((item: { id: string }) => item.id === "component:C-110").modifiers.sif_user_value.value);
  const first = holdNextReply();
  await sifTask("0");
  await first.reached;
  const apply = within(inspector()).getByTestId("apply-editor-intent-inline");
  changeFormControl(within(inspector()).getByTestId("editor-intent-field"), { target: { value: "label" } });
  fireEvent.change(within(inspector()).getByTestId("editor-intent-value"), { target: { value: "Next property draft" } });
  await first.release();
  const region = within(inspector()).getByTestId("inspector-apply-outcome");
  expect(within(region).getByTestId("inspector-apply-outcome-line")).toHaveTextContent(/^Not applied: the engine refused the change to SIF user value\./);
  expect(within(region).getByTestId("inspector-apply-outcome-code")).toHaveTextContent("OP-VALUE-NOT-POSITIVE");
  expect(within(inspector()).getByTestId("apply-editor-intent-inline")).toBe(apply);
  expect(within(inspector()).getByTestId("editor-intent-value")).toHaveValue("Next property draft");
  expect(screen.queryByTestId("operation-apply-panel")).toBeNull();
  // On returning to the SIF user value, its field holds the model's value, not the 0 pressed.
  changeFormControl(within(inspector()).getByTestId("editor-intent-field"), { target: { value: "modifiers.sif_user_value.value" } });
  expect(within(inspector()).getByTestId("editor-intent-value")).toHaveValue(sif);
});

it("round two, A3: an Undo after a continued route keeps a start the person chose again, the same node, and what they typed", async () => {
  const model = JSON.parse(readFileSync(path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../../fixtures/product_preview/invented_demo_model.json"), "utf8"));
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  fireEvent.click(screen.getByTestId("command-pipe"));
  chooseVirtualTarget("viewport-create-pipe-from", model.nodes[0].id);
  chooseVirtualTarget("viewport-create-pipe-to", model.nodes[1].id);
  chooseVirtualTarget("viewport-create-pipe-material", model.materials[0].id);
  for (const [key, value] of Object.entries({ id: "pipe:R2-reselection", label: "R2 pipe", od: "0.168", wall: "0.007", "yref-x": "0", "yref-y": "0", "yref-z": "1", provenance: "R2" })) {
    fireEvent.change(screen.getByTestId(`viewport-create-pipe-${key}`), { target: { value } });
  }
  if (screen.getByTestId("viewport-create-pipe-length-unit").getAttribute("data-value") !== "m") chooseCompactOption(screen.getByTestId("viewport-create-pipe-length-unit"), "m");
  fireEvent.click(screen.getByTestId("continue-pipe-after-queue"));
  fireEvent.click(screen.getByTestId("queue-explicit-pipe-intent"));
  await waitFor(() => expect(screen.getByTestId("apply-reviewed-draft")).toBeEnabled());
  fireEvent.click(screen.getByTestId("apply-reviewed-draft"));
  const from = () => screen.getByTestId("viewport-create-pipe-from").querySelector(".virtual-target-picker-current");
  await waitFor(() => expect(from()).toHaveTextContent(model.nodes[1].id));
  chooseVirtualTarget("viewport-create-pipe-from", model.nodes[0].id);
  chooseVirtualTarget("viewport-create-pipe-from", model.nodes[1].id);
  fireEvent.change(screen.getByTestId("viewport-create-pipe-id"), { target: { value: "P-explicit" } });
  fireEvent.click(screen.getByTestId("rail-stage-model"));
  fireEvent.click(screen.getByTestId("workspace-review"));
  fireEvent.click(screen.getByTestId("undo-session-model-edit"));
  await waitFor(() => expect(screen.getByTestId("session-history-chip")).toHaveTextContent("0 undo / 1 redo"));
  expect(from()).toHaveTextContent(model.nodes[1].id);
  expect(screen.getByTestId("viewport-create-pipe-id")).toHaveValue("P-explicit");
});

// VER-011 (round two, Agent 0): the table cell and the viewport's Add and Apply through the whole application, each refused
// and failing to run: the words at the pressed control, the value entered kept, focus not on the body, and the Review
// changes tab neither mounted nor brought into view.
// Round three, R6: each whole-App case reads the words' role (an alert, for an outcome that did not apply), the value
// entered kept (read in each case), focus on the pressed control (at a table cell, on its editor, where the footer's
// Apply returns it), and the Review changes tab not mounted.
const saidAt = (regionTestId: string, control: HTMLElement) => {
  expect(screen.getByTestId(regionTestId).querySelector("[role=alert]")).not.toBeNull();
  expect(document.activeElement).toBe(control);
  expect(screen.queryByTestId("operation-apply-panel")).toBeNull();
};
async function nodeCell(value: string) {
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  fireEvent.click(screen.getByTestId("layout-mode-grid"));
  const table = screen.getByTestId("engineering-table");
  const cell = () => screen.getByTestId("table-cell-node:N-100-y");
  fireEvent.click(cell());
  fireEvent.click(cell());
  const editor = () => screen.getByRole("textbox", { name: "node:N-100 Y [m]" });
  fireEvent.change(editor(), { target: { value } });
  fireEvent.click(within(table).getByRole("button", { name: "Apply" }));
  return { table, editor };
}
const blocking = { id: "OP-VER-011", source: "engine", code: "OP-VER-011", severity: "blocking", message: "Invented refusal for the test.", remediation: "Change the draft.", affected_refs: [] };
// The engine's own reply, marked refused with one blocking finding (as App.test.tsx's blocked route does at the native
// boundary): a node's coordinate is one the engine accepts, so its refusal is given here.
function refuseNextApply() {
  const real = operationService.applyModelOperation;
  vi.spyOn(operationService, "applyModelOperation").mockImplementationOnce(async (...args) => {
    const actual = await real(...args);
    return { ...actual, validation: { ...actual.validation, application_status: "blocked" }, applied_model: null, diagnostics: [blocking] } as never;
  });
}
it("VER-011, a table cell: the engine's refusal is said at the cell, the value kept, the Review changes tab never mounted", async () => {
  refuseNextApply();
  const { table, editor } = await nodeCell("0.5");
  const region = await within(table).findByTestId("table-apply-outcome", {}, { timeout: 10000 });
  expect(within(region).getByTestId("table-apply-outcome-line")).toHaveTextContent(/^Not applied: the engine refused the change to Y\. Change the draft\.$/);
  expect(within(region).getByTestId("table-apply-outcome-code")).toHaveTextContent("OP-VER-011");
  expect(editor()).toHaveValue("0.5");
  saidAt("table-apply-outcome", editor());
});
it("VER-011, a table cell: a failure to run is said at the cell, the value kept, the Review changes tab never mounted", async () => {
  vi.spyOn(operationService, "applyModelOperation").mockRejectedValueOnce(new Error("invented engine failure"));
  const { table, editor } = await nodeCell("0.5");
  const region = await within(table).findByTestId("table-apply-outcome", {}, { timeout: 10000 });
  expect(within(region).getByTestId("table-apply-outcome-line")).toHaveTextContent("Not applied: SWBPIPE could not run this change, and the model is unchanged. Apply again.");
  expect(editor()).toHaveValue("0.5");
  saidAt("table-apply-outcome", editor());
});
it("the close, R5's regression: Escape at a header's focused Sort cancels the corrected cell edit; the shell's Escape then applies nothing", async () => {
  vi.spyOn(operationService, "applyModelOperation").mockRejectedValueOnce(new Error("invented engine failure"));
  const { table, editor } = await nodeCell("2.625");
  await within(table).findByTestId("table-apply-outcome", {}, { timeout: 10000 });
  fireEvent.change(editor(), { target: { value: "3.875" } });
  fireEvent.keyDown(editor(), { key: "Tab" });
  expect(within(table).getByTestId("table-apply-outcome-details").querySelector("summary")).toHaveFocus();
  const sort = within(table).getByRole("button", { name: /^Sort Y/ });
  act(() => sort.focus());
  fireEvent.click(sort);
  expect(sort).toHaveFocus();
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  await act(async () => { await new Promise((resolve) => setTimeout(resolve, 80)); });
  expect(operationService.applyModelOperation).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("textbox", { name: "node:N-100 Y [m]" })).toBeNull();
  expect(screen.getByTestId("table-cell-node:N-100-y")).toHaveTextContent(String(demoModel().nodes.find((node: { id: string }) => node.id === "node:N-100").position.y));
  expect(screen.getByTestId("table-cell-node:N-100-y")).not.toHaveTextContent("3.875");
});
async function routeDraft(pipeId: string) {
  const model = JSON.parse(readFileSync(path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../../fixtures/product_preview/invented_demo_model.json"), "utf8"));
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  fireEvent.click(screen.getByTestId("command-pipe"));
  chooseVirtualTarget("viewport-create-pipe-from", model.nodes[0].id);
  chooseVirtualTarget("viewport-create-pipe-to", model.nodes[1].id);
  chooseVirtualTarget("viewport-create-pipe-material", model.materials[0].id);
  for (const [key, value] of Object.entries({ id: pipeId, label: "VER-011 pipe", od: "0.168", wall: "0.007", "yref-x": "0", "yref-y": "0", "yref-z": "1", provenance: "VER-011" })) {
    fireEvent.change(screen.getByTestId(`viewport-create-pipe-${key}`), { target: { value } });
  }
  if (screen.getByTestId("viewport-create-pipe-length-unit").getAttribute("data-value") !== "m") chooseCompactOption(screen.getByTestId("viewport-create-pipe-length-unit"), "m");
  return model;
}
it("VER-011, the viewport's Add: the engine's refusal is said in the Route review, the draft kept, the Review changes tab never mounted", async () => {
  const real = operationService.validateModelOperation;
  vi.spyOn(operationService, "validateModelOperation").mockImplementationOnce(async (...args) => {
    const actual = await real(...args);
    return { ...actual, validation: { ...actual.validation, application_status: "blocked" }, diagnostics: [blocking] } as never;
  });
  await routeDraft("pipe:VER-011-add");
  fireEvent.click(screen.getByTestId("queue-explicit-pipe-intent"));
  await waitFor(() => expect(screen.getByTestId("viewport-draft-outcome-line")).toHaveTextContent(/^Not added: the engine refused pipe:VER-011-add\. Change the draft\.$/), { timeout: 10000 });
  expect(screen.getByTestId("viewport-draft-outcome-code")).toHaveTextContent("OP-VER-011");
  expect(screen.getByTestId("viewport-create-pipe-id")).toHaveValue("pipe:VER-011-add");
  saidAt("viewport-draft-outcome", screen.getByTestId("queue-explicit-pipe-intent"));
});
it("VER-011, the viewport's Add: a failure to run is said in the Route review, the draft kept, the Review changes tab never mounted", async () => {
  vi.spyOn(operationService, "validateModelOperation").mockRejectedValueOnce(new Error("invented engine failure"));
  await routeDraft("pipe:VER-011-add-failed");
  fireEvent.click(screen.getByTestId("queue-explicit-pipe-intent"));
  await waitFor(() => expect(screen.getByTestId("viewport-draft-outcome-line")).toHaveTextContent("Not added: SWBPIPE could not check this draft. Add again."), { timeout: 10000 });
  expect(screen.getByTestId("viewport-create-pipe-id")).toHaveValue("pipe:VER-011-add-failed");
  saidAt("viewport-draft-outcome", screen.getByTestId("queue-explicit-pipe-intent"));
});
async function reviewedRoute(pipeId: string) {
  await routeDraft(pipeId);
  fireEvent.click(screen.getByTestId("queue-explicit-pipe-intent"));
  await waitFor(() => expect(screen.getByTestId("apply-reviewed-draft")).toBeEnabled(), { timeout: 10000 });
}
it("VER-011, the viewport's Apply: the engine's refusal is said in the Route review, the review kept, the Review changes tab never mounted", async () => {
  const PIPE_ID = "pipe:VER-011-apply";
  await reviewedRoute(PIPE_ID);
  refuseNextApply();
  fireEvent.click(screen.getByTestId("apply-reviewed-draft"));
  await waitFor(() => expect(screen.getByTestId("viewport-draft-outcome-line")).toHaveTextContent(/^Not applied: the engine refused the change to pipe:VER-011-apply\. Change the draft\.$/), { timeout: 10000 });
  expect(screen.getByTestId("apply-reviewed-draft")).toBeInTheDocument();
  expect(screen.getByTestId("viewport-create-pipe-id")).toHaveValue(PIPE_ID);
  saidAt("viewport-draft-outcome", screen.getByTestId("apply-reviewed-draft"));
});
it("VER-011, the viewport's Apply: a failure to run is said in the Route review, the review kept, the Review changes tab never mounted", async () => {
  const PIPE_ID = "pipe:VER-011-apply-failed";
  await reviewedRoute(PIPE_ID);
  vi.spyOn(operationService, "applyModelOperation").mockRejectedValueOnce(new Error("invented engine failure"));
  fireEvent.click(screen.getByTestId("apply-reviewed-draft"));
  await waitFor(() => expect(screen.getByTestId("viewport-draft-outcome-line")).toHaveTextContent("Not applied: SWBPIPE could not run this change, and the model is unchanged. Apply again."), { timeout: 10000 });
  expect(screen.getByTestId("apply-reviewed-draft")).toBeInTheDocument();
  expect(screen.getByTestId("viewport-create-pipe-id")).toHaveValue(PIPE_ID);
  saidAt("viewport-draft-outcome", screen.getByTestId("apply-reviewed-draft"));
});

// Round three, R1 (both readers; Agent 0's A2-4): where the property moved since the press, an applied reply says what
// applied and the task stays open, whatever was typed on the property now shown.
const demoModel = () => JSON.parse(readFileSync(path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../../fixtures/product_preview/invented_demo_model.json"), "utf8"));
async function pendingTask(row: string, field: string, value: string, alter?: (reply: never) => never) {
  const held = holdNextReply(alter);
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  fireEvent.click(await within(screen.getByLabelText("Model tree")).findByTestId(row));
  fireEvent.click(within(inspector()).getByRole("tab", { name: /^Task$/ }));
  fireEvent.click(within(inspector()).getByTestId("inspector-start-task"));
  changeFormControl(within(inspector()).getByTestId("editor-intent-field"), { target: { value: field } });
  fireEvent.change(within(inspector()).getByTestId("editor-intent-value"), { target: { value } });
  // A pipe's task is prepared from its current snapshot before Apply is offered.
  await waitFor(() => expect(within(inspector()).getByTestId("apply-editor-intent-inline")).toBeEnabled(), { timeout: 10000 });
  fireEvent.click(within(inspector()).getByTestId("apply-editor-intent-inline"));
  await held.reached;
  return held;
}
const choose = (field: string) => changeFormControl(within(inspector()).getByTestId("editor-intent-field"), { target: { value: field } });
it("round three, R1 (Gemini's path A): the property moved to one whose stored entry equals the pressed one; the applied reply says so and the task stays open", async () => {
  const node = demoModel().nodes.find((item: { id: string }) => item.id === "node:N-120");
  const y = String(node.position.y);
  const held = await pendingTask(`tree-row-node-${encodeURIComponent("node:N-120")}`, "position.x", y);
  choose("position.y");
  expect(within(inspector()).getByTestId("editor-intent-value")).toHaveValue(y);
  await held.release();
  expect(within(inspector()).getByTestId("inspector-apply-outcome-line")).toHaveTextContent(/^Applied: the change to X position\.$/);
  expect(screen.queryByTestId("inspector-task-empty")).toBeNull();
  expect(within(inspector()).getByTestId("editor-intent-value")).toHaveValue(y);
  expect(screen.queryByTestId("operation-apply-panel")).toBeNull();
});
it("round three, R1 (Gemini's path B, Astra's 7.125 m): the same value typed on the next property stays, and the task stays open", async () => {
  const held = await pendingTask(`tree-row-node-${encodeURIComponent("node:N-100")}`, "position.x", "7.125");
  choose("position.y");
  fireEvent.change(within(inspector()).getByTestId("editor-intent-value"), { target: { value: "7.125" } });
  await held.release();
  expect(within(inspector()).getByTestId("inspector-apply-outcome-line")).toHaveTextContent(/^Applied: the change to X position\.$/);
  expect(screen.queryByTestId("inspector-task-empty")).toBeNull();
  expect(within(inspector()).getByTestId("editor-intent-value")).toHaveValue("7.125");
});
it("round three, R1 (Gemini's path C): applied with a warning after the property moved and the same value was typed: the comma form, the task open", async () => {
  // The engine's own applied reply, with one invented warning added to its diagnostics: a pipe's task, where the engine
  // warns of an incomplete insulation mass, waits on a pipe snapshot jsdom does not prepare. The value typed on the next
  // property equals the pressed one, so the entry alone cannot tell the press from what is now shown.
  const warning = { id: "OP-R3-WARN", source: "engine", code: "OP-R3-WARN", severity: "warning", message: "Invented warning for the test.", remediation: "", affected_refs: [] };
  const held = await pendingTask(`tree-row-node-${encodeURIComponent("node:N-100")}`, "position.x", "7.25",
    ((reply: { diagnostics: unknown[] }) => ({ ...reply, diagnostics: [...reply.diagnostics, warning] })) as never);
  choose("position.y");
  fireEvent.change(within(inspector()).getByTestId("editor-intent-value"), { target: { value: "7.25" } });
  await held.release();
  expect(within(inspector()).getByTestId("inspector-apply-outcome-line")).toHaveTextContent(/^Applied: the change to X position, with 1 warning from the engine\.$/);
  expect(within(inspector()).getByTestId("inspector-apply-outcome-details")).toHaveTextContent("OP-R3-WARN (warning): Invented warning for the test.");
  expect(screen.queryByTestId("inspector-task-empty")).toBeNull();
  expect(within(inspector()).getByTestId("editor-intent-value")).toHaveValue("7.25");
});

it("round three, R4 (Astra): unticking Continue keeps the automatic start automatic; an Undo withdraws it, never leaving the deleted node's id in From", async () => {
  const model = demoModel();
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  fireEvent.click(screen.getByTestId("command-pipe"));
  chooseVirtualTarget("viewport-create-pipe-from", model.nodes[0].id);
  fireEvent.click(screen.getByLabelText("New node"));
  for (const [key, value] of Object.entries({ id: "node:R4-end", label: "R4 end", x: "3.2", y: "0", z: "0", provenance: "R4" })) {
    fireEvent.change(screen.getByTestId(`viewport-route-end-${key}`), { target: { value } });
  }
  chooseVirtualTarget("viewport-create-pipe-material", model.materials[0].id);
  for (const [key, value] of Object.entries({ id: "pipe:R4", label: "R4 pipe", od: "0.168", wall: "0.007", "yref-x": "0", "yref-y": "0", "yref-z": "1", provenance: "R4" })) {
    fireEvent.change(screen.getByTestId(`viewport-create-pipe-${key}`), { target: { value } });
  }
  if (screen.getByTestId("viewport-create-pipe-length-unit").getAttribute("data-value") !== "m") chooseCompactOption(screen.getByTestId("viewport-create-pipe-length-unit"), "m");
  fireEvent.click(screen.getByTestId("continue-pipe-after-queue"));
  fireEvent.click(screen.getByTestId("queue-explicit-pipe-intent"));
  await waitFor(() => expect(screen.getByTestId("apply-reviewed-draft")).toBeEnabled(), { timeout: 10000 });
  fireEvent.click(screen.getByTestId("apply-reviewed-draft"));
  const from = () => screen.getByTestId("viewport-create-pipe-from").querySelector(".virtual-target-picker-current");
  await waitFor(() => expect(from()).toHaveTextContent("node:R4-end"), { timeout: 10000 });
  fireEvent.click(screen.getByTestId("continue-pipe-after-queue"));
  expect(screen.getByTestId("continue-pipe-after-queue")).not.toBeChecked();
  fireEvent.click(screen.getByTestId("rail-stage-model"));
  fireEvent.click(screen.getByTestId("workspace-review"));
  fireEvent.click(screen.getByTestId("undo-session-model-edit"));
  await waitFor(() => expect(screen.getByTestId("session-history-chip")).toHaveTextContent("0 undo / 1 redo"));
  expect(from()).not.toHaveTextContent("node:R4-end");
  expect(from()).toHaveTextContent("No target selected");
});

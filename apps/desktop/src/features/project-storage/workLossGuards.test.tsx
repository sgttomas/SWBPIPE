import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import demoModel from "../../../../../fixtures/product_preview/invented_demo_model.json";
import { App } from "../../App";
import type { LocalProjectEnvelope, PreviewModel } from "../../types";
import { verifiedSaveReply } from "../../test-support/workLossHost";

// Work-loss guards (HF-08, W-17): the File menu names the command that stores
// the working model as a save (only New Blank Project starts a new, empty
// model); ⌘S / Ctrl+S is Save Local Project and waits while a modal holds the
// window; a native window close or quit asks first while the working model has
// unsaved edits (the host side is src-tauri/src/close_guard.rs).

afterEach(() => {
  vi.restoreAllMocks();
  invokeMock.mockReset();
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

const DEMO = demoModel as unknown as PreviewModel;

function envelope(model: PreviewModel, message: string): LocalProjectEnvelope {
  return {
    summary: { project_id: model.project.id, project_name: model.project.name, message },
    model, editor_intents: [], proposal: null, selected_review_target: null, mechanics_result: null,
    analysis_run: null, model_hash: null, project_envelope_hash: { value: "sha256:guard-base" }, model_document_version: null
  } as unknown as LocalProjectEnvelope;
}

type CommandOptions = {
  /** The host's answer to an acknowledgement (default: accepted). */
  acknowledge?: (requestId: number, attempt: number) => Promise<boolean>;
  /** Save Local Project never settles. */
  saveHangs?: boolean;
  /** Save Local Project settles only when the test refuses it. */
  saveRefusal?: { refuse: (error: Error) => void };
  /** The stored project `find_local_project` returns. */
  stored?: unknown;
};

function nativeCommands(options: CommandOptions = {}) {
  invokeMock.mockImplementation((command: string, args?: Record<string, unknown>) => {
    switch (command) {
      case "sync_native_shell_state": return Promise.resolve(null);
      case "list_model_states": return Promise.resolve([]);
      case "find_local_project": return Promise.resolve(options.stored ?? null);
      case "create_local_project":
        return Promise.resolve(envelope((args as { model: PreviewModel }).model, "Created local SQLite project snapshot without external file copies."));
      case "save_local_project":
        if (options.saveHangs) return new Promise(() => {});
        if (options.saveRefusal) {
          const control = options.saveRefusal;
          return new Promise((_, reject) => { control.refuse = reject; });
        }
        // A correct store's reply: the request's own model and editor intents, with hashes over them.
        return verifiedSaveReply((args!.request as { model: PreviewModel }).model, (args!.request as { editor_intents: unknown[] }).editor_intents, "Saved current project model snapshot without external file copies.");
      case "acknowledge_close_request": {
        const { requestId, attempt } = args as { requestId: number; attempt: number };
        return options.acknowledge ? options.acknowledge(requestId, attempt) : Promise.resolve(true);
      }
      case "resolve_close_request": return Promise.resolve(null);
      default: return Promise.reject(new Error(`Unexpected command ${command}`));
    }
  });
}

const called = (command: string) => invokeMock.mock.calls.filter(([name]) => name === command);

async function renderApp() {
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  await screen.findByTestId(`tree-row-project-${encodeURIComponent(DEMO.project.id)}`);
}

function setTauriRuntime(present: boolean) {
  if (present) (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  else delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
}

const projectMessage = () => screen.getByTestId("local-project-message");

function openNodeGridReview() {
  const summary = screen.getByTestId("node-grid-review-disclosure");
  if (summary.getAttribute("aria-expanded") !== "true") fireEvent.click(summary);
}

/** One applied edit of node N-100's y through the browser operation engine. */
async function applyNodeEdit() {
  fireEvent.click(screen.getByTestId("layout-mode-grid"));
  openNodeGridReview();
  fireEvent.doubleClick(screen.getByTestId("review-cell-node:N-100-y"));
  fireEvent.change(screen.getByTestId("engineering-table-review").querySelector("input")!, { target: { value: "0.5" } });
  fireEvent.click(screen.getByTestId("queue-entity-grid-intents"));
  fireEvent.click(screen.getAllByTestId(/^apply-intent-editor-intent-\d+$/).at(-1)!);
  await waitFor(() => expect(screen.getByTestId("operation-apply-summary")).toHaveTextContent("1 applied"), { timeout: 10000 });
  await waitFor(() => expect(screen.getByTestId("project-edited")).toHaveTextContent("Edited"));
}

/** One change of node N-100's y queued for review and not applied. */
async function queueNodeEdit(value = "0.5") {
  fireEvent.click(screen.getByTestId("layout-mode-grid"));
  openNodeGridReview();
  fireEvent.doubleClick(screen.getByTestId("review-cell-node:N-100-y"));
  fireEvent.change(screen.getByTestId("engineering-table-review").querySelector("input")!, { target: { value } });
  fireEvent.click(screen.getByTestId("queue-entity-grid-intents"));
  await screen.findAllByTestId(/^apply-intent-editor-intent-\d+$/);
}

/** One run sheet row with a typed dX, not queued. */
async function draftRunSheetRow() {
  fireEvent.click(screen.getByTestId("layout-mode-grid"));
  fireEvent.click(await screen.findByTestId("entity-grid-type-run-sheet"));
  await screen.findByTestId("run-sheet");
  fireEvent.click(screen.getByTestId("run-sheet-add-row"));
  const row = screen.getAllByTestId(/^run-sheet-row-r\d+$/).at(-1)!.dataset.testid!.replace("run-sheet-row-", "");
  const cell = screen.getByTestId(`run-sheet-cell-${row}-dx`);
  fireEvent.keyDown(cell, { key: "2" });
  const editor = within(cell).getByRole("textbox");
  fireEvent.change(editor, { target: { value: "2.5" } });
  fireEvent.keyDown(editor, { key: "Enter" });
  await waitFor(() => expect(cell).toHaveTextContent("2.5"));
}

function pressSave(init: KeyboardEventInit = { metaKey: true }) {
  const event = new KeyboardEvent("keydown", { key: "s", bubbles: true, cancelable: true, ...init });
  act(() => { window.dispatchEvent(event); });
  return event;
}

function closeRequest(requestId: number, kind: "window" | "quit", attempt = 1) {
  act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-close-request", { detail: { requestId, attempt, kind } })); });
}

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 50)));

const answers = () => called("resolve_close_request").map(([, args]) => args as { requestId: number; proceed: boolean });
const acknowledgements = () => called("acknowledge_close_request").map(([, args]) => (args as { requestId: number }).requestId);

function fileMenuLabels(): string[] {
  fireEvent.click(screen.getByTestId("menu-file"));
  const labels = within(screen.getByTestId("menu-dropdown-file")).getAllByRole("menuitem").map((item) => item.firstChild?.textContent ?? "");
  fireEvent.click(screen.getByTestId("menu-file"));
  return labels;
}

describe("File menu: New starts empty; storing the working model is a save", () => {
  it("offers New Blank Project as the only New and names file.new-local Save as New Local Project, after Save Local Project", async () => {
    nativeCommands();
    await renderApp();
    const labels = fileMenuLabels();
    expect(labels[0]).toBe("New Blank Project");
    expect(labels.filter((label) => label.startsWith("New "))).toEqual(["New Blank Project"]);
    expect(labels.slice(labels.indexOf("Save Local Project"), labels.indexOf("Save Local Project") + 2))
      .toEqual(["Save Local Project", "Save as New Local Project"]);
  });

  it("Save as New Local Project stores the working model itself (the behaviour is kept)", async () => {
    nativeCommands();
    await renderApp();
    fireEvent.click(screen.getByTestId("menu-file"));
    expect(screen.getByTestId("menu-item-file.new-local")).toHaveTextContent("Save as New Local Project");
    fireEvent.click(screen.getByTestId("menu-file"));
    // The native store, through the native menu's same command id.
    setTauriRuntime(true);
    act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-menu-command", { detail: "file.new-local" })); });
    await waitFor(() => expect(called("create_local_project")).toHaveLength(1));
    const request = called("create_local_project")[0][1] as { model: PreviewModel };
    expect(request.model.project.id).toBe(DEMO.project.id);
    expect(request.model.nodes?.length).toBe(DEMO.nodes?.length);
  });
});

describe("⌘S: Save Local Project", () => {
  it("⌘S and Ctrl+S save the local project, and the browser's own Save is held back", async () => {
    nativeCommands();
    await renderApp();
    // The browser preview saves to its in-memory project store.
    expect(pressSave().defaultPrevented).toBe(true);
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Saved local browser-preview project snapshot"));
    // Ctrl+S takes the same route (the handler claims the key).
    expect(pressSave({ ctrlKey: true }).defaultPrevented).toBe(true);
    // ⌥⌘S and ⇧⌘S are not Save.
    expect(pressSave({ metaKey: true, shiftKey: true }).defaultPrevented).toBe(false);
  });

  it("the File menu shows ⌘S on Save Local Project", async () => {
    nativeCommands();
    await renderApp();
    fireEvent.click(screen.getByTestId("menu-file"));
    const item = screen.getByTestId("menu-item-file.save-local");
    expect(item).toHaveTextContent("⌘S");
    expect(item).toHaveAttribute("aria-keyshortcuts", "Meta+S Control+S");
  });

  it("waits while a modal holds the window: nothing is saved", async () => {
    nativeCommands();
    await renderApp();
    act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-menu-command", { detail: "file.new-blank" })); });
    await screen.findByTestId("project-units-dialog");
    pressSave();
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(called("save_local_project")).toHaveLength(0);
  });

  it("in the native runtime the menu accelerator owns ⌘S: the webview does not save a second time", async () => {
    nativeCommands();
    await renderApp();
    setTauriRuntime(true);
    expect(pressSave().defaultPrevented).toBe(false);
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(called("save_local_project")).toHaveLength(0);
  });
});

describe("Window close and quit: asked first while the working model has unsaved edits", () => {
  it("without edits the request is acknowledged and goes ahead without a prompt", async () => {
    nativeCommands();
    await renderApp();
    setTauriRuntime(true);
    closeRequest(1, "quit");
    await waitFor(() => expect(answers()).toEqual([{ requestId: 1, proceed: true }]));
    expect(acknowledgements()).toEqual([1]);
    expect(screen.queryByTestId("unsaved-changes-prompt")).not.toBeInTheDocument();
  });

  it("with edits Quit asks; Cancel keeps the app open and the edits", async () => {
    nativeCommands();
    await renderApp();
    await applyNodeEdit();
    setTauriRuntime(true);
    closeRequest(2, "quit");
    expect(await screen.findByTestId("unsaved-changes-detail")).toHaveTextContent("Quitting SWBPIPE closes the working model.");
    expect(screen.getByTestId("unsaved-changes-discard")).toHaveTextContent("Quit without saving");
    expect(screen.getByTestId("unsaved-changes-without")).toHaveTextContent("Without saving, the model's unsaved edits are lost.");
    expect(acknowledgements()).toEqual([2]);
    expect(answers()).toEqual([]);
    // A repeat of the open request is acknowledged; its prompt is already showing.
    closeRequest(2, "quit", 2);
    await waitFor(() => expect(acknowledgements()).toEqual([2, 2]));
    await settle();
    expect(screen.getAllByTestId("unsaved-changes-prompt")).toHaveLength(1);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answers()).toEqual([{ requestId: 2, proceed: false }]));
    expect(projectMessage()).toHaveTextContent("Not quit: the working model and its unsaved edits were kept.");
    expect(screen.getByTestId("project-edited")).toHaveTextContent("Edited");
  });

  it("with a change queued and not saved Quit asks and says a save keeps it as a record; Cancel keeps it", async () => {
    nativeCommands();
    await renderApp();
    await queueNodeEdit();
    expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument();
    setTauriRuntime(true);
    closeRequest(21, "quit");
    const detail = await screen.findByTestId("unsaved-changes-detail");
    expect(detail).toHaveTextContent("Quitting SWBPIPE closes the working model.");
    expect(detail).not.toHaveTextContent("Its edits since the last save");
    expect(screen.getByTestId("unsaved-changes-queued")).toHaveTextContent("1 queued change is not in the model. A save keeps it with the project as a record to queue again after reopening.");
    expect(screen.getByRole("alertdialog")).toHaveAccessibleName("Entered work is not yet in the model");
    expect(screen.getByTestId("unsaved-changes-save")).toHaveTextContent("Save Local Project, then quit");
    expect(screen.getByTestId("unsaved-changes-discard")).toHaveTextContent("Quit without saving");
    expect(screen.getByTestId("unsaved-changes-without")).toHaveTextContent("Without saving, queued changes are kept only as far as an earlier save wrote them.");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answers()).toEqual([{ requestId: 21, proceed: false }]));
    expect(projectMessage()).toHaveTextContent("Not quit: the working model and 1 queued change were kept.");
    expect(screen.getAllByTestId(/^apply-intent-editor-intent-\d+$/)).toHaveLength(1);
  });

  it("with edits and a queued change the prompt says both", async () => {
    nativeCommands();
    await renderApp();
    await applyNodeEdit();
    await queueNodeEdit("0.75");
    setTauriRuntime(true);
    closeRequest(22, "quit");
    const detail = await screen.findByTestId("unsaved-changes-detail");
    expect(detail).toHaveTextContent("Its edits since the last save are not saved.");
    expect(screen.getByTestId("unsaved-changes-queued")).toHaveTextContent("1 queued change is not in the model.");
    expect(screen.getByRole("alertdialog")).toHaveAccessibleName("Unsaved edits, and entered work not yet in the model");
    expect(screen.getByTestId("unsaved-changes-discard")).toHaveTextContent("Quit without saving");
    expect(screen.getByTestId("unsaved-changes-without")).toHaveTextContent("Without saving, the model's unsaved edits are lost, and queued changes are kept only as far as an earlier save wrote them.");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answers()).toEqual([{ requestId: 22, proceed: false }]));
    expect(projectMessage()).toHaveTextContent("Not quit: the working model and its unsaved edits, and 1 queued change, were kept.");
  });

  it("a save says what it did with a queued change; a quit after it still asks, the change being still queued (rule 1)", async () => {
    nativeCommands();
    await renderApp();
    await queueNodeEdit();
    setTauriRuntime(true);
    act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-menu-command", { detail: "file.save-local" })); });
    await waitFor(() => expect(projectMessage()).toHaveTextContent("1 queued change saved with the project as a record to queue again after reopening, not as part of the model."));
    closeRequest(23, "quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent("1 queued change is not in the model.");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answers()).toEqual([{ requestId: 23, proceed: false }]));
  });

  it("with a run sheet row drafted and not queued Quit asks, says no save keeps it and offers none", async () => {
    nativeCommands();
    await renderApp();
    await draftRunSheetRow();
    setTauriRuntime(true);
    act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-menu-command", { detail: "file.save-local" })); });
    await waitFor(() => expect(projectMessage()).toHaveTextContent("Not in this save: 1 drafted run sheet row (queue it to keep it)."));
    closeRequest(24, "quit");
    expect(await screen.findByTestId("unsaved-changes-rows")).toHaveTextContent("1 drafted run sheet row is not queued, so no save keeps it. Cancel to go back and queue it.");
    expect(screen.queryByTestId("unsaved-changes-save")).not.toBeInTheDocument();
    expect(screen.getByTestId("unsaved-changes-discard")).toHaveTextContent("Discard it and quit");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answers()).toEqual([{ requestId: 24, proceed: false }]));
    expect(projectMessage()).toHaveTextContent("Not quit: the working model and 1 drafted run sheet row were kept.");
    closeRequest(25, "quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-discard"));
    await waitFor(() => expect(answers()).toContainEqual({ requestId: 25, proceed: true }));
  });

  it("with edits a window close asks; Discard closes without saving", async () => {
    nativeCommands();
    await renderApp();
    await applyNodeEdit();
    setTauriRuntime(true);
    closeRequest(3, "window");
    expect(await screen.findByTestId("unsaved-changes-detail")).toHaveTextContent("Closing the window quits SWBPIPE");
    fireEvent.click(screen.getByTestId("unsaved-changes-discard"));
    await waitFor(() => expect(answers()).toEqual([{ requestId: 3, proceed: true }]));
    expect(called("save_local_project")).toHaveLength(0);
  });

  it("with edits Save Local Project first saves the edits, then quits", async () => {
    nativeCommands();
    await renderApp();
    await applyNodeEdit();
    setTauriRuntime(true);
    closeRequest(4, "quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(answers()).toEqual([{ requestId: 4, proceed: true }]));
    const saved = called("save_local_project")[0][1] as { request: { model: PreviewModel } };
    expect(saved.request.model.nodes.find((node) => node.id === "node:N-100")!.position.y).toBe(0.5);
  });

  it("after ⌘S the model is no longer edited, so a quit goes ahead without a prompt", async () => {
    nativeCommands();
    await renderApp();
    await applyNodeEdit();
    pressSave();
    await waitFor(() => expect(screen.queryByTestId("project-edited")).not.toBeInTheDocument());
    setTauriRuntime(true);
    closeRequest(5, "quit");
    await waitFor(() => expect(answers()).toEqual([{ requestId: 5, proceed: true }]));
    expect(screen.queryByTestId("unsaved-changes-prompt")).not.toBeInTheDocument();
  });

  it("in the browser preview, unloading with edits asks through the page's unload prompt", async () => {
    nativeCommands();
    await renderApp();
    const clean = new Event("beforeunload", { cancelable: true });
    window.dispatchEvent(clean);
    expect(clean.defaultPrevented).toBe(false);
    await applyNodeEdit();
    const edited = new Event("beforeunload", { cancelable: true });
    window.dispatchEvent(edited);
    expect(edited.defaultPrevented).toBe(true);
  });

  it("every close is answered from the webview's current state: an edit whose shell sync has not landed is still asked about", async () => {
    // Codex r1 P1: the host asks on every close; the webview reads `modelEdited` now.
    nativeCommands();
    await renderApp();
    await applyNodeEdit();
    setTauriRuntime(true);
    closeRequest(6, "window");
    expect(await screen.findByTestId("unsaved-changes-prompt")).toBeInTheDocument();
    expect(answers()).toEqual([]);
  });

  it("a refused acknowledgement (late, or superseded) shows no prompt and sends no answer", async () => {
    // Codex r1 P1: the host closes on its own deadline; nothing is shown on that window.
    nativeCommands({ acknowledge: () => Promise.resolve(false) });
    await renderApp();
    await applyNodeEdit();
    setTauriRuntime(true);
    closeRequest(7, "quit");
    await waitFor(() => expect(acknowledgements()).toEqual([7]));
    await settle();
    expect(screen.queryByTestId("unsaved-changes-prompt")).not.toBeInTheDocument();
    expect(answers()).toEqual([]);
  });

  it("a failed acknowledgement shows no prompt and sends no answer", async () => {
    nativeCommands({ acknowledge: () => Promise.reject(new Error("IPC unavailable")) });
    vi.spyOn(console, "warn").mockImplementation(() => {});
    await renderApp();
    await applyNodeEdit();
    setTauriRuntime(true);
    closeRequest(8, "quit");
    await waitFor(() => expect(acknowledgements()).toEqual([8]));
    await settle();
    expect(screen.queryByTestId("unsaved-changes-prompt")).not.toBeInTheDocument();
    expect(answers()).toEqual([]);
  });

  it("the prompt waits for the host to accept the acknowledgement", async () => {
    let accept: (accepted: boolean) => void = () => {};
    nativeCommands({ acknowledge: () => new Promise<boolean>((resolve) => { accept = resolve; }) });
    await renderApp();
    await applyNodeEdit();
    setTauriRuntime(true);
    closeRequest(9, "quit");
    await waitFor(() => expect(acknowledgements()).toEqual([9]));
    await settle();
    expect(screen.queryByTestId("unsaved-changes-prompt")).not.toBeInTheDocument();
    await act(async () => { accept(true); });
    expect(await screen.findByTestId("unsaved-changes-prompt")).toBeInTheDocument();
  });

  it("a save that never settles: a repeat quit offers an explicit way out, and Quit without saving quits", async () => {
    // Codex r1 P2: an outstanding save cannot block quitting, and never quits silently.
    nativeCommands({ saveHangs: true });
    await renderApp();
    await applyNodeEdit();
    setTauriRuntime(true);
    closeRequest(10, "quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(called("save_local_project")).toHaveLength(1));
    closeRequest(10, "quit", 2);
    expect(await screen.findByTestId("quit-while-busy-detail")).toHaveTextContent("If you quit now, the save may not finish, and work not saved is lost.");
    // The prompt takes focus in an effect after it renders.
    await waitFor(() => expect(screen.getByTestId("quit-while-busy-wait")).toHaveFocus());
    expect(answers()).toEqual([]);
    fireEvent.click(screen.getByTestId("quit-while-busy-quit"));
    await waitFor(() => expect(answers()).toEqual([{ requestId: 10, proceed: true }]));
  });

  it("a save that never settles: Keep waiting closes the way out and answers nothing", async () => {
    nativeCommands({ saveHangs: true });
    await renderApp();
    await applyNodeEdit();
    setTauriRuntime(true);
    closeRequest(11, "window");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(called("save_local_project")).toHaveLength(1));
    closeRequest(11, "window", 2);
    expect(await screen.findByTestId("quit-while-busy-quit")).toHaveTextContent("Close without saving");
    fireEvent.click(screen.getByTestId("quit-while-busy-wait"));
    await settle();
    expect(screen.queryByTestId("quit-while-busy-prompt")).not.toBeInTheDocument();
    expect(answers()).toEqual([]);
  });

  it("one question at a time: a refused save's replace prompt closes the way out as Keep waiting, and nothing quits while it is open", async () => {
    // Codex r2 P2: the save refuses as PROJECT-BASE-MOVED while the way out is showing.
    const saveRefusal = { refuse: (_error: Error) => {} };
    nativeCommands({
      saveRefusal,
      stored: { project_id: DEMO.project.id, project_name: "Stored invented demo", storage_mode: "local_sqlite", created_at_unix: 1760000000, updated_at_unix: 1760086400, revision: "sha256:stored@1760086400" }
    });
    await renderApp();
    await applyNodeEdit();
    setTauriRuntime(true);
    closeRequest(13, "quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(called("save_local_project")).toHaveLength(1));
    closeRequest(13, "quit", 2);
    await screen.findByTestId("quit-while-busy-prompt");
    await act(async () => { saveRefusal.refuse(new Error(`PROJECT-BASE-MOVED: project \`${DEMO.project.id}\` was saved since it was opened.`)); });
    expect(await screen.findByTestId("replace-project-prompt")).toBeInTheDocument();
    // Rule a: the operation's own question takes the window; the way out waiting on it closes as Keep waiting.
    await waitFor(() => expect(screen.queryByTestId("quit-while-busy-prompt")).not.toBeInTheDocument());
    await settle();
    expect(answers().some((entry) => entry.proceed)).toBe(false);
    expect(screen.getByTestId("replace-project-prompt")).toBeInTheDocument();
    // A further quit while the replace prompt is open (the first quit's flow still waiting on its save)
    // closes nothing.
    closeRequest(14, "quit");
    await waitFor(() => expect(answers()).toContainEqual({ requestId: 14, proceed: false }));
    expect(screen.getByTestId("replace-project-prompt")).toBeInTheDocument();
    // Cancel at the replace prompt: the save did not land, so the first quit does not go on.
    fireEvent.click(screen.getByTestId("replace-project-cancel"));
    await waitFor(() => expect(answers()).toContainEqual({ requestId: 13, proceed: false }));
  });

  it("while a dialog is open a quit closes nothing, even without edits (the modal rule)", async () => {
    // Codex r1 P2: New Blank Project's units dialog is pending.
    nativeCommands();
    await renderApp();
    act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-menu-command", { detail: "file.new-blank" })); });
    await screen.findByTestId("project-units-dialog");
    setTauriRuntime(true);
    closeRequest(12, "quit");
    await waitFor(() => expect(answers()).toEqual([{ requestId: 12, proceed: false }]));
    expect(projectMessage()).toHaveTextContent("Not quit: a dialog is open. Finish or cancel it first; nothing was closed.");
    expect(screen.getByTestId("project-units-dialog")).toBeInTheDocument();
  });
});

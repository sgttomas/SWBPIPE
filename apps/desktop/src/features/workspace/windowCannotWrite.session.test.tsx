// DEL-07-07 (Agent 0's decision, "a window that can no longer write"), in the mounted application over the run sheet's
// invented fixture and a native host whose replies the test sets (`guardHarness`). Once the page's IPC has fallen back,
// every ingress command is refused INGRESS-RAW-BODY-REQUIRED (`command_ingress.rs` `raw_args_body`); the host here
// refuses that way from the save that meets the fault on. What is asserted is what is shown:
// - the save that meets it keeps its own outcome (the wording piece's commit 6: "Save not confirmed"), and the band says
//   at once, in the notice region beneath that statement, that the window can no longer write;
// - an edit tried afterwards takes the short form, and the notice, once closed, is said again by that refusal;
// - a session mounted in a page that already cannot write says it at once.
// The words are reached through the words module. All data are invented.
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { guardHarness, OTHER } from "../../test-support/guardHarness";
import * as projectService from "../../services/projectService";
import type { PreviewModel } from "../../types";
import { NATIVE_INGRESS_COMMANDS, invokeWithIngress, windowCannotWrite } from "../../services/nativeIngress";
import { AUTOSAVE_CANNOT_WRITE, EDIT_CANNOT_WRITE, SORT_CANNOT_WRITE, windowCannotWriteNotice } from "./outcomeWords";
import { saveCsvTableStream } from "../result-export/csvSave";
import { NATIVE_INGRESS_COMMANDS as INGRESS } from "../../services/nativeIngress";

const g = guardHarness(invokeMock);
const { h } = g;

const RAW = (command: string) => ({ code: "INVALID_REQUEST", message: `INGRESS-RAW-BODY-REQUIRED: send \`${command}\`'s arguments as raw UTF-8 JSON bytes.` });
const SAVE_SENTENCE = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_local_project`'s arguments as raw UTF-8 JSON bytes.";
const noticeMessage = () => screen.queryByTestId("project-notice-band-message");
const noticeCode = () => screen.queryByTestId("project-notice-band-code");

/** From the save that meets the fault on, the host refuses every ingress command as the native admission does after the
 * fall back; any other command is answered as before. */
function fallBackAtSave() {
  let fallen = false;
  g.overlayHost((command, _args, next) => {
    if (command === "save_local_project") fallen = true;
    if (fallen && (NATIVE_INGRESS_COMMANDS as readonly string[]).includes(command)) throw RAW(command);
    return next();
  });
}

describe("a window that can no longer write (DEL-07-07)", () => {
  it("the save that meets the fault keeps its own outcome, and the band says at once beneath it that the window can no longer write", async () => {
    await g.render();
    g.native(true);
    fallBackAtSave();
    g.menu("file.save-local");
    await waitFor(() => expect(screen.queryByTestId("toolbar-project-status")).toHaveTextContent(/^Save not confirmed$/));
    expect(windowCannotWrite()).toEqual({ command: "save_local_project", sentence: SAVE_SENTENCE });
    // The save's statement, as commit 6 classifies it; the notice in its own region beneath it.
    expect(h.session.project.projectStatus.statement?.said.code).toBe("INGRESS-RAW-BODY-REQUIRED");
    const notice = windowCannotWriteNotice(SAVE_SENTENCE);
    expect(noticeMessage()?.textContent).toBe(`${notice.line} INGRESS-RAW-BODY-REQUIRED`);
    expect(noticeCode()?.textContent).toBe("INGRESS-RAW-BODY-REQUIRED");
    expect(h.session.project.projectStatus.notice?.source).toBe("cannot-write");
    const band = screen.getByTestId("project-outcome-band");
    expect(band.compareDocumentPosition(screen.getByTestId("project-notice-band")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  }, 30_000);

  it("an edit tried afterwards takes the short form, and the closed notice is said again by that refusal", async () => {
    await g.render();
    g.native(true);
    fallBackAtSave();
    g.menu("file.save-local");
    await waitFor(() => expect(h.session.project.projectStatus.notice?.source).toBe("cannot-write"));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    act(() => { screen.getByTestId("project-notice-band-close").click(); });
    expect(noticeMessage()).toBeNull();
    g.queueChange(41);
    const intent = h.session.operations.editorIntents.at(-1)!;
    let applied: boolean | undefined;
    await act(async () => { applied = (await h.session.operations.handleApplyIntent(intent)).kind === "applied"; });
    expect(applied).toBe(false);
    expect(h.session.operations.operationMessage).toBe(EDIT_CANNOT_WRITE);
    expect(h.session.operations.operationMessage).not.toContain("INGRESS-RAW-BODY-REQUIRED");
    // Round one's B5: the edit's own native sentence is the line's title and accessible description, though the notice's
    // Details name the save that met the fault first.
    const apply = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `apply_model_operation`'s arguments as raw UTF-8 JSON bytes.";
    expect(h.session.operations.operationMessageTitle).toBe(apply);
    const line = screen.getByTestId("operation-apply-message");
    expect(line.getAttribute("title")).toBe(`${EDIT_CANNOT_WRITE} ${apply}`);
    expect(line.getAttribute("aria-description")).toBe(apply);
    await waitFor(() => expect(noticeCode()?.textContent).toBe("INGRESS-RAW-BODY-REQUIRED"));
  }, 30_000);

  // Commit 16 (the lane and Agent 0): the default flipped. Marking each call the product sends on its own kept missing one
  // (the launches found three); a call is now the person's act only where it is marked so, and a call nobody marked or
  // thought about never brings a closed notice back. The stand-in is a call sent with no options at all.
  it("an ingress call nobody marked, refused after the notice is closed, leaves it closed", async () => {
    await g.render();
    g.native(true);
    fallBackAtSave();
    g.menu("file.save-local");
    await waitFor(() => expect(h.session.project.projectStatus.notice?.source).toBe("cannot-write"));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    act(() => { screen.getByTestId("project-notice-band-close").click(); });
    expect(noticeMessage()).toBeNull();
    await act(async () => {
      await expect(invokeWithIngress("embedded_agent_host", { request: { kind: "availability" } })).rejects.toThrow("INGRESS-RAW-BODY-REQUIRED");
    });
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 50)); });
    expect(h.session.project.projectStatus.notice).toBeNull();
    expect(noticeMessage()).toBeNull();
  }, 30_000);

  it("a session mounted in a page that already cannot write says it at once", async () => {
    // The page met the fault before this session mounted (an earlier workspace in the same page).
    invokeMock.mockRejectedValueOnce(RAW("write_project_autosave"));
    await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "h" }).catch(() => undefined);
    await g.render();
    await waitFor(() => expect(noticeCode()?.textContent).toBe("INGRESS-RAW-BODY-REQUIRED"));
    expect(h.session.project.projectStatus.notice?.said).toEqual(windowCannotWriteNotice("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `write_project_autosave`'s arguments as raw UTF-8 JSON bytes."));
  }, 30_000);

  // The launch of journey 35 (3509 to 3510): with the Project page in view, the notice was closed, and at the next autosave
  // tick it came back. The autosave's own refusal is a background one; the page's line of recoverable autosaves follows
  // the autosave line and listed the autosaves again, and that refusal was told as the person's act. Agent 0: the notice
  // returns only on the person's own act.
  it("a closed notice stays closed when the autosave tick is refused while the Project page is shown, and the page's own listing with it", async () => {
    try {
      await g.render();
      // An unsaved change, applied by the page's own engine before the window is the app's.
      await g.applyEdit(42);
      g.native(true);
      const listings: Array<"listed" | "refused"> = [];
      let fallen = false;
      let ticked = false;
      g.overlayHost((command, _args, next) => {
        if (command === "set_autosave_settings") return { outcome: "saved", settings: { autosave_minutes: 1, backup_folder: null, backup_keep: null } };
        if (command === "save_local_project") fallen = true;
        if (fallen && (NATIVE_INGRESS_COMMANDS as readonly string[]).includes(command)) {
          if (command === "list_project_autosaves" && ticked) listings.push("refused");
          throw RAW(command);
        }
        return next();
      });
      // The window as the journey had it: autosave on (a session that reads the settings), an unsaved change, the
      // Project page in view.
      g.menu("view.section.project");
      await waitFor(() => expect(screen.getByTestId("project-page")).toBeInTheDocument());
      // Autosave every minute, chosen as the journey chose it, on a clock the test moves.
      vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
      // The settings, read when the window became the app's (autosave off, as the test host has it).
      await waitFor(() => expect((screen.getByTestId("autosave-interval") as HTMLSelectElement).value).toBe("0"));
      fireEvent.change(screen.getByTestId("autosave-interval"), { target: { value: "1" } });
      await waitFor(() => expect((screen.getByTestId("autosave-interval") as HTMLSelectElement).value).toBe("1"));
      g.menu("file.save-local");
      await waitFor(() => expect(h.session.project.projectStatus.notice?.source).toBe("cannot-write"));
      await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
      // What the save's end set going (the page's own listing after it) has settled, as it had in the launch before 3509.
      await act(async () => { await new Promise((resolve) => setTimeout(resolve, 200)); });
      act(() => { screen.getByTestId("project-notice-band-close").click(); });
      await act(async () => { await new Promise((resolve) => setTimeout(resolve, 50)); });
      expect(noticeMessage()).toBeNull();
      // The next tick, and nothing else.
      ticked = true;
      await act(async () => { vi.advanceTimersByTime(60_000); });
      await waitFor(() => expect(screen.getByTestId("autosave-status").textContent).toBe(AUTOSAVE_CANNOT_WRITE));
      await waitFor(() => expect(listings).toContain("refused"));
      await act(async () => { await new Promise((resolve) => setTimeout(resolve, 50)); });
      expect(h.session.project.projectStatus.notice).toBeNull();
      expect(noticeMessage()).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  }, 30_000);

  // The relaunch of journey 35 (3513): after the fault the Materials table's Elastic cell was read-only, titled "Direct
  // editing unavailable while this quantity or its actual unit cannot be converted." A quantity cell can be edited in
  // place only once convert_display_quantities has converted it, and that ingress command is refused after the fault.
  const materialsAfterFault = async (closeFirst: boolean) => {
    await g.render();
    g.native(true);
    const conversions: string[] = [];
    let fallen = false;
    g.overlayHost((command, _args, next) => {
      if (command === "save_local_project") fallen = true;
      if (fallen && (INGRESS as readonly string[]).includes(command)) {
        if (command === "convert_display_quantities") conversions.push("refused");
        throw RAW(command);
      }
      return next();
    });
    g.menu("file.save-local");
    await waitFor(() => expect(h.session.project.projectStatus.notice?.source).toBe("cannot-write"));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    if (closeFirst) {
      act(() => { screen.getByTestId("project-notice-band-close").click(); });
      expect(noticeMessage()).toBeNull();
    }
    // The table shown, as a person shows it: Grid, then Materials.
    fireEvent.click(screen.getByTestId("layout-mode-grid"));
    fireEvent.click(screen.getByTestId("entity-grid-type-materials"));
    await waitFor(() => expect(conversions).toContain("refused"));
    const elastic = await waitFor(() => {
      const cell = screen.getByTestId("material-engineering-table").querySelector('[data-testid^="table-cell-"][data-testid$="-elastic"]');
      expect(cell).not.toBeNull();
      return cell!.closest('[role="gridcell"]')!;
    });
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 50)); });
    return elastic;
  };

  it("a quantity cell shown after the fault is read-only and says what to do itself (Agent 0's words), not \"cannot be converted\"", async () => {
    const elastic = await materialsAfterFault(false);
    await waitFor(() => expect(elastic.getAttribute("title")).toBe(EDIT_CANNOT_WRITE));
    expect(elastic.getAttribute("aria-readonly")).toBe("true");
  }, 30_000);

  it("showing the Materials table after the fault leaves a closed notice closed (its conversion is the table's own, not the person's act)", async () => {
    await materialsAfterFault(true);
    expect(h.session.project.projectStatus.notice).toBeNull();
    expect(noticeMessage()).toBeNull();
  }, 30_000);

  it("a quantity sort asked for after the fault says so in the table's footer (Agent 0's words), not \"cannot be converted\"", async () => {
    await materialsAfterFault(false);
    const table = screen.getByTestId("material-engineering-table");
    fireEvent.click(within(table).getByRole("button", { name: "Sort Elastic" }));
    await waitFor(() => expect(within(table).getAllByText(SORT_CANNOT_WRITE).length).toBeGreaterThan(0));
    expect(within(table).queryByText(/while values or units cannot be converted/)).toBeNull();
  }, 30_000);

  // Commit 15 (the lane, under Agent 0's rule): every view that converts on being shown is its own sender. Each view is
  // shown after the fault with the notice closed; its conversion is refused, and the notice stays closed.
  it.each([
    ["the load case manager's unit probe (the Loads page shown)", async () => { g.menu("view.section.loads"); }]
    // The viewport's own conversions: PipeViewport.windowCannotWrite.test.tsx; the run sheet's: RunSheet.windowCannotWrite.test.tsx.
  ])("%s: refused after the fault, it leaves a closed notice closed", async (_view, show) => {
    await g.render();
    await g.applyEdit(43);
    g.native(true);
    let fallen = false;
    let shown = false;
    const refused: string[] = [];
    g.overlayHost((command, _args, next) => {
      if (command === "save_local_project") fallen = true;
      if (fallen && (INGRESS as readonly string[]).includes(command)) {
        if (shown && command === "convert_display_quantities") refused.push(command);
        throw RAW(command);
      }
      return next();
    });
    g.menu("file.save-local");
    await waitFor(() => expect(h.session.project.projectStatus.notice?.source).toBe("cannot-write"));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 200)); });
    act(() => { screen.getByTestId("project-notice-band-close").click(); });
    expect(noticeMessage()).toBeNull();
    shown = true;
    await show();
    await waitFor(() => expect(refused.length).toBeGreaterThan(0));
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 100)); });
    expect(h.session.project.projectStatus.notice).toBeNull();
  }, 30_000);
});

// PR 689 round one (Agent 0's rulings). The principle: a write begun after the window knew it could no longer write
// reached nothing in the store (certain); the save that met the fault may have stored its project (ambiguous).
describe("round one: a write begun after the state stood, and what the window says of a save that may have stored", () => {
  const ingressCalls = (command: string) => invokeMock.mock.calls.filter(([sent]) => sent === command).length;

  it("B3's exception: a second Save after the first met the fault says Save not confirmed again, never Not saved", async () => {
    await g.render();
    g.native(true);
    fallBackAtSave();
    g.menu("file.save-local");
    await waitFor(() => expect(h.session.project.projectStatus.command?.outcome.kind).toBe("unconfirmed"));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    const first = h.session.project.projectStatus.statement?.said;
    g.menu("file.save-local");
    await waitFor(() => expect(ingressCalls("save_local_project")).toBe(2));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(h.session.project.projectStatus.command?.outcome.kind).toBe("unconfirmed");
    expect(screen.queryByTestId("toolbar-project-status")).toHaveTextContent(/^Save not confirmed$/);
    // The unconfirmed form whole, as the first save's.
    expect(h.session.project.projectStatus.statement?.said.line).toBe(first?.line);
  }, 30_000);

  it("B3: New Blank begun after the window could no longer write says Not created, in the certain form", async () => {
    await g.render();
    g.native(true);
    fallBackAtSave();
    g.menu("file.save-local");
    await waitFor(() => expect(windowCannotWrite()).not.toBeNull());
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    await act(async () => { await h.session.project.handleCreateBlankProject(); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(ingressCalls("create_local_project")).toBe(1);
    expect(h.session.project.projectStatus.command?.outcome.kind).toBe("not-done");
    expect(screen.queryByTestId("toolbar-project-status")).toHaveTextContent(/^Not created$/);
    const said = h.session.project.projectStatus.statement?.said;
    expect(said?.line).toBe("this window can no longer save or export the model, so this attempt wrote nothing.");
    expect(said?.code).toBe("INGRESS-RAW-BODY-REQUIRED");
    // The service's sentence, then the id the blank asked for (round two's B3).
    expect(said?.details[0]).toBe("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `create_local_project`'s arguments as raw UTF-8 JSON bytes.");
    expect(said?.details).toHaveLength(2);
  }, 30_000);

  it("B2: a window not bound to a project, whose save met the fault, says on the Project page that it may or may not have been saved", async () => {
    await g.render();
    g.native(true);
    fallBackAtSave();
    g.menu("file.save-local");
    await waitFor(() => expect(h.session.project.projectStatus.command?.outcome.kind).toBe("unconfirmed"));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    g.menu("view.section.project");
    await waitFor(() => expect(screen.getByTestId("project-page-saved-line").textContent).toBe("Save not confirmed: this model may or may not have been saved as a project."));
  }, 30_000);

  it("B1: the unsaved-edits prompt in a window that can no longer save offers no save, in Agent 0's words, and keeps \"… without saving\"", async () => {
    await g.render();
    await g.applyEdit(42);
    g.native(true);
    fallBackAtSave();
    g.menu("file.save-local");
    await waitFor(() => expect(windowCannotWrite()).not.toBeNull());
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    g.closeRequest("quit");
    const prompt = await screen.findByTestId("unsaved-changes-prompt");
    expect(within(prompt).getByRole("heading").textContent).toBe("This window can no longer save");
    expect(screen.getByTestId("unsaved-changes-detail").textContent).toContain("This window can no longer save, so any of its edits not already saved or autosaved cannot be saved from it.");
    expect(screen.getByTestId("unsaved-changes-detail").textContent).not.toContain("are not saved.");
    expect(screen.queryByTestId("unsaved-changes-save")).toBeNull();
    expect(screen.queryByTestId("unsaved-changes-without")).toBeNull();
    expect(screen.getByTestId("unsaved-changes-discard").textContent).toBe("Quit without saving");
  }, 30_000);

  it("B1: a fault that arrives while the prompt is open takes its save away at once", async () => {
    await g.render();
    await g.applyEdit(42);
    g.native(true);
    g.closeRequest("quit");
    await screen.findByTestId("unsaved-changes-prompt");
    expect(screen.getByTestId("unsaved-changes-save")).toBeInTheDocument();
    invokeMock.mockRejectedValueOnce(RAW("write_project_autosave"));
    await act(async () => { await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "h" }).catch(() => undefined); });
    expect(screen.queryByTestId("unsaved-changes-save")).toBeNull();
    expect(within(screen.getByTestId("unsaved-changes-prompt")).getByRole("heading").textContent).toBe("This window can no longer save");
    expect(screen.getByTestId("unsaved-changes-discard").textContent).toBe("Quit without saving");
  }, 30_000);

  it("B5: a batch refused after the fault takes the edit's short form, its own native sentence in the line's title", async () => {
    await g.render();
    g.native(true);
    fallBackAtSave();
    g.menu("file.save-local");
    await waitFor(() => expect(windowCannotWrite()).not.toBeNull());
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    await act(async () => { await h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:after-fault", 91)); });
    const entry = h.session.operations.queuedBatches.at(-1)!;
    await act(async () => { await h.session.operations.handleRunOperationBatch(entry, false); });
    await waitFor(() => expect(h.session.operations.batchMessage).toBe(EDIT_CANNOT_WRITE));
    const validate = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `validate_model_operation_batch`'s arguments as raw UTF-8 JSON bytes.";
    expect(h.session.operations.batchMessageTitle).toBe(validate);
    const line = screen.getByTestId("batch-review-message");
    expect(line.getAttribute("title")).toBe(`${EDIT_CANNOT_WRITE} ${validate}`);
    expect(line.getAttribute("aria-description")).toBe(validate);
  }, 30_000);
});

// PR 689 round two (Astra's blocking 1–3; Agent 0's rulings). Adapted from the reader's probes.
describe("round two: the handoff's whole command, the fact by project id, and the identifiers behind Details", () => {
  const ingress = (command: string) => (NATIVE_INGRESS_COMMANDS as readonly string[]).includes(command);
  const statement = () => h.session.project.projectStatus.statement!;
  const settled = () => waitFor(() => expect(h.session.project.projectBusy).toBe(false));

  it("B1: a handoff whose project it saved first, then met a certain basis refusal, says the project was saved first", async () => {
    await g.render();
    g.native(true);
    expect(h.session.project.projectSummary).toBeNull();
    let saved = false;
    let fell = false;
    g.overlayHost(async (command, _args, next) => {
      if (command === "save_local_project") { const reply = await next(); saved = true; return reply; }
      if (saved && command === "write_project_backup") fell = true;
      if (fell && ingress(command)) throw RAW(command);
      return next();
    });
    g.menu("file.save-handoff");
    const dialog = await screen.findByTestId("handoff-save-dialog");
    const name = dialog.querySelector<HTMLInputElement>("[data-testid=handoff-save-state-name]");
    if (name) { fireEvent.change(name, { target: { value: "Invented handoff" } }); fireEvent.click(screen.getByTestId("handoff-save-state-confirm")); }
    fireEvent.click(screen.getByTestId("handoff-save-intent"));
    fireEvent.click(screen.getByTestId("handoff-save-confirm"));
    await waitFor(() => expect(statement()?.said.line).toContain("The project was saved first"));
    expect(statement().lead).toBe("Not saved");
    expect(statement().said.line).toBe("this window can no longer save or export the model, so the handoff package was not written. The project was saved first.");
    expect(h.host.saves.length).toBe(1);
    expect(invokeMock.mock.calls.some(([command]) => command === "save_handoff_package")).toBe(false);
  }, 30_000);

  it.each([["file.save-local", "file.new-local"], ["file.new-local", "file.save-local"]])("B2: %s then %s, both under the model's own id, keep the unconfirmed form for the second", async (first, second) => {
    await g.render();
    g.native(true);
    const calls: Array<{ command: string; id: string }> = [];
    let fallen = false;
    g.overlayHost((command, args, next) => {
      if (command === "save_local_project" || command === "create_local_project") {
        calls.push({ command, id: ((args.request as { model?: PreviewModel } | undefined)?.model ?? (args.model as PreviewModel)).project.id });
        fallen = true;
      }
      if (fallen && ingress(command)) throw RAW(command);
      return next();
    });
    g.menu(first);
    await waitFor(() => expect(h.session.project.projectStatus.command?.outcome.kind).toBe("unconfirmed"));
    await settled();
    g.menu(second);
    await waitFor(() => expect(calls).toHaveLength(2));
    await settled();
    expect(calls[1].id).toBe(calls[0].id);
    expect(statement().lead).toBe("Save not confirmed");
    expect(statement().said.line).toContain("may or may not have been written");
  }, 30_000);

  it.each([true, false])("B2 and B3: the conflict prompt's renamed copy (the window already knew: %s)", async (known) => {
    await g.render();
    g.native(true);
    g.collideOnSave();
    let fallen = false;
    let id = "";
    g.overlayHost((command, args, next) => {
      if (command === "write_project_autosave") fallen = true;
      if (command === "save_local_project" && (args.request as { model: PreviewModel }).model.project.id.includes(":copy-")) { id = (args.request as { model: PreviewModel }).model.project.id; fallen = true; }
      if (fallen && ingress(command)) throw RAW(command);
      return next();
    });
    g.menu("file.save-local");
    const choice = await screen.findByTestId("replace-project-save-as-new");
    if (known) await act(async () => { await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "h" }).catch(() => undefined); });
    fireEvent.click(choice);
    await waitFor(() => expect(id).toContain(":copy-"));
    await settled();
    expect(h.session.project.projectStatus.command?.outcome.kind).toBe(known ? "not-done" : "unconfirmed");
    // The renamed copy's id behind Details either way (round two's B3).
    expect(statement().said.details).toContain(id);
    if (!known) {
      // The copy's id is not this model's: a later Save of this model takes the certain form.
      g.menu("file.save-local");
      await waitFor(() => expect(statement()?.lead).toBe("Not saved"));
      await settled();
      expect(statement().said.line).toContain("this attempt wrote nothing");
    }
  }, 30_000);

  it("B3: New Blank begun after the window knew keeps the id it asked for behind Details", async () => {
    await g.render();
    g.native(true);
    let id = "";
    g.overlayHost((command, args, next) => {
      if (command === "create_local_project") id = (args.model as PreviewModel).project.id;
      if (ingress(command)) throw RAW(command);
      return next();
    });
    await act(async () => { await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "h" }).catch(() => undefined); });
    await act(async () => { await h.session.project.handleCreateBlankProject(); });
    await settled();
    expect(id).toBeTruthy();
    expect(statement().said.line).toContain("this attempt wrote nothing");
    expect(statement().said.details).toEqual([`INVALID_REQUEST: ${RAW("create_local_project").message}`, id]);
  }, 30_000);

  it("B3: the recovery export begun after the window knew keeps its target behind Details", async () => {
    await g.render();
    g.native(true);
    vi.spyOn(projectService, "openStoredProject").mockRejectedValue(new projectService.StoredProjectUnitsRefusal("Model document refused: MODEL-FILE-SHAPE at project.units.", OTHER.project.id));
    g.overlayHost((command, _args, next) => { if (command === "write_project_autosave" || command === "save_stored_model_document_file") throw RAW(command); return next(); });
    await act(async () => { await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "h" }).catch(() => undefined); });
    act(() => { void h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
    fireEvent.click(await screen.findByTestId("model-document-save-intent"));
    fireEvent.click(screen.getByTestId("model-document-save-confirm"));
    await waitFor(() => expect(statement()?.said.line).toContain("this attempt wrote nothing"));
    expect(statement().said.details[0]).toBe(`INVALID_REQUEST: ${RAW("save_stored_model_document_file").message}`);
    expect(statement().said.details.slice(1).join(" ")).toContain(OTHER.project.id);
  }, 30_000);

  // Round two's S2 (Astra; Agent 0): the recovery listing that follows an open is the product's own; only Recover
  // autosave…'s is the person's act.
  it("S2: the recovery listing after an open, refused, leaves a closed notice closed", async () => {
    await g.render();
    g.native(true);
    const held = g.deferred<Awaited<ReturnType<typeof projectService.openStoredProject>>>();
    const open = vi.spyOn(projectService, "openStoredProject").mockReturnValue(held.promise);
    let released = false;
    let lists = 0;
    g.overlayHost((command, _args, next) => {
      if (command === "check_preview_model" || (released && command === "list_project_autosaves")) {
        if (command === "list_project_autosaves") lists += 1;
        throw RAW(command);
      }
      return next();
    });
    act(() => { void h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
    await waitFor(() => expect(open).toHaveBeenCalled());
    await act(async () => { await invokeWithIngress("check_preview_model", { model: {} }).catch(() => undefined); });
    fireEvent.click(await screen.findByTestId("project-notice-band-close"));
    expect(h.session.project.projectStatus.notice).toBeNull();
    await act(async () => { released = true; held.resolve({ envelope: g.storedEnvelope(OTHER), native: null } as never); });
    await waitFor(() => expect(lists).toBeGreaterThan(0));
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 50)); });
    expect(h.session.project.projectStatus.notice).toBeNull();
  }, 30_000);

  // Round two (Gemini's NIT 3, Agent 0): the toolbar's note takes the prompt's sentences in this state.
  it("NIT 3: the toolbar's at-stake note says nothing of a save once the window can no longer save", async () => {
    await g.render();
    g.native(true);
    await act(async () => { await h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:queued", 77)); });
    const note = await screen.findByTestId("toolbar-save-not-kept");
    await waitFor(() => expect(note.getAttribute("title")).toContain("A save keeps"));
    invokeMock.mockRejectedValueOnce(RAW("write_project_autosave"));
    await act(async () => { await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "h" }).catch(() => undefined); });
    const title = screen.getByTestId("toolbar-save-not-kept").getAttribute("title")!;
    expect(title).toMatch(/^\d+ queued changes? (is|are) not in the model\.$/);
  }, 30_000);
});

// PR 689's final repair (Agent 0's decision after round three), from Astra's round-three probes.
describe("final repair: New Blank's save first, the copy's id through an enclosing command, the CSV stream's cleanup", () => {
  const isIngress = (command: string) => (NATIVE_INGRESS_COMMANDS as readonly string[]).includes(command);
  const statement = () => h.session.project.projectStatus.statement;

  it("item 1: New Blank whose Save first returned confirmed says the project was saved first", async () => {
    await g.render();
    g.native(true);
    g.queueChange();
    const source = h.session.model.model!.project.id;
    let saved = false;
    let fell = false;
    let blank = "";
    g.overlayHost(async (command, args, next) => {
      if (command === "save_local_project") { const reply = await next(); saved = true; return reply; }
      if (saved && command === "write_project_backup") fell = true;
      if (command === "create_local_project") blank = (args as { model: PreviewModel }).model.project.id;
      if (fell && isIngress(command)) throw RAW(command);
      return next();
    });
    g.menu("file.new-blank");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await screen.findByTestId("project-units-dialog");
    await waitFor(() => expect(windowCannotWrite()?.command).toBe("write_project_backup"));
    expect(h.host.saves).toHaveLength(1);
    expect(h.session.project.projectSummary?.project_id).toBe(source);
    fireEvent.click(screen.getByTestId("project-units-create"));
    await waitFor(() => expect(statement()?.lead).toBe("Not created"));
    expect(blank).toBeTruthy();
    expect(statement()!.said.line).toBe("this window can no longer save or export the model, so the new project was not created. The project was saved first.");
    expect(statement()!.said.code).toBe("INGRESS-RAW-BODY-REQUIRED");
    expect(statement()!.said.details).toEqual(["INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `create_local_project`'s arguments as raw UTF-8 JSON bytes.", blank]);
  }, 30_000);

  it.each(["new blank", "handoff"])("item 2: %s, its Save first refused for certain as a renamed copy, keeps the copy's id behind Details", async (command) => {
    await g.render();
    g.native(true);
    g.collideOnSave();
    let copy = "";
    let fell = false;
    g.overlayHost((cmd, args, next) => {
      if (cmd === "write_project_autosave") fell = true;
      if (cmd === "save_local_project" && (args as { request: { model: PreviewModel } }).request.model.project.id.includes(":copy-")) copy = (args as { request: { model: PreviewModel } }).request.model.project.id;
      if (fell && isIngress(cmd)) throw RAW(cmd);
      return next();
    });
    if (command === "new blank") {
      g.queueChange();
      g.menu("file.new-blank");
      fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    } else {
      g.menu("file.save-handoff");
      const dialog = await screen.findByTestId("handoff-save-dialog");
      const name = dialog.querySelector<HTMLInputElement>("[data-testid=handoff-save-state-name]");
      if (name) {
        fireEvent.change(name, { target: { value: "Invented basis" } });
        fireEvent.click(screen.getByTestId("handoff-save-state-confirm"));
      }
      fireEvent.click(screen.getByTestId("handoff-save-intent"));
      fireEvent.click(screen.getByTestId("handoff-save-confirm"));
    }
    const choice = await screen.findByTestId("replace-project-save-as-new");
    await act(async () => { await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "h" }).catch(() => undefined); });
    fireEvent.click(choice);
    await waitFor(() => expect(copy).toContain(":copy-"));
    await waitFor(() => expect(statement()?.lead).toBe(command === "new blank" ? "Not created" : "Not saved"));
    const details = statement()!.said.details;
    expect(details.join(" ")).toContain("save_local_project");
    expect(details).toContain(copy);
  }, 30_000);

  it("item 4: the CSV stream's automatic abort, refused after the notice is closed, leaves it closed", async () => {
    await g.render();
    g.native(true);
    const held = g.deferred<unknown>();
    let appended = false;
    let aborts = 0;
    g.overlayHost((command, _args, next) => {
      if (command === "begin_local_csv_stream") return { stream_id: "0".repeat(32), sequence: 1 };
      if (command === "append_local_csv_stream") { appended = true; return held.promise; }
      if (command === "write_project_autosave") throw RAW(command);
      if (command === "abort_local_csv_stream") { aborts += 1; throw RAW(command); }
      return next();
    });
    async function* chunks() { yield "\uFEFFnotice,x\r\ntable,results-displacement\r\n\r\nResult id,Value [mm]\r\n"; yield "a,1\r\n"; }
    const fileName = "swbpipe-results-displacement.csv";
    const task = saveCsvTableStream({ fileName, jobId: "job:invented", chunks: chunks(), explicitLocalPrivateIntent: true }).catch((error) => error);
    await waitFor(() => expect(appended).toBe(true));
    await act(async () => { await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "h" }).catch(() => undefined); });
    fireEvent.click(await screen.findByTestId("project-notice-band-close"));
    expect(h.session.project.projectStatus.notice).toBeNull();
    await act(async () => {
      held.reject({ code: "WRITE_FAILED", stage: "write", message: "Local result save did not complete.", partial_file_name: fileName, cleanup: "removed" });
      await task;
    });
    expect(aborts).toBe(1);
    expect(h.session.project.projectStatus.notice).toBeNull();
  }, 30_000);
});


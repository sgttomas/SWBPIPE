// DEL-07-11 REQ-011 (Agent 0, after the first reader of PR 687 found a menu path that did not exist): "every menu path and
// every control label a sentence names ("File > …", "Open without saving", the recover control, "Run") is looked up in the
// rendered menu or component and the test fails if it is not there. A sentence that names a control is only as true as
// that lookup." A standing case: it reads the words module's own source, so a sentence added later is looked up too.
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it, vi } from "vitest";
const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));
import * as hashService from "../../services/hashService";
import * as projectService from "../../services/projectService";
import { OTHER, guardHarness } from "../../test-support/guardHarness";
import { storedEnvelope } from "../../test-support/workLossHost";
import { RECOVER_CONTROL, SAVED_STATES_AFTER_RELOAD, SAVED_STATES_PLACE } from "./outcomeWords";

const g = guardHarness(invokeMock);
const { h } = g;
/** The module's code, its comments left out (they describe the form, e.g. "File > Name…"; they are not sentences). */
const SOURCE = readFileSync(resolve(__dirname, "outcomeWords.ts"), "utf8").split("\n").filter((line) => !/^\s*(\/\/|\/\*\*|\*)/.test(line)).join("\n");
const NATIVE_MENU = readFileSync(resolve(__dirname, "../../../src-tauri/src/lib.rs"), "utf8");
/** The native File menu's own table (`NATIVE_FILE_MENU`, lib.rs), not the whole file. */
const NATIVE_FILE_MENU = /const NATIVE_FILE_MENU[^=]*= &\[([\s\S]*?)\n\];/.exec(NATIVE_MENU)?.[1] ?? "";
/** What may follow a label named in a sentence: nothing, a punctuation mark, or a space and a word in lower case. */
const SENTENCE_GOES_ON = /^(?:$|[.,;:)]|\s+[a-z"])/;
/** The sentences outside the module that name a menu path (Agent 0, decisions 17: the seven turned in commit 14, each
 * looked up like the module's): their files' code, comments left out, JSX text joined and its entities read. */
const OUTSIDE = ["workspaceSession.ts", "../project-storage/unsavedChangesGuard.ts", "../model-file/storedDocumentExport.ts", "../history/HistoryPanel.tsx", "../model-file/ModelDocumentSaveDialog.tsx", "../history/useModelStateHistory.ts", "../handoff/HandoffPanel.tsx"]
  .map((file) => readFileSync(resolve(__dirname, file), "utf8").split("\n").filter((line) => !/^\s*(\/\/|\/\*\*|\*|\{\/\*)/.test(line)).join(" ").replace(/&gt;/g, ">").replace(/\s+/g, " "))
  .join("\n");

/** The File menu's items as the window renders them (each item's own label, without its shortcut or reason). */
function renderedFileMenu(): string[] {
  fireEvent.click(screen.getByTestId("menu-file"));
  const items = within(screen.getByTestId("menu-dropdown-file")).getAllByRole("menuitem").map((item) => item.childNodes[0]?.textContent ?? "");
  fireEvent.click(screen.getByTestId("menu-file"));
  return items;
}

describe("every control a sentence names is there, as it is named (Agent 0, commit 10)", () => {
  it("each \"File > …\" path names an item of the rendered File menu, and of the native one", async () => {
    await g.render();
    const labels = renderedFileMenu();
    const paths = [...`${SOURCE}\n${OUTSIDE}`.matchAll(/File > ([^"`\n<]+)/g)].map((match) => match[1]);
    expect(paths.length).toBeGreaterThan(5);
    for (const rest of paths) {
      // Exactly, to a boundary (round two's should-fix, both readers' mutants): the label ends where the sentence goes on
      // in the person's words: its end, a punctuation mark, or a word in lower case. A capitalised word or an ellipsis
      // after it ("Open Local Project… WRONG", "Save as New Local Project…" for "Save as New Local Project") is not.
      const named = labels.filter((label) => label && rest.startsWith(label) && SENTENCE_GOES_ON.test(rest.slice(label.length))).sort((a, b) => b.length - a.length)[0];
      expect(named, `"File > ${rest.slice(0, 40)}…" names no item of the rendered File menu exactly (${labels.join(" | ")})`).toBeDefined();
      expect(NATIVE_FILE_MENU, `the native File menu has no "${named}"`).toContain(`"${named}"`);
    }
  }, 30_000);

  it("the recover control is named by its rendered label, in the toolbar's control the place names", async () => {
    await g.render();
    const place = screen.getByTestId("toolbar-appearance");
    const summary = place.querySelector("summary")!;
    expect(RECOVER_CONTROL.place).toContain(summary.getAttribute("aria-label")!);
    expect(RECOVER_CONTROL.place).toContain("toolbar");
    expect(place.closest("header")).not.toBeNull();
    expect(within(place as HTMLElement).getByTestId("recover-autosave").textContent?.trim()).toBe(RECOVER_CONTROL.label);
    expect(SOURCE).toContain("RECOVER_CONTROL.label");
    // Its place too, as the sentences use it (round two, Gemini's nit 3).
    expect(SOURCE).toContain("RECOVER_CONTROL.place");
    expect(RECOVER_CONTROL.place).toBe(`${summary.getAttribute("aria-label")} on the toolbar`);
  }, 30_000);

  it("the user guide's backup paragraph names the backup control, its place and File menu items exactly as they are (13d)", async () => {
    const guide = readFileSync(resolve(__dirname, "../../../../../docs/user_guide/index.md"), "utf8");
    const paragraph = guide.split(/\n\s*\n/).find((part) => part.startsWith("SWBPIPE can also keep backups"))?.replace(/\s*\n\s*/g, " ");
    expect(paragraph).toBeDefined();
    await g.render();
    const labels = renderedFileMenu();
    const paths = [...paragraph!.matchAll(/File > (.+?)(?= and | do |[;,.](?:\s|$))/g)].map((match) => match[1]);
    expect(paths).toEqual(["Save as New Local Project", "New Blank Project"]);
    for (const label of paths) {
      expect(labels).toContain(label);
      expect(NATIVE_MENU).toContain(`"${label}"`);
    }
    // "Save Local Project" as the command the paragraph names, and the control's legend, in Appearance on the toolbar.
    expect(labels).toContain("Save Local Project");
    const place = screen.getByTestId("toolbar-appearance");
    expect(place.querySelector("summary")!.getAttribute("aria-label")).toBe("Appearance");
    expect(place.closest("header")).not.toBeNull();
    const legend = within(place as HTMLElement).getByText("Backups after Save Local Project");
    expect(legend.tagName).toBe("LEGEND");
    expect(paragraph).toContain("turn on Backups after Save Local Project, in Appearance on the toolbar");
    // The temporary copy's name as backup.rs writes it (TEMP_PREFIX, then letters and digits, then ".tmp").
    expect(readFileSync(resolve(__dirname, "../../../src-tauri/src/backup.rs"), "utf8")).toContain('TEMP_PREFIX: &str = ".swbpipe-backup-";');
    expect(paragraph).toContain(".swbpipe-backup-<letters and digits>.tmp");
  }, 30_000);

  it("where saved states are found: File > Open Local Project… shows the page headed \"Project\", with Model History on it (Agent 0, decisions 21)", async () => {
    expect(SAVED_STATES_PLACE).toContain("under Model History on the Project page");
    expect(SAVED_STATES_AFTER_RELOAD).toContain("under Model History");
    await g.render();
    act(() => { g.menu("file.list-local"); });
    const section = await screen.findByTestId("workspace-section-project");
    await waitFor(() => expect(within(section).queryByTestId("model-history-panel")).not.toBeNull());
    // The page's heading, as a person sees it, is "Project": the Project page.
    expect([...document.querySelectorAll("h2")].map((heading) => heading.textContent?.trim())).toContain("Project");
    expect(within(section).getByTestId("model-history-panel").querySelector(".panel-title")?.textContent?.trim()).toBe("Model History");
  }, 30_000);

  // Commit 15 (Agent 0, decisions 23): the user guide's New Blank sentence, turned so it no longer ends on the label, names
  // the File menu's item exactly.
  it("the user guide's New Blank sentence names File › Open Local Project… exactly, and does not end on it", async () => {
    const guide = readFileSync(resolve(__dirname, "../../../../../docs/user_guide/index.md"), "utf8").replace(/\s*\n\s*/g, " ");
    const sentence = /The blank is stored: [^.]*\./.exec(guide)?.[0];
    expect(sentence).toBe("The blank is stored: use File › Open Local Project… to open it.");
    await g.render();
    const labels = renderedFileMenu();
    const rest = /File › (.+)$/.exec(sentence!)![1];
    const named = labels.filter((label) => label && rest.startsWith(label) && SENTENCE_GOES_ON.test(rest.slice(label.length)));
    expect(named).toEqual(["Open Local Project…"]);
    expect(NATIVE_FILE_MENU).toContain('"Open Local Project…"');
  }, 30_000);

  it("\"Run\", the verb the sentences use for solving, is the toolbar's button", async () => {
    await g.render();
    expect(SOURCE).toMatch(/Run the model/);
    // The button reads "Run", or "Run withheld" while a model check withholds it (this fixture's state): its verb is "Run".
    expect(screen.getByTestId("toolbar-run").textContent?.trim()).toMatch(/^Run( withheld)?$/);
  }, 30_000);

  it("each label a sentence tells the person to choose is a button of the prompt it names (\"Open without saving\")", async () => {
    const chosen = [...SOURCE.matchAll(/choose \\"([^"\\]+)\\" when asked about unsaved edits/g)].map((match) => match[1]);
    expect(chosen).toEqual(["Open without saving"]);
    await g.render();
    // The state that notice is about: an open whose model hash failed, so the project shows as edited; opening it again
    // asks about unsaved edits.
    vi.spyOn(projectService, "openStoredProject").mockResolvedValue({ envelope: storedEnvelope(OTHER), native: null } as never);
    const real = hashService.computeModelHash;
    vi.spyOn(hashService, "computeModelHash").mockImplementation(async (model) => {
      if (model.project.id === OTHER.project.id) throw new Error("invented hash failure");
      return real(model);
    });
    await act(async () => { await h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
    let again: Promise<unknown> = Promise.resolve();
    act(() => { again = h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
    const prompt = await screen.findByTestId("unsaved-changes-prompt");
    const buttons = within(prompt).getAllByRole("button").map((button) => button.textContent?.trim());
    for (const label of chosen) expect(buttons).toContain(label);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await act(async () => { await again; });
  }, 30_000);
});

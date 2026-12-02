// DEL-07-11 REQ-011: the band's region under the toolbar, rendered alone over the status as the session's state makes it
// (the same reducers, `projectStatus.ts`; the state hook itself is the session's alone, `sessionBoundary.test.ts`), for
// what the mounted shell cannot be made to show cheaply: a publication with details (today only the reference
// inspection's retention notice has any), so that the keyboard's order reaches Details and then Close; the two slots and
// their own Closes; focus; the prompt's hold; and the status words of every command and kind. The mounted shell's cases
// are `projectOutcome.shell.test.tsx`, `projectOwnership.shell.test.tsx` and `withheldRunCaption.session.test.tsx`.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { WorkspaceSessionProvider } from "../WorkspaceSessionContext";
import type { WorkspaceSession } from "../workspaceSession";
import { INITIAL_PROJECT_STATUS, begun, noticeClosed, noticeSaid, published, statementClosed, type ProjectStatus } from "../projectStatus";
import { cancelled, done, notDone, progress, projectStatusTitle, projectStatusWords, statementOf, unconfirmed, type NoticeSource, type ProjectOperation, type ProjectOutcome } from "../projectOutcome";
import { ProjectOutcomeBand } from "./ProjectOutcomeBand";
import { alsoBehind, asSaid, withheldRun } from "../outcomeWords";

/** What the session's state offers the band and the test, over the same reducers. */
type State = {
  projectStatus: ProjectStatus;
  publishProject: (operation: ProjectOperation, outcome: ProjectOutcome) => void;
  publishProjectNotice: (message: string, details: string | null, source: NoticeSource, strip?: boolean) => void;
  beginProjectCommand: () => void;
  closeProjectStatement: (seq: number) => void;
  closeProjectNotice: (seq: number) => void;
};

/** The band over the status; `state()` is the state as last rendered. */
function harness() {
  const state: { current: State | null } = { current: null };
  let seq = 0;
  function Harness({ promptOpen = false }: { promptOpen?: boolean }) {
    const [status, setStatus] = useState<ProjectStatus>(INITIAL_PROJECT_STATUS);
    const project: State = {
      projectStatus: status,
      publishProject: (operation, outcome) => { const at = ++seq; setStatus((prev) => published(prev, operation, outcome, null, at, null, 0)); },
      publishProjectNotice: (message, details, source, strip = true) => { const at = ++seq; setStatus((prev) => noticeSaid(prev, message, asSaid(message, details), details, source, at, 0, strip)); },
      beginProjectCommand: () => setStatus((prev) => begun(prev, prev.owner + 1)),
      closeProjectStatement: (at) => setStatus((prev) => statementClosed(prev, at)),
      closeProjectNotice: (at) => setStatus((prev) => noticeClosed(prev, at))
    };
    state.current = project;
    const session = { project: { ...project, projectNotice: status.notice } } as unknown as WorkspaceSession;
    return (
      <WorkspaceSessionProvider session={session}>
        <button type="button" data-testid="before">Before</button>
        <button type="button" data-testid="other">Other</button>
        <ProjectOutcomeBand promptOpen={promptOpen} />
      </WorkspaceSessionProvider>
    );
  }
  return { Harness, state: () => state.current! };
}

const statement = () => screen.queryByTestId("project-outcome-band");
const notice = () => screen.queryByTestId("project-notice-band");

describe("the band's two slots (DEL-07-11 REQ-011, Agent 0)", () => {
  it("a refusal's statement and a notice are both shown, each with its own region, words and Close; neither replaces the other", () => {
    const { Harness, state } = harness();
    render(<Harness />);
    act(() => state().publishProject("save_failed", notDone("Save failed: invented.", asSaid("Save failed: invented."))));
    act(() => state().publishProjectNotice("The stored run was not opened: invented.", null, "withheld-run", false));
    // The notice came after the refusal and did not replace it.
    expect(statement()).toHaveAccessibleName("Outcome of the last project command");
    // Agent 0's form: the lead, a colon, the first line.
    expect(statement()!.querySelector("[role=alert]")).toHaveTextContent("Not saved: Save failed: invented.");
    expect(notice()).toHaveAccessibleName("Notice about the project");
    expect(notice()!.querySelector("[role=status]")).toHaveTextContent("The stored run was not opened: invented.");
    expect(notice()!.querySelector("[role=alert]")).toBeNull();
    // The notice is beneath the statement, in the page's order.
    expect(statement()!.compareDocumentPosition(notice()!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(screen.getByTestId("project-outcome-band-close")).toHaveAccessibleName("Close message");
    expect(screen.getByTestId("project-notice-band-close")).toHaveAccessibleName("Close notice");
    expect(screen.getByTestId("project-notice-band-close")).toHaveTextContent(/^Close$/);
    // A refusal published after the notice does not remove it either.
    act(() => state().publishProject("save_failed", notDone("Save failed: again.", asSaid("Save failed: again."))));
    expect(screen.getByTestId("project-outcome-band-message")).toHaveTextContent("Save failed: again.");
    expect(notice()).not.toBeNull();
  });

  it("each Close closes only its own slot", () => {
    const { Harness, state } = harness();
    render(<Harness />);
    act(() => state().publishProject("save_failed", notDone("Save failed: invented.", asSaid("Save failed: invented."))));
    act(() => state().publishProjectNotice("A notice: invented.", null, "retention"));
    fireEvent.click(screen.getByTestId("project-notice-band-close"));
    expect(notice()).toBeNull();
    expect(statement()).not.toBeNull();
    act(() => state().publishProjectNotice("A notice again: invented.", null, "retention"));
    fireEvent.click(screen.getByTestId("project-outcome-band-close"));
    expect(statement()).toBeNull();
    expect(notice()).not.toBeNull();
  });

  it("a Close closes the publication it showed, never a newer one that arrived meanwhile", () => {
    const { Harness, state } = harness();
    render(<Harness />);
    act(() => state().publishProject("save_failed", notDone("Save failed: first.", asSaid("Save failed: first."))));
    const shown = state().projectStatus.statement!.seq;
    act(() => state().publishProject("save_failed", notDone("Save failed: second.", asSaid("Save failed: second."))));
    act(() => state().closeProjectStatement(shown));
    expect(screen.getByTestId("project-outcome-band-message")).toHaveTextContent("Save failed: second.");
  });

  it("the next project command's start clears the statement and keeps a notice of a standing fact; a command's own notice goes with it", () => {
    const { Harness, state } = harness();
    render(<Harness />);
    act(() => state().publishProject("save_failed", notDone("Save failed: invented.", asSaid("Save failed: invented."))));
    act(() => state().publishProjectNotice("The stored run was not opened: invented.", null, "withheld-run", false));
    act(() => state().beginProjectCommand());
    expect(statement()).toBeNull();
    expect(notice()).toHaveTextContent("The stored run was not opened: invented.");
    // A saved file whose durability is uncertain is that command's own outcome: the next command's start ends it.
    act(() => state().publishProject("save_model_document", done("Saved model document invented.json. Its durability is uncertain.", asSaid("Saved model document invented.json. Its durability is uncertain."))));
    expect(notice()).toHaveTextContent("Saved model document invented.json.");
    act(() => state().beginProjectCommand());
    expect(notice()).toBeNull();
  });

  it("a cancel, a progress and a plain done leave both slots as they were", () => {
    const { Harness, state } = harness();
    render(<Harness />);
    act(() => state().publishProject("quit_dialog_open", notDone("Not quit: a dialog is open.", asSaid("Not quit: a dialog is open."))));
    act(() => state().publishProjectNotice("A notice: invented.", null, "retention"));
    for (const [operation, outcome] of [["save_model_document_cancelled", cancelled("Cancelled.")], ["opening", progress("Opening …")], ["list", done("Listed.")]] as const) {
      act(() => state().publishProject(operation, outcome));
      expect(screen.getByTestId("project-outcome-band-message")).toHaveTextContent("Not quit: a dialog is open.");
      expect(notice()).toHaveTextContent("A notice: invented.");
    }
  });

  it("is not shown while a prompt holds the window; what arrived meanwhile is shown when it closes", () => {
    const { Harness, state } = harness();
    const view = render(<Harness promptOpen />);
    act(() => state().publishProject("quit_dialog_open", notDone("Not quit: a dialog is open.", asSaid("Not quit: a dialog is open."))));
    expect(statement()).toBeNull();
    // The prompt's Cancel publishes a cancel: it does not remove the refusal held meanwhile.
    act(() => state().publishProject("save_model_document_cancelled", cancelled("Save model document cancelled; nothing was saved.")));
    view.rerender(<Harness promptOpen={false} />);
    expect(screen.getByTestId("project-outcome-band-message")).toHaveTextContent("Not quit: a dialog is open.");
  });
});

describe("the band and focus (DEL-07-11 REQ-011)", () => {
  it("never takes focus: a control focused before the band mounts keeps it", () => {
    const { Harness, state } = harness();
    render(<Harness />);
    const other = screen.getByTestId("other");
    act(() => other.focus());
    expect(statement()).toBeNull();
    act(() => state().publishProject("save_failed", notDone("Save failed: invented.", asSaid("Save failed: invented."))));
    act(() => state().publishProjectNotice("A notice: invented.", null, "retention"));
    expect(statement()).not.toBeNull();
    expect(notice()).not.toBeNull();
    expect(document.activeElement).toBe(other);
  });

  it("with details, the document's sequential order reaches Details and then Close; Close returns focus to where it was", () => {
    const { Harness, state } = harness();
    render(<Harness />);
    const before = screen.getByTestId("before");
    act(() => before.focus());
    act(() => state().publishProjectNotice("The current solve's result is not retained while the reference is inspected.", "REFERENCE-RETENTION: invented detail.", "retention"));
    const band = notice()!;
    // jsdom does not move focus on Tab, and no keyboard emulator is a dependency here: the order the keyboard takes is
    // read from the document, as a browser's sequential navigation takes it (tree order of the focusable elements, none
    // taken out of it). Details' summary is its details element's first child, which is what makes it focusable.
    const sequential = [...document.querySelectorAll<HTMLElement>("button, summary, [tabindex]")]
      .filter((element) => element.getAttribute("tabindex") !== "-1" && !element.closest("[hidden], [inert]"));
    // Repair 6: the notice region itself is a keyboard stop (it scrolls when its parts exceed its bound), before its Details.
    expect(sequential.map((element) => element.dataset.testid ?? element.textContent)).toEqual(["before", "other", "project-notice-band", "Details", "project-notice-band-close"]);
    const summary = band.querySelector("summary")!;
    expect(summary.parentElement!.tagName).toBe("DETAILS");
    expect(summary.parentElement!.firstElementChild).toBe(summary);
    // Keyboard on the band's controls: Tab to Details, Enter opens it, Tab to Close, Enter closes the notice.
    act(() => summary.focus());
    fireEvent.keyDown(summary, { key: "Enter" });
    fireEvent.click(summary);
    expect(band.querySelector("details")).toHaveProperty("open", true);
    const close = screen.getByTestId("project-notice-band-close");
    act(() => close.focus());
    fireEvent.keyDown(close, { key: "Enter" });
    fireEvent.click(close);
    expect(notice()).toBeNull();
    expect(document.activeElement).toBe(before);
  });

  it("forgets where focus was once the band closes by any means, so a later band's Close never returns it there", () => {
    const { Harness, state } = harness();
    render(<Harness />);
    const before = screen.getByTestId("before");
    act(() => before.focus());
    act(() => state().publishProject("save_failed", notDone("Save failed: first.", asSaid("Save failed: first."))));
    // Closed by the next command's start, not by its Close.
    act(() => state().beginProjectCommand());
    expect(statement()).toBeNull();
    // Focus leaves for the page's body; a later band is shown with nothing outside it focused.
    act(() => before.blur());
    expect(document.activeElement).toBe(document.body);
    act(() => state().publishProject("save_failed", notDone("Save failed: second.", asSaid("Save failed: second."))));
    fireEvent.click(screen.getByTestId("project-outcome-band-close"));
    expect(statement()).toBeNull();
    expect(document.activeElement).not.toBe(before);
  });
});

describe("the status's words (Agent 0), by the command the person chose", () => {
  const words = (operation: ProjectOperation, outcome: ProjectOutcome) => projectStatusWords({ operation, outcome } as never);
  it("open, save (Save as New Local Project's create path included), New Blank, import, listing, quit and close", () => {
    expect(words("open", done("x"))).toBe("Opened");
    expect(words("open_failed", notDone("x", asSaid("x")))).toBe("Not opened");
    expect(words("open_model_cancelled", cancelled("x"))).toBe("Not opened: cancelled");
    expect(words("open_kept_edits", unconfirmed("x", asSaid("x")))).toBe("Save not confirmed");
    expect(words("save", done("x"))).toBe("Saved");
    expect(words("save_failed", notDone("x", asSaid("x")))).toBe("Not saved");
    expect(words("save_kept_stored_project", cancelled("x"))).toBe("Not saved: cancelled");
    expect(words("save_reply_unverified", unconfirmed("x", asSaid("x")))).toBe("Save not confirmed");
    expect(words("create", done("x"))).toBe("Saved");
    expect(words("create_failed", notDone("x", asSaid("x")))).toBe("Not saved");
    expect(words("create_kept_stored_project", cancelled("x"))).toBe("Not saved: cancelled");
    expect(words("create_reply_unverified", unconfirmed("x", asSaid("x")))).toBe("Save not confirmed");
    expect(words("create_blank", done("x"))).toBe("Created");
    expect(words("create_blank_failed", notDone("x", asSaid("x")))).toBe("Not created");
    expect(words("create_blank_cancelled", cancelled("x"))).toBe("Not created: cancelled");
    expect(words("create_blank_reply_unverified", unconfirmed("x", asSaid("x")))).toBe("Creation not confirmed");
    expect(words("create_blank_kept_edits", unconfirmed("x", asSaid("x")))).toBe("Save not confirmed");
    expect(words("import_mbf_refused", notDone("x", asSaid("x")))).toBe("Not imported");
    expect(words("import_mbf_failed", notDone("x", asSaid("x")))).toBe("Not imported");
    expect(words("import_mbf_superseded", notDone("x", asSaid("x")))).toBe("Not imported");
    expect(words("import_mbf_kept_edits", notDone("x", asSaid("x")))).toBe("Not imported");
    expect(words("import_mbf_kept_edits", unconfirmed("x", asSaid("x")))).toBe("Save not confirmed");
    expect(words("import_mbf_cancelled", cancelled("x"))).toBe("Not imported: cancelled");
    expect(words("list_failed", notDone("x", asSaid("x")))).toBe("Projects not listed");
    expect(words("quit_dialog_open", notDone("x", asSaid("x")))).toBe("Not quit");
    expect(words("close_dialog_open", notDone("x", asSaid("x")))).toBe("Window not closed");
    expect(words("quit_kept_waiting", cancelled("x"))).toBe("Still open: waiting");
    expect(words("close_kept_waiting", cancelled("x"))).toBe("Still open: waiting");
    expect(words("quit_kept_edits", cancelled("x"))).toBe("Still open: cancelled");
    expect(words("close_kept_edits", cancelled("x"))).toBe("Still open: cancelled");
    // The export of a model batch file has its own words (Agent 0).
    expect(words("export_mbf_saved", done("x"))).toBe("Exported");
    expect(words("export_mbf_refused", notDone("x", asSaid("x")))).toBe("Not exported");
    expect(words("export_mbf_cancelled", cancelled("x"))).toBe("Not exported: cancelled");
    expect(words("export_mbf_outcome_unknown", unconfirmed("x", asSaid("x")))).toBe("Export not confirmed");
    expect(words("export_mbf_finishing", progress("x"))).toBe("Exporting…");
    // While a command runs: a short word, its own sentence (without backticks) as the title (S1 to S4).
    expect(words("opening", progress("Opening Invented…"))).toBe("Opening…");
    expect(words("saving", progress("Saving Invented…"))).toBe("Saving…");
    expect(words("save_model_document_saving", progress("Saving Invented…"))).toBe("Saving…");
    expect(words("creating", progress("Creating Untitled…"))).toBe("Creating…");
    expect(words("save_handoff_saving_project", progress("x"))).toBe("Saving the project first…");
    const title = (operation: ProjectOperation, outcome: ProjectOutcome) => projectStatusTitle({ operation, outcome } as never);
    expect(title("export_stored_document_saving", progress("Saving the stored project `project:p`…"))).toBe("Saving the stored project project:p…");
    expect(title("quit_kept_waiting", cancelled("Not quit: the project operation is still running; nothing was closed."))).toBe("Not quit: the project operation is still running; nothing was closed.");
    expect(title("save_failed", notDone("x", asSaid("x")))).toBe("Not saved");
  });
  it("a statement follows the publication's kind, never its words", () => {
    expect(statementOf("save", notDone("Saved.", asSaid("Saved.")), null, 1)?.lead).toBe("Not saved");
    expect(statementOf("save_failed", done("Not saved: invented."), null, 1)).toBeNull();
    expect(statementOf("open", done("Opened.", asSaid("Opened.")), null, 1)).toBeNull();
  });
});

// Repair 6 (Agent 0, decision (A): "repair 5 itself introduced both things: a region with no bound inside a shell that
// clips, and a Close that can do nothing"): the notice region's bound, and its Close.
describe("the notice region's bound and its Close (repair 6)", () => {
  const parts = () => screen.queryAllByTestId("project-notice-band-part").map((part) => part.textContent);
  const close = () => screen.getByTestId("project-notice-band-close");

  it("the reader's sequence: a begin removes the last part shown before the Close runs; the Close still closes what was shown", () => {
    const { Harness, state } = harness();
    render(<Harness />);
    act(() => {
      state().publishProjectNotice("The backup of \"Invented\" was not written: BACKUP-FOLDER-UNAVAILABLE: invented. The project itself was saved.", null, "late-backup");
      state().publishProjectNotice("Saved; the folder's update may not be durable yet.", null, "durability");
    });
    expect(parts()).toHaveLength(2);
    // Before the next render: a begin removes the durability part (the last shown), a later export's notice joins, and the
    // person's press, on the two parts shown, runs.
    act(() => {
      state().beginProjectCommand();
      state().publishProjectNotice("The export of \"Invented\", closed before its result came back, finished.", null, "superseded-export");
      fireEvent.click(close());
    });
    expect(notice()?.textContent).toContain("The export of \"Invented\"");
    expect(notice()?.textContent).not.toContain("The backup of \"Invented\"");
    expect(parts()).toEqual([]);
  });

  it("many parts: one Close closes every part shown", () => {
    const { Harness, state } = harness();
    render(<Harness />);
    act(() => { for (let n = 1; n <= 12; n += 1) state().publishProjectNotice(`The backup of "Invented ${n}" was not written: invented. The project itself was saved.`, null, "late-backup"); });
    expect(parts()).toHaveLength(12);
    act(() => { fireEvent.click(close()); });
    expect(notice()).toBeNull();
  });

  it.each([1, 2, 3])("%i part(s) read and close as before; the region is a keyboard stop with its name unchanged", (count) => {
    const { Harness, state } = harness();
    render(<Harness />);
    const said = Array.from({ length: count }, (_, n) => `The backup of "Invented ${n + 1}" was not written: invented. The project itself was saved.`);
    act(() => { for (const sentence of said) state().publishProjectNotice(sentence, null, "late-backup"); });
    const region = notice()!;
    expect(region).toHaveAttribute("aria-label", "Notice about the project");
    expect(region).toHaveAttribute("tabindex", "0");
    expect(screen.getByTestId("project-notice-band-message").textContent).toBe(said.join(""));
    expect(parts()).toEqual(count === 1 ? [] : said);
    expect(close()).toHaveAttribute("aria-label", "Close notice");
    act(() => { fireEvent.click(close()); });
    expect(notice()).toBeNull();
  });

  it("the region's bound: six lines of body text and its padding, scrolling within it, its Close held in view", () => {
    const sheet = document.createElement("style");
    sheet.textContent = readFileSync(resolve(process.cwd(), "src/styles.css"), "utf8");
    document.head.appendChild(sheet);
    try {
      const { Harness, state } = harness();
      render(<div className="app-shell"><Harness /></div>);
      act(() => { state().publishProjectNotice("The backup of \"Invented\" was not written: invented. The project itself was saved.", null, "late-backup"); });
      const style = getComputedStyle(notice()!);
      expect(style.overflowY).toBe("auto");
      expect(style.maxHeight.replace(/\s+/g, "")).toBe("calc(6*var(--type-lineHeight-body)+2*var(--space-2)+1px)");
      expect(getComputedStyle(close()).position).toBe("sticky");
    } finally {
      sheet.remove();
    }
  });
});

// Commit 13 (the launched N1 at b83819b700): the same sentence twice behind the notice's Details. A paragraph wholly
// contained, word for word, in another paragraph of the same Details is not shown again; the longer one stays.
describe("Details does not repeat a paragraph another one holds whole (commit 13)", () => {
  const SERVICE = "STORED-RESULT-RESTORE-REFUSED: project project:p's stored run was not opened: its record does not hold one matching reference (ANALYSIS_ROW_SOURCE_BINDING_MISMATCH), so its rows are not shown; solve the model again.";
  const OPENED = `Opened local SQLite project snapshot. ${SERVICE}`;
  it("N1: the refusal's sentence once, and the open's message whole", () => {
    const { Harness, state } = harness();
    render(<Harness />);
    act(() => state().publishProject("open_by_id", done(OPENED, alsoBehind(withheldRun("refused", "STORED-RESULT-RESTORE-REFUSED", SERVICE), OPENED))));
    const paragraphs = [...screen.getByTestId("project-notice-band-details").querySelectorAll("p")].map((p) => p.textContent);
    expect(paragraphs).toEqual([OPENED]);
    expect(paragraphs.join(" ").split(SERVICE)).toHaveLength(2);
  });
  it("a paragraph not contained in another is never dropped", () => {
    const { Harness, state } = harness();
    render(<Harness />);
    act(() => state().publishProject("save_failed", notDone("Save failed: one.", asSaid("one", "two"))));
    act(() => state().publishProjectNotice("three", "four", "durability"));
    expect([...screen.getByTestId("project-outcome-band-details").querySelectorAll("p")].map((p) => p.textContent)).toEqual(["two"]);
    expect([...screen.getByTestId("project-notice-band-details").querySelectorAll("p")].map((p) => p.textContent)).toEqual(["four"]);
  });
});

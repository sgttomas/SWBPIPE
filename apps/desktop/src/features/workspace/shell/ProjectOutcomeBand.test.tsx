// DEL-07-11 REQ-011: the band under the toolbar, rendered alone over a session whose status the test sets, for what the
// mounted shell cannot be made to show cheaply: a publication with details (today only the reference inspection's
// retention notice has any), so that the keyboard's order reaches Details and then Close; the prompt's hold; and the
// status words of every command and kind. The mounted shell's cases are `projectOutcome.shell.test.tsx`.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { WorkspaceSessionProvider } from "../WorkspaceSessionContext";
import type { WorkspaceSession } from "../workspaceSession";
import type { ProjectStatus } from "../projectSessionState";
import { cancelled, done, notDone, progress, projectBand, projectStatusWords, unconfirmed, type ProjectOperation, type ProjectOutcome } from "../projectOutcome";
import { ProjectOutcomeBand } from "./ProjectOutcomeBand";

function statusOf(operation: ProjectOperation, outcome: ProjectOutcome, details: string | null = null, seq = 1): ProjectStatus {
  return {
    message: outcome.message, details, kind: outcome.kind, notice: outcome.kind === "done" && outcome.notice === true,
    operation, command: outcome.kind === "notice" ? null : { operation, outcome }, seq, backupOf: null
  };
}

function Harness({ initial, promptOpen = false }: { initial: ProjectStatus; promptOpen?: boolean }) {
  const [closed, setClosed] = useState(0);
  const session = { project: { projectStatus: initial, projectBandClosed: closed, closeProjectBand: () => setClosed(initial.seq) } } as unknown as WorkspaceSession;
  return (
    <WorkspaceSessionProvider session={session}>
      <button type="button" data-testid="before">Before</button>
      <ProjectOutcomeBand promptOpen={promptOpen} />
    </WorkspaceSessionProvider>
  );
}

describe("the band (DEL-07-11 REQ-011)", () => {
  it("with details, the keyboard reaches Details and then Close, and Close returns focus to where it was", () => {
    const notice = { kind: "notice" as const, message: "The current solve's result is not retained while the reference is inspected." };
    render(<Harness initial={{ ...statusOf("save", done("Saved.")), ...{ message: notice.message, kind: "notice", details: "REFERENCE-RETENTION: invented detail." } }} />);
    const band = screen.getByTestId("project-outcome-band");
    expect(band).toHaveAccessibleName("Outcome of the last project command");
    // A notice: announced as a status, without the alert's first words.
    expect(band.querySelector("[role=status]")).not.toBeNull();
    expect(screen.queryByTestId("project-outcome-band-lead")).toBeNull();
    const controls = [...band.querySelectorAll<HTMLElement>("summary, button")];
    expect(controls.map((control) => control.textContent)).toEqual(["Details", "Close"]);
    expect(screen.getByTestId("project-outcome-band-close")).toHaveAccessibleName("Close message");
    const before = screen.getByTestId("before");
    act(() => before.focus());
    act(() => controls[0].focus());
    act(() => controls[1].focus());
    fireEvent.click(controls[1]);
    expect(screen.queryByTestId("project-outcome-band")).toBeNull();
    expect(document.activeElement).toBe(before);
  });

  it("not done and not confirmed are alerts led by the status's words; done, cancelled and progress open no band", () => {
    const alert = render(<Harness initial={statusOf("save_failed", notDone("Save failed: invented."))} />);
    expect(screen.getByTestId("project-outcome-band").querySelector("[role=alert]")).toHaveTextContent("Not savedSave failed: invented.");
    alert.unmount();
    const unconfirmedView = render(<Harness initial={statusOf("create_blank_reply_unverified", unconfirmed("The create's reply could not be verified."))} />);
    expect(screen.getByTestId("project-outcome-band-lead")).toHaveTextContent("Creation not confirmed");
    unconfirmedView.unmount();
    for (const status of [statusOf("save", done("Saved.")), statusOf("save_kept_stored_project", cancelled("Not saved: kept.")), statusOf("opening", progress("Opening …"))]) {
      const view = render(<Harness initial={status} />);
      expect(screen.queryByTestId("project-outcome-band")).toBeNull();
      view.unmount();
    }
  });

  it("is not shown while a prompt holds the window, and is shown when it closes", () => {
    const status = statusOf("quit_dialog_open", notDone("Not quit: a dialog is open."));
    const view = render(<Harness initial={status} promptOpen />);
    expect(screen.queryByTestId("project-outcome-band")).toBeNull();
    view.rerender(<Harness initial={status} promptOpen={false} />);
    expect(screen.getByTestId("project-outcome-band-message")).toHaveTextContent("Not quit: a dialog is open.");
  });
});

describe("the status's words (Agent 0), by the command the person chose", () => {
  const words = (operation: ProjectOperation, outcome: ProjectOutcome) => projectStatusWords({ operation, outcome } as never);
  it("open, save (Save as New Local Project's create path included), New Blank, import, listing, quit and close", () => {
    expect(words("open", done("x"))).toBe("Opened");
    expect(words("open_failed", notDone("x"))).toBe("Not opened");
    expect(words("open_model_cancelled", cancelled("x"))).toBe("Not opened: cancelled");
    expect(words("open_kept_edits", unconfirmed("x"))).toBe("Save not confirmed");
    expect(words("save", done("x"))).toBe("Saved");
    expect(words("save_failed", notDone("x"))).toBe("Not saved");
    expect(words("save_kept_stored_project", cancelled("x"))).toBe("Not saved: cancelled");
    expect(words("save_reply_unverified", unconfirmed("x"))).toBe("Save not confirmed");
    expect(words("create", done("x"))).toBe("Saved");
    expect(words("create_failed", notDone("x"))).toBe("Not saved");
    expect(words("create_kept_stored_project", cancelled("x"))).toBe("Not saved: cancelled");
    expect(words("create_reply_unverified", unconfirmed("x"))).toBe("Save not confirmed");
    expect(words("create_blank", done("x"))).toBe("Created");
    expect(words("create_blank_failed", notDone("x"))).toBe("Not created");
    expect(words("create_blank_cancelled", cancelled("x"))).toBe("Not created: cancelled");
    expect(words("create_blank_reply_unverified", unconfirmed("x"))).toBe("Creation not confirmed");
    expect(words("create_blank_kept_edits", unconfirmed("x"))).toBe("Save not confirmed");
    expect(words("import_mbf_refused", notDone("x"))).toBe("Not imported");
    expect(words("import_mbf_cancelled", cancelled("x"))).toBe("Not imported: cancelled");
    expect(words("list_failed", notDone("x"))).toBe("Projects not listed");
    expect(words("quit_dialog_open", notDone("x"))).toBe("Not quit");
    expect(words("close_dialog_open", notDone("x"))).toBe("Window not closed");
    expect(words("quit_kept_waiting", cancelled("x"))).toBe("Still open: you chose to keep waiting");
    expect(words("close_kept_waiting", cancelled("x"))).toBe("Still open: you chose to keep waiting");
    expect(words("quit_kept_edits", cancelled("x"))).toBe("Still open: cancelled");
    expect(words("close_kept_edits", cancelled("x"))).toBe("Still open: cancelled");
    expect(words("opening", progress("Opening Invented…"))).toBe("Opening Invented…");
  });
  it("the band's kind follows the publication's kind, never its words", () => {
    expect(projectBand(statusOf("save", notDone("Saved.")))?.alert).toBe(true);
    expect(projectBand(statusOf("save_failed", done("Not saved: invented.")))).toBeNull();
    expect(projectBand(statusOf("open", done("Opened.", true)))?.alert).toBe(false);
  });
});

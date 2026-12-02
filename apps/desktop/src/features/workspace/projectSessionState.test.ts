// Issue 519 under DEL-07-11 REQ-011 (Agent 0, round three, reader E 1): a write that settles after the session moved on
// states what it did to the stored proposal. It is published as its command's outcome while that command still owns the
// status, whatever was published while it ran (a notice, or its own refusal of a quit); once a newer command has begun,
// it is added to the newer line without hiding it, even one with identical text.
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useProjectSessionState } from "./projectSessionState";
import { done, notDone, progress } from "./projectOutcome";
import { noticeFromService, ownRefusal } from "./outcomeWords";

describe("a late write's outcome on the status line", () => {
  it("takes the line, without the earlier details, while its command owns the status", () => {
    const { result } = renderHook(() => useProjectSessionState());
    // DEL-07-11 REQ-011: a publication is made by a command that began (its request).
    let request = 0;
    act(() => { request = result.current.beginCommand().request; });
    act(() => result.current.publishProject(request, "open", done("Opened."), "a detail of the open"));
    act(() => result.current.settleLateProject(request, "save", done("Saved. Replaced."), " Replaced."));
    expect(result.current.projectMessage).toBe("Saved. Replaced.");
    expect(result.current.projectMessageDetails).toBeNull();
  });

  it("takes the status though a notice and its own command's refusal were published while it ran; the refusal's statement stays", () => {
    const { result } = renderHook(() => useProjectSessionState());
    let request = 0;
    act(() => { request = result.current.beginCommand().request; });
    act(() => result.current.publishProject(request, "saving", progress("Saving Invented…")));
    act(() => result.current.publishProjectNotice("The export of \"Invented\", closed before its result came back, finished.", noticeFromService("The export of \"Invented\", closed before its result came back, finished."), null, "superseded-export"));
    act(() => result.current.publishProject(request, "quit_dialog_open", notDone("Not quit: a dialog is open. Finish or cancel it first; nothing was closed.", ownRefusal("Not quit: a dialog is open. Finish or cancel it first; nothing was closed."))));
    act(() => result.current.settleLateProject(request, "save", done("Saved. Replaced."), " Replaced."));
    expect(result.current.projectStatus.command?.operation).toBe("save");
    expect(result.current.projectMessage).toBe("Saved. Replaced.");
    expect(result.current.projectStatus.statement?.message).toBe("Not quit: a dialog is open. Finish or cancel it first; nothing was closed.");
    expect(result.current.projectStatus.notice?.source).toBe("superseded-export");
  });

  it("is added to a newer command's status, even one whose text equals the earlier one", () => {
    const { result } = renderHook(() => useProjectSessionState());
    let request = 0;
    act(() => { request = result.current.beginCommand().request; });
    act(() => result.current.publishProject(request, "close_dialog_open", notDone("Window not closed: a dialog is open.", ownRefusal("Window not closed: a dialog is open."))));
    let newer = 0;
    act(() => { newer = result.current.beginCommand().request; });
    act(() => result.current.publishProject(newer, "close_dialog_open", notDone("Window not closed: a dialog is open.", ownRefusal("Window not closed: a dialog is open.")), "its detail"));
    act(() => result.current.settleLateProject(request, "save", done("Saved. Replaced."), " Replaced."));
    expect(result.current.projectMessage).toBe("Window not closed: a dialog is open. Replaced.");
    expect(result.current.projectMessageDetails).toBe("its detail");
  });
});

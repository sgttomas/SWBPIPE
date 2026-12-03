// Issue 519 under DEL-07-11 REQ-011 (Agent 0, round three, reader E 1): a write that settles after the session moved on
// states what it did to the stored proposal. It is published as its command's outcome while that command still owns the
// status, whatever was published while it ran (a notice, or its own refusal of a quit); once a newer command has begun,
// it is added to the newer line without hiding it, even one with identical text.
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useProjectSessionState } from "./projectSessionState";
import { done, notDone, progress, unconfirmed } from "./projectOutcome";
import { noticeFromService, ownRefusal, projectUnconfirmed, windowCannotWriteNotice, withheldRun } from "./outcomeWords";
import { noticeParts, standingNotice } from "./projectStatus";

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

// DEL-07-07 (Agent 0's decision, "a window that can no longer write"): the band says so at once, as a notice of the write
// kind, beside the statement of the command that met the fault; a later notice joins beneath it and does not replace it;
// no command's start and no new project session ends it; its Close does.
describe("a window that can no longer write: a notice of the write kind", () => {
  const SERVICE = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_local_project`'s arguments as raw UTF-8 JSON bytes.";
  const tell = (result: { current: ReturnType<typeof useProjectSessionState> }, first = true, background = false) =>
    act(() => result.current.tellWindowCannotWrite(windowCannotWriteNotice(SERVICE), first, background));
  const sources = (result: { current: ReturnType<typeof useProjectSessionState> }) => noticeParts(result.current.projectStatus.notice).map((part) => part.source);

  it("stands beside the statement of the save that met the fault, which keeps its own outcome", () => {
    const { result } = renderHook(() => useProjectSessionState());
    let request = 0;
    act(() => { request = result.current.beginCommand().request; });
    act(() => result.current.publishProject(request, "saving", progress("Saving Invented…")));
    // The order the product has: the ingress tells the state before the save's own rejection reaches the session.
    tell(result);
    act(() => result.current.publishProject(request, "save_reply_unverified", unconfirmed(SERVICE, projectUnconfirmed({ message: SERVICE, failure: SERVICE }))));
    expect(result.current.projectStatus.statement?.lead).toBe("Save not confirmed");
    expect(result.current.projectStatus.statement?.said.code).toBe("INGRESS-RAW-BODY-REQUIRED");
    expect(noticeParts(result.current.projectStatus.notice).map((part) => [part.source, part.said.code])).toEqual([["cannot-write", "INGRESS-RAW-BODY-REQUIRED"]]);
    // Not said again on the project line: that is the command's own sentence.
    expect(result.current.projectMessage).toBe(SERVICE);
  });

  it("is not replaced by a later notice, which joins beneath it, and no begin or new project session ends it; its Close does", () => {
    let generation = 0;
    const { result } = renderHook(() => useProjectSessionState(undefined, () => generation));
    tell(result);
    act(() => result.current.publishProjectNotice("withheld", withheldRun("refused", null, "withheld"), null, "withheld-run"));
    expect(noticeParts(result.current.projectStatus.notice).map((part) => part.source)).toEqual(["cannot-write", "withheld-run"]);
    act(() => { result.current.beginCommand(); });
    generation = 1;
    act(() => { result.current.beginCommand(); });
    expect(standingNotice(result.current.projectStatus, 1, false)?.source).toBe("cannot-write");
    act(() => result.current.closeProjectNotice(noticeParts(result.current.projectStatus.notice).at(-1)!.seq));
    expect(result.current.projectStatus.notice).toBeNull();
  });

  it("is said at once by the first refusal whatever sent it, and not twice while it stands", () => {
    const { result } = renderHook(() => useProjectSessionState());
    tell(result, true, true);
    tell(result, false, false);
    tell(result, false, true);
    expect(sources(result)).toEqual(["cannot-write"]);
  });

  it("once closed, is said again by a refusal of the person's own act, and not by a background refusal (Agent 0)", () => {
    const { result } = renderHook(() => useProjectSessionState());
    tell(result);
    act(() => result.current.closeProjectNotice(noticeParts(result.current.projectStatus.notice).at(-1)!.seq));
    // An autosave tick or a backup: its own line says it; the closed notice does not come back.
    tell(result, false, true);
    expect(result.current.projectStatus.notice).toBeNull();
    // An Apply, a Validate, a save, an export: the notice is said again.
    tell(result, false, false);
    expect(sources(result)).toEqual(["cannot-write"]);
    expect(result.current.projectStatus.notice?.said.code).toBe("INGRESS-RAW-BODY-REQUIRED");
  });
});

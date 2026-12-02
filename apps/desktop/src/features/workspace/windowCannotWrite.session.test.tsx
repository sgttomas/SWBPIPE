// DEL-07-07 (Agent 0's decision, "a window that can no longer write"), in the mounted application over the run sheet's
// invented fixture and a native host whose replies the test sets (`guardHarness`). Once the page's IPC has fallen back,
// every ingress command is refused INGRESS-RAW-BODY-REQUIRED (`command_ingress.rs` `raw_args_body`); the host here
// refuses that way from the save that meets the fault on. What is asserted is what is shown:
// - the save that meets it keeps its own outcome (the wording piece's commit 6: "Save not confirmed"), and the band says
//   at once, in the notice region beneath that statement, that the window can no longer write;
// - an edit tried afterwards takes the short form, and the notice, once closed, is said again by that refusal;
// - a session mounted in a page that already cannot write says it at once.
// The words are reached through the words module. All data are invented.
import { act, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { guardHarness } from "../../test-support/guardHarness";
import { NATIVE_INGRESS_COMMANDS, invokeWithIngress, windowCannotWrite } from "../../services/nativeIngress";
import { EDIT_CANNOT_WRITE, windowCannotWriteNotice } from "./outcomeWords";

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
    await act(async () => { applied = await h.session.operations.handleApplyIntent(intent); });
    expect(applied).toBe(false);
    expect(h.session.operations.operationMessage).toBe(EDIT_CANNOT_WRITE);
    expect(h.session.operations.operationMessage).not.toContain("INGRESS-RAW-BODY-REQUIRED");
    await waitFor(() => expect(noticeCode()?.textContent).toBe("INGRESS-RAW-BODY-REQUIRED"));
  }, 30_000);

  it("a session mounted in a page that already cannot write says it at once", async () => {
    // The page met the fault before this session mounted (an earlier workspace in the same page).
    invokeMock.mockRejectedValueOnce(RAW("write_project_autosave"));
    await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "h" }, { background: true }).catch(() => undefined);
    await g.render();
    await waitFor(() => expect(noticeCode()?.textContent).toBe("INGRESS-RAW-BODY-REQUIRED"));
    expect(h.session.project.projectStatus.notice?.said).toEqual(windowCannotWriteNotice("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `write_project_autosave`'s arguments as raw UTF-8 JSON bytes."));
  }, 30_000);
});

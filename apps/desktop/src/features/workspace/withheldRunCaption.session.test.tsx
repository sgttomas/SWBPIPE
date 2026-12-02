/** DEL-07-11 REQ-011 and AC-010 (Agent 0's ruling, "it meant the run on screen"): the Results item's caption "Not opened"
 * and its reason are shown while two things are both true: the stored run is withheld, and the session holds no result of
 * its own to show. Through the actual workspace session (`test/storedRunGuardSession.tsx`: the native job transport's
 * replay of committed producer bytes, the operation applier compiled to wasm for a real edit, the native persistence fake
 * and the store's refused-open reply), with the session's rendered rail and band read from the screen. NOT a native UI
 * witness. All data are invented. */
import { act, cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock, { nativeReopen: "actual" }) }));
import { resetSessionResultCustodyForTests } from "../../services/previewService";
import { REFUSED_OPEN, storedRunGuardSession } from "../../test/storedRunGuardSession";
import { WorkspaceSessionProvider } from "./WorkspaceSessionContext";
import { StageRail } from "./shell/StageRail";
import { ProjectOutcomeBand } from "./shell/ProjectOutcomeBand";
import { RAIL_WITHHELD_CAPTION, RAIL_WITHHELD_TITLE } from "./outcomeWords";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  invokeMock.mockReset();
  resetSessionResultCustodyForTests();
  window.localStorage.clear();
  delete (window as Json).__TAURI_INTERNALS__;
});

const results = () => screen.getByTestId("rail-stage-results");
const caption = () => screen.queryByTestId("rail-caption-results");
const notice = () => screen.queryByTestId("project-notice-band");

describe("the withheld run's caption follows the run on screen (DEL-07-11 REQ-011, Agent 0)", () => {
  it("at rest; still after a cancelled solve; gone after a completed one; back once an edit drops the result; the save's refusal stands", async () => {
    const h = await storedRunGuardSession(invokeMock, {
      view: (session) => (
        <WorkspaceSessionProvider session={session}>
          <ProjectOutcomeBand promptOpen={false} />
          <StageRail issueCount={0} />
        </WorkspaceSessionProvider>
      )
    });
    await h.open(REFUSED_OPEN.stored_run);
    // At rest: withheld, and nothing of the session's own to show.
    expect(h.state().project.storedRunNotOpened).toBe(true);
    expect(results()).toHaveAttribute("aria-disabled", "true");
    // R2 (Agent 0): the title names the stored run in every state the caption shows, at rest and disabled included.
    expect(results()).toHaveAttribute("title", RAIL_WITHHELD_TITLE);
    expect(caption()?.textContent).toBe(RAIL_WITHHELD_CAPTION);
    expect(notice()).toHaveTextContent(/The stored run is kept unchanged/);
    // A solve, cancelled while it runs: Results is enabled for the stopped run, which shows nothing; the caption stays.
    const { release, done } = await h.startHeldSolve();
    act(() => { h.state().results.handleCancelRun(); });
    await act(async () => { release(); await done; });
    await waitFor(() => expect(h.state().results.solveJob.state).toBe("cancelled"));
    expect(h.state().results.result).toBeNull();
    expect(results()).not.toHaveAttribute("aria-disabled");
    expect(caption()?.textContent).toBe(RAIL_WITHHELD_CAPTION);
    // A solve that completes: Results shows the session's own run, so "Not opened" would contradict it; the caption goes.
    await act(async () => { await h.state().results.handleRun(); });
    await waitFor(() => expect(h.state().results.solveJob.state).toBe("completed"));
    expect(h.state().results.result).not.toBeNull();
    expect(h.state().project.storedRunNotOpened).toBe(true);
    expect(caption()).toBeNull();
    expect(results()).toHaveAttribute("title", "Results");
    // An edit drops the result, the stored run still withheld: the caption is back, since it is again why Results is empty.
    await h.edit();
    await waitFor(() => expect(h.state().results.result).toBeNull());
    expect(h.state().project.storedRunNotOpened).toBe(true);
    expect(caption()?.textContent).toBe(RAIL_WITHHELD_CAPTION);
    // The save's own rule is unchanged and separate: in place, with no new result, it is refused and the stored run kept.
    await h.save();
    expect(h.state().project.projectMessage).toContain("STORED-RESULT-RESTORE-REFUSED: Not saved.");
    expect(h.state().project.storedRunNotOpened).toBe(true);
    expect(caption()?.textContent).toBe(RAIL_WITHHELD_CAPTION);
    expect(screen.getByTestId("project-outcome-band-lead")).toHaveTextContent("Not saved");
    expect(notice()).not.toBeNull();
    // A new solve saved with the project replaces the stored run: the caption and the withheld run's notice go. (The edit
    // is undone first: the transport replays the solve of the model as opened.)
    h.undo();
    expect(caption()?.textContent).toBe(RAIL_WITHHELD_CAPTION);
    await act(async () => { await h.state().results.handleRun(); });
    await waitFor(() => expect(h.state().results.result).not.toBeNull());
    await h.save();
    await waitFor(() => expect(h.state().project.storedRunNotOpened).toBe(false));
    expect(caption()).toBeNull();
    expect(notice()).toBeNull();
  }, 60000);

  // The wording piece's first defect (Agent 0): the notice said "saving the project in place is refused until a new solve
  // replaces the run" after a solve had completed, when a save in place was no longer refused. It now ends on the
  // caption's own condition, and is said again, as the caption is, once an edit drops the session's result.
  it("the withheld run's notice goes when a solve completes, and is said again once an edit drops the result", async () => {
    const h = await storedRunGuardSession(invokeMock, {
      view: (session) => (
        <WorkspaceSessionProvider session={session}>
          <ProjectOutcomeBand promptOpen={false} />
          <StageRail issueCount={0} />
        </WorkspaceSessionProvider>
      )
    });
    await h.open(REFUSED_OPEN.stored_run);
    expect(notice()).not.toBeNull();
    await act(async () => { await h.state().results.handleRun(); });
    await waitFor(() => expect(h.state().results.solveJob.state).toBe("completed"));
    expect(h.state().results.result).not.toBeNull();
    expect(h.state().project.storedRunNotOpened).toBe(true);
    expect(notice()).toBeNull();
    await h.edit();
    await waitFor(() => expect(h.state().results.result).toBeNull());
    expect(notice()).not.toBeNull();
  }, 60000);
});

// Commit 10 (the second reader's blocking 1, its own sequence: review-astra/probe-withheld.txt; Agent 0: "A code is read
// only where the service puts it"): a project id that contains INGRESS-RAW-BODY-REQUIRED does not make the save's own
// refusal, which wrote nothing, read as the transport's fault.
describe("a code is read only where the service puts it (commit 10; R2, round two's finding 5)", () => {
  it.each(["project:INGRESS-RAW-BODY-REQUIRED", "project:PROJECT-PERSISTENCE-RESPONSE-INTEGRITY"])("a project id %s: the save's refusal stays \"Not saved\" with its own code", async (id) => {
    const h = await storedRunGuardSession(invokeMock, {
      view: (session) => (
        <WorkspaceSessionProvider session={session}>
          <ProjectOutcomeBand promptOpen={false} />
          <StageRail issueCount={0} />
        </WorkspaceSessionProvider>
      )
    });
    await h.open(REFUSED_OPEN.stored_run, id);
    await h.save();
    expect(h.writes).toHaveLength(0);
    expect(screen.getByTestId("project-outcome-band-lead")).toHaveTextContent(/^Not saved$/);
    expect(screen.getByTestId("project-outcome-band-code")).toHaveTextContent(/^STORED-RESULT-RESTORE-REFUSED$/);
    expect(screen.getByTestId("project-outcome-band-details")).not.toHaveTextContent("next save asks");
  });
});

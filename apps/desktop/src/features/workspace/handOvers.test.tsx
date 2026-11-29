import { act, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import * as hashService from "../../services/hashService";
import * as operationService from "../../services/operationService";
import type { EditorOperationIntent, PreviewModel } from "../../types";
import { useEngineCheckedQueue } from "../condition-sets/engineCheckedQueue";
import { PREPARATION_SUPERSEDED, usePreparation } from "../offline-proposal-intake/workflowSupport";
import { createHandOvers, FORM_CLOSED, HandOverContext, useHandOver, type HandOvers } from "./handOvers";

// Rule 2's one call for a form (DEL-07-11 REQ-006): `useHandOver()` declares work in hand from the press
// until the queue holds the change or the attempt is refused, fails or is abandoned, and a draft whose form
// has gone is said beside the review queue, never dropped unsaid.

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
function session(blocked = () => false) {
  const reported: string[] = [];
  const handOvers = createHandOvers(blocked, (message) => { reported.push(message); });
  const wrapper = ({ children }: { children: ReactNode }) => <HandOverContext.Provider value={handOvers}>{children}</HandOverContext.Provider>;
  return { handOvers, reported, wrapper };
}

afterEach(() => { vi.restoreAllMocks(); });

describe("useHandOver: a form's work in hand", () => {
  it("begins in the press's own turn when nothing blocks, and ends however the work ends (queued, refused, failed)", async () => {
    const { handOvers, wrapper } = session();
    const { result } = renderHook(() => useHandOver(), { wrapper });
    for (const ending of ["queued", "refused", "failed"] as const) {
      const work = deferred<string>();
      let running: Promise<string> = Promise.resolve("");
      act(() => { running = result.current(() => work.promise); });
      expect(handOvers.active(), ending).toBe(true);
      await act(async () => {
        if (ending === "failed") work.reject(new Error("invented failure")); else work.resolve(ending);
        await running.catch(() => "failed");
      });
      expect(handOvers.active(), ending).toBe(false);
    }
  });

  it("waits at the gate while a question is open, then begins", async () => {
    let open = true;
    const { handOvers, wrapper } = session(() => open);
    const { result } = renderHook(() => useHandOver(), { wrapper });
    const work = vi.fn(async () => "queued");
    let running: Promise<string> = Promise.resolve("");
    act(() => { running = result.current(work); });
    expect(handOvers.active()).toBe(false);
    expect(work).not.toHaveBeenCalled();
    open = false;
    await act(async () => { handOvers.gateChanged(); await running; });
    expect(work).toHaveBeenCalledOnce();
    expect(handOvers.active()).toBe(false);
  });

  it("not queued: said in the form while it is shown; once the form is gone, said beside the review queue", async () => {
    const { reported, wrapper } = session();
    const { result, unmount } = renderHook(() => useHandOver(), { wrapper });
    const inForm = vi.fn();
    await act(async () => { await result.current(async (attempt) => { attempt.notQueued("refused by the engine.", inForm); }); });
    expect(inForm).toHaveBeenCalledWith("refused by the engine.");
    expect(reported).toEqual([]);
    const work = deferred<void>();
    let running: Promise<void> = Promise.resolve();
    act(() => { running = result.current(async (attempt) => { await work.promise; expect(attempt.shown()).toBe(false); attempt.notQueued(FORM_CLOSED, inForm); }); });
    unmount();
    await act(async () => { work.resolve(); await running; });
    expect(inForm).toHaveBeenCalledTimes(1);
    expect(reported).toEqual([`Not queued: ${FORM_CLOSED}`]);
  });
});

describe("an engine-checked queue (condition sets, load-case deletion, support configuration) closed while the engine checks its change", () => {
  it("does not queue what its form can no longer show, says so beside the review queue, and ends its hand-over", async () => {
    const { handOvers, reported, wrapper } = session();
    const model = { project: { id: "project:invented" } } as unknown as PreviewModel;
    const intent = { target: { object_type: "ConditionSet", ref: "cs:1" }, change: { field_path: "label", field_label: "Condition set label" } } as unknown as EditorOperationIntent;
    vi.spyOn(hashService, "computeModelHash").mockResolvedValue({ value: "sha256:invented" } as never);
    const check = deferred<Awaited<ReturnType<typeof operationService.validateModelOperation>>>();
    vi.spyOn(operationService, "validateModelOperation").mockReturnValue(check.promise);
    const onQueueIntent = vi.fn();
    const { result, unmount } = renderHook(() => useEngineCheckedQueue({ model, queuedIntents: [], onQueueIntent }), { wrapper });
    let submitted: Promise<boolean> = Promise.resolve(true);
    act(() => { submitted = result.current.submit(() => intent); });
    expect(handOvers.active()).toBe(true);
    unmount();
    await act(async () => { check.resolve({ diagnostics: [] } as never); expect(await submitted).toBe(false); });
    expect(onQueueIntent).not.toHaveBeenCalled();
    expect(reported).toEqual(["Not queued: Condition set label: its form closed while the operation engine checked it; prepare it again."]);
    expect(handOvers.active()).toBe(false);
  });
});

describe("a prepared batch (the self-weight plan's usePreparation) whose form closed while it was prepared", () => {
  it("is not queued, and the dropped result is passed on to be said, not discarded unsaid", async () => {
    const props = { model: {} as PreviewModel, selection: { type: "project", id: "project:invented" }, busy: false, requestEpoch: 0 } as never;
    const { result, unmount } = renderHook(() => usePreparation(props, {}));
    const prepared = deferred<string>();
    const consume = vi.fn();
    const dropped = vi.fn();
    let running: Promise<void> = Promise.resolve();
    act(() => { running = result.current.run(() => prepared.promise, consume, dropped); });
    unmount();
    await act(async () => { prepared.resolve("batch"); await running; });
    expect(consume).not.toHaveBeenCalled();
    expect(dropped).toHaveBeenCalledWith(PREPARATION_SUPERSEDED);
  });
});

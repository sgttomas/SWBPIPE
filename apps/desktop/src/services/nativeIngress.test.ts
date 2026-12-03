// The raw-body ingress helper (DEL-04-07): bytes plus the ingress header, no
// JSON argument object; string rejections pass through; typed rejections are
// read as the native memory-pool verdicts they are. Mocked invoke only.
import { afterEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

import {
  HEADROOM_RESEND_INTERVAL_MS, HEADROOM_RESEND_WINDOW_MS, IngressRequestRetiredError, invokeWithIngress, NATIVE_INGRESS_COMMANDS, nativeFailureText,
  readSolveStartRefusal, refusalIsCertain, subscribeWindowCannotWrite, windowCannotWrite, WindowCannotWriteRefusal, type CannotWriteRefusal,
  type WindowCannotWrite
} from "./nativeIngress";
import { ResourceUnavailableError } from "./memoryPool";
import { INGRESS_COMMANDS, ingressArgs } from "../test/nativeIngress";

const GiB = 1024 ** 3;
afterEach(() => {
  invokeMock.mockReset();
  vi.useRealTimers();
});

describe("invokeWithIngress", () => {
  it("names exactly the commands the native host takes as a raw body", () => {
    expect(new Set(NATIVE_INGRESS_COMMANDS)).toEqual(INGRESS_COMMANDS);
  });

  it("sends the UTF-8 JSON bytes of the argument object with the ingress header and no JSON arguments", async () => {
    invokeMock.mockResolvedValue({ ok: true });
    const args = { model: { id: "Ω-1", value: -0, absent: undefined, list: [1.5, 2e-7] }, intent: { kind: "x" }, claimedModelHash: null };
    expect(await invokeWithIngress("apply_model_operation", args)).toEqual({ ok: true });
    expect(invokeMock).toHaveBeenCalledOnce();
    const call = invokeMock.mock.calls[0];
    expect(call[0]).toBe("apply_model_operation");
    expect(Object.prototype.toString.call(call[1])).toBe("[object Uint8Array]");
    expect(call[2]).toEqual({ headers: { "x-swbpipe-ingress": "args-json-v1" } });
    expect(call).toHaveLength(3);
    // Exactly the text Tauri would have sent for the same argument object.
    expect(new TextDecoder().decode(call[1] as Uint8Array)).toBe(JSON.stringify(args));
    expect(ingressArgs(call)).toEqual({ model: { id: "Ω-1", value: 0, list: [1.5, 2e-7] }, intent: { kind: "x" }, claimedModelHash: null });
  });

  it("passes a plain string rejection through unchanged", async () => {
    invokeMock.mockRejectedValue("PROJECT-BASE-MOVED: the stored project changed");
    await expect(invokeWithIngress("save_local_project", { request: {} })).rejects.toBe("PROJECT-BASE-MOVED: the stored project changed");
  });

  it("reads a typed resource refusal as a ResourceUnavailableError with its plain-language sentence", async () => {
    vi.useFakeTimers();
    const pool = null;
    invokeMock.mockRejectedValue({ code: "RESOURCE_UNAVAILABLE", refusal: { kind: "headroom_insufficient", required_bytes: 3 * GiB, available_bytes: GiB }, pool });
    const pending = invokeWithIngress("validate_model_operation", { model: {}, intent: {}, claimedModelHash: null }).catch((error: unknown) => error);
    await vi.runAllTimersAsync();
    const failure = await pending;
    expect(failure).toBeInstanceOf(ResourceUnavailableError);
    expect((failure as ResourceUnavailableError).refusal).toEqual({ kind: "headroom_insufficient", required_bytes: 3 * GiB, available_bytes: GiB });
    expect((failure as Error).message).toBe("RESOURCE_UNAVAILABLE: Not enough available memory on this Mac right now (free plus reclaimable file cache and purgeable memory, less the kernel's reserve): needs 3 GiB, 1 GiB available.");
    expect(nativeFailureText(failure)).toBe("Refused by the native memory pool: Not enough available memory on this Mac right now (free plus reclaimable file cache and purgeable memory, less the kernel's reserve): needs 3 GiB, 1 GiB available.");
  });

  const headroomRefusal = (required: number, available: number) => ({
    code: "RESOURCE_UNAVAILABLE",
    refusal: { kind: "headroom_insufficient", required_bytes: required, available_bytes: available },
    pool: null
  });

  it("re-sends the same bytes after a headroom_insufficient refusal and returns the first admitted result", async () => {
    vi.useFakeTimers();
    invokeMock
      .mockRejectedValueOnce(headroomRefusal(17_363_664, 6_752_829))
      .mockRejectedValueOnce(headroomRefusal(17_363_664, 0))
      .mockResolvedValueOnce({ outcome: "saved" });
    const pending = invokeWithIngress("save_local_result_json", { request: { href: "data:application/json;charset=utf-8,%7B%7D" } });
    await vi.runAllTimersAsync();
    expect(await pending).toEqual({ outcome: "saved" });
    expect(invokeMock).toHaveBeenCalledTimes(3);
    const bodies = invokeMock.mock.calls.map((call) => new TextDecoder().decode(call[1] as Uint8Array));
    expect(new Set(bodies).size).toBe(1);
    for (const call of invokeMock.mock.calls) expect(call[2]).toEqual({ headers: { "x-swbpipe-ingress": "args-json-v1" } });
  });

  it("stops re-sending once the window would be exceeded and reports the last refusal", async () => {
    vi.useFakeTimers();
    let sends = 0;
    invokeMock.mockImplementation(() => Promise.reject(headroomRefusal(17_363_664, ++sends)));
    const started = performance.now();
    const pending = invokeWithIngress("save_local_project", { request: {} }).catch((error: unknown) => error);
    await vi.runAllTimersAsync();
    const failure = await pending;
    expect(failure).toBeInstanceOf(ResourceUnavailableError);
    expect((failure as ResourceUnavailableError).refusal).toEqual({ kind: "headroom_insufficient", required_bytes: 17_363_664, available_bytes: sends });
    expect(performance.now() - started).toBeLessThanOrEqual(HEADROOM_RESEND_WINDOW_MS);
    // Sends at 0, 100, …, 2000 ms: none starts after the window.
    expect(sends).toBe(Math.floor(HEADROOM_RESEND_WINDOW_MS / HEADROOM_RESEND_INTERVAL_MS) + 1);
  });

  it("starts no send after the window even when a timer fires late", async () => {
    vi.useFakeTimers();
    invokeMock
      .mockRejectedValueOnce(headroomRefusal(17_363_664, 1))
      .mockResolvedValueOnce({ outcome: "saved" });
    const pending = invokeWithIngress("save_local_result_json", { request: {} }).catch((error: unknown) => error);
    await vi.advanceTimersByTimeAsync(0);
    expect(invokeMock).toHaveBeenCalledOnce();
    // The host stalls past the window before the pause's timer runs.
    const stalled = performance.now() + HEADROOM_RESEND_WINDOW_MS + 3000;
    const clock = vi.spyOn(performance, "now").mockReturnValue(stalled);
    await vi.runAllTimersAsync();
    clock.mockRestore();
    const failure = await pending;
    expect(failure).toBeInstanceOf(ResourceUnavailableError);
    expect((failure as ResourceUnavailableError).refusal).toEqual({ kind: "headroom_insufficient", required_bytes: 17_363_664, available_bytes: 1 });
    expect(invokeMock).toHaveBeenCalledOnce();
  });

  it("sends nothing for a request already retired", async () => {
    invokeMock.mockResolvedValue({ ok: true });
    await expect(invokeWithIngress("render_calculation_report", { input: {} }, { stillCurrent: () => false })).rejects.toBeInstanceOf(IngressRequestRetiredError);
    expect(invokeMock).not.toHaveBeenCalled();
  });

  it("does not re-send a request retired during the pause after a headroom refusal", async () => {
    vi.useFakeTimers();
    let current = true;
    invokeMock.mockRejectedValueOnce(headroomRefusal(17_363_664, 0)).mockResolvedValue({ ok: true });
    const pending = invokeWithIngress("render_calculation_report", { input: {} }, { stillCurrent: () => current }).catch((error: unknown) => error);
    await vi.advanceTimersByTimeAsync(0);
    expect(invokeMock).toHaveBeenCalledOnce();
    current = false;
    await vi.runAllTimersAsync();
    expect(await pending).toBeInstanceOf(IngressRequestRetiredError);
    expect(invokeMock).toHaveBeenCalledOnce();
  });

  it("does not re-send any other refusal or failure", async () => {
    for (const rejection of [
      { code: "RESOURCE_UNAVAILABLE", refusal: { kind: "pool_exhausted", requested_bytes: 1, reserved_bytes: 2, pool_bytes: 3 }, pool: null },
      { code: "RESOURCE_UNAVAILABLE", refusal: { kind: "headroom_unknown" }, pool: null },
      { code: "RESOURCE_UNAVAILABLE", refusal: { kind: "ingress_exceeds_budget", required_bytes: 2, budget_bytes: 1 }, pool: null },
      { code: "INVALID_REQUEST", message: "no" },
      "PROJECT-BASE-MOVED: the stored project changed"
    ]) {
      invokeMock.mockReset();
      invokeMock.mockRejectedValue(rejection);
      await invokeWithIngress("save_local_project", { request: {} }).catch(() => undefined);
      expect(invokeMock).toHaveBeenCalledOnce();
    }
  });

  it("reads a typed invalid request as an INVALID_REQUEST error", async () => {
    invokeMock.mockRejectedValue({ code: "INVALID_REQUEST", message: "the request body is not valid JSON" });
    await expect(invokeWithIngress("convert_display_quantities", { input: { items: [] } })).rejects.toThrow("INVALID_REQUEST: the request body is not valid JSON");
  });

  it("keeps any other failure's text as before", () => {
    expect(nativeFailureText(new Error("boom"))).toBe("Error: boom");
    expect(nativeFailureText("PROJECT-ID-EXISTS: p")).toBe("PROJECT-ID-EXISTS: p");
  });
});

// A window that can no longer write (DEL-07-07, Agent 0's decision): the first INGRESS-RAW-BODY-REQUIRED from any
// command sets one page-wide state, before the call's own rejection reaches its caller; nothing else sets it.
describe("a window that can no longer write", () => {
  const rawBody = (command: string) => ({ code: "INVALID_REQUEST", message: `INGRESS-RAW-BODY-REQUIRED: send \`${command}\`'s arguments as raw UTF-8 JSON bytes.` });

  it("is set by the first INGRESS-RAW-BODY-REQUIRED from any command, autosave and model edits included, and keeps the first", async () => {
    const told: WindowCannotWrite[] = [];
    subscribeWindowCannotWrite((fact) => told.push(fact));
    expect(windowCannotWrite()).toBeNull();
    invokeMock.mockRejectedValueOnce(rawBody("write_project_autosave"));
    await expect(invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "h" }))
      .rejects.toThrow("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `write_project_autosave`'s arguments as raw UTF-8 JSON bytes.");
    const first = { command: "write_project_autosave", sentence: "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `write_project_autosave`'s arguments as raw UTF-8 JSON bytes." };
    expect(windowCannotWrite()).toEqual(first);
    // A model edit refused the same way later: told again, the first refusal kept as the state.
    invokeMock.mockRejectedValueOnce(rawBody("apply_model_operation"));
    await invokeWithIngress("apply_model_operation", { model: {}, intent: {}, claimedModelHash: null }).catch(() => undefined);
    expect(windowCannotWrite()).toEqual(first);
    expect(told).toEqual([first, first]);
  });

  it("is told before the call's rejection reaches its caller", async () => {
    const order: string[] = [];
    subscribeWindowCannotWrite(() => order.push("told"));
    invokeMock.mockRejectedValueOnce(rawBody("save_local_project"));
    await invokeWithIngress("save_local_project", { request: {} }).catch(() => order.push("rejected"));
    expect(order).toEqual(["told", "rejected"]);
  });

  it("is not set by another refusal, a command's own failure that names the code, or a success", async () => {
    vi.useFakeTimers();
    for (const rejection of [
      { code: "INVALID_REQUEST", message: "INGRESS-HEADER-REQUIRED: `save_local_project` needs header `x-swbpipe-ingress: args-json-v1` and a raw body." },
      { code: "RESOURCE_UNAVAILABLE", refusal: { kind: "headroom_insufficient", required_bytes: 3 * GiB, available_bytes: GiB }, pool: null },
      "SAVE-FAILED: INGRESS-RAW-BODY-REQUIRED: a command's own string",
      new Error("INGRESS-RAW-BODY-REQUIRED: thrown by the page, not the host")
    ]) {
      invokeMock.mockReset();
      invokeMock.mockRejectedValue(rejection);
      const pending = invokeWithIngress("save_local_project", { request: {} }).catch(() => undefined);
      await vi.runAllTimersAsync();
      await pending;
    }
    invokeMock.mockReset();
    invokeMock.mockResolvedValue({ ok: true });
    await invokeWithIngress("save_local_project", { request: {} });
    expect(windowCannotWrite()).toBeNull();
  });

  it("keeps the call's own rejection when a listener throws, and stops telling one that unsubscribed", async () => {
    const told: string[] = [];
    subscribeWindowCannotWrite(() => { throw new Error("listener"); });
    const unsubscribe = subscribeWindowCannotWrite((fact) => told.push(fact.command));
    invokeMock.mockRejectedValueOnce(rawBody("save_local_project"));
    await expect(invokeWithIngress("save_local_project", { request: {} })).rejects.toThrow("INGRESS-RAW-BODY-REQUIRED");
    unsubscribe();
    invokeMock.mockRejectedValueOnce(rawBody("create_local_project"));
    await expect(invokeWithIngress("create_local_project", { request: {} })).rejects.toThrow("INGRESS-RAW-BODY-REQUIRED");
    expect(told).toEqual(["save_local_project"]);
  });

  it("tells each refusal whether it set the state and whether the person's own act sent the call", async () => {
    const told: CannotWriteRefusal[] = [];
    subscribeWindowCannotWrite((_fact, refusal) => told.push(refusal));
    invokeMock.mockRejectedValue(rawBody("write_project_autosave"));
    await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "h" }).catch(() => undefined);
    await invokeWithIngress("apply_model_operation", { model: {}, intent: {}, claimedModelHash: null }, { act: true }).catch(() => undefined);
    await invokeWithIngress("write_project_backup", { projectId: "p", expectedModelHash: "h" }).catch(() => undefined);
    expect(told).toEqual([{ first: true, background: true }, { first: false, background: false }, { first: false, background: true }]);
    // The option is never sent.
    expect(invokeMock.mock.calls[1][2]).toEqual({ headers: { "x-swbpipe-ingress": "args-json-v1" } });
  });

  // Commit 16 (the lane and Agent 0): the default flipped. A call nobody marked is the product's own, so a call nobody
  // thought about never brings a closed notice back; only a call marked as the person's own act does.
  it("tells a refusal of a call nobody marked as the product's own, with options or none, and only `act` as the person's", async () => {
    const told: CannotWriteRefusal[] = [];
    subscribeWindowCannotWrite((_fact, refusal) => told.push(refusal));
    invokeMock.mockRejectedValue(rawBody("embedded_agent_host"));
    await invokeWithIngress("embedded_agent_host", { request: { kind: "availability" } }).catch(() => undefined);
    await invokeWithIngress("list_model_states", { projectId: "p" }, {}).catch(() => undefined);
    await invokeWithIngress("check_preview_model", { model: {} }, { stillCurrent: () => true }).catch(() => undefined);
    await invokeWithIngress("save_local_project", { request: {} }, { stillCurrent: () => true, act: true }).catch(() => undefined);
    expect(told.map((refusal) => refusal.background)).toEqual([true, true, true, false]);
  });

  // Round one (Agent 0's principle): a refusal of a call begun after the state stood is certain, nothing reached the
  // store; one begun before it, the first included, is ambiguous. The rejection carries the fact to its caller.
  it("carries to its caller whether the refused call began after the state stood: certain after, ambiguous before and for the first", async () => {
    let releaseEarly: (value: unknown) => void = () => undefined;
    invokeMock.mockImplementationOnce(() => new Promise((_resolve, reject) => { releaseEarly = reject; }));
    // Begun before the state stood; refused only after it.
    const early = invokeWithIngress("save_local_project", { request: {} }).catch((error: unknown) => error);
    invokeMock.mockRejectedValueOnce(rawBody("write_project_autosave"));
    const first = await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "h" }).catch((error: unknown) => error);
    releaseEarly(rawBody("save_local_project"));
    const before = await early;
    invokeMock.mockRejectedValueOnce(rawBody("create_local_project"));
    const after = await invokeWithIngress("create_local_project", { request: {} }, { act: true }).catch((error: unknown) => error);
    expect([first, before, after].map(refusalIsCertain)).toEqual([false, false, true]);
    // Each reads as the native refusal did before: its text unchanged.
    for (const error of [first, before, after]) {
      expect(error).toBeInstanceOf(WindowCannotWriteRefusal);
      expect(String(error)).toMatch(/^Error: INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: /);
    }
    // Any other error is never certain.
    expect(refusalIsCertain(new Error("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: x"))).toBe(false);
  });

  it("a solve's start refused for its JSON body sets the same state, the person's Run told as the person's act", () => {
    const told: Array<{ fact: WindowCannotWrite; refusal: CannotWriteRefusal }> = [];
    subscribeWindowCannotWrite((fact, refusal) => told.push({ fact, refusal }));
    const solve = { code: "INVALID_REQUEST", message: "PREVIEW-SOLVE-RAW-BODY-REQUIRED: send the model document as raw UTF-8 JSON bytes." };
    const firstRead = readSolveStartRefusal(solve, false, true);
    expect(windowCannotWrite()).toEqual({ command: "start_preview_mechanics_job", sentence: "INVALID_REQUEST: PREVIEW-SOLVE-RAW-BODY-REQUIRED: send the model document as raw UTF-8 JSON bytes." });
    const agentRead = readSolveStartRefusal(solve, true, false);
    expect(told.map((item) => item.refusal)).toEqual([{ first: true, background: false }, { first: false, background: true }]);
    expect([refusalIsCertain(firstRead), refusalIsCertain(agentRead)]).toEqual([false, true]);
    // Another refusal of the start is read as before and sets nothing more.
    const other = readSolveStartRefusal({ code: "INVALID_REQUEST", message: "unsupported preview solver mode header" }, true, true);
    expect(String(other)).toBe("Error: INVALID_REQUEST: unsupported preview solver mode header");
    expect(told).toHaveLength(2);
  });
});

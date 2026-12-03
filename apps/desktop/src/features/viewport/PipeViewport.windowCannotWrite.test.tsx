// DEL-07-07 (the lane, under Agent 0's rule: a closed notice returns only on the person's own act). The viewport converts
// on its own account: its pipes' outside diameters when it is drawn, and a measurement's readout. After the page's IPC
// fell back (INGRESS-RAW-BODY-REQUIRED), each of those refusals is told as a background one, so that showing the view, or
// reading a measurement, brings no closed notice back. The native host is mocked at the invoke boundary.
import { act, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { DisplayUnitsProvider } from "../display-units";
import { loadPreviewModel } from "../../services/previewService";
import { subscribeWindowCannotWrite, type CannotWriteRefusal } from "../../services/nativeIngress";
import type { ViewportViewCommand } from "./viewportSelection";
import { PipeViewport } from "./PipeViewport";

beforeEach(() => { (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {}; });
afterEach(() => { invokeMock.mockReset(); delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__; });

describe("the viewport's own conversions in a window that can no longer write", () => {
  it("its outside diameters when drawn so, and a measurement's readout, are refused as background refusals", async () => {
    const told: Array<{ command: string; refusal: CannotWriteRefusal }> = [];
    subscribeWindowCannotWrite((_fact, refusal) => told.push({ command: "convert_display_quantities", refusal }));
    const sent: string[] = [];
    invokeMock.mockImplementation((command: string) => {
      sent.push(command);
      if (command === "convert_display_quantities") throw { code: "INVALID_REQUEST", message: "INGRESS-RAW-BODY-REQUIRED: send `convert_display_quantities`'s arguments as raw UTF-8 JSON bytes." };
      throw new Error(`unexpected ${command}`);
    });
    const model = await loadPreviewModel();
    const viewCommandRef: { current: ((command: ViewportViewCommand) => void) | null } = { current: null };
    render(<DisplayUnitsProvider initialPreference="SI"><PipeViewport model={model} selection={{ type: "project", id: model.project.id }} onSelect={vi.fn()} viewCommandRef={viewCommandRef} /></DisplayUnitsProvider>);
    const send = (command: ViewportViewCommand) => act(() => viewCommandRef.current?.(command));
    // Drawn with its pipes' actual outside diameters: their conversion.
    send({ type: "set-geometry-mode", mode: "actual-od" });
    await waitFor(() => expect(sent.filter((command) => command === "convert_display_quantities").length).toBeGreaterThan(0));
    // A measurement between a pipe's two ends: its readout.
    const pipe = model.pipe_segments[0];
    const before = sent.length;
    send({ type: "set-measurement", active: true });
    send({ type: "apply-measurement-target", ref: { type: "node", id: pipe.from } });
    send({ type: "apply-measurement-target", ref: { type: "node", id: pipe.to } });
    await waitFor(() => expect(sent.slice(before)).toContain("convert_display_quantities"));
    await waitFor(() => expect(told.length).toBeGreaterThanOrEqual(2));
    expect(told.every((item) => item.refusal.background)).toBe(true);
  });
});

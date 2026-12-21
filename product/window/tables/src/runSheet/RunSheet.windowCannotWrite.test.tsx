// DEL-07-07 (the lane, under Agent 0's rule: a closed notice returns only on the person's own act). The run sheet
// converts its draft increments on its own account (RunSheet.tsx, the missing conversions), not for a person's Apply,
// Validate, save or export. After the page's IPC fell back (INGRESS-RAW-BODY-REQUIRED), that refusal is told as a
// background one. The native host is mocked at the invoke boundary; the sheet's timed engine check is held off.
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { useMemo, useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import fixtureJson from "../../../../../../fixtures/model_operations/run_sheet_authoring.json";
import type { PreviewModel } from "../../../types";
import { modelIndexFor } from "../../workspace/modelIndex";
import { createSessionEventChannel } from "../../workspace/sessionEvents";
import { invokeWithIngress, subscribeWindowCannotWrite, type CannotWriteRefusal } from "../../../services/nativeIngress";
import { INITIAL_PROJECT_STATUS, cannotWriteTold, noticeClosed, type ProjectStatus } from "../../workspace/projectStatus";
import { windowCannotWriteNotice } from "../../workspace/outcomeWords";
import { RUN_SHEET_TIMING, RunSheet } from "./RunSheet";
import { useRunSheetStore } from "./runSheetStore";

const model = () => structuredClone((fixtureJson as unknown as { basis_model: PreviewModel }).basis_model);
function Harness({ basis }: { basis: PreviewModel }) {
  const [channel] = useState(() => createSessionEventChannel());
  const index = useMemo(() => modelIndexFor(basis, 0, 0), [basis]);
  const store = useRunSheetStore(channel, index, basis.project.id);
  return <RunSheet host={{ store, queuedBatches: [], editorIntents: [], registerBatch: async () => null }} model={basis} />;
}
const cell = (row: string, column: string) => screen.getByTestId(`run-sheet-cell-${row}-${column}`);
function type(row: string, column: string, text: string) {
  const target = cell(row, column);
  act(() => target.focus());
  fireEvent.keyDown(target, { key: text[0] });
  fireEvent.change(within(target).getByRole("textbox"), { target: { value: text } });
  fireEvent.keyDown(within(target).getByRole("textbox"), { key: "Tab" });
}

beforeEach(() => { (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {}; RUN_SHEET_TIMING.engineCheckDelayMs = 600_000; });
afterEach(() => { cleanup(); invokeMock.mockReset(); RUN_SHEET_TIMING.engineCheckDelayMs = 250; delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__; });

describe("the run sheet's own conversions in a window that can no longer write", () => {
  it("its draft increments' conversion is refused as a background refusal", async () => {
    const told: CannotWriteRefusal[] = [];
    subscribeWindowCannotWrite((_fact, refusal) => told.push(refusal));
    const sent: string[] = [];
    invokeMock.mockImplementation((command: string) => {
      sent.push(command);
      throw { code: "INVALID_REQUEST", message: `INGRESS-RAW-BODY-REQUIRED: send \`${command}\`'s arguments as raw UTF-8 JSON bytes.` };
    });
    render(<Harness basis={model()} />);
    // Inch increments in a metre model: the sheet converts them itself.
    fireEvent.change(screen.getByLabelText("Run sheet source"), { target: { value: "invented sheet source" } });
    fireEvent.change(screen.getByLabelText("Length unit"), { target: { value: "in" } });
    const target = cell("r1", "kind");
    act(() => target.focus());
    fireEvent.keyDown(target, { key: "f" });
    type("r1", "node", "node:H");
    fireEvent.click(screen.getByTestId("run-sheet-add-row"));
    type("r2", "dx", "0.3");
    await waitFor(() => expect(sent).toContain("convert_display_quantities"));
    await waitFor(() => expect(told.length).toBeGreaterThan(0));
    expect(told.every((refusal) => refusal.background)).toBe(true);
  });

  it("its timed engine check after a draft is refused as a background refusal, and a closed notice stays closed", async () => {
    // The band's notice region as the session keeps it, told each refusal by the session's own rule (cannotWriteTold).
    let status: ProjectStatus = INITIAL_PROJECT_STATUS;
    let seq = 0;
    const told: Array<{ command: string; refusal: CannotWriteRefusal }> = [];
    let last = "";
    subscribeWindowCannotWrite((fact, refusal) => {
      told.push({ command: last, refusal });
      status = cannotWriteTold(status, windowCannotWriteNotice(fact.sentence), null, refusal.first, refusal.background, ++seq, 0);
    });
    invokeMock.mockImplementation((command: string) => {
      last = command;
      throw { code: "INVALID_REQUEST", message: `INGRESS-RAW-BODY-REQUIRED: send \`${command}\`'s arguments as raw UTF-8 JSON bytes.` };
    });
    // A person's save meets the fault: the notice is said; the person closes it.
    await invokeWithIngress("save_local_project", { request: {} }).catch(() => undefined);
    expect(status.notice?.source).toBe("cannot-write");
    status = noticeClosed(status, status.notice!.seq);
    expect(status.notice).toBeNull();
    // A draft in the sheet; after its delay the sheet checks it on its own.
    RUN_SHEET_TIMING.engineCheckDelayMs = 10;
    render(<Harness basis={model()} />);
    fireEvent.change(screen.getByLabelText("Run sheet source"), { target: { value: "invented sheet source" } });
    const target = cell("r1", "kind");
    act(() => target.focus());
    fireEvent.keyDown(target, { key: "f" });
    type("r1", "node", "node:H");
    fireEvent.click(screen.getByTestId("run-sheet-add-row"));
    // A whole pipe row (the fixture's own values), so that nothing blocks the sheet's check.
    for (const [column, text] of [["dx", "0.3"], ["od", "0.1143"], ["wall", "0.00602"], ["material", "material:steel"], ["orientation", "0 0 1"]]) type("r2", column, text);
    await waitFor(() => expect(told.some((item) => item.command === "validate_model_operation_batch")).toBe(true));
    expect(told.filter((item) => item.command === "validate_model_operation_batch").every((item) => item.refusal.background)).toBe(true);
    expect(status.notice).toBeNull();
  });

  // PR 689 round one's S2 (Astra, Gemini): the person's Queue is the person's act; a closed notice is said again.
  it("its Queue, pressed after the fault, is the person's act, and a closed notice is said again", async () => {
    let status: ProjectStatus = INITIAL_PROJECT_STATUS;
    let seq = 0;
    const told: Array<{ command: string; refusal: CannotWriteRefusal }> = [];
    let last = "";
    subscribeWindowCannotWrite((fact, refusal) => {
      told.push({ command: last, refusal });
      status = cannotWriteTold(status, windowCannotWriteNotice(fact.sentence), null, refusal.first, refusal.background, ++seq, 0);
    });
    invokeMock.mockImplementation((command: string) => {
      last = command;
      throw { code: "INVALID_REQUEST", message: `INGRESS-RAW-BODY-REQUIRED: send \`${command}\`'s arguments as raw UTF-8 JSON bytes.` };
    });
    await invokeWithIngress("save_local_project", { request: {} }, { act: true }).catch(() => undefined);
    status = noticeClosed(status, status.notice!.seq);
    expect(status.notice).toBeNull();
    render(<Harness basis={model()} />);
    fireEvent.change(screen.getByLabelText("Run sheet source"), { target: { value: "invented sheet source" } });
    const target = cell("r1", "kind");
    act(() => target.focus());
    fireEvent.keyDown(target, { key: "f" });
    type("r1", "node", "node:H");
    fireEvent.click(screen.getByTestId("run-sheet-add-row"));
    for (const [column, text] of [["dx", "0.3"], ["od", "0.1143"], ["wall", "0.00602"], ["material", "material:steel"], ["orientation", "0 0 1"]]) type("r2", column, text);
    const button = screen.getByTestId("run-sheet-queue");
    expect(button).toBeEnabled();
    fireEvent.click(button);
    await waitFor(() => expect(told.some((item) => item.command === "validate_model_operation_batch")).toBe(true));
    expect(told.filter((item) => item.command === "validate_model_operation_batch").every((item) => !item.refusal.background)).toBe(true);
    expect(status.notice?.source).toBe("cannot-write");
  });
});


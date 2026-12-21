// Cleanup C1 (PR 703 round two, Astra's finding 1a): on an exact-route document a corrosion allowance or mill
// tolerance typed and erased inside the open editor, then left with Tab, is a clear, as Delete on the cell is: the
// row is refused with the ruled sentence and Queue stays disabled; it is never written as the default 0. Opening the
// editor and leaving it unchanged is not a clear. Every value is invented test input (the S1 fixture model).
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { useMemo, useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import fixtureJson from "../../../../../../fixtures/model_operations/run_sheet_authoring.json";
import type { OperationBatch } from "../../../services/operationBatchService";
import type { PreviewModel } from "../../../types";
import { BLANK_PRESSURE_CONTRACT } from "../../../services/projectService";
import { CORROSION_ALLOWANCE_SHEET_REFUSAL, MILL_TOLERANCE_SHEET_REFUSAL } from "../../../services/exactModelWords";
import { modelIndexFor } from "../../workspace/modelIndex";
import { createSessionEventChannel } from "../../workspace/sessionEvents";
import { useModelledVisibility } from "../../../test-support/modelledVisibility";
import { RUN_SHEET_TIMING, RunSheet } from "./RunSheet";
import { useRunSheetStore } from "./runSheetStore";

const fixture = fixtureJson as unknown as { basis_model: PreviewModel };
function exactBasis(): PreviewModel {
  const model = structuredClone(fixture.basis_model);
  model.pressure_contract = { ...BLANK_PRESSURE_CONTRACT };
  delete model.model_settings;
  return model;
}
function Harness({ model }: { model: PreviewModel }) {
  const [channel] = useState(() => createSessionEventChannel());
  const index = useMemo(() => modelIndexFor(model, 0, 0), [model]);
  const store = useRunSheetStore(channel, index, model.project.id);
  const register = vi.fn(async (batch: OperationBatch) => `operation-batch-for-${batch.batch_id}`);
  return <RunSheet host={{ store, queuedBatches: [], editorIntents: [], registerBatch: register as never }} model={model} />;
}
const cell = (row: string, column: string) => screen.getByTestId(`run-sheet-cell-${row}-${column}`);
function type(row: string, column: string, text: string) {
  const target = cell(row, column);
  act(() => target.focus());
  fireEvent.keyDown(target, { key: text[0] });
  const input = within(target).getByRole("textbox");
  fireEvent.change(input, { target: { value: text } });
  fireEvent.keyDown(input, { key: "Tab" });
}
/** F node:E, then one run with every cell it needs: Queue is enabled, both members at the default. */
async function oneRun() {
  render(<Harness model={exactBasis()} />);
  fireEvent.change(screen.getByLabelText("Run sheet source"), { target: { value: "invented sheet source" } });
  const kind = cell("r1", "kind");
  act(() => kind.focus());
  fireEvent.keyDown(kind, { key: "f" });
  type("r1", "node", "node:E");
  fireEvent.click(screen.getByTestId("run-sheet-add-row"));
  for (const [column, text] of [["dx", "2"], ["od", "0.1143"], ["wall", "0.00602"], ["material", "material:steel"], ["orientation", "0 0 1"]] as const) type("r2", column, text);
  await waitFor(() => expect(screen.getByTestId("run-sheet-queue")).toBeEnabled());
}
/** F2 on the cell, then the editor's text set to each value in turn, then Tab. */
function editThenTab(row: string, column: string, ...texts: string[]) {
  const target = cell(row, column);
  act(() => target.focus());
  fireEvent.keyDown(target, { key: "F2" });
  const input = within(target).getByRole("textbox");
  for (const text of texts) fireEvent.change(input, { target: { value: text } });
  fireEvent.keyDown(input, { key: "Tab" });
}

useModelledVisibility();
beforeEach(() => { RUN_SHEET_TIMING.engineCheckDelayMs = 60_000; });
afterEach(() => { cleanup(); vi.restoreAllMocks(); RUN_SHEET_TIMING.engineCheckDelayMs = 250; });

describe("the open editor's clear on an exact-route run sheet", () => {
  it.each([["corrosionAllowance", CORROSION_ALLOWANCE_SHEET_REFUSAL], ["millTolerance", MILL_TOLERANCE_SHEET_REFUSAL]])(
    "%s typed and erased in the editor, then Tab, refuses the row and disables Queue", async (column, sentence) => {
      await oneRun();
      editThenTab("r2", column, "0.002", "");
      await waitFor(() => expect(screen.getByTestId("run-sheet-queue")).toBeDisabled());
      expect(document.body).toHaveTextContent(sentence);
    });

  it("opening the editor and leaving it unchanged is not a clear: the default stands and Queue stays enabled", async () => {
    await oneRun();
    editThenTab("r2", "corrosionAllowance");
    expect(screen.getByTestId("run-sheet-queue")).toBeEnabled();
    expect(document.body).not.toHaveTextContent(CORROSION_ALLOWANCE_SHEET_REFUSAL);
  });
});

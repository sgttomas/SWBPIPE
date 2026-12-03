// Cleanup C1 (DEL-07-03 REQ-010; DEL-07-02 REQ-004): on an exact-route document the run sheet's pipe rows start
// with the product's default, zero, for the pipe's corrosion allowance and mill tolerance, shown in the row and
// written by the person's Apply; a typed value or `-` replaces it. On any other document nothing is supplied.
import { describe, expect, it } from "vitest";
import fixtureJson from "../../../../../../fixtures/model_operations/run_sheet_authoring.json";
import type { PreviewModel } from "../../../types";
import { BLANK_PRESSURE_CONTRACT } from "../../../services/projectService";
import { originText } from "./runSheetView";
import { pipeRecord } from "./runSheetBatch";
import {
  DEFAULT_NUMBERING, assignRowNumber, initialIdState, modelIds, resolveRunSheet, SECTION_ALLOWANCE_COLUMNS,
  type RunSheetIdState, type RunSheetInput
} from "./runSheetModel";

type FixtureCase = { id: string; sheet: RunSheetInput };
const fixture = fixtureJson as unknown as { basis_model: PreviewModel; cases: FixtureCase[] };
const sheet = (fixture.cases.find((item) => item.id === "straight-chain")!).sheet;

/** The fixture's pressure-free basis, or the same document on the exact route (the blank's contract). */
function basis(exact: boolean): PreviewModel {
  const model = JSON.parse(JSON.stringify(fixture.basis_model)) as PreviewModel;
  if (exact) {
    model.pressure_contract = { ...BLANK_PRESSURE_CONTRACT };
    delete model.model_settings;
  }
  return model;
}
function idStateFor(input: RunSheetInput, model: PreviewModel): RunSheetIdState {
  const numbering = { ...DEFAULT_NUMBERING, ...(input.numbering ?? {}) };
  const taken = new Set(modelIds(model));
  return input.rows.reduce((state, row) => assignRowNumber(state, numbering, row.key, taken), initialIdState(numbering));
}
const resolve = (input: RunSheetInput, model: PreviewModel) => resolveRunSheet(input, { model, idState: idStateFor(input, model) });

describe("the run sheet's corrosion allowance and mill tolerance on an exact-route document", () => {
  it("start at zero in the length unit on every pipe row, shown as the default and written with the pipe", () => {
    const model = basis(true);
    const resolved = resolve(sheet, model);
    const pipes = resolved.rows.filter((row) => row.ids.pipe);
    expect(pipes.length).toBeGreaterThan(0);
    for (const row of pipes) {
      for (const column of SECTION_ALLOWANCE_COLUMNS) {
        expect(row.cells[column], `${row.key} ${column}`).toEqual({ value: { value: 0, unit: "m" }, origin: { kind: "default" } });
        expect(originText(row.cells[column].origin)).toBe("default");
      }
      if (!row.refusals.length && row.end) {
        const section = pipeRecord(row, "invented").section;
        expect(section.corrosion_allowance).toEqual({ value: 0, unit: "m" });
        expect(section.mill_tolerance).toEqual({ value: 0, unit: "m" });
      }
    }
  });

  it("a typed value replaces the default and carries down the sheet; `-` leaves the member absent", () => {
    const model = basis(true);
    const rows = sheet.rows.map((row, index) => index === 1 ? { ...row, corrosionAllowance: "0.0015", millTolerance: "-" } : row);
    const resolved = resolve({ ...sheet, rows }, model);
    const pipes = resolved.rows.filter((row) => row.ids.pipe);
    const typedAt = pipes.findIndex((row) => row.key === sheet.rows[1].key);
    expect(typedAt).toBeGreaterThanOrEqual(0);
    expect(pipes[typedAt].cells.corrosionAllowance).toEqual({ value: { value: 0.0015, unit: "m" }, origin: { kind: "entered" } });
    expect(pipes[typedAt].cells.millTolerance).toEqual({ absent: true, origin: { kind: "entered" } });
    for (const row of pipes.slice(typedAt + 1)) {
      expect(row.cells.corrosionAllowance.value).toEqual({ value: 0.0015, unit: "m" });
      expect(row.cells.corrosionAllowance.origin.kind).toBe("inherited");
      expect(row.cells.millTolerance.absent).toBe(true);
    }
  });

  it("supplies nothing on a document without the exact contract", () => {
    const resolved = resolve(sheet, basis(false));
    for (const row of resolved.rows.filter((item) => item.ids.pipe)) {
      for (const column of SECTION_ALLOWANCE_COLUMNS) expect(row.cells[column].value, `${row.key} ${column}`).toBeUndefined();
    }
  });
});

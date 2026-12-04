// Cleanup C1 (DEL-07-03 REQ-010; DEL-07-02 REQ-004): on an exact-route document the run sheet's pipe rows start
// with the product's default, zero, for the pipe's corrosion allowance and mill tolerance, shown in the row and
// written by the person's Apply; a typed value replaces it. `-`, or a cell the person cleared with nothing above it, is
// refused in the sheet with the ruled sentence: never zeroed, never absent (PR 703 round one). On any other document
// nothing is supplied and both keep their meaning (blank inherits, `-` ends the member).
import { describe, expect, it } from "vitest";
import fixtureJson from "../../../../../../fixtures/model_operations/run_sheet_authoring.json";
import type { PreviewModel } from "../../../types";
import { BLANK_PRESSURE_CONTRACT } from "../../../services/projectService";
import { CORROSION_ALLOWANCE_SHEET_REFUSAL, MILL_TOLERANCE_SHEET_REFUSAL, RUN_SHEET_EXACT_SOURCE_NOTE } from "../../../services/exactModelWords";
import { initialRunSheetState, type RunSheetState } from "./runSheetLedger";
import { assignIds, originText, setCell, sheetView, type SheetColumnKey } from "./runSheetView";
import { buildRunSheetBatch, pipeRecord } from "./runSheetBatch";
import { applyOperationBatch } from "../../../services/operationBatchService";
import { computeModelHash } from "../../../services/hashService";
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

  it("a typed value replaces the default and carries down the sheet", () => {
    const model = basis(true);
    const rows = sheet.rows.map((row, index) => index === 1 ? { ...row, corrosionAllowance: "0.0015", millTolerance: "0.0005" } : row);
    const resolved = resolve({ ...sheet, rows }, model);
    const pipes = resolved.rows.filter((row) => row.ids.pipe);
    const typedAt = pipes.findIndex((row) => row.key === sheet.rows[1].key);
    expect(typedAt).toBeGreaterThanOrEqual(0);
    expect(pipes[typedAt].cells.corrosionAllowance).toEqual({ value: { value: 0.0015, unit: "m" }, origin: { kind: "entered" } });
    expect(pipes[typedAt].cells.millTolerance).toEqual({ value: { value: 0.0005, unit: "m" }, origin: { kind: "entered" } });
    for (const row of pipes.slice(typedAt + 1)) {
      expect(row.cells.corrosionAllowance.value).toEqual({ value: 0.0015, unit: "m" });
      expect(row.cells.corrosionAllowance.origin.kind).toBe("inherited");
      expect(row.cells.millTolerance.value).toEqual({ value: 0.0005, unit: "m" });
    }
  });

  const RULED = { corrosionAllowance: CORROSION_ALLOWANCE_SHEET_REFUSAL, millTolerance: MILL_TOLERANCE_SHEET_REFUSAL } as const;

  it.each(SECTION_ALLOWANCE_COLUMNS)("`-` in %s is refused with the ruled sentence: the member is never absent", (column) => {
    const rows = sheet.rows.map((row, index) => index === 1 ? { ...row, [column]: "-" } : row);
    const row = resolve({ ...sheet, rows }, basis(true)).rows[1];
    expect(row.cells[column].absent).toBeUndefined();
    expect(row.cells[column].value).toBeUndefined();
    expect(row.refusals).toContainEqual(expect.objectContaining({ rule: "section-allowance", message: RULED[column] }));
  });

  it.each(SECTION_ALLOWANCE_COLUMNS)("a cleared %s with nothing above it is refused, never zeroed", (column) => {
    const rows = sheet.rows.map((row, index) => index === 1 ? { ...row, [column]: "" } : row);
    const row = resolve({ ...sheet, rows }, basis(true)).rows[1];
    expect(row.cells[column].value).toBeUndefined();
    expect(row.refusals).toContainEqual(expect.objectContaining({ rule: "section-allowance", message: RULED[column] }));
  });

  it("a cleared cell under a value takes that value, as any blank cell does", () => {
    const rows = sheet.rows.map((row, index) => index === 1 ? { ...row, corrosionAllowance: "0.0015" } : index === 2 ? { ...row, corrosionAllowance: "" } : row);
    const row = resolve({ ...sheet, rows }, basis(true)).rows[2];
    expect(row.cells.corrosionAllowance).toEqual({ value: { value: 0.0015, unit: "m" }, origin: { kind: "inherited", row: 2 } });
    expect(row.refusals.map((finding) => finding.rule)).not.toContain("section-allowance");
  });

  // The named case of PR 703 round one, through the sheet's own edits: a person types a value, then clears it.
  it.each(SECTION_ALLOWANCE_COLUMNS)("in the sheet, a typed %s then cleared is refused in its row, not set back to 0", (column) => {
    const model = basis(true);
    let state: RunSheetState = initialRunSheetState(model.project.id, "c1", sheet.rows.length);
    state = { ...state, header: { ...state.header, source: sheet.source ?? "invented", lengthUnit: "m" } };
    for (const row of sheet.rows) {
      const key = state.rows[sheet.rows.indexOf(row)].key;
      for (const [cell, value] of Object.entries(row)) if (cell !== "key") state = assignIds(setCell(state, key, cell as SheetColumnKey, value as string), key, model, []);
    }
    const key = state.rows[1].key;
    state = setCell(setCell(state, key, column, "0.002"), key, column, "");
    const view = sheetView({ state, model, statuses: new Map(), conversions: new Map(), reservedIds: [] });
    const row = view.rows.find((item) => item.sheetRow.key === key)!;
    expect(row.resolved.cells[column].value).toBeUndefined();
    expect(row.refusals.map((finding) => finding.message)).toContain(RULED[column]);
    // An untouched row below still shows the stated default.
    expect(view.rows[2].resolved.cells[column]).toMatchObject({ value: { value: 0 }, origin: { kind: "default" } });
  });

  // PR 703 round two (Astra's 1b; Gemini): an F or P row accepts these cells and carries them down, so a clear or `-`
  // there is refused on that row, as on a pipe row, and never reaches the next pipe as the default.
  it.each(SECTION_ALLOWANCE_COLUMNS.flatMap((column) => [[column, "-"], [column, ""]] as const))(
    "%s %j on the starting F row is refused on that row", (column, value) => {
      const rows = sheet.rows.map((row, index) => index === 0 ? { ...row, [column]: value } : row);
      const resolved = resolve({ ...sheet, rows }, basis(true));
      expect(resolved.rows[0].refusals).toContainEqual(expect.objectContaining({ rule: "section-allowance", message: RULED[column] }));
      expect(resolved.queueable).toBe(false);
    });

  // PR 703 round three (Astra's 1): text the cell does not accept keeps the parse error a pipe row shows, and is refused
  // on the row that holds it; the pipe below never takes the default in its place.
  const NOT_A_NUMBER = { corrosionAllowance: "Corrosion allowance is a number in m.", millTolerance: "Mill tolerance is a number in m." } as const;
  const pointStart = (fixture.cases.find((item) => item.id === "point-start")!).sheet;

  it.each(SECTION_ALLOWANCE_COLUMNS.flatMap((column) => [[column, "F", sheet], [column, "P", pointStart]] as const))(
    "`2mm` in %s on the starting %s row is refused on that row, and the pipe below is not given the default", (column, _kind, input) => {
      const rows = input.rows.map((row, index) => index === 0 ? { ...row, [column]: "2mm" } : row);
      const resolved = resolve({ ...input, rows }, basis(true));
      expect(resolved.rows[0].refusals).toContainEqual(expect.objectContaining({ rule: "quantity-not-number", message: NOT_A_NUMBER[column] }));
      expect(resolved.queueable).toBe(false);
    });

  it.each(SECTION_ALLOWANCE_COLUMNS)("`2mm` in %s on a pipe row, and on a row with a value above it, is refused on that row", (column) => {
    const onPipe = resolve({ ...sheet, rows: sheet.rows.map((row, index) => index === 1 ? { ...row, [column]: "2mm" } : row) }, basis(true));
    expect(onPipe.rows[1].refusals).toContainEqual(expect.objectContaining({ rule: "quantity-not-number", message: NOT_A_NUMBER[column] }));
    expect(onPipe.queueable).toBe(false);
    const underValue = resolve({ ...sheet, rows: sheet.rows.map((row, index) => index === 1 ? { ...row, [column]: "0.001" } : index === 2 ? { ...row, [column]: "2mm" } : row) }, basis(true));
    expect(underValue.rows[1].refusals).toEqual([]);
    expect(underValue.rows[2].cells[column].value).toBeUndefined();
    expect(underValue.rows[2].refusals).toContainEqual(expect.objectContaining({ rule: "quantity-not-number", message: NOT_A_NUMBER[column] }));
    expect(underValue.queueable).toBe(false);
  });

  it("the F row corrected from `2mm` to 0.002 applies through the engine, and the pipe below holds 0.002 m", async () => {
    const model = basis(true);
    const refused = resolve({ ...sheet, rows: sheet.rows.map((row, index) => index === 0 ? { ...row, corrosionAllowance: "2mm", millTolerance: "2mm" } : row) }, basis(true));
    expect(refused.queueable).toBe(false);
    const corrected = resolve({ ...sheet, rows: sheet.rows.map((row, index) => index === 0 ? { ...row, corrosionAllowance: "0.002", millTolerance: "0.002" } : row) }, model);
    const outcome = await applyOperationBatch(model, (await buildRunSheetBatch(corrected)).batch, await computeModelHash(model));
    expect(outcome.validation.application_status, JSON.stringify(outcome.diagnostics)).toBe("applied_to_session_model");
    const stored = new Set(model.pipe_segments.map((pipe) => pipe.id));
    const pipes = outcome.applied_model!.pipe_segments.filter((pipe) => !stored.has(pipe.id));
    expect(pipes.length).toBeGreaterThan(0);
    for (const pipe of pipes) {
      expect(pipe.section.corrosion_allowance, pipe.id).toEqual({ value: 0.002, unit: "m" });
      expect(pipe.section.mill_tolerance, pipe.id).toEqual({ value: 0.002, unit: "m" });
    }
  });

  it("a value entered on the starting F row carries to the next pipe (control)", () => {
    const rows = sheet.rows.map((row, index) => index === 0 ? { ...row, corrosionAllowance: "0.001" } : row);
    const resolved = resolve({ ...sheet, rows }, basis(true));
    expect(resolved.rows[0].refusals).toEqual([]);
    expect(resolved.rows[1].cells.corrosionAllowance).toEqual({ value: { value: 0.001, unit: "m" }, origin: { kind: "inherited", row: 1 } });
  });

  // PR 703 round two (Astra's 1c): the default on an applied row is the value its pipe holds, so a row below that
  // clears an override takes it, as it takes an entered value.
  it.each(SECTION_ALLOWANCE_COLUMNS)("a cleared %s under an applied row's 0 takes that 0 and is not refused", (column) => {
    const rows = sheet.rows.map((row, index) => index === 1 ? { ...row, storedPipeId: "pipe:applied-1" } : index === 2 ? { ...row, [column]: "" } : row);
    const resolved = resolve({ ...sheet, rows }, basis(true));
    expect(resolved.rows[1].cells[column]).toEqual({ value: { value: 0, unit: "m" }, origin: { kind: "stored", pipe: "pipe:applied-1" } });
    expect(resolved.rows[2].cells[column]).toEqual({ value: { value: 0, unit: "m" }, origin: { kind: "stored", pipe: "pipe:applied-1" } });
    expect(resolved.rows[2].refusals.map((finding) => finding.rule)).not.toContain("section-allowance");
  });

  // PR 703 round two (Astra's 5): the stored source note is true of what the sheet wrote.
  it("each operation's stored source note names the default on an exact-route document; elsewhere it is unchanged", async () => {
    const exact = await buildRunSheetBatch(resolve(sheet, basis(true)));
    expect(new Set(exact.batch.operations.map((operation) => operation.change.source_note))).toEqual(new Set([RUN_SHEET_EXACT_SOURCE_NOTE]));
    const free = await buildRunSheetBatch(resolve(sheet, basis(false)));
    expect(new Set(free.batch.operations.map((operation) => operation.change.source_note))).toEqual(new Set(["Run-sheet row values as entered or shown inherited; no value is suggested or defaulted."]));
  });

  it("supplies nothing on a document without the exact contract, where blank and `-` keep their meaning", () => {
    const resolved = resolve(sheet, basis(false));
    for (const row of resolved.rows.filter((item) => item.ids.pipe)) {
      for (const column of SECTION_ALLOWANCE_COLUMNS) expect(row.cells[column].value, `${row.key} ${column}`).toBeUndefined();
    }
    const rows = sheet.rows.map((row, index) => index === 1 ? { ...row, corrosionAllowance: "", millTolerance: "-" } : row);
    const row = resolve({ ...sheet, rows }, basis(false)).rows[1];
    expect(row.cells.millTolerance).toEqual({ absent: true, origin: { kind: "entered" } });
    expect(row.cells.corrosionAllowance.value).toBeUndefined();
    expect(row.refusals.map((finding) => finding.rule)).not.toContain("section-allowance");
  });
});

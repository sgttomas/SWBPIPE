import { describe, expect, it } from "vitest";
import { applySessionEvent, initialRunSheetState, reconcileRunSheet, runSheetWork, type RunSheetState } from "./runSheetLedger";
import { setCell } from "./runSheetView";

// What the unsaved-changes guard counts on the run sheet (DEL-07-11 REQ-006): every piece of
// entered work that is neither queued nor in the model, whatever layer holds it.

const none = () => undefined;
const work = (state: RunSheetState, editing: Parameters<typeof runSheetWork>[2] = null) => runSheetWork(state, reconcileRunSheet(state, none), editing);

describe("run sheet work at stake", () => {
  it("counts a draft row whose values an Undo put back (row.restored), not only typed edits", () => {
    const base = initialRunSheetState("project:test");
    const restored: RunSheetState = { ...base, rows: [{ ...base.rows[0], restored: { dx: "3" } }] };
    expect(work(restored)).toMatchObject({ draftRows: 1, editedRows: 0 });
  });

  it("does not count a row whose cells were entered and cleared again (ids {} or component { weight: \"\" })", () => {
    let state = initialRunSheetState("project:test");
    const key = state.rows[0].key;
    state = setCell(state, key, "nodeId", "node:N-99");
    state = setCell(state, key, "nodeId", "");
    expect(work(state).draftRows).toBe(0);
    let other = initialRunSheetState("project:test");
    other = setCell(other, key, "component.weight", "42");
    other = setCell(other, key, "component.weight", "");
    expect(work(other).draftRows).toBe(0);
  });

  it("counts a cell whose editor holds text that differs from its committed value", () => {
    const state = initialRunSheetState("project:test");
    const key = state.rows[0].key;
    expect(work(state, { rowKey: key, column: "dx", text: "21.75", committed: "" })).toMatchObject({ draftRows: 1 });
    expect(work(state, { rowKey: key, column: "dx", text: "", committed: "" }).draftRows).toBe(0);
    // A typed row with an open editor is still one row; the typing is its own fingerprint.
    const typed = setCell(state, key, "dx", "2");
    const fingerprints = work(typed, { rowKey: key, column: "dy", text: "4", committed: "" });
    expect(fingerprints.draftRows).toBe(1);
    expect(fingerprints.items.some((item) => item.startsWith("typing:"))).toBe(true);
  });

  it("counts an applied row with a value edited and not applied, including a stored value cleared", () => {
    const base = initialRunSheetState("project:test");
    const key = base.rows[0].key;
    const entry = { batchId: "b1", action: "create" as const, ownedIds: [], removedIds: [], valuesAfter: { dx: "3", label: "Run" }, expected: [] };
    const applied: RunSheetState = { ...base, ledger: { base: { [key]: entry }, records: [], cursor: 0 } };
    expect(work(applied)).toMatchObject({ draftRows: 0, editedRows: 0 });
    const edited: RunSheetState = { ...applied, rows: [{ ...applied.rows[0], edits: { label: "Field change" } }] };
    expect(work(edited)).toMatchObject({ draftRows: 0, editedRows: 1 });
    const cleared: RunSheetState = { ...applied, rows: [{ ...applied.rows[0], edits: { dx: "" } }] };
    expect(work(cleared)).toMatchObject({ editedRows: 1 });
  });

  it("counts a cell being typed on an applied row as an edit the sheet cannot queue, once per row", () => {
    const base = initialRunSheetState("project:test");
    const key = base.rows[0].key;
    const entry = { batchId: "b1", action: "create" as const, ownedIds: [], removedIds: [], valuesAfter: { dx: "3" }, expected: [] };
    const applied: RunSheetState = { ...base, ledger: { base: { [key]: entry }, records: [], cursor: 0 } };
    expect(work(applied, { rowKey: key, column: "dx", text: "99.5", committed: "3" })).toMatchObject({ draftRows: 0, editedRows: 1 });
    expect(work(applied, { rowKey: key, column: "dx", text: "3", committed: "3" })).toMatchObject({ draftRows: 0, editedRows: 0 });
    const edited: RunSheetState = { ...applied, rows: [{ ...applied.rows[0], edits: { label: "Field change" } }] };
    expect(work(edited, { rowKey: key, column: "dx", text: "99.5", committed: "3" })).toMatchObject({ editedRows: 1 });
  });

  it("names the rows Queue rows took while their batch is not registered, and counts them in neither draft nor edited", () => {
    const base = setCell(initialRunSheetState("project:test"), "r1", "dx", "3");
    const taken: RunSheetState = { ...base, rows: base.rows.map((row) => ({ ...row, pending: { batchId: "batch:run-sheet-1", registrationKey: null, action: "create" } as never })) };
    const counted = work(taken);
    expect(counted).toMatchObject({ draftRows: 0, editedRows: 0, pending: [{ rowKey: "r1", batchId: "batch:run-sheet-1" }] });
    expect(counted.items.some((item) => item.startsWith("pending:batch:run-sheet-1:r1:"))).toBe(true);
    const registered: RunSheetState = { ...taken, rows: taken.rows.map((row) => ({ ...row, pending: { ...row.pending!, registrationKey: "operation-batch-1" } })) };
    expect(work(registered).pending).toEqual([]);
  });

  it("does not change its fingerprints when the sheet records state that enters no value (pipe ids shown, the header)", () => {
    const state = setCell(initialRunSheetState("project:test"), "r1", "dx", "3");
    const recorded: RunSheetState = { ...state, idState: { ...state.idState, pipes: { r1: { id: "P-1", rule: "end" } } }, header: { ...state.header, source: "invented" } };
    expect(work(recorded).items).toEqual(work(state).items);
  });

  it("Save as a new project (a history reset that renames) keeps the rows, drafts and applied entries; another project starts empty", () => {
    const base = initialRunSheetState("project:test");
    const key = base.rows[0].key;
    const entry = { batchId: "b1", action: "create" as const, ownedIds: [], removedIds: [], valuesAfter: { dx: "3" }, expected: [] };
    const state: RunSheetState = { ...base, rows: [...base.rows, { ...base.rows[0], key: "r9", edits: { dx: "5" } }], ledger: { base: { [key]: entry }, records: [], cursor: 0 } };
    const renamed = applySessionEvent(state, { type: "history-reset", projectId: "project:test:copy-1", renamedFrom: "project:test" });
    expect(renamed.projectId).toBe("project:test:copy-1");
    expect(renamed.rows).toEqual(state.rows);
    expect(renamed.ledger.base[key]).toEqual(entry);
    expect(work(renamed).draftRows).toBe(1);
    const other = applySessionEvent(state, { type: "history-reset", projectId: "project:other" });
    expect(work(other).draftRows).toBe(0);
  });
});

// The results table read as an engineer reads it (DEL-07-05 REQ-003, REQ-010; DEL-07-06 AC-007):
// each row states its case, its value by the report's display rule with the exact stored value
// reachable, and the table can be ordered by value across all its pages, by the rule of
// `resultSort.ts`, while its CSV keeps publication order with a Case column. Whole-value rows; the
// native query's order is checked against the same rule in `resultSort.test.ts` and
// `result_detail_tests.rs`.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { loadBundledMechanicsReference } from "../../services/previewService";
import type { MechanicsResult } from "../../types";
import { readCsv, textField } from "../../test/csvRead";
import { displayQuantityParts } from "../report/reportQuantityDisplay";
import { ResultsPanel } from "./ResultsPanel";
import { rowCaseLabel } from "./resultsNavigator";
import { sortResultRows } from "./resultSort";
import { semanticLabels } from "./resultSemantics";

const saved: Array<{ text: string; fileName: string }> = [];
vi.mock("../result-export/csvSave", () => ({
  saveCsvTable: vi.fn(async (input: { text: string; fileName: string }) => {
    saved.push(input);
    return { mode: "browser", file_name: input.fileName, byte_count: input.text.length };
  })
}));
afterEach(() => { saved.length = 0; });

type Row = MechanicsResult["results"][number];

function shownIds(): string[] {
  return [...document.querySelectorAll<HTMLElement>("tr[data-testid^='result-row-']")].map((row) => row.dataset.testid!.slice("result-row-".length));
}

async function reactionTable() {
  const { source } = await loadBundledMechanicsReference();
  render(<ResultsPanel result={source} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => {}} />);
  fireEvent.click(screen.getByTestId("result-family-reaction"));
  const labels = semanticLabels(source, null);
  const reactions = source.results.filter((row) => labels.family(row) === "reaction");
  return { source, reactions };
}

describe("the results table read by value", () => {
  it("states each row's case and shows its value by the display rule, the stored value reachable", async () => {
    const { reactions } = await reactionTable();
    const byId = new Map(reactions.map((row) => [row.id, row] as const));
    const ids = shownIds();
    expect(ids.length).toBe(50);
    for (const id of ids) {
      const row = byId.get(id)!;
      expect(screen.getByTestId(`result-row-case-${id}`).textContent).toBe(rowCaseLabel(row));
      const cell = screen.getByTestId(`result-row-value-${id}`);
      const parts = displayQuantityParts(row.value, row.unit);
      expect(cell.textContent).toBe(`${parts.number} ${parts.unit}`);
      expect(cell.querySelector("[title]")!.getAttribute("title")).toBe(`Stored value: ${String(row.value)} ${row.unit}`);
      expect(screen.getByTestId(`result-row-dual-${id}`).textContent).toBe(`Entered: ${row.value} ${row.unit}`);
    }
  });

  it("orders every page by magnitude within each unit, largest first and the reverse, ties in publication order", async () => {
    const { reactions } = await reactionTable();
    for (const order of ["magnitude_descending", "magnitude_ascending"] as const) {
      fireEvent.change(screen.getByTestId("result-sort"), { target: { value: order } });
      expect(screen.getByTestId("result-sort-rule").textContent).toContain("Export CSV keeps publication order");
      const expected = sortResultRows(reactions, order).map((row) => row.id);
      const seen: string[] = [];
      for (;;) {
        seen.push(...shownIds());
        const next = screen.getByTestId("next-result-page");
        if ((next as HTMLButtonElement).disabled) break;
        fireEvent.click(next);
      }
      expect(seen).toEqual(expected);
      // The first row is the largest (or smallest) magnitude of the first unit published.
      const firstUnit = reactions[0].unit;
      const magnitudes = reactions.filter((row) => row.unit === firstUnit).map((row) => Math.abs(row.value));
      expect(Math.abs(reactions.find((row) => row.id === seen[0])!.value)).toBe(order === "magnitude_descending" ? Math.max(...magnitudes) : Math.min(...magnitudes));
      // Back to the first page for the next order.
      fireEvent.change(screen.getByTestId("result-page-size"), { target: { value: "50" } });
    }
    fireEvent.change(screen.getByTestId("result-sort"), { target: { value: "publication" } });
    expect(shownIds()).toEqual(reactions.slice(0, 50).map((row) => row.id));
  });

  it("exports the CSV in publication order with a Case column while the table is sorted", async () => {
    const { reactions } = await reactionTable();
    fireEvent.change(screen.getByTestId("result-sort"), { target: { value: "magnitude_descending" } });
    fireEvent.click(within(screen.getByTestId("result-group-reaction")).getByRole("button", { name: /^Export CSV/ }));
    await waitFor(() => expect(saved.length).toBe(1));
    const csv = readCsv(saved[0].text);
    expect(csv.header).toContain("Case");
    expect(csv.header.indexOf("Case")).toBe(csv.header.indexOf("Entity") + 1);
    expect(csv.rows.map((line) => textField(csv, line, "Result id"))).toEqual(reactions.map((row: Row) => row.id));
    expect(csv.rows.map((line) => textField(csv, line, "Case"))).toEqual(reactions.map((row: Row) => rowCaseLabel(row)));
  });
});

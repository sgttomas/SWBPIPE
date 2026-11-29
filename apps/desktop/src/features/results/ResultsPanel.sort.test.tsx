// The results table read as an engineer reads it (DEL-07-05 REQ-003, REQ-010; DEL-07-06 AC-007):
// each row states its case, its value by the report's display rule with the exact stored value
// reachable, and the table can be ordered by value across all its pages, by the rule of
// `resultSort.ts`, while its CSV keeps publication order with a Case column. Whole-value rows; the
// native query's order is checked against the same rule in `resultSort.test.ts` and
// `result_detail_tests.rs`.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { loadBundledMechanicsReference } from "../../services/previewService";
import type { EntityRef, MechanicsResult } from "../../types";
import { navigatorEntities } from "./resultsNavigator";
import { setSurfaceVisibilityProbeForTests } from "../workspace/surfaceReveal";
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

  // PR 626 review finding 4: under an order by value with "Selected entity only" on, a navigator step
  // to an entity whose first published row is past the first page of its rows in that order shows
  // that row's page, not page 1.
  it("shows a stepped-to row on its page in the order, with Selected entity only on", async () => {
    const { source: bundled } = await loadBundledMechanicsReference();
    // Invented: the second entity's first row is followed by 60 copies of larger magnitude, so that
    // in the order largest first its first published row is on the second page of its rows.
    const entities = navigatorEntities(bundled.results);
    const late = 1;
    const first = bundled.results.find((row) => row.entity_ref === entities[late])!;
    const copies = Array.from({ length: 60 }, (_, i) => ({ ...first, id: `${first.id}:larger-${i}`, value: (Math.abs(first.value) + 1 + i) * (first.value < 0 ? -1 : 1) }));
    const source = { ...bundled, results: [...bundled.results, ...copies] } as MechanicsResult;
    const ownRows = source.results.filter((row) => row.entity_ref === entities[late]);
    expect(sortResultRows(ownRows, "magnitude_descending").indexOf(first)).toBeGreaterThanOrEqual(50);
    const before = entities[late - 1];
    const target = entities[late];
    const chosen: string[] = [];
    function Session() {
      const [entity, setEntity] = useState<EntityRef>({ type: "node", id: before });
      const [selected, setSelected] = useState<string | null>(null);
      return <ResultsPanel result={source} knowledge={null} analysisRun={null} selectedResultId={selected} selectedEntity={entity}
        onSelectResult={(id) => {
          chosen.push(id);
          setSelected(id);
          // As the session does: choosing a row selects its entity.
          setEntity({ type: "node", id: source.results.find((row) => row.id === id)!.entity_ref });
        }} />;
    }
    setSurfaceVisibilityProbeForTests(() => true);
    try {
      render(<Session />);
      fireEvent.change(screen.getByTestId("result-sort"), { target: { value: "magnitude_descending" } });
      fireEvent.click(screen.getByTestId("result-selection-only"));
      fireEvent.click(screen.getByTestId("results-navigator-entity-next"));
      const firstRow = source.results.find((row) => row.entity_ref === target)!;
      await waitFor(() => expect(chosen.at(-1)).toBe(firstRow.id));
      await waitFor(() => expect(screen.queryByTestId(`result-row-${firstRow.id}`)).not.toBeNull());
      expect(screen.getByTestId("result-page-summary").textContent).not.toMatch(/; page 1 of/);
    } finally {
      setSurfaceVisibilityProbeForTests(null);
    }
  });
});

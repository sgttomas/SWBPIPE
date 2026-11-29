/** Parts the results tables share on both routes (`ResultsPanel` for whole-value rows,
 * `NativeResultsPanel` for rows paged natively; DEL-07-05 REQ-003, REQ-010, REQ-011). */
import type { ReactNode } from "react";
import { useDisplayQuantity, type DisplaySourceQuantity } from "../display-units";
import { displayQuantityParts } from "../report/reportQuantityDisplay";
import { RESULT_SORT_OPTIONS, RESULT_SORT_RULE_TEXT, type ResultSortOrder } from "./resultSort";

/** A row's value as the table shows it: in the display units the user chose (the session's
 * converter, as before), then by the report's display rule (`reportQuantityDisplay.ts`: six
 * significant digits, half away from zero; a value shown as stored in Pa reads in MPa), so a table,
 * a report and the summaries read the same number. The exact stored value is the cell's title and
 * the row's "Entered source" cell; the CSV writes it unrounded (DEL-08-04 AC-002). */
export function ResultValueReadout({ quantity }: { quantity: DisplaySourceQuantity }) {
  const display = useDisplayQuantity(quantity);
  const shown = display.status === "converted" && typeof display.value === "number" && Number.isFinite(display.value)
    ? displayQuantityParts(display.value, display.unit)
    : typeof quantity.value === "number" && Number.isFinite(quantity.value)
      ? displayQuantityParts(quantity.value, quantity.unit)
      : { number: String(quantity.value), unit: quantity.unit };
  return (
    <span className="result-value" data-display-status={display.status} title={`Stored value: ${String(quantity.value)} ${quantity.unit}`}>
      <span className="result-value-number">{shown.number}</span> {shown.unit}
      {display.notice ? <small role="status"> ({display.notice})</small> : null}
    </span>
  );
}

/** The name of the closed disclosure that holds the result's standing statement, word for word. */
export const RESULT_STANDING_SUMMARY = "Solver basis, admitted families and limitations of these results";

/** The standing statement (REQ-011), kept whole and reachable below the headline numbers. */
export function ResultStandingDisclosure({ children }: { children: ReactNode }) {
  return (
    <details className="result-detail-panel result-standing-details" data-testid="result-standing-details">
      <summary>{RESULT_STANDING_SUMMARY}</summary>
      {children}
    </details>
  );
}

/** The table's order: publication order, or by value (`resultSort.ts`). A view only: the CSV
 * keeps publication order. */
export function ResultSortControl({ order, onChange }: { order: ResultSortOrder; onChange: (order: ResultSortOrder) => void }) {
  return (
    <div className="result-sort-row">
      <label>
        <span>Order</span>
        <select aria-label="Order of result rows" data-testid="result-sort" value={order} onChange={(event) => onChange(event.target.value as ResultSortOrder)}>
          {RESULT_SORT_OPTIONS.map((option) => <option key={option.id} value={option.id}>{option.label}</option>)}
        </select>
      </label>
      {order !== "publication" ? <small className="muted" data-testid="result-sort-rule">{RESULT_SORT_RULE_TEXT} Export CSV keeps publication order.</small> : null}
    </div>
  );
}

/** The page line an engineer reads: which rows of how many are on screen. */
export function resultPageText(page: Readonly<{ start: number; end: number; pageIndex: number; pageCount: number }>, filteredCount: number): string {
  return filteredCount === 0 ? "No rows to show" : `Rows ${page.start}–${page.end} of ${filteredCount}; page ${page.pageIndex + 1} of ${page.pageCount}`;
}

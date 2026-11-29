/** Parts the results tables share on both routes (`ResultsPanel` for whole-value rows,
 * `NativeResultsPanel` for rows paged natively; DEL-07-05 REQ-003, REQ-010, REQ-011). */
import { Fragment, type ReactNode } from "react";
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
    <span className="result-value" data-display-status={display.status} title={`Stored value: ${storedValueText(quantity.value)} ${quantity.unit}`}>
      <span className="result-value-number">{shown.number}</span> {shown.unit}
      {display.notice ? <small role="status"> ({display.notice})</small> : null}
    </span>
  );
}

/** A stored value as stored, for the screen: its shortest round-trip text, a negative zero kept as
 * "-0" (JavaScript's own text of it is "0"; the CSV keeps it too). */
export function storedValueText(value: unknown): string {
  return Object.is(value, -0) ? "-0" : String(value);
}

/** The name of the closed disclosure that holds the result's standing statement, word for word. */
export const RESULT_STANDING_SUMMARY = "Solver basis, admitted families and limitations of these results";
export function resultStandingSummary(limitations: number | null): string {
  return limitations === null || limitations === 0 ? RESULT_STANDING_SUMMARY
    : `Solver basis, admitted families and the ${limitations} published limitation${limitations === 1 ? "" : "s"} of these results`;
}

/** The standing statement (REQ-011), kept whole and reachable below the headline numbers. It is
 * folded only where `fold` holds: on the ordinary routes, whose statement is the solver basis and
 * its published limitations. A run read under a recorded table, an unsupported result and a
 * retained-precision result keep theirs in view: there it qualifies every number shown. A warning
 * that qualifies shown values (the hanger preload) is shown with them, outside (REQ-006). */
export function ResultStandingDisclosure({ children, fold = true, limitations = null }: { children: ReactNode; fold?: boolean; limitations?: number | null }) {
  if (!fold) return <>{children}</>;
  return (
    <details className="result-detail-panel result-standing-details" data-testid="result-standing-details">
      <summary>{resultStandingSummary(limitations)}</summary>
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

/** An identifier or label that may wrap only between its parts: at a space, or (with `colons`, the
 * default) after a colon ("support:" then "RS-A"), never inside a part ("RS-OPE-REF" stays whole, as
 * does a number). Its text is the text given, unchanged. */
export function BreakableRef({ text, colons = true }: { text: string; colons?: boolean }) {
  const tokens = text.split(/(\s+)/);
  return (
    <>
      {tokens.map((token, t) => (/^\s+$/.test(token) || token === "" ? token : (
        <Fragment key={t}>
          {(colons ? token.split(/(?<=:)/) : [token]).map((part, p) => (
            <Fragment key={p}>{p > 0 ? <wbr /> : null}<span className="result-ref-part">{part}</span></Fragment>
          ))}
        </Fragment>
      )))}
    </>
  );
}

/** Where a narrow results pane leaves out the Entered source column, the line that says where the
 * exact stored values are (shown only then, by the stylesheet's container query). */
export const RESULT_EXACT_VALUE_NOTE = "Exact stored values are shown in the Entered source column of the Table view, and in the detail of a selected row.";
export function ResultExactValueNote() {
  return <p className="result-exact-note muted" data-testid="result-exact-note">{RESULT_EXACT_VALUE_NOTE}</p>;
}

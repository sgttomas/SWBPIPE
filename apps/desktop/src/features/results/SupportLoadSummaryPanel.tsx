/** The per-support load summary panel (survey item A2; DEL-07-05 Design
 * `support-load-summary.md` §5, §6). One support at a time: a table of its emitted reactions,
 * resultants and node movements for every case and combination, then the maximum and minimum of
 * each column with the case that holds it. Previous and next step through the model's supports
 * (also Alt+ArrowLeft and Alt+ArrowRight inside the panel).
 *
 * Self-contained: it takes the model, the result and the overlays' standing and derives
 * everything through `buildSupportLoadSummaries`, so another surface (W-17's key-results panel,
 * A6) can embed it with the same props. Values, and the titles that carry them with their
 * result-row ids, follow the report's display rule (`reportQuantityDisplay.ts`: six significant
 * digits, half away from zero, Pa shown as MPa) in the stored units. A view only: it changes no model, result or export. */

import { boundSummary, isNativeResult, type SessionAnalysisRun, type SessionResult } from "../../services/nativeResult";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import type { AnalysisRunEnvelope, MechanicsResult, PreviewModel } from "../../types";
import { displayQuantityParts } from "../report/reportQuantityDisplay";
import { CsvExportControl } from "../result-export/CsvExportControl";
import { CSV_SOFTWARE_VERSION, CSV_UNIT_BASIS_DISPLAY_RULE, csvResultProvenance, csvUnitBasis } from "../result-export/csvProvenance";
import {
  SUPPORT_LOADS_ALL_CSV_KIND,
  SUPPORT_LOADS_CSV_KIND,
  SUPPORT_LOAD_NOT_EMITTED,
  SUPPORT_LOAD_NO_EXTREME,
  supportLoadAbsenceText,
  supportLoadCsv,
  supportLoadsAllCsv
} from "./supportLoadSummaryCsv";
import { CaseInCell, ChecksPassedValue, SummaryStandingNote } from "./SummaryStandingNote";
import type { ResultOverlayStanding } from "./numericalHealth";
import { hangerPreloadSupportNotice } from "./hangerPreload";
import { BreakableRef } from "./resultTableParts";
import {
  SUPPORT_ALONG_DIRECTION_KIND,
  SUPPORT_LOAD_COLUMNS,
  buildSupportLoadSummaries,
  supportSecondValue,
  type SupportDirection,
  type SupportLoadColumn,
  type SupportLoadRow,
  type SupportLoadSummary,
  type SupportLoadValue
} from "./supportLoadSummary";

export const SUPPORT_LOAD_SUMMARY_TITLE = "Support Load Summary";
export const SUPPORT_LOAD_BOUNDARY_TEXT =
  "Emitted rows in global axes, as the solver states them. Maximum and minimum are taken over the listed solved rows; they mark no limit and qualify nothing.";
export const SUPPORT_LOAD_ENVELOPE_TEXT =
  "Range envelope: each value is selected separately from the envelope's operands, so a row is not one solved state and stays out of the maximum and minimum.";
/** RT-A4: an absolute sum or SRSS is unsigned, and a solved state plus derived bounds is not one
 * solved state either. */
export const SUPPORT_LOAD_DERIVED_TEXT =
  "Absolute sum or SRSS: each value is unsigned, a bound formed from its terms, so a row is not one solved state and stays out of the maximum and minimum.";
export const SUPPORT_LOAD_ALLOWABLES_TEXT = "No allowable loads are shown: the support record carries none.";
/** S-K1: the along-direction reaction's statement (its kind's exact string is named). Each
 * listed value states its own row's derivation and sign convention. */
export function supportAlongDirectionText(direction: SupportDirection | null): string {
  const d = direction ? `d = (${direction.x}, ${direction.y}, ${direction.z}), as stored` : "no stored direction on the record";
  return `Reaction along the support direction (${SUPPORT_ALONG_DIRECTION_KIND}; ${d}): the emitted value per case, each with its own row's derivation and sign convention. `
    + "It is not a global component, so it is not a column, not in the maximum and minimum, and not included in this global-component CSV.";
}
/** One listed along value: the case (with the table's envelope or derivation note), the value, and
 * the row's own derivation and sign convention. */
function alongLabel(row: SupportLoadRow): string | null {
  const note = row.along?.derivation ?? (row.case.envelope ? row.case.note ?? "range envelope" : null);
  return note;
}
export const SUPPORT_ALONG_NONE_TEXT = "No along-direction value is listed: none was emitted for a case.";

export type SupportLoadSummaryPanelProps = Readonly<{
  model: PreviewModel;
  result: SessionResult | null;
  /** The result's analysis-run record, for the CSV preamble's result hash (RT-R6). */
  analysisRun?: SessionAnalysisRun | null;
  /** The reader's numerical standing and the session's numerical health view (the overlays' input). */
  standing: ResultOverlayStanding | null | undefined;
  /** When this names a support of the model (for example the session's selection), the panel shows it. */
  focusSupportId?: string | null;
  /** A request count: each new value shows `focusSupportId` again, even when it is unchanged and
   * the user has stepped to another support (A6's "Show support load summary"). */
  focusRequest?: number;
  /** The value the results headline chose (its support, case row, column and row id). Each new
   * value (a new object) shows that support, even when the user has chosen another, and says so
   * when it changed the user's choice. That row is marked as selected, and that cell is marked and
   * states its unit only while it holds that very row (`resultId`). */
  focusCell?: SupportFocusCell | null;
  /** A prefix for the panel's test ids, so two embeddings stay distinct. */
  testIdPrefix?: string;
}>;

export type SupportFocusCell = Readonly<{ supportId: string; caseKey: string; column: string; resultId?: string }>;

const REACTION_COLUMN_COUNT = SUPPORT_LOAD_COLUMNS.filter((item) => item.of === "support").length;


function columnUnit(rows: readonly SupportLoadRow[], item: SupportLoadColumn): string | null {
  const units = new Set(rows.flatMap((row) => (row.values[item.id] ? [row.values[item.id]!.unit] : [])));
  return units.size === 1 ? [...units][0] : null;
}

/** A value's text under the display rule; its title gives the number with its display unit and
 * the result-row id, so no surface of the panel shows a stored value unrounded. */
function ValueText({ value, shareUnit }: { value: SupportLoadValue; shareUnit: boolean }) {
  const parts = displayQuantityParts(value.value, value.unit);
  return <span className="summary-quantity" title={`${parts.number} ${parts.unit} (${value.resultId})`}>{shareUnit ? parts.number : `${parts.number} ${parts.unit}`}</span>;
}

function equipmentText(summary: SupportLoadSummary): string | null {
  const parts: string[] = [];
  if (summary.equipment) {
    const kind = summary.equipment.kind === "equipment_nozzle" ? "equipment nozzle" : "equipment";
    parts.push(`Equipment connection (${kind}): ${summary.equipment.equipmentReference}${summary.equipment.nozzleReference ? `, nozzle ${summary.equipment.nozzleReference}` : ""}`);
  }
  if (summary.equipmentInterfaces.length > 0) parts.push(`Equipment interface at this node: ${summary.equipmentInterfaces.join(", ")}`);
  return parts.length > 0 ? parts.join(". ") : null;
}

function exclusionText(summary: SupportLoadSummary): string {
  const { envelope, empty } = summary.exclusions;
  const derived = summary.rows.filter((row) => row.case.envelope && row.case.note !== undefined).length;
  const parts = [
    envelope - derived > 0 ? `${envelope - derived} range envelope${envelope - derived === 1 ? "" : "s"}` : null,
    derived > 0 ? `${derived} unsigned or bounded combination${derived === 1 ? "" : "s"}` : null,
    empty > 0 ? `${empty} with no emitted values` : null
  ].filter((part): part is string => part !== null);
  const base = `Maximum and minimum over ${summary.extremeRowCount} of ${summary.rows.length} rows`;
  return parts.length > 0 ? `${base}; not included: ${parts.join(", ")}.` : `${base}.`;
}

export function SupportLoadSummaryPanel({ model, result, analysisRun = null, standing, focusSupportId = null, focusRequest = 0, focusCell = null, testIdPrefix = "support-load" }: SupportLoadSummaryPanelProps) {
  // C1: a native result's summaries are S's table (the builder's output over the full rows).
  const nativeSummary = boundSummary(result, model);
  const summaries = useMemo(() => (result && isNativeResult(result)
    ? (nativeSummary ? nativeSummary.header.tables.support_load_summaries as ReturnType<typeof buildSupportLoadSummaries> : buildSupportLoadSummaries({ model, result: null, standing }))
    : buildSupportLoadSummaries({ model, result: result as MechanicsResult | null, standing })), [model, result, nativeSummary, standing]);
  const supports = summaries.supports;
  const [chosenId, setChosenId] = useState<string | null>(null);
  // A focused support (the session's selection) moves the panel to it once each time the focus
  // or the focus request changes; a new result or standing does not undo the user's stepping.
  const focusKey = focusSupportId ? JSON.stringify([focusSupportId, focusRequest]) : null;
  const appliedFocus = useRef<string | null>(null);
  useEffect(() => {
    if (focusKey === appliedFocus.current) return;
    if (!focusKey) appliedFocus.current = null;
    else if (supports.some((item) => item.supportId === focusSupportId)) {
      appliedFocus.current = focusKey;
      setChosenId(focusSupportId);
    }
  }, [focusKey, focusSupportId, supports]);
  // A headline's Show (each new request) shows its support; where that replaces a support the user
  // chose, the panel says so.
  const userChose = useRef(false);
  const [focusNote, setFocusNote] = useState<string | null>(null);
  // Each Show hands a new focus value (a new object), so a repeated Show is applied again.
  const appliedCell = useRef<SupportFocusCell | null>(null);
  useEffect(() => {
    if (focusCell === appliedCell.current) return;
    if (!focusCell) { appliedCell.current = null; return; }
    if (!supports.some((item) => item.supportId === focusCell.supportId)) return;
    appliedCell.current = focusCell;
    const shown = supports[Math.max(0, supports.findIndex((item) => item.supportId === chosenId))];
    const replaced = userChose.current && shown && shown.supportId !== focusCell.supportId ? shown : null;
    const target = supports.find((item) => item.supportId === focusCell.supportId)!;
    setFocusNote(replaced ? `Showing ${supportName(target)}, the headline's value, in place of ${supportName(replaced)}, which you had chosen.` : null);
    userChose.current = false;
    setChosenId(focusCell.supportId);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [focusCell, supports]);
  const index = Math.max(0, supports.findIndex((item) => item.supportId === chosenId));
  const summary = supports[index] ?? null;
  const choose = (supportId: string) => {
    userChose.current = true;
    setFocusNote(null);
    setChosenId(supportId);
  };
  const step = (delta: number) => {
    const next = supports[index + delta];
    if (next) choose(next.supportId);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (!event.altKey || (event.key !== "ArrowLeft" && event.key !== "ArrowRight")) return;
    event.preventDefault();
    step(event.key === "ArrowRight" ? 1 : -1);
  };
  const health = standing?.health ?? null;
  const tid = (suffix: string) => `${testIdPrefix}-${suffix}`;
  const csvContext = async () => ({
    provenance: await csvResultProvenance({ model, result, analysisRun }),
    softwareVersion: CSV_SOFTWARE_VERSION,
    unitBasis: csvUnitBasis(model, CSV_UNIT_BASIS_DISPLAY_RULE)
  });

  return (
    <section className="result-detail-panel support-load-summary" aria-label="Support load summary" data-testid={tid("summary")} onKeyDown={onKeyDown}>
      <h3>{SUPPORT_LOAD_SUMMARY_TITLE}</h3>
      {summaries.state === "unavailable" || !summary ? (
        <p className="muted" data-testid={tid("unavailable")}>{summaries.reason ?? "No supports"}</p>
      ) : (
        <>
          <div className="support-load-stepper" role="group" aria-label="Support">
            <button type="button" aria-label="Previous support" aria-keyshortcuts="Alt+ArrowLeft" data-testid={tid("previous")} disabled={index === 0} onClick={() => step(-1)}>
              <ChevronLeft size={14} aria-hidden="true" />
            </button>
            <select aria-label="Support" data-testid={tid("select")} value={summary.supportId} onChange={(event) => choose(event.target.value)}>
              {supports.map((item) => <option key={item.supportId} value={item.supportId}>{item.label === item.supportId ? item.supportId : `${item.label} (${item.supportId})`}</option>)}
            </select>
            <button type="button" aria-label="Next support" aria-keyshortcuts="Alt+ArrowRight" data-testid={tid("next")} disabled={index >= supports.length - 1} onClick={() => step(1)}>
              <ChevronRight size={14} aria-hidden="true" />
            </button>
            <span aria-live="polite" data-testid={tid("position")}>Support {index + 1} of {supports.length}</span>
          </div>
          {focusNote ? <p role="status" data-testid={tid("focus-note")}>{focusNote}</p> : null}
          <p data-testid={tid("context")}>
            Node {summary.nodeId}. Frame: global. Sign convention: {summary.signConvention ?? "no reaction rows listed"}.
            {equipmentText(summary) ? <> <span data-testid={tid("equipment")}>{equipmentText(summary)}.</span></> : null}
          </p>
          {health ? <p data-testid={tid("standing")}>{health.headline}{health.outputSentence ? `. ${health.outputSentence}` : ""}</p> : null}
          {summaries.standingLine ? <p role="note" data-testid={tid("standing-line")}>{summaries.standingLine}</p> : null}
          {/* DEL-07-05 REQ-006: the solver's preload warning, with the values it qualifies. */}
          {hangerPreloadSupportNotice(result as MechanicsResult | null, summary.supportId) ? <p role="note" className="results-headline-warning" data-testid={tid("hanger-preload")}>{hangerPreloadSupportNotice(result as MechanicsResult | null, summary.supportId)}</p> : null}
          <div className="csv-export-controls">
            <CsvExportControl
              tableLabel={`Loads and movements at support ${summary.label}`}
              testId={tid("export-csv")}
              build={async () => supportLoadCsv({ summary, ...await csvContext() })}
            />
            <CsvExportControl
              tableLabel="Loads and movements at every support"
              testId={tid("export-csv-all")}
              build={async () => supportLoadsAllCsv({ summaries, ...await csvContext() })}
            />
          </div>
          <SupportLoadTable summary={summary} tid={tid} focus={focusCell && focusCell.supportId === summary.supportId ? focusCell : null} />
          <SupportAlongDirection summary={summary} tid={tid} />
          <p data-testid={tid("extremes-note")}>{exclusionText(summary)}</p>
          {summary.rows.some((row) => row.case.envelope && row.case.note === undefined) ? <small data-testid={tid("envelope-note")}>{SUPPORT_LOAD_ENVELOPE_TEXT}</small> : null}
          {summary.rows.some((row) => row.case.note !== undefined) ? <small data-testid={tid("derived-note")}>{SUPPORT_LOAD_DERIVED_TEXT}</small> : null}
          <small data-testid={tid("allowables")}>{SUPPORT_LOAD_ALLOWABLES_TEXT}</small>
          <small>{SUPPORT_LOAD_BOUNDARY_TEXT}</small>
        </>
      )}
    </section>
  );
}

function SupportLoadTable({ summary, tid, focus }: { summary: SupportLoadSummary; tid: (suffix: string) => string; focus: SupportFocusCell | null }) {
  const units = new Map(SUPPORT_LOAD_COLUMNS.map((item) => [item.id, columnUnit(summary.rows, item)] as const));
  const header = (item: SupportLoadColumn) => {
    const unit = units.get(item.id);
    return unit ? `${item.label} (${displayQuantityParts(0, unit).unit})` : item.label;
  };
  const extremes = new Map(summary.extremes.map((item) => [item.column, item] as const));
  return (
    <div className="support-load-table-scroll">
      <table aria-label={`Loads and movements at support ${summary.label}`} data-testid={tid("table")} data-csv-export={`${SUPPORT_LOADS_CSV_KIND} ${SUPPORT_LOADS_ALL_CSV_KIND}`}>
        <thead>
          <tr>
            <th scope="col">Case</th>
            {SUPPORT_LOAD_COLUMNS.map((item) => <th key={item.id} scope="col" data-testid={tid(`column-${item.id}`)}>{header(item)}</th>)}
          </tr>
        </thead>
        <tbody>
          {summary.rows.map((row) => (
            <tr key={row.case.key} data-testid={tid(`row-${row.case.key}`)} data-standing={row.standing.basis} data-checks-passed={row.standing.checksPassed ? "true" : "false"}
              aria-current={rowFocused(focus, row) ? "true" : undefined} className={rowFocused(focus, row) ? "selected-result-row" : undefined}>
              <th scope="row">
                <BreakableRef text={row.case.label} colons={false} />{row.case.envelope ? <small> {row.case.note ?? "range envelope"}</small> : null}
                <br /><SummaryStandingNote standing={row.standing} testId={tid(`row-standing-${row.case.key}`)} />
              </th>
              {row.reactionAbsence ? (
                <td colSpan={REACTION_COLUMN_COUNT} data-testid={tid(`absence-${row.case.key}`)}>
                  {supportLoadAbsenceText(row)}
                </td>
              ) : (
                SUPPORT_LOAD_COLUMNS.filter((item) => item.of === "support").map((item) => <ValueCell key={item.id} row={row} item={item} shareUnit={units.get(item.id) !== null} tid={tid} focused={isFocused(focus, row, item)} />)
              )}
              {SUPPORT_LOAD_COLUMNS.filter((item) => item.of === "node").map((item) => <ValueCell key={item.id} row={row} item={item} shareUnit={units.get(item.id) !== null} tid={tid} focused={isFocused(focus, row, item)} />)}
            </tr>
          ))}
        </tbody>
        <tbody className="support-load-extremes">
          {(["max", "min"] as const).map((which) => (
            <tr key={which} data-testid={tid(`extreme-${which}`)}>
              <th scope="row">{which === "max" ? "Maximum" : "Minimum"}</th>
              {SUPPORT_LOAD_COLUMNS.map((item) => {
                const extreme = extremes.get(item.id);
                const value = extreme?.[which] ?? null;
                const second = supportSecondValue(extreme, which);
                return (
                  <td key={item.id} data-testid={tid(`extreme-${which}-${item.id}`)}>
                    {value ? (
                      <>
                        {/* Each small below is a block of its own in a table cell (styles.css): no line break between them. */}
                        <ValueText value={value} shareUnit={units.get(item.id) !== null} /><br /><CaseInCell caseKey={value.caseKey} caseLabel={value.caseLabel} />
                        <SummaryStandingNote standing={value.standing} testId={tid(`extreme-${which}-${item.id}-standing`)} />
                        {second?.shown ? <ChecksPassedValue value={second.value} which={which} inCell testId={tid(`extreme-${which}-${item.id}-checks-passed`)} /> : null}
                      </>
                    ) : extreme?.note ? <small>{extreme.note}</small> : <Dash label={SUPPORT_LOAD_NO_EXTREME} />}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** S-K1: a skewed support's emitted reaction along its stored direction, listed per case outside
 * the table (it is not a global component, so it is no column, extreme or CSV value). */
function SupportAlongDirection({ summary, tid }: { summary: SupportLoadSummary; tid: (suffix: string) => string }) {
  const listed = summary.rows.filter((row) => row.along !== null || row.alongDetail !== null);
  if (summary.direction === null && listed.length === 0) return null;
  return (
    <div data-testid={tid("along")}>
      <p data-testid={tid("along-note")}>{supportAlongDirectionText(summary.direction)}</p>
      {listed.length > 0 ? (
        <ul>
          {listed.map((row) => (
            <li key={row.case.key} data-testid={tid(`along-${row.case.key}`)}>
              {row.case.label}{alongLabel(row) ? <small> {alongLabel(row)}</small> : null}: {row.along
                ? <><ValueText value={row.along} shareUnit={false} /> <small data-testid={tid(`along-sign-${row.case.key}`)}>(sign convention: {row.along.signConvention ?? "none stated"})</small> <SummaryStandingNote standing={row.standing} /></>
                : row.alongDetail}
            </li>
          ))}
        </ul>
      ) : <small data-testid={tid("along-none")}>{SUPPORT_ALONG_NONE_TEXT}</small>}
    </div>
  );
}

function ValueCell({ row, item, shareUnit, tid, focused = false }: { row: SupportLoadRow; item: SupportLoadColumn; shareUnit: boolean; tid: (suffix: string) => string; focused?: boolean }) {
  const value = row.values[item.id];
  // The chosen value states its unit in its own cell, readable without the column's heading.
  return <td data-testid={tid(`cell-${row.case.key}-${item.id}`)} data-focused={focused ? "true" : undefined}>{value ? <ValueText value={value} shareUnit={shareUnit && !focused} /> : <Dash label={SUPPORT_LOAD_NOT_EMITTED} />}</td>;
}

/** The focused cell is the headline's value: its case row and column, holding its very row. */
function isFocused(focus: SupportFocusCell | null, row: SupportLoadRow, item: SupportLoadColumn): boolean {
  if (!focus || focus.caseKey !== row.case.key || focus.column !== item.id) return false;
  return focus.resultId === undefined || row.values[item.id]?.resultId === focus.resultId;
}

function rowFocused(focus: SupportFocusCell | null, row: SupportLoadRow): boolean {
  return focus !== null && SUPPORT_LOAD_COLUMNS.some((item) => isFocused(focus, row, item));
}

function supportName(item: SupportLoadSummary): string {
  return item.label === item.supportId ? item.supportId : `${item.label} (${item.supportId})`;
}

/** An empty cell: a dash on screen, a word for a screen reader. */
function Dash({ label }: { label: string }) {
  return <span title={label}><span aria-hidden="true">—</span><span className="visually-hidden">{label}</span></span>;
}

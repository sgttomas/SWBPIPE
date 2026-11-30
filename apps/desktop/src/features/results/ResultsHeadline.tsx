/** The numbers the Results stage opens on (`resultsHeadlineValues.ts`): the largest displacement and the
 * largest support force and moment, each with its value and unit by the report's display rule in
 * the stored unit (as the summary it leads to states it), its component, where it is and in which
 * case, with what that value's own row states of itself (its sign convention) and the case's own
 * statement of pressure elongation. Choosing one selects its node or support and has the
 * displacement extremes or support load summary show that very value (`HeadlineFocus`). Each value
 * states its case's numerical standing and, where that case is not one whose solver checks found no
 * problem and some case is, the largest among those cases' values (REQ-019). Where nothing can be
 * compared the line says why. A view only. */

import { useEffect, useMemo, useState } from "react";
import { canSurfaceRevealNow } from "../workspace/surfaceReveal";
import { boundSummary, isNativeResult, lookupNativeRows, type SessionResult } from "../../services/nativeResult";
import { displacementExtremesFromSummary } from "../../services/resultSummary";
import type { MechanicsResult, PreviewModel, ResultBasisRef } from "../../types";
import { displayQuantityParts } from "../report/reportQuantityDisplay";
import { buildDisplacementExtremes } from "./displacementExtremes";
import type { ResultOverlayStanding } from "./numericalHealth";
import { pressureElongationLabel } from "./pressureElongationLabel";
import { testCaseMarkFor, TEST_CASE_LABEL } from "./hydrostaticTestMark";
import { HEADLINE_BASIS_TEXT, LEFT_OUT_NAMED, headlineAnyPassed, headlineStandingLine, largestDisplacement, largestSupportLoad, type Headline, type HeadlineLeftOut } from "./resultsHeadlineValues";
import { ChecksPassedValue, SummaryStandingNote } from "./SummaryStandingNote";
import { storedValueText } from "./resultTableParts";
import { buildSupportLoadSummaries, type SupportLoadSummaries } from "./supportLoadSummary";

/** The value a headline's Show leads to: its case row, its column, which extreme it is, and its
 * row id. The summary that lists it shows that cell, and marks it only while it holds that row. */
export type HeadlineFocus = Readonly<{ caseKey: string; column: string; which: "max" | "min"; resultId: string }>;

export type ResultsHeadlineProps = Readonly<{
  model: PreviewModel;
  result: SessionResult | null;
  /** The reader's numerical standing and the session's numerical health view (the overlays' and
   * the summary panels' input). */
  standing: ResultOverlayStanding | null | undefined;
  onSelectNode?: (nodeId: string, focus: HeadlineFocus) => void;
  onSelectSupport?: (supportId: string, focus: HeadlineFocus) => void;
}>;

type Row = MechanicsResult["results"][number];

/** The rows of `ids`, read from the rows held here or, for a native handle, by one bounded native
 * lookup; a row not found (or not yet read) is absent. */
function useRowsById(result: SessionResult | null, ids: readonly string[]): ReadonlyMap<string, Row> {
  const key = ids.join("\u0000");
  const native = Boolean(result && isNativeResult(result));
  const held = useMemo(() => {
    const found = new Map<string, Row>();
    if (!result || native || !Array.isArray((result as MechanicsResult).results)) return found;
    const wanted = new Set(ids);
    for (const row of (result as MechanicsResult).results) if (wanted.has(row.id) && !found.has(row.id)) found.set(row.id, row);
    return found;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [result, native, key]);
  const [looked, setLooked] = useState<{ of: unknown; key: string; rows: ReadonlyMap<string, Row> } | null>(null);
  useEffect(() => {
    if (!result || !native || ids.length === 0) return;
    let live = true;
    lookupNativeRows(result as never, { ids: [...ids], match: "first" }).then(
      (found) => {
        if (!live) return;
        const rows = new Map<string, Row>();
        found.ids.forEach((entry, index) => { if (entry?.row) rows.set(ids[index], entry.row as Row); });
        setLooked({ of: result, key, rows });
      },
      () => { if (live) setLooked({ of: result, key, rows: new Map() }); }
    );
    return () => { live = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [result, native, key]);
  if (!native) return held;
  return looked && looked.of === result && looked.key === key ? looked.rows : new Map();
}

/** The basis a summary's case key names (`load_case:<id>`, `combination:<id>`). */
function caseBasis(caseKey: string): ResultBasisRef | null {
  const at = caseKey.indexOf(":");
  return at > 0 ? { ref_type: caseKey.slice(0, at), ref_id: caseKey.slice(at + 1) } as ResultBasisRef : null;
}

/** Every place left out, beside the line that names the first few, where it names fewer than all. */
function LeftOutAll({ leftOut, testId }: { leftOut: HeadlineLeftOut; testId: string }) {
  if (leftOut.count <= LEFT_OUT_NAMED) return null;
  return (
    <details className="results-headline-left-out-all" data-testid={`${testId}-left-out-all`}>
      <summary>All {leftOut.count} {leftOut.kind}s left out</summary>
      <ul>{leftOut.places.map((item) => <li key={item.id}>{item.components.join(", ")} at {leftOut.kind} {item.label}</li>)}</ul>
    </details>
  );
}

function HeadlineLine({ label, headline, testId, row, elongation, testCase = false, secondTestCase = false, onChoose }: {
  label: string; headline: Headline; testId: string; row: Row | null; elongation: string | null;
  /** The value's case is one the result marks as a hydrostatic test case (DEL-05-01 REQ-014). */
  testCase?: boolean;
  /** The second value's (`checksPassed`) case is a hydrostatic test case. */
  secondTestCase?: boolean;
  onChoose?: (headline: Extract<Headline, { state: "available" }>) => void;
}) {
  if (headline.state === "unavailable") {
    return (
      <div className="results-headline-item" data-testid={testId} data-state="unavailable">
        <dt>{label}</dt>
        <dd><span className="muted" data-testid={`${testId}-reason`}>{headline.reason}</span>{headline.leftOut ? <LeftOutAll leftOut={headline.leftOut} testId={testId} /> : null}</dd>
      </div>
    );
  }
  const { value, leftOut, checksPassed } = headline;
  const place = value.place.kind === "node" ? `node ${value.place.label}` : `support ${value.place.label}`;
  // In the stored unit by the display rule: the number the summary's cell states.
  const parts = displayQuantityParts(value.value, value.unit);
  const sign = typeof row?.metadata?.sign_convention === "string" && row.metadata.sign_convention ? row.metadata.sign_convention : null;
  return (
    <div className="results-headline-item" data-testid={testId} data-state="available">
      <dt>{label}</dt>
      <dd>
        <strong className="results-headline-value" data-testid={`${testId}-value`}>
          <span className="result-value" title={`Stored value: ${storedValueText(value.value)} ${value.unit} (${value.resultId})`}>
            <span className="result-value-number">{parts.number}</span> {parts.unit}
          </span>
        </strong>{" "}
        <span data-testid={`${testId}-component`}>{value.component}</span>
        {" at "}
        <span data-testid={`${testId}-place`}>{place}</span>
        {value.place.detail ? <small className="muted"> ({value.place.detail})</small> : null}
        {", "}
        <span data-testid={`${testId}-case`}>{value.caseLabel}</span>
        {testCase ? <strong className="results-test-case-mark" data-testid={`${testId}-test-case`}> ({TEST_CASE_LABEL})</strong> : null}
        {elongation ? <small className="muted" data-testid={`${testId}-elongation`}> ({elongation})</small> : null}
        {/* The standing set apart from the prose around it: a line of its own, no punctuation beside a badge. */}
        <span className="results-headline-standing">Standing: <SummaryStandingNote standing={value.standing} testId={`${testId}-standing`} /></span>
        {sign ? <small className="muted" data-testid={`${testId}-sign`}> Sign, as its row states it: {sign}.</small> : null}
        {onChoose ? (
          <>
            {" "}
            <button type="button" className="link-button" data-testid={`${testId}-show`} onClick={() => onChoose(headline)}
              title={`Select ${place} in the model and show this value in its summary`}>
              Show {value.place.kind}
            </button>
          </>
        ) : null}
        {checksPassed ? (
          <>
            <br />
            <ChecksPassedValue
              value={checksPassed.value ? { ...checksPassed.value, caseLabel: `${checksPassed.value.component} at ${checksPassed.value.place.kind} ${checksPassed.value.place.label}, ${checksPassed.value.caseLabel}${secondTestCase ? ` (${TEST_CASE_LABEL})` : ""}` } : null}
              which="largest" testId={`${testId}-checks-passed`} />
          </>
        ) : null}
        {leftOut ? (
          <small className="muted results-headline-left-out" data-testid={`${testId}-left-out`}>
            {" "}{leftOut.text}
            <LeftOutAll leftOut={leftOut} testId={testId} />
          </small>
        ) : null}
      </dd>
    </div>
  );
}

export function ResultsHeadline({ model, result, standing, onSelectNode, onSelectSupport }: ResultsHeadlineProps) {
  // The same derivations, from the same inputs, as the displacement extremes and support load
  // summary panels: a native result's are S's tables.
  const summary = boundSummary(result, model);
  const extremes = useMemo(() => (result && isNativeResult(result)
    ? (summary ? displacementExtremesFromSummary(summary) : buildDisplacementExtremes({ model, result: null, standing }))
    : buildDisplacementExtremes({ model, result: result as MechanicsResult | null, standing })), [model, result, summary, standing]);
  const supports = useMemo(() => (result && isNativeResult(result)
    ? (summary ? summary.header.tables.support_load_summaries as SupportLoadSummaries : buildSupportLoadSummaries({ model, result: null, standing }))
    : buildSupportLoadSummaries({ model, result: result as MechanicsResult | null, standing })), [model, result, summary, standing]);
  // The cases the one line is read over decide the second value too (`headlineAnyPassed`).
  const anyPassed = useMemo(() => headlineAnyPassed(extremes, supports), [extremes, supports]);
  const displacement = useMemo(() => largestDisplacement(extremes, anyPassed), [extremes, anyPassed]);
  const force = useMemo(() => largestSupportLoad(supports, "force", anyPassed), [supports, anyPassed]);
  const moment = useMemo(() => largestSupportLoad(supports, "moment", anyPassed), [supports, anyPassed]);
  const standingLine = useMemo(() => headlineStandingLine(extremes, supports), [extremes, supports]);
  // What each value's own row states of itself is read from that row, and no other.
  const ids = [displacement, force, moment].flatMap((item) => (item.state === "available" ? [item.value.resultId] : []));
  const rows = useRowsById(result, ids);
  const rowOf = (headline: Headline) => (headline.state === "available" ? rows.get(headline.value.resultId) ?? null : null);
  const evidence = (result as MechanicsResult | null)?.contract_evidence ?? null;
  const elongationOf = (headline: Headline) => (headline.state === "available" ? pressureElongationLabel(evidence, caseBasis(headline.value.caseKey)) : null);
  const testCaseOf = (headline: Headline) => headline.state === "available" && testCaseMarkFor(evidence, caseBasis(headline.value.caseKey)) !== null;
  const secondTestCaseOf = (headline: Headline) => headline.state === "available" && headline.checksPassed?.value != null && testCaseMarkFor(evidence, caseBasis(headline.checksPassed.value.caseKey)) !== null;
  if (!result) return null;
  // After the selection, the summary shows the chosen value's own cell, marked only while it holds
  // that row; that cell is brought into view, across and down, once the panel has rendered it (a
  // task later, not an animation frame, so that a window not in front still scrolls). An unmarked
  // cell is never brought into view.
  const reveal = (selector: string) => window.setTimeout(() => {
    const target = document.querySelector(`${selector}[data-focused="true"]`);
    if (!canSurfaceRevealNow(target)) return;
    // Centred down its table's own box and nearest across, clear of the sticky case or node column
    // (its scroll padding); then that box is brought whole into view, so the sticky column headings
    // above the cell are seen with it.
    target.scrollIntoView?.({ block: "center", inline: "nearest" });
    target.closest(".support-load-table-scroll, .displacement-extremes-table-scroll")?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, 50);
  const focusOf = (headline: Extract<Headline, { state: "available" }>): HeadlineFocus => {
    const { caseKey, columnId, which, resultId } = headline.value;
    return { caseKey, column: columnId, which, resultId };
  };
  const chooseNode = onSelectNode ? (headline: Extract<Headline, { state: "available" }>) => {
    const { place, columnId, which } = headline.value;
    onSelectNode(place.id, focusOf(headline));
    reveal(`[data-testid="${CSS.escape(`displacement-extremes-cell-${place.id}-${columnId}-${which}`)}"]`);
  } : undefined;
  const chooseSupport = onSelectSupport ? (headline: Extract<Headline, { state: "available" }>) => {
    const { place, caseKey, columnId } = headline.value;
    onSelectSupport(place.id, focusOf(headline));
    reveal(`[data-testid="${CSS.escape(`support-load-cell-${caseKey}-${columnId}`)}"]`);
  } : undefined;
  return (
    <section className="result-detail-panel results-headline" aria-label="Largest values" data-testid="results-headline">
      <h3>Largest values</h3>
      {standingLine ? <p role="note" data-testid="results-headline-standing-line">{standingLine}</p> : null}
      <dl>
        <HeadlineLine label="Displacement, largest global component" headline={displacement} testId="results-headline-displacement" row={rowOf(displacement)} elongation={elongationOf(displacement)} testCase={testCaseOf(displacement)} secondTestCase={secondTestCaseOf(displacement)} onChoose={chooseNode} />
        <HeadlineLine label="Support force, largest global component" headline={force} testId="results-headline-support-force" row={rowOf(force)} elongation={elongationOf(force)} testCase={testCaseOf(force)} secondTestCase={secondTestCaseOf(force)} onChoose={chooseSupport} />
        <HeadlineLine label="Support moment, largest global component" headline={moment} testId="results-headline-support-moment" row={rowOf(moment)} elongation={elongationOf(moment)} testCase={testCaseOf(moment)} secondTestCase={secondTestCaseOf(moment)} onChoose={chooseSupport} />
      </dl>
      <small className="muted" data-testid="results-headline-basis">{HEADLINE_BASIS_TEXT}</small>
    </section>
  );
}

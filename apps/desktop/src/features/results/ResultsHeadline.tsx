/** The numbers the Results stage opens on (`resultsHeadlineValues.ts`): the largest displacement and the
 * largest support force and moment, each with its value and unit by the report's display rule,
 * its component, where it is and in which case. Choosing one selects its node or support, so the
 * viewport locates it, the displacement extremes or support load summary shows its rows, and the
 * results table can follow it. Where nothing is admitted the line says why. A view only. */

import { useMemo } from "react";
import { canSurfaceRevealNow } from "../workspace/surfaceReveal";
import { boundSummary, isNativeResult, type SessionResult } from "../../services/nativeResult";
import { displacementExtremesFromSummary } from "../../services/resultSummary";
import type { MechanicsResult, PreviewModel } from "../../types";
import { buildDisplacementExtremes } from "./displacementExtremes";
import type { ResultOverlayStanding } from "./numericalHealth";
import { hangerPreloadStanding } from "./hangerPreload";
import { HEADLINE_BASIS_TEXT, largestDisplacement, largestSupportLoad, type Headline } from "./resultsHeadlineValues";
import { ResultValueReadout } from "./resultTableParts";
import { buildSupportLoadSummaries, type SupportLoadSummaries } from "./supportLoadSummary";

export type ResultsHeadlineProps = Readonly<{
  model: PreviewModel;
  result: SessionResult | null;
  /** The reader's numerical standing and the session's numerical health view (the overlays' and
   * the summary panels' input). */
  standing: ResultOverlayStanding | null | undefined;
  onSelectNode?: (nodeId: string) => void;
  /** Selects a support; `focus` names the case row and column of the value chosen, which the
   * support load summary marks. */
  onSelectSupport?: (supportId: string, focus: Readonly<{ caseKey: string; column: string }>) => void;
}>;

function HeadlineLine({ label, headline, testId, onChoose }: { label: string; headline: Headline; testId: string; onChoose?: (headline: Extract<Headline, { state: "available" }>) => void }) {
  if (headline.state === "unavailable") {
    return (
      <div className="results-headline-item" data-testid={testId} data-state="unavailable">
        <dt>{label}</dt>
        <dd><span className="muted" data-testid={`${testId}-reason`}>{headline.reason}</span></dd>
      </div>
    );
  }
  const { value } = headline;
  const place = value.place.kind === "node" ? `node ${value.place.label}` : `support ${value.place.label}`;
  return (
    <div className="results-headline-item" data-testid={testId} data-state="available">
      <dt>{label}</dt>
      <dd>
        <strong className="results-headline-value" data-testid={`${testId}-value`}>
          <ResultValueReadout quantity={{ value: value.value, unit: value.unit, dimension_id: value.dimension }} />
        </strong>{" "}
        <span data-testid={`${testId}-component`}>{value.component}</span>
        {" at "}
        <span data-testid={`${testId}-place`}>{place}</span>
        {value.place.detail ? <small className="muted"> ({value.place.detail})</small> : null}
        {", "}
        <span data-testid={`${testId}-case`}>{value.caseLabel}</span>
        {value.signConvention ? <small className="muted" data-testid={`${testId}-sign`}> Sign, as the rows state it: {value.signConvention}.</small> : null}
        {onChoose ? (
          <>
            {" "}
            <button type="button" className="link-button" data-testid={`${testId}-show`} onClick={() => onChoose(headline)}
              title={`Select ${place} in the model and show its rows`}>
              Show {value.place.kind}
            </button>
          </>
        ) : null}
        {headline.leftOut ? <small className="muted results-headline-left-out" data-testid={`${testId}-left-out`}> {headline.leftOut.text}</small> : null}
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
  const displacement = useMemo(() => largestDisplacement(extremes), [extremes]);
  const force = useMemo(() => largestSupportLoad(supports, "force"), [supports]);
  const moment = useMemo(() => largestSupportLoad(supports, "moment"), [supports]);
  // The solver's warning that a hanger's entered loads are not applied as preload qualifies the
  // support values shown here, so it is shown with them (DEL-07-05 REQ-006).
  const preload = useMemo(() => (result ? hangerPreloadStanding(result as MechanicsResult) : null), [result]);
  if (!result) return null;
  // After the selection, the panel that lists the chosen node's or support's rows is brought into
  // view once the panels have rendered it (a task later, not an animation frame, so that a window
  // not in front still scrolls).
  // The chosen value's own cell is brought into view, across and down, in the summary that lists it.
  const reveal = (selector: string) => window.setTimeout(() => {
    const target = document.querySelector(selector);
    // Nearest across: clear of the summary's sticky case or node column (its scroll padding).
    if (canSurfaceRevealNow(target)) target.scrollIntoView?.({ block: "center", inline: "nearest" });
  }, 50);
  const chooseNode = onSelectNode ? (headline: Extract<Headline, { state: "available" }>) => {
    const { place, columnId, which } = headline.value;
    onSelectNode(place.id);
    reveal(`[data-testid="${CSS.escape(`displacement-extremes-cell-${place.id}-${columnId}-${which}`)}"]`);
  } : undefined;
  const chooseSupport = onSelectSupport ? (headline: Extract<Headline, { state: "available" }>) => {
    const { place, caseKey, columnId } = headline.value;
    onSelectSupport(place.id, { caseKey, column: columnId });
    reveal(`[data-testid="${CSS.escape(`support-load-cell-${caseKey}-${columnId}`)}"]`);
  } : undefined;
  return (
    <section className="result-detail-panel results-headline" aria-label="Largest values" data-testid="results-headline">
      <h3>Largest values</h3>
      <dl>
        <HeadlineLine label="Displacement, largest global component" headline={displacement} testId="results-headline-displacement" onChoose={chooseNode} />
        <HeadlineLine label="Support force, largest global component" headline={force} testId="results-headline-support-force" onChoose={chooseSupport} />
        <HeadlineLine label="Support moment, largest global component" headline={moment} testId="results-headline-support-moment" onChoose={chooseSupport} />
      </dl>
      {preload ? <p className="results-headline-warning" role="note" data-testid="results-headline-hanger-preload">{preload}</p> : null}
      <small className="muted" data-testid="results-headline-basis">{HEADLINE_BASIS_TEXT}</small>
    </section>
  );
}

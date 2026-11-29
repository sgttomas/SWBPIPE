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
  onSelectSupport?: (supportId: string) => void;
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
        {onChoose ? (
          <>
            {" "}
            <button type="button" className="link-button" data-testid={`${testId}-show`} onClick={() => onChoose(headline)}
              title={`Select ${place} in the model and show its rows`}>
              Show {value.place.kind}
            </button>
          </>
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
  const displacement = useMemo(() => largestDisplacement(extremes), [extremes]);
  const force = useMemo(() => largestSupportLoad(supports, "force"), [supports]);
  const moment = useMemo(() => largestSupportLoad(supports, "moment"), [supports]);
  if (!result) return null;
  // After the selection, the panel that lists the chosen node's or support's rows is brought into
  // view once the panels have rendered it (a task later, not an animation frame, so that a window
  // not in front still scrolls).
  const reveal = (selector: string) => window.setTimeout(() => {
    const target = document.querySelector(selector);
    if (canSurfaceRevealNow(target)) target.scrollIntoView?.({ block: "center" });
  }, 50);
  const chooseNode = onSelectNode ? (headline: Extract<Headline, { state: "available" }>) => {
    onSelectNode(headline.value.place.id);
    reveal(`[data-testid="displacement-extremes-row-${CSS.escape(headline.value.place.id)}"]`);
  } : undefined;
  const chooseSupport = onSelectSupport ? (headline: Extract<Headline, { state: "available" }>) => {
    onSelectSupport(headline.value.place.id);
    reveal(`[data-testid="support-load-summary"]`);
  } : undefined;
  return (
    <section className="result-detail-panel results-headline" aria-label="Largest values" data-testid="results-headline">
      <h3>Largest values</h3>
      <dl>
        <HeadlineLine label="Displacement" headline={displacement} testId="results-headline-displacement" onChoose={chooseNode} />
        <HeadlineLine label="Support force" headline={force} testId="results-headline-support-force" onChoose={chooseSupport} />
        <HeadlineLine label="Support moment" headline={moment} testId="results-headline-support-moment" onChoose={chooseSupport} />
      </dl>
      <small className="muted" data-testid="results-headline-basis">{HEADLINE_BASIS_TEXT}</small>
    </section>
  );
}

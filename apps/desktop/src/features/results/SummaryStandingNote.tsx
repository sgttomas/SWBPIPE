/** How a derived summary writes the standing beside a value (REQ-019, `summaryStanding.ts`): its short
 * form in the cell, the whole statement in its title and to a screen reader, and the second value
 * among the cases whose solver checks found no problem where it is given. A view only. */

import { displayQuantityParts } from "../report/reportQuantityDisplay";
import { badgeOf, type NumericalHealthBadge } from "./numericalHealth";
import { CHECKS_PASSED_VALUE_NONE, checksPassedValueName, type SummaryStanding } from "./summaryStanding";

/** The health badge's tone for a standing that is not a pass, as the results table's row badge gives a
 * case's state (`badgeOf`): red for sensitive, quality unresolved, solve failed and a result not
 * numerically eligible; grey for not assessed and an unavailable standing. None for a standing whose
 * solver checks found no problem, or a result that is numerically eligible: those read as plain text. */
export function summaryStandingBadge(standing: SummaryStanding): NumericalHealthBadge | null {
  if (standing.checksPassed) return null;
  if (standing.basis === "case_health") return badgeOf(standing.state ?? "not_assessed");
  return standing.basis === "result_standing" ? "red" : "grey";
}

export function SummaryStandingNote({ standing, testId }: { standing: SummaryStanding; testId?: string }) {
  const badge = summaryStandingBadge(standing);
  return (
    <small className="summary-standing" title={standing.text} data-testid={testId} data-standing-basis={standing.basis} data-checks-passed={standing.checksPassed ? "true" : "false"}>
      <span aria-hidden="true" className={badge ? `numerical-health-badge numerical-health-${badge}` : undefined} data-badge={badge ?? undefined}>{standing.short}</span>
      <span className="visually-hidden">{standing.text}</span>
    </small>
  );
}

type Valued = Readonly<{ value: number; unit: string; resultId: string; caseLabel: string; standing: SummaryStanding }>;

/** The second value, named as that: the value among the cases whose solver checks found no problem,
 * with its case, or that none of them states it. */
export function ChecksPassedValue({ value, which, testId }: { value: Valued | null; which: "max" | "min" | "largest"; testId?: string }) {
  const name = checksPassedValueName(which);
  if (!value) return <small className="summary-checks-passed" data-testid={testId} title={CHECKS_PASSED_VALUE_NONE}>{name}: none</small>;
  const parts = displayQuantityParts(value.value, value.unit);
  return (
    <small className="summary-checks-passed" data-testid={testId}>
      {name}: <span title={`${parts.number} ${parts.unit} (${value.resultId})`}>{parts.number} {parts.unit}</span>, {value.caseLabel}
    </small>
  );
}

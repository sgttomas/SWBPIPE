/** How a derived summary writes the standing beside a value (REQ-019, `summaryStanding.ts`): its short
 * form in the cell, the whole statement in its title and to a screen reader, and the second value
 * among the cases whose solver checks found no problem where it is given. A view only. */

import { displayQuantityParts } from "../report/reportQuantityDisplay";
import { CHECKS_PASSED_VALUE_NONE, checksPassedValueName, type SummaryStanding } from "./summaryStanding";

export function SummaryStandingNote({ standing, testId }: { standing: SummaryStanding; testId?: string }) {
  return (
    <small className="summary-standing" title={standing.text} data-testid={testId} data-standing-basis={standing.basis} data-checks-passed={standing.checksPassed ? "true" : "false"}>
      <span aria-hidden="true">{standing.short}</span><span className="visually-hidden">{standing.text}</span>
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

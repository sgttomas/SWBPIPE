/** The numerical standing a derived summary states beside each value (DEL-07-05 REQ-019): the support
 * load summary, the displacement extremes and the headline values that lead to them.
 *
 * A summary shows a value wherever the row tables show the rows it is taken from, and states beside
 * each governing value the standing that applies to it. This module says which standing that is and
 * words it; it withholds nothing. The viewport's result colours and reaction arrows keep their own
 * test (`overlayMayShowRow`, REQ-016 and REQ-017), which this module does not use.
 *
 * - On the ordinary routes (a health view with row badges) it is the case's own numerical health
 *   state; for a combination the health's own state, which is the worst of its load cases, and "not
 *   assessed" where the health gives none.
 * - On the pressure-source route (a health view without row badges) it is the result's standing,
 *   numerically eligible or not, with the reader's findings: there the per-case health describes the
 *   ordinary solve, not the recovered values.
 * - Where there is no health view (a retained or unsupported route, a missing engine, a findings
 *   mismatch, no standing) the standing is unavailable and the values are historical (REQ-002).
 *
 * Every user-visible phrase the summaries add to the health's own words (`numericalHealthText.ts`)
 * is here. Presentation only: it reads nothing back into standing, admission or an output gate. The
 * native summary (`src-tauri/src/result_summary_tables.rs`, `summary_standing`) forms the same
 * standings, word for word. */

import type { ResultBasisRef } from "../../types";
import type { ResultOverlayStanding } from "./numericalHealth";
import { NUMERICAL_HEALTH_STATE_TEXT, numericalHealthHeadline, type NumericalHealthState } from "./numericalHealthText";

export type SummaryStandingBasis = "case_health" | "result_standing" | "unavailable";

/** The standing stated beside a summary value. */
export type SummaryStanding = Readonly<{
  /** `case_health`: the case's numerical health (ordinary routes); `result_standing`: the result's
   * standing (pressure-source route); `unavailable`: no health view, the values are historical. */
  basis: SummaryStandingBasis;
  /** The case's state on the ordinary routes ("not assessed" where the health gives none); null
   * otherwise. */
  state: NumericalHealthState | null;
  /** Whether the value is one of a case whose solver checks found no problem: the case's state on the
   * ordinary routes, the result being numerically eligible on the pressure-source route, never where
   * the standing is unavailable. The second value is taken over these. */
  checksPassed: boolean;
  /** The standing in words, as the panel's lines, its titles and the CSV state it. */
  text: string;
  /** Its short form, written beside a value in a table cell (the cell's title gives `text`). */
  short: string;
}>;

/** A combination the health gives no state (a withheld combination, or one with none). */
export const SUMMARY_COMBINATION_NOT_ASSESSED = `${numericalHealthHeadline("not_assessed")} (the numerical health gives this combination no state)`;
/** No health view: the standing is unavailable and the values are historical (REQ-002). */
export const SUMMARY_STANDING_UNAVAILABLE =
  "Numerical standing unavailable: no numerical health is available for this result, so its values are historical.";
/** The pressure-source route, numerically eligible. */
export const SUMMARY_RESULT_ELIGIBLE =
  "Result standing: numerically eligible; the values are the producer's recovery, which passed its own checks.";
/** The pressure-source route, not numerically eligible, with the reader's findings. */
export function summaryResultNotEligibleText(findings: readonly string[]): string {
  return `Result standing: not numerically eligible (${findings.length > 0 ? findings.join(", ") : "no finding stated"}).`;
}

const PASSED = NUMERICAL_HEALTH_STATE_TEXT.checks_passed;
/** The short forms of the standings that are not a case's own state. */
export const SUMMARY_COMBINATION_NOT_ASSESSED_SHORT = `${NUMERICAL_HEALTH_STATE_TEXT.not_assessed} (no state given)`;
export const SUMMARY_STANDING_UNAVAILABLE_SHORT = "standing unavailable; historical";
export const SUMMARY_RESULT_ELIGIBLE_SHORT = "result numerically eligible";
export const SUMMARY_RESULT_NOT_ELIGIBLE_SHORT = "result not numerically eligible";

/** The name of the second value: the largest (or smallest) value among the cases whose solver checks
 * found no problem. */
export function checksPassedValueName(which: "max" | "min" | "largest"): string {
  return `${which === "min" ? "Smallest" : "Largest"} among cases with "${PASSED}"`;
}
/** Where the governing value's own case is one whose solver checks found no problem: no second value
 * is needed. */
export function checksPassedNotNeededText(which: "max" | "min"): string {
  return `not needed: the ${which === "max" ? "maximum" : "minimum"} is of a case with "${PASSED}"`;
}
/** Where no case of the table is one whose solver checks found no problem (its one line says so). */
export const CHECKS_PASSED_NO_CASE = `not given: no case here has "${PASSED}"`;
/** Where such cases exist but none of them states this value. */
export const CHECKS_PASSED_VALUE_NONE = `none among cases with "${PASSED}"`;
/** One line where no case of a summary is one whose solver checks found no problem. */
export const SUMMARY_NO_CASE_PASSED =
  `No case here has "${PASSED}": each value is shown with its case's numerical health, and there is no value among such cases to give beside it.`;
/** One line where some, not all, cases of a summary are not ones whose solver checks found no problem. */
export function summarySomeCasesNotPassedText(notPassed: number, total: number): string {
  return `${notPassed} of ${total} case${total === 1 ? "" : "s"} here ${notPassed === 1 ? "does" : "do"} not have "${PASSED}": each value is shown with its case's numerical health, and where such a case governs a value, the value among cases with "${PASSED}" is given beside it.`;
}

function freeze(basis: SummaryStandingBasis, state: NumericalHealthState | null, checksPassed: boolean, text: string, short: string): SummaryStanding {
  return Object.freeze({ basis, state, checksPassed, text, short });
}
const ofState = (state: NumericalHealthState) => freeze("case_health", state, state === "checks_passed", numericalHealthHeadline(state), NUMERICAL_HEALTH_STATE_TEXT[state]);

/** The standing that applies to a summary value of the case or combination `basis`. */
export function summaryStanding(standing: ResultOverlayStanding | null | undefined, basis: ResultBasisRef | null | undefined): SummaryStanding {
  const health = standing?.health;
  if (!standing || !health) return freeze("unavailable", null, false, SUMMARY_STANDING_UNAVAILABLE, SUMMARY_STANDING_UNAVAILABLE_SHORT);
  if (!health.rowBadges) {
    return standing.eligible
      ? freeze("result_standing", null, true, SUMMARY_RESULT_ELIGIBLE, SUMMARY_RESULT_ELIGIBLE_SHORT)
      : freeze("result_standing", null, false, summaryResultNotEligibleText(health.findings), SUMMARY_RESULT_NOT_ELIGIBLE_SHORT);
  }
  if (basis?.ref_type === "combination") {
    const state = health.combinationState(basis.ref_id)?.state ?? null;
    return state ? ofState(state) : freeze("case_health", "not_assessed", false, SUMMARY_COMBINATION_NOT_ASSESSED, SUMMARY_COMBINATION_NOT_ASSESSED_SHORT);
  }
  return ofState((basis?.ref_type === "load_case" ? health.caseState(basis.ref_id) : null) ?? "not_assessed");
}

/** The one line above a summary table, from the standings of the cases in it: null where every case
 * is one whose solver checks found no problem (or there is none). */
export function summaryStandingLine(standings: readonly SummaryStanding[]): string | null {
  if (standings.length === 0) return null;
  const unavailable = standings.find((item) => item.basis === "unavailable");
  if (unavailable) return unavailable.text;
  const notPassed = standings.filter((item) => !item.checksPassed);
  if (notPassed.length === 0) return null;
  // The pressure-source route: one standing for the whole result.
  if (notPassed[0].basis === "result_standing") return `${notPassed[0].text} Every value here carries this standing.`;
  return notPassed.length === standings.length ? SUMMARY_NO_CASE_PASSED : summarySomeCasesNotPassedText(notPassed.length, standings.length);
}

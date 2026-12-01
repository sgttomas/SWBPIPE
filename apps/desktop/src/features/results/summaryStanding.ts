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
 *   ordinary solve, not the recovered values. That a value is the producer's recovery is said only of
 *   a load case the health view holds as recovered (`caseRecovered`, the method the result records
 *   for it); an ordinary companion of a mixed run, and a combination, are stated with the result's
 *   standing alone, as the health view says nothing of their recovery.
 * - On an ordinary route, a case's state is the one the health view states for it (`statedCase`,
 *   REQ-023): where the reader finds against the result what its cases' own states and records do not
 *   account for (the health view's `wholeResult`, such as `NUMERICAL_AGGREGATE_CONTRADICTION`), it is
 *   the result's standing with the reader's findings for every value, in the pressure-source route's
 *   words; where the reader does not find a case's own record eligible, it is that case's "not
 *   numerically eligible" with the record's finding. So nothing reads as a pass the reader does not
 *   find.
 * - Where there is no health view (a retained or unsupported route, a missing engine, a findings
 *   mismatch, no standing) the standing is unavailable and the values are historical (REQ-002).
 *
 * The one place that decides what a summary says, for the screen and the CSV alike: the standing
 * beside a value (`summaryStanding`), the line above a summary (`summaryStandingLine`, and for a
 * standing that covers the whole result `resultStandingLine`), and whether a second value is given
 * beside a governing value and, where it is not, why (`secondValue`). "The cases" are the cases that
 * can enter that summary's extremes (not range envelopes or unsigned or bounded combinations).
 *
 * Every user-visible phrase the summaries add to the health's own words (`numericalHealthText.ts`)
 * is here. Presentation only: it reads nothing back into standing, admission or an output gate. The
 * native summary (`src-tauri/src/result_summary_tables.rs`, `summary_standing`) forms the same
 * standings, word for word. */

import type { ResultBasisRef } from "../../types";
import type { ResultOverlayStanding, StatedCase } from "./numericalHealth";
import { NUMERICAL_HEALTH_STATE_TEXT, findingsText, numericalHealthHeadline, type NumericalHealthState, type StatedHealthState } from "./numericalHealthText";

export type SummaryStandingBasis = "case_health" | "result_standing" | "unavailable";

/** The standing stated beside a summary value. */
export type SummaryStanding = Readonly<{
  /** `case_health`: the case's numerical health (ordinary routes); `result_standing`: the result's
   * standing (pressure-source route); `unavailable`: no health view, the values are historical. */
  basis: SummaryStandingBasis;
  /** The case's stated state on the ordinary routes ("not assessed" where the health gives none;
   * "not_eligible" where the reader does not find its record eligible); null otherwise. */
  state: StatedHealthState | null;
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
/** The pressure-source route, numerically eligible, for a load case whose values the health view holds
 * as the producer's recovery. */
export const SUMMARY_RESULT_ELIGIBLE =
  "Result standing: numerically eligible; the values are the producer's recovery, which passed its own checks.";
/** The pressure-source route, numerically eligible, for a case the health view does not hold as
 * recovered: an ordinary companion of a mixed run, or a combination. */
export const SUMMARY_RESULT_ELIGIBLE_NOT_RECOVERED = "Result standing: numerically eligible.";
/** The result's standing, not numerically eligible, with the reader's findings: the pressure-source
 * route's, and an ordinary route's where the reader's finding is of the whole result (REQ-023). */
export function summaryResultNotEligibleText(findings: readonly string[]): string {
  return `Result standing: not numerically eligible (${findingsText(findings)}).`;
}
/** A case whose own record the reader does not find eligible (REQ-023). */
export function caseRecordNotEligibleText(findings: readonly string[]): string {
  return `Numerical standing: this case's record is not numerically eligible (${findingsText(findings)}).`;
}

const PASSED = NUMERICAL_HEALTH_STATE_TEXT.checks_passed;
/** The short forms of the standings that are not a case's own state. */
export const SUMMARY_COMBINATION_NOT_ASSESSED_SHORT = `${NUMERICAL_HEALTH_STATE_TEXT.not_assessed} (no state given)`;
export const SUMMARY_STANDING_UNAVAILABLE_SHORT = "standing unavailable; historical";
export const SUMMARY_RESULT_ELIGIBLE_SHORT = "result numerically eligible";
export const SUMMARY_RESULT_NOT_ELIGIBLE_SHORT = "result not numerically eligible";
export const SUMMARY_RECORD_NOT_ELIGIBLE_SHORT = "record not numerically eligible";

/** The name of the second value: the largest (or smallest) value among the cases whose solver checks
 * found no problem. */
export function checksPassedValueName(which: "max" | "min" | "largest"): string {
  return `${which === "min" ? "Smallest" : "Largest"} among cases with "${PASSED}"`;
}
/** Where the governing value's own case is one whose solver checks found no problem: no second value
 * is needed. */
export function checksPassedNotNeededText(which: "max" | "min" | "largest"): string {
  return `not needed: the ${which === "max" ? "maximum" : which === "min" ? "minimum" : "largest"} is of a case with "${PASSED}"`;
}
/** Where no case of the table is one whose solver checks found no problem (its one line says so). */
export const CHECKS_PASSED_NO_CASE = `not given: no case here has "${PASSED}"`;
/** Where such cases exist but none of them states this value. */
export const CHECKS_PASSED_VALUE_NONE = `none among cases with "${PASSED}"`;
/** Where every value carries the result's standing (the pressure-source route, or a finding of the
 * whole result: REQ-019, REQ-023): no case's own state is stated, so there is no second value. */
export const CHECKS_PASSED_RESULT_STANDING = "not given: each value here carries the result's standing";
/** Where the standing is unavailable: no case's state is known. */
export const CHECKS_PASSED_STANDING_UNAVAILABLE = "not given: the numerical standing is unavailable";
/** One line where no case of a summary is one whose solver checks found no problem. */
export const SUMMARY_NO_CASE_PASSED =
  `No case here has "${PASSED}": each value is shown with its case's numerical health, and there is no value among such cases to give beside it.`;
/** One line where some, not all, cases of a summary are not ones whose solver checks found no problem. */
export function summarySomeCasesNotPassedText(notPassed: number, total: number): string {
  return `${notPassed} of ${total} case${total === 1 ? "" : "s"} here ${notPassed === 1 ? "does" : "do"} not have "${PASSED}": each value is shown with its case's numerical health, and where such a case governs a value, the value among cases with "${PASSED}" is given beside it.`;
}

function freeze(basis: SummaryStandingBasis, state: StatedHealthState | null, checksPassed: boolean, text: string, short: string): SummaryStanding {
  return Object.freeze({ basis, state, checksPassed, text, short });
}
const ofState = (state: NumericalHealthState) => freeze("case_health", state, state === "checks_passed", numericalHealthHeadline(state), NUMERICAL_HEALTH_STATE_TEXT[state]);

/** The standing that applies to a summary value of the case or combination `basis`. */
export function summaryStanding(standing: ResultOverlayStanding | null | undefined, basis: ResultBasisRef | null | undefined): SummaryStanding {
  const health = standing?.health;
  if (!standing || !health) return freeze("unavailable", null, false, SUMMARY_STANDING_UNAVAILABLE, SUMMARY_STANDING_UNAVAILABLE_SHORT);
  const notEligible = () => freeze("result_standing", null, false, summaryResultNotEligibleText(health.findings), SUMMARY_RESULT_NOT_ELIGIBLE_SHORT);
  if (!health.rowBadges) {
    if (!standing.eligible) return notEligible();
    const recovered = basis?.ref_type === "load_case" && health.caseRecovered(basis.ref_id);
    return freeze("result_standing", null, true, recovered ? SUMMARY_RESULT_ELIGIBLE : SUMMARY_RESULT_ELIGIBLE_NOT_RECOVERED, SUMMARY_RESULT_ELIGIBLE_SHORT);
  }
  // REQ-023: a finding of the whole result is why the result is not eligible; every value carries it.
  if (health.wholeResult) return freeze("result_standing", null, false, summaryResultNotEligibleText(health.resultFindings), SUMMARY_RESULT_NOT_ELIGIBLE_SHORT);
  const stated = health.statedCase(basis);
  if (!stated) {
    return basis?.ref_type === "combination"
      ? freeze("case_health", "not_assessed", false, SUMMARY_COMBINATION_NOT_ASSESSED, SUMMARY_COMBINATION_NOT_ASSESSED_SHORT)
      : ofState("not_assessed");
  }
  // REQ-023: the reader does not find the case's own record (a combination: one of its load cases') eligible.
  if (stated.notEligible) return freeze("case_health", "not_eligible", false, caseRecordNotEligibleText(stated.findings), SUMMARY_RECORD_NOT_ELIGIBLE_SHORT);
  return ofState(stated.state);
}

/** The line a standing that covers the whole result gives (no health view; the result's standing not
 * numerically eligible); null for a case's own state and for an eligible result's standing. */
function wholeResultLine(standing: SummaryStanding): string | null {
  if (standing.basis === "unavailable") return standing.text;
  if (standing.basis === "result_standing" && !standing.checksPassed) return `${standing.text} Every value here carries this standing.`;
  return null;
}

/** The one line above a summary table, from the standings of the cases that can enter its extremes:
 * null where every such case is one whose solver checks found no problem (or there is none). */
export function summaryStandingLine(standings: readonly SummaryStanding[]): string | null {
  if (standings.length === 0) return null;
  const whole = standings.map(wholeResultLine).find((line) => line !== null);
  if (whole) return whole;
  const notPassed = standings.filter((item) => !item.checksPassed);
  if (notPassed.length === 0) return null;
  return notPassed.length === standings.length ? SUMMARY_NO_CASE_PASSED : summarySomeCasesNotPassedText(notPassed.length, standings.length);
}

/** The line of a standing that covers the whole result, read from the result alone (Key results'
 * line beside the health's own headline): the standing unavailable, or the result's standing not
 * numerically eligible; null where each value carries its own case's state, or the result is eligible. */
export function resultStandingLine(standing: ResultOverlayStanding | null | undefined): string | null {
  return wholeResultLine(summaryStanding(standing, null));
}

/** Why a second value is given beside a governing value, or is not. */
export type SecondValueReason =
  /** The governing case is not one whose solver checks found no problem, some case is, and the value
   * among those cases is `value`. */
  | "given"
  /** As `given`, but none of those cases states this quantity. */
  | "none"
  /** The governing case is one whose solver checks found no problem. */
  | "not_needed"
  /** No case of the summary is one whose solver checks found no problem. */
  | "no_case"
  /** Every value carries the result's standing: no case's own state is stated. */
  | "result_standing"
  /** The standing is unavailable. */
  | "unavailable";

export type SecondValue<T> = Readonly<{
  reason: SecondValueReason;
  /** The value among the cases whose solver checks found no problem (`given` only). */
  value: T | null;
  /** Whether the screen gives it beside the governing value (`given` and `none`). */
  shown: boolean;
  /** Its words where no value is given, as the CSV states them (`none`: that none of those cases
   * states it; else why none is given); null for `given`. */
  text: string | null;
}>;

/**
 * Whether a second value is given beside a governing value, and, where it is not, why: the one rule the
 * panels, the headline and the CSVs read. `governing` is the governing value's standing; `passed` the
 * value among the cases whose solver checks found no problem (null where none states it); `anyPassed`
 * whether any case that can enter the summary's extremes is one whose solver checks found no problem.
 */
export function secondValue<T>(governing: SummaryStanding, passed: T | null | undefined, anyPassed: boolean, which: "max" | "min" | "largest"): SecondValue<T> {
  const not = (reason: SecondValueReason, text: string): SecondValue<T> => Object.freeze({ reason, value: null, shown: false, text });
  if (governing.basis === "unavailable") return not("unavailable", CHECKS_PASSED_STANDING_UNAVAILABLE);
  if (governing.basis === "result_standing") return not("result_standing", CHECKS_PASSED_RESULT_STANDING);
  if (governing.checksPassed) return not("not_needed", checksPassedNotNeededText(which));
  if (!anyPassed) return not("no_case", CHECKS_PASSED_NO_CASE);
  return passed
    ? Object.freeze({ reason: "given", value: passed, shown: true, text: null })
    : Object.freeze({ reason: "none", value: null, shown: true, text: CHECKS_PASSED_VALUE_NONE });
}

/** Whether any of `standings` is one whose solver checks found no problem. */
export function anyChecksPassed(standings: readonly SummaryStanding[]): boolean {
  return standings.some((item) => item.checksPassed);
}

/** A results-table row's Numerical health cell in its CSV export: the case's stated state (REQ-023),
 * but nothing where the row carries another standing: a case stated "not numerically eligible"
 * (`rowStandingCell` states it), or Key results' mark (`supportStateRowStandings`) that is not the
 * case's own stated headline; there the row's Standing cell states what applies, and no column of the
 * export states the case's own state beside it. The browser export and the native stream both read it. */
export function rowHealthCell(stated: StatedCase | null, mark: string | undefined): string {
  if (!stated || stated.notEligible) return "";
  if (mark && mark !== stated.headline) return "";
  return stated.words;
}

/** A results-table row's Standing cell in its CSV export: Key results' mark where the row has one, else
 * the standing of a case stated "not numerically eligible" (REQ-023), the result's or the case record's,
 * else nothing. The browser export and the native stream both read it. */
export function rowStandingCell(stated: StatedCase | null, mark: string | undefined): string {
  if (mark) return mark;
  if (!stated?.notEligible) return "";
  return stated.notEligible === "result" ? summaryResultNotEligibleText(stated.findings) : caseRecordNotEligibleText(stated.findings);
}

/** The words a results-table row shows beside its health badge for its standing (Key results' support
 * state rows): none where the badge already says it (the row's own stated headline, for a case not
 * stated as passed), else the words. */
export function rowStandingWords(words: string | undefined, stated: StatedCase | null): string | null {
  if (!words) return null;
  return stated !== null && !stated.passed && words === stated.headline ? null : words;
}

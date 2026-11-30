/** The headline numbers the Results stage opens on (DEL-07-05 REQ-019, REQ-021; DEL-07-06
 * interface criterion 4): the largest displacement and the largest support force and moment, each
 * with its value, unit, place and case.
 *
 * Read from the derivations the summary panels already show, under their rule (REQ-019), and
 * forming no value: the displacement extremes (`displacementExtremes.ts`, every solved case
 * chosen, every node) and the support load summaries (`supportLoadSummary.ts`). Each headline is
 * the extreme of largest magnitude among those derivations' own maxima and minima of the global
 * components (ux, uy, uz; Fx, Fy, Fz; Mx, My, Mz), compared only within one stored unit. So the
 * derivations' rules hold: a range envelope and an unsigned or bounded combination never enter; an
 * emitted magnitude row (|F|, a displacement magnitude) is not a component and is not compared.
 * Ties keep the first in the derivation's order (model order of nodes or supports, then component
 * order, the maximum before the minimum). Each headline states its case's numerical standing; where
 * that case is not one whose solver checks found no problem and some case is, the headline also
 * gives the largest among those cases' values (the derivations' `checksPassed` extremes), named as
 * that. A headline is a maximum of emitted values, not a check: it marks no limit and qualifies
 * nothing. Where nothing can be compared, the headline states why. */

import {
  DISPLACEMENT_COMPONENTS,
  FILTER_ALL,
  displacementExtremesView,
  type DisplacementComponentId,
  type DisplacementExtremes
} from "./displacementExtremes";
import { SUPPORT_LOAD_COLUMNS, type SupportLoadColumnId, type SupportLoadSummaries } from "./supportLoadSummary";
import { anyChecksPassed, secondValue, summaryStandingLine, type SummaryStanding } from "./summaryStanding";

export type HeadlinePlace = Readonly<{ kind: "node" | "support"; id: string; label: string; nodeId: string; detail: string | null }>;

export type HeadlineValue = Readonly<{
  value: number;
  unit: string;
  /** The display-units dimension of the value. */
  dimension: "displacement" | "force" | "moment";
  /** The component's label (ux, Fx, ...), and its column in the summary table with the extreme it is. */
  component: string;
  columnId: string;
  which: "max" | "min";
  /** The id of the row the value is: what that row states of itself (its sign convention, and for
   * a combination that it is a difference or sum of solved states) is read from that row alone. */
  resultId: string;
  caseKey: string;
  caseLabel: string;
  place: HeadlinePlace;
  /** The numerical standing of the value's case (REQ-019). */
  standing: SummaryStanding;
}>;

/** Beside a value whose case is not one whose solver checks found no problem, where some case of the
 * derivation is: the largest among those cases' values (`value`), or none where none of them
 * states this quantity in one comparable unit (`value` null). */
export type HeadlineChecksPassed = Readonly<{ value: HeadlineValue | null }>;

/** A node or support left out, by its label, with the components left out there. */
export type HeadlineLeftOutPlace = Readonly<{ id: string; label: string; components: readonly string[] }>;

/** Nodes or supports whose admitted values of a compared component are stored in different units
 * across cases: their extremes derivation forms no extreme for it (its "Units differ" note), so they
 * are left out of the comparison, and the headline counts and names them and says why. `units`
 * lists the stated units, with `NO_STATED_UNIT` for a value whose unit is empty. `places` is every
 * place left out, in the derivation's order; `text` names the first `LEFT_OUT_NAMED` of them. */
export type HeadlineLeftOut = Readonly<{ count: number; kind: "node" | "support"; components: readonly string[]; units: readonly string[]; places: readonly HeadlineLeftOutPlace[]; text: string }>;

/** How a value with an empty unit is named among the units that differ. */
export const NO_STATED_UNIT = "no stated unit";
/** The places a left-out line names before "and k more" (the line stays within one or two lines). */
export const LEFT_OUT_NAMED = 3;

export type Headline = Readonly<
  | { state: "available"; value: HeadlineValue; leftOut: HeadlineLeftOut | null; checksPassed: HeadlineChecksPassed | null }
  | { state: "unavailable"; reason: string; leftOut?: HeadlineLeftOut }
>;

export const HEADLINE_BASIS_TEXT =
  "The largest magnitudes among the emitted global components (each a component, not the resultant) of the solved cases, each with the numerical standing that applies to it; range envelopes and unsigned or bounded combinations are left out. A maximum of values, not a check: no limit is applied.";

const TRANSLATIONS: readonly DisplacementComponentId[] = ["ux", "uy", "uz"];

type Candidate = { value: number; unit: string; resultId: string; caseKey: string; caseLabel: string; component: string; columnId: string; which: "max" | "min"; place: HeadlinePlace; standing: SummaryStanding };
/** The candidates, the candidates among the cases whose solver checks found no problem (`passed`),
 * whether any case the headline values are taken from is one (`anyPassed`, `headlineAnyPassed`), and
 * each place left out because a compared component's units differ across cases (in the derivation's
 * order: a Map keeps insertion order). */
type Collected = { candidates: Candidate[]; passed: Candidate[]; anyPassed: boolean; leftOut: Map<string, { label: string; units: Set<string>; components: string[] }> };
type ExtremeLike = { value: number; unit: string; resultId: string; caseKey: string; caseLabel: string; standing: SummaryStanding };

/** A derivation's extreme as a candidate, and the one among the cases whose solver checks found no
 * problem: the extreme itself where its case is one, else the derivation's `checksPassed` extreme. */
function collect(collected: Collected, extreme: { max: ExtremeLike | null; min: ExtremeLike | null; checksPassed: { max: ExtremeLike | null; min: ExtremeLike | null } | null } | undefined, at: Omit<Candidate, "which" | keyof ExtremeLike>) {
  for (const which of ["max", "min"] as const) {
    const value = extreme?.[which] ?? null;
    if (!value) continue;
    const of = (item: ExtremeLike): Candidate => ({ value: item.value, unit: item.unit, resultId: item.resultId, caseKey: item.caseKey, caseLabel: item.caseLabel, standing: item.standing, ...at, which });
    collected.candidates.push(of(value));
    const passed = value.standing.checksPassed ? value : extreme?.checksPassed?.[which] ?? null;
    if (passed) collected.passed.push(of(passed));
  }
}

/** The first candidate of largest magnitude. */
function best(candidates: readonly Candidate[]): Candidate {
  let found = candidates[0];
  for (const item of candidates) if (Math.abs(item.value) > Math.abs(found.value)) found = item;
  return found;
}

function leaveOut(collected: Collected, place: HeadlinePlace, component: string, note: string) {
  const entry = collected.leftOut.get(place.id) ?? { label: place.label, units: new Set<string>(), components: [] };
  noteUnits(note).forEach((unit) => entry.units.add(unit));
  if (!entry.components.includes(component)) entry.components.push(component);
  collected.leftOut.set(place.id, entry);
}

/** A unit as it is named in a list: an empty unit is `NO_STATED_UNIT`. */
const unitName = (unit: string) => unit || NO_STATED_UNIT;

function unitsDifferText(what: string, units: readonly string[]): string {
  return `The ${what} are stated in different units (${units.map(unitName).join(", ")}), so no largest is formed; the tables list each.`;
}

const plural = (count: number, word: string) => `${count} ${word}${count === 1 ? "" : "s"}`;

/** The units a derivation's "Units differ (a, b); ..." note names; an empty unit (a value that
 * states none) is named `NO_STATED_UNIT`, never dropped. */
function noteUnits(note: string): string[] {
  const match = /\(([^)]*)\)/.exec(note);
  return match ? match[1].split(",").map((unit) => unit.trim() || NO_STATED_UNIT) : [];
}

const SUMMARY_TABLE: Readonly<Record<"node" | "support", string>> = {
  node: "each is listed with its note in the Displacement Extremes table",
  support: "each is listed with its note under Maximum and Minimum in that support's Support Load Summary"
};

function leftOutOf(collected: Collected, kind: "node" | "support", what: string): HeadlineLeftOut | null {
  if (collected.leftOut.size === 0) return null;
  const entries = [...collected.leftOut.entries()];
  const stated = [...new Set(entries.flatMap(([, entry]) => [...entry.units]))].filter((unit) => unit !== NO_STATED_UNIT).sort();
  const unstated = entries.some(([, entry]) => entry.units.has(NO_STATED_UNIT));
  const units = unstated ? [...stated, NO_STATED_UNIT] : stated;
  const components = [...new Set(entries.flatMap(([, entry]) => entry.components))].sort();
  const places = entries.map(([id, entry]) => Object.freeze({ id, label: entry.label, components: Object.freeze([...entry.components]) }));
  const count = places.length;
  const named = places.slice(0, LEFT_OUT_NAMED).map((place) => `${place.components.join(", ")} at ${kind} ${place.label}`);
  const more = count - named.length;
  const list = more > 0 ? `${named.join("; ")}; and ${more} more ${kind}${more === 1 ? "" : "s"}` : named.join("; ");
  const why = unstated
    ? `whose ${what} are stored with a unit in some cases and none in others (${units.join(", ")}): a value with no stated unit is not comparable with one that has a unit`
    : `whose ${what} are stored in different units across cases (${units.join(", ")})`;
  return Object.freeze({
    count, kind, components: Object.freeze(components), units: Object.freeze(units), places: Object.freeze(places),
    text: `Not compared, at ${plural(count, kind)}: ${list}, ${why}, so no extreme is formed there; ${SUMMARY_TABLE[kind]}.`
  });
}

/** The first candidate of largest magnitude, or why none is formed. A place left out is never
 * silent: it is counted beside the value, or, where every place with values was left out, it is the
 * reason. */
function largest(collected: Collected, kind: "node" | "support", what: string, dimension: HeadlineValue["dimension"]): Headline | null {
  const { candidates } = collected;
  const leftOut = leftOutOf(collected, kind, what);
  if (candidates.length === 0) {
    return leftOut ? Object.freeze({ state: "unavailable", reason: `No largest is formed: ${leftOut.text}`, leftOut }) : null;
  }
  const units = [...new Set(candidates.map((item) => item.unit))].sort();
  // An empty unit is no stated unit: there is none to compare within, and no bare number is a headline.
  if (units.length === 1 && units[0] === "") {
    return Object.freeze({ state: "unavailable", reason: `No largest is formed: the ${what} state no unit, so there is no stated unit to compare within; the tables list each.${leftOut ? ` Also: ${leftOut.text}` : ""}` });
  }
  if (units.length > 1) {
    return Object.freeze({ state: "unavailable", reason: `${unitsDifferText(what, units)}${leftOut ? ` Also: ${leftOut.text}` : ""}`, ...(leftOut ? { leftOut } : {}) });
  }
  const value = Object.freeze({ ...best(candidates), dimension });
  // The second value, by the one rule (`secondValue`): only beside a value whose case's solver checks
  // found something or did not assess it, and only where some case the headline values are taken from
  // is one whose checks found no problem. The candidates among those cases share the one unit (each
  // is one of its extreme's own listed values).
  const second = secondValue(value.standing, collected.passed.length > 0 ? Object.freeze({ ...best(collected.passed), dimension }) : null, collected.anyPassed, "largest");
  const checksPassed = second.shown ? Object.freeze({ value: second.value }) : null;
  return Object.freeze({ state: "available", value, leftOut, checksPassed });
}

/** Why no case could enter: every case a range envelope or unsigned combination, or else none states
 * the rows. */
function noCaseReason(cases: readonly { envelope: boolean }[], none: string): string {
  if (cases.length > 0 && cases.every((item) => item.envelope)) {
    return "No solved case: the cases are range envelopes or unsigned or bounded combinations, which are not one solved state.";
  }
  return none;
}

/** The largest translation component of any node over every solved case. `anyPassed`: whether any
 * case the headline values are taken from is one whose solver checks found no problem
 * (`headlineAnyPassed`; by default, over this derivation's own solved cases). */
export function largestDisplacement(data: DisplacementExtremes, anyPassed?: boolean): Headline {
  if (data.state === "unavailable") return Object.freeze({ state: "unavailable", reason: data.reason ?? "No displacement rows." });
  const view = displacementExtremesView(data, { caseKeys: null, filter: FILTER_ALL, sort: "model" });
  if (view.chosenCases.length === 0) return Object.freeze({ state: "unavailable", reason: noCaseReason(data.cases, "No solved case states these rows.") });
  const labels = new Map(DISPLACEMENT_COMPONENTS.map((item) => [item.id, item.label] as const));
  const collected: Collected = { candidates: [], passed: [], anyPassed: anyPassed ?? anyChecksPassed(view.chosenCases.map((item) => item.standing)), leftOut: new Map() };
  for (const row of view.rows) {
    const supports = row.supports.map((item) => `${item.label}: ${item.kindText}`).join("; ");
    const place: HeadlinePlace = Object.freeze({ kind: "node", id: row.nodeId, label: row.label, nodeId: row.nodeId, detail: supports || null });
    for (const component of TRANSLATIONS) {
      const extreme = row.extremes[component];
      if (extreme.note) leaveOut(collected, place, labels.get(component) ?? component, extreme.note);
      collect(collected, extreme, { component: labels.get(component) ?? component, columnId: component, place });
    }
  }
  return largest(collected, "node", "translations", "displacement")
    ?? Object.freeze({ state: "unavailable", reason: "No node has a translation row of a solved case in the global frame." });
}

const FORCE_COLUMNS: readonly SupportLoadColumnId[] = ["Fx", "Fy", "Fz"];
const MOMENT_COLUMNS: readonly SupportLoadColumnId[] = ["Mx", "My", "Mz"];

/** The largest support reaction component of `group` over every support and solved case.
 * `anyPassed` as `largestDisplacement`'s (by default, over this derivation's own solved cases). */
export function largestSupportLoad(summaries: SupportLoadSummaries, group: "force" | "moment", anyPassed?: boolean): Headline {
  if (summaries.state === "unavailable") return Object.freeze({ state: "unavailable", reason: summaries.reason ?? "No support rows." });
  const columns = group === "force" ? FORCE_COLUMNS : MOMENT_COLUMNS;
  const labels = new Map(SUPPORT_LOAD_COLUMNS.map((item) => [item.id, item.label] as const));
  const own = (summaries.supports[0]?.rows ?? []).filter((row) => !row.case.envelope).map((row) => row.standing);
  const collected: Collected = { candidates: [], passed: [], anyPassed: anyPassed ?? anyChecksPassed(own), leftOut: new Map() };
  let rowsInExtremes = 0;
  for (const summary of summaries.supports) {
    rowsInExtremes += summary.extremeRowCount;
    const place: HeadlinePlace = Object.freeze({ kind: "support", id: summary.supportId, label: summary.label, nodeId: summary.nodeId, detail: summary.equipment ? summary.equipment.equipmentReference : null });
    for (const column of columns) {
      const extreme = summary.extremes.find((item) => item.column === column);
      if (extreme?.note) leaveOut(collected, place, labels.get(column) ?? column, extreme.note);
      collect(collected, extreme, { component: labels.get(column) ?? column, columnId: column, place });
    }
  }
  const what = group === "force" ? "support forces" : "support moments";
  const found = largest(collected, "support", what, group);
  if (found) return found;
  if (rowsInExtremes === 0) {
    // As for the displacement: every case an envelope or unsigned sum, or no rows.
    return Object.freeze({ state: "unavailable", reason: noCaseReason(summaries.cases, "No support has a reaction row of a solved case in the global frame.") });
  }
  return Object.freeze({ state: "unavailable", reason: `No support states a global ${group} component for a solved case.` });
}

/** The headline's one standing line (`summaryStandingLine`), over the solved cases the headline
 * values are taken from (the displacement extremes' and the support load summaries' cases that are
 * not range envelopes or unsigned combinations), each case once; null where each is one whose
 * solver checks found no problem. */
export function headlineStandingLine(data: DisplacementExtremes, summaries: SupportLoadSummaries): string | null {
  return summaryStandingLine(headlineStandings(data, summaries));
}

/** Whether any case the headline values are taken from is one whose solver checks found no problem:
 * the cases its line is read over, so that a value beside which the line promises a second value is
 * given one, or "none" where none of those cases states it. */
export function headlineAnyPassed(data: DisplacementExtremes, summaries: SupportLoadSummaries): boolean {
  return anyChecksPassed(headlineStandings(data, summaries));
}

/** The standings of the solved cases the headline values are taken from, each case once. */
function headlineStandings(data: DisplacementExtremes, summaries: SupportLoadSummaries): SummaryStanding[] {
  const standings = new Map<string, SummaryStanding>();
  for (const item of data.cases) if (!item.envelope) standings.set(item.key, item.standing);
  for (const row of summaries.supports[0]?.rows ?? []) if (!row.case.envelope && !standings.has(row.case.key)) standings.set(row.case.key, row.standing);
  return [...standings.values()];
}

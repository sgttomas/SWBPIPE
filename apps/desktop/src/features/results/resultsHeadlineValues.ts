/** The headline numbers the Results stage opens on (DEL-07-05 REQ-019, REQ-021; DEL-07-06
 * interface criterion 4): the largest displacement and the largest support force and moment, each
 * with its value, unit, place and case.
 *
 * Read from the derivations the summary panels already show, under their own admission rules, and
 * forming no value: the displacement extremes (`displacementExtremes.ts`, every admitted case
 * chosen, every node) and the support load summaries (`supportLoadSummary.ts`). Each headline is
 * the extreme of largest magnitude among those derivations' own maxima and minima of the global
 * components (ux, uy, uz; Fx, Fy, Fz; Mx, My, Mz), compared only within one stored unit. So the
 * derivations' rules hold: a case the numerical standing withholds, a range envelope and an
 * unsigned or bounded combination never enter; an emitted magnitude row (|F|, a displacement
 * magnitude) is not a component and is not compared. Ties keep the first in the derivation's order
 * (model order of nodes or supports, then component order, the maximum before the minimum). A
 * headline is a maximum of emitted values, not a check: it marks no limit and qualifies nothing.
 * Where nothing is admitted, the headline states why. */

import {
  DISPLACEMENT_COMPONENTS,
  FILTER_ALL,
  displacementExtremesView,
  type DisplacementComponentId,
  type DisplacementExtremes
} from "./displacementExtremes";
import { SUPPORT_LOAD_COLUMNS, type SupportLoadColumnId, type SupportLoadSummaries } from "./supportLoadSummary";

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
}>;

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
  | { state: "available"; value: HeadlineValue; leftOut: HeadlineLeftOut | null }
  | { state: "unavailable"; reason: string; leftOut?: HeadlineLeftOut }
>;

export const HEADLINE_BASIS_TEXT =
  "The largest magnitudes among the emitted global components (each a component, not the resultant) of the solved cases the numerical standing admits; range envelopes and unsigned combinations are left out. A maximum of values, not a check: no limit is applied.";

const TRANSLATIONS: readonly DisplacementComponentId[] = ["ux", "uy", "uz"];

type Candidate = { value: number; unit: string; resultId: string; caseKey: string; caseLabel: string; component: string; columnId: string; which: "max" | "min"; place: HeadlinePlace };
/** The candidates, and each place left out because a compared component's units differ across
 * cases (in the derivation's order: a Map keeps insertion order). */
type Collected = { candidates: Candidate[]; leftOut: Map<string, { label: string; units: Set<string>; components: string[] }> };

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
  let best = candidates[0];
  for (const item of candidates) if (Math.abs(item.value) > Math.abs(best.value)) best = item;
  return Object.freeze({ state: "available", value: Object.freeze({ ...best, dimension }), leftOut });
}

/** Why no case could enter, from the derivation's own case standing: every case withheld, or the
 * rest range envelopes or unsigned combinations, or else none states the rows. */
function noCaseReason(cases: readonly { standing: "admitted" | "withheld"; withheldReason: string | null; envelope: boolean }[], none: string): string {
  const withheld = cases.filter((item) => item.standing === "withheld");
  if (withheld.length > 0 && withheld.length === cases.length) {
    return `No solved case is admitted: ${withheld[0].withheldReason ?? "the numerical standing withholds every case."}`;
  }
  if (cases.length > 0 && cases.every((item) => item.standing === "withheld" || item.envelope)) {
    return "No solved case is admitted: the remaining cases are range envelopes or unsigned combinations, which are not one solved state.";
  }
  return none;
}

/** The largest translation component of any node over every admitted case. */
export function largestDisplacement(data: DisplacementExtremes): Headline {
  if (data.state === "unavailable") return Object.freeze({ state: "unavailable", reason: data.reason ?? "No displacement rows." });
  const view = displacementExtremesView(data, { caseKeys: null, filter: FILTER_ALL, sort: "model" });
  if (view.chosenCases.length === 0) return Object.freeze({ state: "unavailable", reason: noCaseReason(data.cases, "No admitted solved case states these rows.") });
  const labels = new Map(DISPLACEMENT_COMPONENTS.map((item) => [item.id, item.label] as const));
  const collected: Collected = { candidates: [], leftOut: new Map() };
  for (const row of view.rows) {
    const supports = row.supports.map((item) => `${item.label}: ${item.kindText}`).join("; ");
    const place: HeadlinePlace = Object.freeze({ kind: "node", id: row.nodeId, label: row.label, nodeId: row.nodeId, detail: supports || null });
    for (const component of TRANSLATIONS) {
      const extreme = row.extremes[component];
      if (extreme.note) leaveOut(collected, place, labels.get(component) ?? component, extreme.note);
      for (const which of ["max", "min"] as const) {
        const value = extreme[which];
        if (value) collected.candidates.push({ value: value.value, unit: value.unit, resultId: value.resultId, caseKey: value.caseKey, caseLabel: value.caseLabel, component: labels.get(component) ?? component, columnId: component, which, place });
      }
    }
  }
  return largest(collected, "node", "translations", "displacement")
    ?? Object.freeze({ state: "unavailable", reason: "No node has an admitted translation row in the global frame." });
}

const FORCE_COLUMNS: readonly SupportLoadColumnId[] = ["Fx", "Fy", "Fz"];
const MOMENT_COLUMNS: readonly SupportLoadColumnId[] = ["Mx", "My", "Mz"];

/** The largest support reaction component of `group` over every support and admitted case. */
export function largestSupportLoad(summaries: SupportLoadSummaries, group: "force" | "moment"): Headline {
  if (summaries.state === "unavailable") return Object.freeze({ state: "unavailable", reason: summaries.reason ?? "No support rows." });
  const columns = group === "force" ? FORCE_COLUMNS : MOMENT_COLUMNS;
  const labels = new Map(SUPPORT_LOAD_COLUMNS.map((item) => [item.id, item.label] as const));
  const collected: Collected = { candidates: [], leftOut: new Map() };
  let rowsInExtremes = 0;
  for (const summary of summaries.supports) {
    rowsInExtremes += summary.extremeRowCount;
    const place: HeadlinePlace = Object.freeze({ kind: "support", id: summary.supportId, label: summary.label, nodeId: summary.nodeId, detail: summary.equipment ? summary.equipment.equipmentReference : null });
    for (const column of columns) {
      const extreme = summary.extremes.find((item) => item.column === column);
      if (extreme?.note) leaveOut(collected, place, labels.get(column) ?? column, extreme.note);
      for (const which of ["max", "min"] as const) {
        const value = extreme?.[which] ?? null;
        if (value) collected.candidates.push({ value: value.value, unit: value.unit, resultId: value.resultId, caseKey: value.caseKey, caseLabel: value.caseLabel, component: labels.get(column) ?? column, columnId: column, which, place });
      }
    }
  }
  const what = group === "force" ? "support forces" : "support moments";
  const found = largest(collected, "support", what, group);
  if (found) return found;
  if (rowsInExtremes === 0) {
    // As for the displacement: every case withheld, or the rest envelopes or unsigned sums, or no rows.
    const cases = summaries.cases.map((item) => {
      const rows = summaries.supports.map((summary) => summary.rows.find((row) => row.case.key === item.key)).filter((row) => row !== undefined);
      const withheld = rows.length > 0 && rows.every((row) => row!.standing === "withheld");
      return { standing: withheld ? "withheld" as const : "admitted" as const, withheldReason: withheld ? rows[0]!.withheldReason : null, envelope: item.envelope };
    });
    return Object.freeze({ state: "unavailable", reason: noCaseReason(cases, "No support has an admitted reaction row in the global frame.") });
  }
  return Object.freeze({ state: "unavailable", reason: `No support states a global ${group} component for an admitted solved case.` });
}

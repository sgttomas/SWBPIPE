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
  /** The component's label (ux, Fx, ...). */
  component: string;
  resultId: string;
  caseKey: string;
  caseLabel: string;
  place: HeadlinePlace;
}>;

export type Headline = Readonly<{ state: "available"; value: HeadlineValue } | { state: "unavailable"; reason: string }>;

export const HEADLINE_BASIS_TEXT =
  "The largest magnitudes among the emitted global components of the solved cases the numerical standing admits; range envelopes and unsigned combinations are left out. A maximum of values, not a check: no limit is applied.";

const TRANSLATIONS: readonly DisplacementComponentId[] = ["ux", "uy", "uz"];

type Candidate = { value: number; unit: string; resultId: string; caseKey: string; caseLabel: string; component: string; place: HeadlinePlace };

function unitsDifferText(what: string, units: readonly string[]): string {
  return `The ${what} are stated in different units (${units.join(", ")}), so no largest is formed; the tables list each.`;
}

/** The first candidate of largest magnitude, or why none is formed. */
function largest(candidates: readonly Candidate[], what: string, dimension: HeadlineValue["dimension"]): Headline | null {
  if (candidates.length === 0) return null;
  const units = [...new Set(candidates.map((item) => item.unit))].sort();
  if (units.length > 1) return Object.freeze({ state: "unavailable", reason: unitsDifferText(what, units) });
  let best = candidates[0];
  for (const item of candidates) if (Math.abs(item.value) > Math.abs(best.value)) best = item;
  return Object.freeze({ state: "available", value: Object.freeze({ ...best, dimension }) });
}

/** Why no case could enter, from the derivation's own case standing. */
function noCaseReason(cases: readonly { standing: "admitted" | "withheld"; withheldReason: string | null; envelope: boolean }[]): string {
  const withheld = cases.filter((item) => item.standing === "withheld");
  if (withheld.length > 0 && withheld.length === cases.length) {
    return `No solved case is admitted: ${withheld[0].withheldReason ?? "the numerical standing withholds every case."}`;
  }
  if (cases.length > 0 && cases.every((item) => item.standing === "withheld" || item.envelope)) {
    return "No solved case is admitted: the remaining cases are range envelopes or unsigned combinations, which are not one solved state.";
  }
  return "No admitted solved case states these rows.";
}

/** The largest translation component of any node over every admitted case. */
export function largestDisplacement(data: DisplacementExtremes): Headline {
  if (data.state === "unavailable") return Object.freeze({ state: "unavailable", reason: data.reason ?? "No displacement rows." });
  const view = displacementExtremesView(data, { caseKeys: null, filter: FILTER_ALL, sort: "model" });
  if (view.chosenCases.length === 0) return Object.freeze({ state: "unavailable", reason: noCaseReason(data.cases) });
  const labels = new Map(DISPLACEMENT_COMPONENTS.map((item) => [item.id, item.label] as const));
  const candidates: Candidate[] = [];
  for (const row of view.rows) {
    const supports = row.supports.map((item) => `${item.label}: ${item.kindText}`).join("; ");
    const place: HeadlinePlace = Object.freeze({ kind: "node", id: row.nodeId, label: row.label, nodeId: row.nodeId, detail: supports || null });
    for (const component of TRANSLATIONS) {
      const extreme = row.extremes[component];
      for (const value of [extreme.max, extreme.min]) {
        if (value) candidates.push({ value: value.value, unit: value.unit, resultId: value.resultId, caseKey: value.caseKey, caseLabel: value.caseLabel, component: labels.get(component) ?? component, place });
      }
    }
  }
  return largest(candidates, "translations", "displacement")
    ?? Object.freeze({ state: "unavailable", reason: "No node has an admitted translation row in the global frame." });
}

const FORCE_COLUMNS: readonly SupportLoadColumnId[] = ["Fx", "Fy", "Fz"];
const MOMENT_COLUMNS: readonly SupportLoadColumnId[] = ["Mx", "My", "Mz"];

/** The largest support reaction component of `group` over every support and admitted case. */
export function largestSupportLoad(summaries: SupportLoadSummaries, group: "force" | "moment"): Headline {
  if (summaries.state === "unavailable") return Object.freeze({ state: "unavailable", reason: summaries.reason ?? "No support rows." });
  const columns = group === "force" ? FORCE_COLUMNS : MOMENT_COLUMNS;
  const labels = new Map(SUPPORT_LOAD_COLUMNS.map((item) => [item.id, item.label] as const));
  const candidates: Candidate[] = [];
  let rowsInExtremes = 0;
  for (const summary of summaries.supports) {
    rowsInExtremes += summary.extremeRowCount;
    const place: HeadlinePlace = Object.freeze({ kind: "support", id: summary.supportId, label: summary.label, nodeId: summary.nodeId, detail: summary.equipment ? summary.equipment.equipmentReference : null });
    for (const column of columns) {
      const extreme = summary.extremes.find((item) => item.column === column);
      for (const value of [extreme?.max ?? null, extreme?.min ?? null]) {
        if (value) candidates.push({ value: value.value, unit: value.unit, resultId: value.resultId, caseKey: value.caseKey, caseLabel: value.caseLabel, component: labels.get(column) ?? column, place });
      }
    }
  }
  const what = group === "force" ? "support forces" : "support moments";
  const found = largest(candidates, what, group);
  if (found) return found;
  if (rowsInExtremes === 0) {
    const withheld = summaries.supports.flatMap((summary) => summary.rows).find((row) => row.standing === "withheld");
    return Object.freeze({ state: "unavailable", reason: withheld?.withheldReason ? `No solved case is admitted: ${withheld.withheldReason}` : "No support has an admitted reaction row in the global frame." });
  }
  return Object.freeze({ state: "unavailable", reason: `No support states a global ${group} component for an admitted solved case.` });
}

/** Per-support load summary across every solved case and combination (survey item A2;
 * DEL-07-05 Design `support-load-summary.md`).
 *
 * For each support of the model: one row per load case and combination the result states rows
 * for, with the support's emitted reaction components (Fx, Fy, Fz, Mx, My, Mz), its emitted
 * force and moment magnitude rows (|F|, |M|) and the emitted translations and rotations of its
 * node (ux, uy, uz, rx, ry, rz), all in the global frame; then the largest and smallest value of
 * each column over the rows that are one solved state, each naming the first row (in row order)
 * that holds it.
 *
 * Pure post-processing of emitted rows: nothing here forms a new engineering quantity. A
 * resultant is the emitted magnitude row or is absent; it is never computed from components.
 * Extremes are arithmetic over the listed values, not a qualification or a limit. Every case the
 * result states rows for is listed with its values, as the row tables list them, and with the
 * numerical standing that applies to it (REQ-019, `summaryStanding.ts`); each extreme states its
 * case's standing and, where some case of the summary that can enter its extremes is one whose
 * solver checks found no problem, the extremes over those cases alone (`checksPassed`), which the
 * panel and the CSV give beside a governing value whose case is not such a case, as
 * `supportSecondValue` decides; the line above the summary is read over the same cases. A row that is not one solved state stays out of the extremes,
 * and the summary counts it. Stored values and units are kept unchanged for an export (D2).
 *
 * R-6/R-7 S-K1: a skewed support also emits one
 * `support_reaction_along_direction_v1` row per solved state, its reaction along its stored
 * `direction` (component `along_direction`, coordinate system `support_direction`). That row is
 * not a global component: it is never a column, never in the extremes and never in the CSV
 * (whose columns are `SUPPORT_LOAD_COLUMNS`), and the global columns keep the support's emitted
 * global components. It is listed beside them, per case, as `along`: the emitted value and unit
 * only, never formed here from the components, with that row's own sign convention and its
 * derivation note (`derivedRowNote`, the table's rule), so an absolute sum, SRSS or selected
 * envelope value is never described as a signed physical action. The
 * producer emits at most one per support and state; if more than one is indexed, none is listed
 * (never the first) and `alongDetail` states why. */

import type { MechanicsResult, PreviewModel, ResultBasisRef, SupportDirection as StoredSupportDirection } from "../../types";
import {
  REACTION_COMPONENT_KIND,
  REACTION_DRAWN_FRAME,
  REACTION_FORCE_MAGNITUDE_KIND,
  REACTION_MOMENT_MAGNITUDE_KIND,
  withheldSupportAttributions
} from "../viewport/reactionOverlay";
import { basisKey, derivedRowNote, type DerivedRowNote } from "../viewport/resultColourOverlay";
import { rowHealthState, type ResultOverlayStanding } from "./numericalHealth";
import { NUMERICAL_HEALTH_STATE_TEXT } from "./numericalHealthText";
import { anyChecksPassed, secondValue, summaryStanding, summaryStandingLine, type SecondValue, type SummaryStanding } from "./summaryStanding";

type ResultRow = MechanicsResult["results"][number];
type Support = PreviewModel["supports"][number];

/** S-K1's along-direction reaction kind (the exact string the semantic tables carry). */
export const SUPPORT_ALONG_DIRECTION_KIND = "support_reaction_along_direction_v1";
/** Why no along value is listed for a case that has more than one along row. */
export const SUPPORT_ALONG_MULTIPLE = "more than one along-direction row was emitted for this case; none is listed";
export type SupportDirection = Readonly<StoredSupportDirection>;
/** S-K1: an emitted along-direction value, with the row's own sign convention and derivation. */
export type SupportAlongValue = Readonly<SupportLoadValue & {
  /** The row's `metadata.sign_convention`, as emitted; null when it states none. */
  signConvention: string | null;
  /** The row's derivation note (`derivedRowNote`): unsigned, selected or bounded; null for a
   * load case or a signed linear combination. */
  derivation: DerivedRowNote | null;
}>;

/** The support's stored `direction`, as authored; null when it has none. */
function storedDirection(support: Support): SupportDirection | null {
  const direction: unknown = support.direction;
  if (!direction || typeof direction !== "object") return null;
  const { x, y, z } = direction as Record<string, unknown>;
  return typeof x === "number" && typeof y === "number" && typeof z === "number" ? Object.freeze({ x, y, z }) : null;
}

export type SupportLoadColumnId =
  | "Fx" | "Fy" | "Fz" | "F" | "Mx" | "My" | "Mz" | "M"
  | "ux" | "uy" | "uz" | "rx" | "ry" | "rz";
export type SupportLoadColumnGroup = "force" | "moment" | "translation" | "rotation";
export type SupportLoadColumn = Readonly<{
  id: SupportLoadColumnId;
  label: string;
  group: SupportLoadColumnGroup;
  /** The display-units dimension of the column. */
  dimension: "force" | "moment" | "displacement" | "rotation";
  /** The emitted row kind, and for reaction components the row's `metadata.component`. */
  kind: string;
  component?: string;
  /** Rows of the support itself, or of the support's node. */
  of: "support" | "node";
}>;

const column = (id: SupportLoadColumnId, label: string, group: SupportLoadColumnGroup, kind: string, component?: string): SupportLoadColumn =>
  Object.freeze({
    id, label, group, kind, ...(component ? { component } : {}),
    dimension: group === "translation" ? "displacement" : group,
    of: group === "translation" || group === "rotation" ? "node" : "support"
  } as SupportLoadColumn);

/** The table's columns, in display order. */
export const SUPPORT_LOAD_COLUMNS: readonly SupportLoadColumn[] = Object.freeze([
  column("Fx", "Fx", "force", REACTION_COMPONENT_KIND, "Fx"),
  column("Fy", "Fy", "force", REACTION_COMPONENT_KIND, "Fy"),
  column("Fz", "Fz", "force", REACTION_COMPONENT_KIND, "Fz"),
  column("F", "|F|", "force", REACTION_FORCE_MAGNITUDE_KIND),
  column("Mx", "Mx", "moment", REACTION_COMPONENT_KIND, "Mx"),
  column("My", "My", "moment", REACTION_COMPONENT_KIND, "My"),
  column("Mz", "Mz", "moment", REACTION_COMPONENT_KIND, "Mz"),
  column("M", "|M|", "moment", REACTION_MOMENT_MAGNITUDE_KIND),
  column("ux", "ux", "translation", "global_nodal_displacement_x"),
  column("uy", "uy", "translation", "global_nodal_displacement_y"),
  column("uz", "uz", "translation", "global_nodal_displacement_z"),
  column("rx", "rx", "rotation", "global_nodal_rotation_x"),
  column("ry", "ry", "rotation", "global_nodal_rotation_y"),
  column("rz", "rz", "rotation", "global_nodal_rotation_z")
]);

/** The only frame tabulated, as the reaction arrows draw: the model's global axes. */
export const SUPPORT_LOAD_FRAME = REACTION_DRAWN_FRAME;

export type SupportLoadCase = Readonly<{
  key: string;
  basis: ResultBasisRef;
  label: string;
  /** Not one solved state: a range-envelope combination (each value is selected separately from
   * its operands) or, with `note`, an absolute sum or SRSS (unsigned) or a solved state plus derived
   * bounds (RT-A4). Such a case stays out of the maximum and minimum. */
  envelope: boolean;
  /** RT-A4: what the case is when it is not a range envelope but not one solved state either. */
  note?: string;
}>;

/** One emitted value: the stored value and unit, unchanged, and the row it comes from. */
export type SupportLoadValue = Readonly<{ value: number; unit: string; resultId: string }>;

/** Why a row's reactions are not listed (its node's movements may still be). */
export type SupportReactionAbsence =
  /** The solver withheld this support's attribution for the load case. */
  | "attribution_withheld"
  /** No reaction rows of this support for the case. */
  | "no_rows"
  /** The rows state a frame other than global; they are not tabulated. */
  | "frame_not_global";

export type SupportLoadRow = Readonly<{
  case: SupportLoadCase;
  /** The numerical standing that applies to the case's values (REQ-019). */
  standing: SummaryStanding;
  /** Null when reaction values are listed. */
  reactionAbsence: SupportReactionAbsence | null;
  /** The producer's reason code (`attribution_withheld`) or the stated frame (`frame_not_global`). */
  reactionAbsenceDetail: string | null;
  values: Readonly<Partial<Record<SupportLoadColumnId, SupportLoadValue>>>;
  /** S-K1: the emitted along-direction reaction of a skewed support for the case; null when none
   * is emitted. Never a column and never in the extremes. */
  along: SupportAlongValue | null;
  /** Why `along` is null although along rows were emitted (`SUPPORT_ALONG_MULTIPLE`); else null. */
  alongDetail: string | null;
  /** Whether the row is one solved state that the extremes are taken over. */
  inExtremes: boolean;
}>;

export type SupportLoadExtremeValue = Readonly<SupportLoadValue & { caseKey: string; caseLabel: string; standing: SummaryStanding }>;
/** The maximum and minimum over the rows whose solver checks found no problem. */
export type SupportLoadChecksPassed = Readonly<{ max: SupportLoadExtremeValue | null; min: SupportLoadExtremeValue | null }>;
export type SupportLoadExtreme = Readonly<{
  column: SupportLoadColumnId;
  max: SupportLoadExtremeValue | null;
  min: SupportLoadExtremeValue | null;
  /** Why no extreme is formed although values exist (the units differ). */
  note: string | null;
  /** The extremes over the rows in the extremes whose standing is one whose solver checks found no
   * problem, where some case of the summary that can enter its extremes is such a case (whether or
   * not it states rows here: then both are null) and the extremes are formed; else null. */
  checksPassed: SupportLoadChecksPassed | null;
}>;

/** The second value beside `extreme`'s `which` (`secondValue`, the one rule); null where there is no
 * governing value. */
export function supportSecondValue(extreme: SupportLoadExtreme | undefined, which: "max" | "min"): SecondValue<SupportLoadExtremeValue> | null {
  const governing = extreme?.[which];
  return governing ? secondValue(governing.standing, extreme!.checksPassed?.[which] ?? null, extreme!.checksPassed !== null, which) : null;
}

/** Rows listed but not in the extremes, by reason. */
export type SupportLoadExclusions = Readonly<{ envelope: number; empty: number }>;

export type SupportLoadSummary = Readonly<{
  supportId: string;
  label: string;
  nodeId: string;
  /** The support's equipment boundary association, when it has one. */
  equipment: Readonly<{ kind: string; equipmentReference: string; nozzleReference: string | null }> | null;
  /** Equipment interface records at the support's node (model annotations; no evaluation). */
  equipmentInterfaces: readonly string[];
  /** The sign convention the listed reaction rows state (first listed row), or null. */
  signConvention: string | null;
  /** S-K1: the support's stored direction (each listed along value carries its own sign
   * convention; there is no summary-level one). */
  direction: SupportDirection | null;
  rows: readonly SupportLoadRow[];
  extremes: readonly SupportLoadExtreme[];
  /** Rows in the extremes. */
  extremeRowCount: number;
  exclusions: SupportLoadExclusions;
}>;

export type SupportLoadSummaries = Readonly<{
  state: "available" | "unavailable";
  /** Why nothing is tabulated, when unavailable. */
  reason: string | null;
  frame: typeof SUPPORT_LOAD_FRAME;
  cases: readonly SupportLoadCase[];
  /** The line above the table, over the cases that can enter the extremes: null where every such
   * case is one whose solver checks found no problem (`summaryStandingLine`). */
  standingLine: string | null;
  supports: readonly SupportLoadSummary[];
}>;

export const SUPPORT_LOAD_NO_RESULT = "No result";
export const SUPPORT_LOAD_NOT_SOLVED = "Mechanics not solved";
export const SUPPORT_LOAD_NO_SUPPORTS = "The model has no supports";
export const SUPPORT_LOAD_NO_CASES = "No load case or combination with result rows";
export const SUPPORT_LOAD_WITHHELD_NO_HEALTH = "Withheld: numerical health is not available for this result.";
export const SUPPORT_LOAD_WITHHELD_NOT_ELIGIBLE = "Withheld: the result's numerical standing does not admit it.";
export const SUPPORT_LOAD_WITHHELD_NO_STATE = "Withheld: this case has no numerical health state.";
export function supportLoadWithheldStateText(state: keyof typeof NUMERICAL_HEALTH_STATE_TEXT): string {
  return `Withheld: numerical health ${NUMERICAL_HEALTH_STATE_TEXT[state]}.`;
}

const COLUMN_BY_KIND = new Map<string, SupportLoadColumn>(
  SUPPORT_LOAD_COLUMNS.filter((item) => item.kind !== REACTION_COMPONENT_KIND).map((item) => [item.kind, item] as const)
);
const COLUMN_BY_COMPONENT = new Map<string, SupportLoadColumn>(
  SUPPORT_LOAD_COLUMNS.filter((item) => item.kind === REACTION_COMPONENT_KIND).map((item) => [item.component!, item] as const)
);

function columnOf(row: ResultRow): SupportLoadColumn | null {
  if (row.kind === REACTION_COMPONENT_KIND) return COLUMN_BY_COMPONENT.get(row.metadata?.component ?? "") ?? null;
  return COLUMN_BY_KIND.get(row.kind) ?? null;
}

/** The cases the result states rows for, in the order they first appear, load cases first, then
 * combinations (the viewport's case order), range-envelope combinations included and marked. */
export function supportLoadCases(model: PreviewModel, result: MechanicsResult): SupportLoadCase[] {
  const caseLabels = new Map(model.load_cases.map((item) => [item.id, item.label] as const));
  const combinationLabels = new Map((model.combinations ?? []).map((item) => [item.id, item.label] as const));
  const seen = new Map<string, { basis: ResultBasisRef; envelope: boolean; note?: string }>();
  for (const row of result.results) {
    const basis = row.basis_ref;
    if (!basis || (basis.ref_type !== "load_case" && basis.ref_type !== "combination") || !Number.isFinite(row.value)) continue;
    const key = basisKey(basis)!;
    const entry: { basis: ResultBasisRef; envelope: boolean; note?: string } =
      seen.get(key) ?? { basis: Object.freeze({ ref_type: basis.ref_type, ref_id: basis.ref_id }), envelope: false };
    const note = derivedRowNote(row);
    if (note !== null) entry.envelope = true;
    if (note !== null && note !== "range envelope" && entry.note === undefined) entry.note = note;
    seen.set(key, entry);
  }
  const cases = [...seen].map(([key, entry]) => {
    const own = entry.basis.ref_type === "load_case" ? caseLabels.get(entry.basis.ref_id) : combinationLabels.get(entry.basis.ref_id);
    return Object.freeze({
      key, basis: entry.basis, label: own ? `${own} (${entry.basis.ref_id})` : entry.basis.ref_id, envelope: entry.envelope,
      ...(entry.note ? { note: entry.note } : {})
    });
  });
  return [...cases.filter((item) => item.basis.ref_type === "load_case"), ...cases.filter((item) => item.basis.ref_type === "combination")];
}

/** Why the viewport overlays' rule (`overlayMayShowRow`) withholds a case's rows (the texts above).
 * A3's stress and ratio table states its withheld cases with them; the summaries here withhold no
 * case. */
export function caseWithheldReason(standing: ResultOverlayStanding | null | undefined, basis: ResultBasisRef | null): string {
  if (!standing?.health) return SUPPORT_LOAD_WITHHELD_NO_HEALTH;
  if (!standing.eligible) return SUPPORT_LOAD_WITHHELD_NOT_ELIGIBLE;
  const state = rowHealthState(standing.health, { basis_ref: basis ?? undefined });
  return state ? supportLoadWithheldStateText(state) : SUPPORT_LOAD_WITHHELD_NO_STATE;
}

/** The first largest and smallest of `values`, in order (strict comparisons: a tie keeps the first,
 * and 0 ties -0). */
export function maxMinOf<T extends { value: number }>(values: readonly T[]): { max: T | null; min: T | null } {
  let max: T | null = null;
  let min: T | null = null;
  for (const value of values) {
    if (max === null || value.value > max.value) max = value;
    if (min === null || value.value < min.value) min = value;
  }
  return { max, min };
}

/** `anyPassed`: some case of the summary that can enter its extremes (not a range envelope or an
 * unsigned or bounded combination) is one whose solver checks found no problem, whether or not it
 * states rows at this support. */
function extremesOf(rows: readonly SupportLoadRow[], anyPassed: boolean): SupportLoadExtreme[] {
  return SUPPORT_LOAD_COLUMNS.map((item) => {
    const values = rows.flatMap((row) => {
      const value = row.inExtremes ? row.values[item.id] : undefined;
      return value ? [Object.freeze({ ...value, caseKey: row.case.key, caseLabel: row.case.label, standing: row.standing })] : [];
    });
    const units = [...new Set(values.map((value) => value.unit))].sort();
    if (units.length > 1) return Object.freeze({ column: item.id, max: null, min: null, note: `Units differ (${units.join(", ")}); no extreme is formed`, checksPassed: null });
    const { max, min } = maxMinOf(values);
    const checksPassed = anyPassed ? Object.freeze(maxMinOf(values.filter((value) => value.standing.checksPassed))) : null;
    return Object.freeze({ column: item.id, max, min, note: null, checksPassed });
  });
}

type RowIndex = Readonly<{
  /** Finite reaction rows by support id, and finite node-movement rows by node id, each by case key. */
  reactions: ReadonlyMap<string, ReadonlyMap<string, readonly ResultRow[]>>;
  movements: ReadonlyMap<string, ReadonlyMap<string, readonly ResultRow[]>>;
  /** S-K1: finite along-direction rows by support id, each by case key. */
  along: ReadonlyMap<string, ReadonlyMap<string, readonly ResultRow[]>>;
  /** The producer's withheld attributions, by case key then support id. */
  attributions: ReadonlyMap<string, ReadonlyMap<string, string>>;
}>;

function rowIndex(result: MechanicsResult, cases: readonly SupportLoadCase[]): RowIndex {
  const reactions = new Map<string, Map<string, ResultRow[]>>();
  const movements = new Map<string, Map<string, ResultRow[]>>();
  const along = new Map<string, Map<string, ResultRow[]>>();
  const add = (index: Map<string, Map<string, ResultRow[]>>, entity: string, key: string, row: ResultRow) => {
    let byCase = index.get(entity);
    if (!byCase) index.set(entity, byCase = new Map<string, ResultRow[]>());
    const bucket = byCase.get(key);
    if (bucket) bucket.push(row);
    else byCase.set(key, [row]);
  };
  for (const row of result.results) {
    const key = basisKey(row.basis_ref);
    if (key === null || !Number.isFinite(row.value)) continue;
    if (row.kind === SUPPORT_ALONG_DIRECTION_KIND) {
      add(along, row.entity_ref, key, row);
      continue;
    }
    const target = columnOf(row);
    if (target?.of === "support" || row.kind === REACTION_COMPONENT_KIND) add(reactions, row.entity_ref, key, row);
    else if (target?.of === "node") add(movements, row.entity_ref, key, row);
  }
  const attributions = new Map(cases.map((item) => [
    item.key,
    new Map(withheldSupportAttributions(result, item).map((entry) => [entry.supportId, entry.reason] as const))
  ] as const));
  return { reactions, movements, along, attributions };
}

function summaryOf(
  support: Support,
  model: PreviewModel,
  index: RowIndex,
  cases: readonly SupportLoadCase[],
  caseStandings: ReadonlyMap<string, SummaryStanding>,
  anyPassed: boolean
): SupportLoadSummary {
  let signConvention: string | null = null;
  const rows = cases.map((item): SupportLoadRow => {
    const reactionRows = index.reactions.get(support.id)?.get(item.key) ?? [];
    const caseRows = [...reactionRows, ...(index.movements.get(support.node)?.get(item.key) ?? [])];
    const attributionReason = index.attributions.get(item.key)?.get(support.id);
    const withheldAttribution = attributionReason === undefined ? null : { reason: attributionReason };
    const values: Partial<Record<SupportLoadColumnId, SupportLoadValue>> = {};
    const otherFrame = reactionRows.find((row) => row.metadata?.coordinate_system !== SUPPORT_LOAD_FRAME);
    for (const row of caseRows) {
      const target = columnOf(row);
      if (!target) continue;
      if (target.of === "support" && otherFrame) continue;
      // A node row that states a frame states the global one (the kinds are global).
      if (target.of === "node" && row.metadata?.coordinate_system !== undefined && row.metadata.coordinate_system !== SUPPORT_LOAD_FRAME) continue;
      // The first emitted row of a column for the case is kept; the producer emits one.
      if (values[target.id]) continue;
      values[target.id] = Object.freeze({ value: row.value, unit: row.unit, resultId: row.id });
      if (target.of === "support" && signConvention === null && row.kind === REACTION_COMPONENT_KIND && row.metadata?.sign_convention) {
        signConvention = row.metadata.sign_convention;
      }
    }
    const reactionAbsence: SupportReactionAbsence | null = withheldAttribution && reactionRows.length === 0
      ? "attribution_withheld"
      : otherFrame ? "frame_not_global" : reactionRows.length === 0 ? "no_rows" : null;
    const reactionAbsenceDetail = reactionAbsence === "attribution_withheld"
      ? withheldAttribution!.reason
      : reactionAbsence === "frame_not_global" ? otherFrame!.metadata?.coordinate_system ?? "none stated" : null;
    const frozen = Object.freeze(values);
    // The producer emits one along row per skewed support and state. More than one is not
    // resolved by choosing: none is listed, and the reason is stated.
    const alongRows = index.along.get(support.id)?.get(item.key) ?? [];
    const alongRow = alongRows.length === 1 ? alongRows[0] : null;
    return Object.freeze({
      case: item, standing: caseStandings.get(item.key)!, reactionAbsence, reactionAbsenceDetail,
      values: frozen,
      along: alongRow ? Object.freeze({
        value: alongRow.value, unit: alongRow.unit, resultId: alongRow.id,
        signConvention: alongRow.metadata?.sign_convention ?? null, derivation: derivedRowNote(alongRow)
      }) : null,
      alongDetail: alongRows.length > 1 ? SUPPORT_ALONG_MULTIPLE : null,
      inExtremes: !item.envelope && Object.keys(frozen).length > 0
    });
  });
  const boundary = support.boundary_association;
  const exclusions = Object.freeze({
    envelope: rows.filter((row) => row.case.envelope).length,
    empty: rows.filter((row) => !row.case.envelope && !row.inExtremes).length
  });
  return Object.freeze({
    supportId: support.id,
    label: support.label || support.id,
    nodeId: support.node,
    equipment: boundary
      ? Object.freeze({ kind: boundary.kind, equipmentReference: boundary.equipment_reference, nozzleReference: boundary.nozzle_reference ?? null })
      : null,
    equipmentInterfaces: Object.freeze((model.equipment_interfaces ?? []).filter((item) => item.node_ref === support.node).map((item) => item.label || item.id)),
    signConvention,
    direction: storedDirection(support),
    rows: Object.freeze(rows),
    extremes: Object.freeze(extremesOf(rows, anyPassed)),
    extremeRowCount: rows.filter((row) => row.inExtremes).length,
    exclusions
  });
}

function unavailable(reason: string, cases: readonly SupportLoadCase[] = []): SupportLoadSummaries {
  return Object.freeze({ state: "unavailable", reason, frame: SUPPORT_LOAD_FRAME, cases, standingLine: null, supports: Object.freeze([]) });
}

/**
 * The summary of every support of the model, in model order. `standing` is the reader's numerical
 * standing and the session's numerical health view, the same input the viewport overlays take.
 */
export function buildSupportLoadSummaries(input: {
  model: PreviewModel;
  result: MechanicsResult | null;
  standing: ResultOverlayStanding | null | undefined;
}): SupportLoadSummaries {
  const { model, result, standing } = input;
  if (!result) return unavailable(SUPPORT_LOAD_NO_RESULT);
  if (result.status.mechanics !== "MECHANICS_SOLVED") return unavailable(SUPPORT_LOAD_NOT_SOLVED);
  if (model.supports.length === 0) return unavailable(SUPPORT_LOAD_NO_SUPPORTS);
  const cases = supportLoadCases(model, result);
  if (cases.length === 0) return unavailable(SUPPORT_LOAD_NO_CASES);
  const index = rowIndex(result, cases);
  const caseStandings = new Map(cases.map((item) => [item.key, summaryStanding(standing, item.basis)] as const));
  // The cases that can enter the extremes: the line and the second value are read over them.
  const extremeStandings = cases.filter((item) => !item.envelope).map((item) => caseStandings.get(item.key)!);
  const anyPassed = anyChecksPassed(extremeStandings);
  return Object.freeze({
    state: "available",
    reason: null,
    frame: SUPPORT_LOAD_FRAME,
    cases: Object.freeze(cases),
    standingLine: summaryStandingLine(extremeStandings),
    supports: Object.freeze(model.supports.map((support) => summaryOf(support, model, index, cases, caseStandings, anyPassed)))
  });
}

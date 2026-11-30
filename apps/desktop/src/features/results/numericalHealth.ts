/** The numerical health indicator's one derived presentation object (DEL-07-05 Design
 * `numerical-health-indicator.md` §2.6, §3, §5).
 *
 * The Rust `numerical_health_json` (wasm, `core/model_operations/operation_applier`)
 * decides every state, the parsed conditioning estimate (rcond), its sensitivity flag, the
 * located causes and `verdict_only`. This module carries the result text and the reader's
 * findings to it, checks the shape of what comes back and fails closed: an absent export, a
 * refusal or any unexpected shape gives no indicator, and every surface keeps today's text.
 * It then only arranges and formats; the printed conditioning figure is formed here from
 * rcond by exact integer comparisons (`formatConditioningFigure`), so it is the same in
 * every engine. It never takes part in admission, standing or an output gate. */
import { loadedWasmEngine } from "../../services/wasmEngine/loadWasmEngine";
import { readerSourceText, type IntegrityBound } from "./resultReader";
import {
  CONDITIONING_CAUSE_TEXT,
  DIGITS_BELOW_FIRST_DECIMAL,
  ELIGIBLE_RECOVERY_TEXT,
  KEPT_FOR_INSPECTION_TEXT,
  MECHANISM_TEXT,
  NEGATIVE_ENERGY_TEXT,
  QUALITY_UNRESOLVED_CLOSING_TEXT,
  RECOVERY_BASIS_UNQUALIFIED_TEXT,
  SEE_DIAGNOSTIC_TEXT,
  SENSITIVE_CLOSING_TEXT,
  checksPassedText,
  combinationText,
  conditioningDetailText,
  formationCauseText,
  formationRecoveryCauseText,
  loadFidelityCauseText,
  nodeDofLocationText,
  notAssessedText,
  numericalHealthCountHeadline,
  numericalHealthHeadline,
  outputSentence,
  qualityUnresolvedLeadText,
  sensitiveLeadText,
  solveFailedLeadText,
  type NumericalHealthState
} from "./numericalHealthText";
import type { MechanicsResult, ResultBasisRef } from "../../types";
import { documentStatusState, SUPPORT_STATES_UNREAD, supportStatesOf, worseState, type SupportStates, type SupportStatesLine } from "./integrityStatus";

export type { NumericalHealthState } from "./numericalHealthText";
export type NumericalHealthRoute = "generic" | "pressure_source" | "retained" | "unsupported";
export type NumericalHealthCauseKind =
  | "conditioning" | "load_fidelity" | "formation" | "formation_recovery" | "curved_bend_short"
  | "recovery_basis_unqualified" | "mechanism" | "negative_energy";
export type NumericalHealthLocation =
  | Readonly<{ kind: "node_dof"; node: string; dof: string }>
  | Readonly<{ kind: "ref"; ref: string }>
  | Readonly<{ kind: "text"; text: string }>;
export type NumericalHealthCause = Readonly<{ kind: NumericalHealthCauseKind; diagnostic_id: string | null; locations: readonly NumericalHealthLocation[] }>;
export type NumericalHealthCase = Readonly<{
  case_id: string;
  state: NumericalHealthState;
  code: string | null;
  integrity_diagnostic_id: string | null;
  /** The solver's reciprocal condition estimate, 0 < rcond <= 1; null where none is parsed. */
  rcond: number | null;
  conditioning_sensitive: boolean;
  causes: readonly NumericalHealthCause[];
}>;
/** A combination and the load cases it names. */
export type NumericalHealthCombination = Readonly<{
  combination_id: string;
  /** Null for a withheld combination: it has no health of its own. */
  state: NumericalHealthState | null;
  cases: readonly string[];
  withheld: boolean;
}>;
/** The Rust parse output, shape-checked. */
export type NumericalHealth = Readonly<{
  route: NumericalHealthRoute;
  verdict_only: boolean;
  cases: readonly NumericalHealthCase[];
  combinations: readonly NumericalHealthCombination[];
}>;

const ROUTES: readonly string[] = ["generic", "pressure_source", "retained", "unsupported"];
const STATES: readonly string[] = ["checks_passed", "sensitive", "quality_unresolved", "solve_failed", "not_assessed"];
const CAUSE_KINDS: readonly string[] = [
  "conditioning", "load_fidelity", "formation", "formation_recovery", "curved_bend_short",
  "recovery_basis_unqualified", "mechanism", "negative_energy"
];

class Shape extends Error {}
function fail(): never { throw new Shape(); }
/** Every member of the response is required: nothing is defaulted, so a missing or
 * ill-typed member means no indicator at all (fail closed). */
function field(o: Record<string, unknown>, key: string): unknown {
  return Object.hasOwn(o, key) ? o[key] : fail();
}
function obj(value: unknown): Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value) ? value as Record<string, unknown> : fail();
}
function arr(value: unknown): unknown[] {
  return Array.isArray(value) ? value : fail();
}
function str(value: unknown): string {
  return typeof value === "string" && value.length > 0 ? value : fail();
}
function strOrNull(value: unknown): string | null {
  return value === null ? null : str(value);
}
function numOrNull(value: unknown): number | null {
  if (value === null) return null;
  return typeof value === "number" && Number.isFinite(value) ? value : fail();
}
function bool(value: unknown): boolean {
  return typeof value === "boolean" ? value : fail();
}
function state(value: unknown): NumericalHealthState {
  return typeof value === "string" && STATES.includes(value) ? value as NumericalHealthState : fail();
}
function location(value: unknown): NumericalHealthLocation {
  const o = obj(value);
  switch (field(o, "kind")) {
    case "node_dof": return { kind: "node_dof", node: str(field(o, "node")), dof: str(field(o, "dof")) };
    case "ref": return { kind: "ref", ref: str(field(o, "ref")) };
    case "text": return { kind: "text", text: str(field(o, "text")) };
    default: return fail();
  }
}
function cause(value: unknown): NumericalHealthCause {
  const o = obj(value);
  const kind = field(o, "kind");
  if (typeof kind !== "string" || !CAUSE_KINDS.includes(kind)) fail();
  return { kind: kind as NumericalHealthCauseKind, diagnostic_id: strOrNull(field(o, "diagnostic_id")), locations: arr(field(o, "locations")).map(location) };
}
function healthCase(value: unknown): NumericalHealthCase {
  const o = obj(value);
  // The projection's parse gives 0 < rcond <= 1; the figure is printed from it, so any other is refused.
  const rcond = numOrNull(field(o, "rcond"));
  if (rcond !== null && !(rcond > 0 && rcond <= 1)) fail();
  return {
    case_id: str(field(o, "case_id")),
    state: state(field(o, "state")),
    code: strOrNull(field(o, "code")),
    integrity_diagnostic_id: strOrNull(field(o, "integrity_diagnostic_id")),
    rcond,
    conditioning_sensitive: bool(field(o, "conditioning_sensitive")),
    causes: arr(field(o, "causes")).map(cause)
  };
}
function combination(value: unknown): NumericalHealthCombination {
  const o = obj(value);
  const combinationState = field(o, "state");
  return {
    combination_id: str(field(o, "combination_id")),
    state: combinationState === null ? null : state(combinationState),
    cases: arr(field(o, "cases")).map(str),
    withheld: bool(field(o, "withheld"))
  };
}

/** The shape check of `numerical_health_json`'s output; null for anything else. */
export function parseNumericalHealth(value: unknown): NumericalHealth | null {
  try {
    const o = obj(value);
    const routeValue = field(o, "route");
    const route = typeof routeValue === "string" && ROUTES.includes(routeValue) ? routeValue as NumericalHealthRoute : fail();
    const verdictOnly = bool(field(o, "verdict_only"));
    // Rust gives verdict_only only on a generic route; anything else is not its output.
    if (verdictOnly && route !== "generic") fail();
    const cases = arr(field(o, "cases")).map(healthCase);
    if (new Set(cases.map((c) => c.case_id)).size !== cases.length) fail();
    const combinations = arr(field(o, "combinations")).map(combination);
    if (new Set(combinations.map((c) => c.combination_id)).size !== combinations.length) fail();
    return Object.freeze({ route, verdict_only: verdictOnly, cases: Object.freeze(cases), combinations: Object.freeze(combinations) });
  } catch (error) {
    if (error instanceof Shape) return null;
    throw error;
  }
}

const CACHE_LIMIT = 8;
/** Readings by source text, then by the findings' text: a lookup keys on the source
 * text itself, never on a copy of it joined to the findings. */
const cache = new Map<string, Map<string, NumericalHealth | null>>();
let cacheOwner: unknown = null;

/** The Rust indicator for this result and the reader's findings for it (the standing
 * call's `findings`), or null when the engine, its export or a readable output is
 * missing (fail closed). */
export function readNumericalHealth(result: MechanicsResult, readerFindings?: readonly string[] | null): NumericalHealth | null {
  const engine = loadedWasmEngine();
  if (!engine?.numericalHealthJson) return null;
  // Readings are kept per engine binding: another binding reads afresh.
  if (cacheOwner !== engine.numericalHealthJson) { cache.clear(); cacheOwner = engine.numericalHealthJson; }
  let sourceJson: string;
  try { sourceJson = readerSourceText(result); } catch { return null; }
  const findingsJson = readerFindings ? JSON.stringify([...readerFindings]) : undefined;
  const key = findingsJson ?? "";
  let readings = cache.get(sourceJson);
  if (readings) { cache.delete(sourceJson); cache.set(sourceJson, readings); }
  if (readings?.has(key)) return readings.get(key)!;
  let health: NumericalHealth | null;
  try { health = parseNumericalHealth(JSON.parse(engine.numericalHealthJson(sourceJson, findingsJson))); } catch { health = null; }
  if (!readings) {
    readings = new Map();
    cache.set(sourceJson, readings);
    while (cache.size > CACHE_LIMIT) cache.delete(cache.keys().next().value!);
  }
  readings.set(key, health);
  return health;
}

/* -------------------------------------------------------------------------- *
 * Presentation
 * -------------------------------------------------------------------------- */
/** Release exit criterion 18: no state is styled as success. A case the solver's checks found no problem
 * with takes the neutral grey style a not-assessed case has; there is no green badge. */
export type NumericalHealthBadge = "red" | "grey";
/** The header's count order, which is also the order of the worst state. */
export const NUMERICAL_HEALTH_ORDER: readonly NumericalHealthState[] = ["solve_failed", "quality_unresolved", "sensitive", "not_assessed", "checks_passed"];

export function badgeOf(state: NumericalHealthState): NumericalHealthBadge {
  return state === "checks_passed" || state === "not_assessed" ? "grey" : "red";
}
/** Red if any case is red, otherwise grey (no case, or every case found no problem or not assessed). */
export function headerBadge(cases: readonly Pick<NumericalHealthCase, "state">[]): NumericalHealthBadge {
  return cases.some((c) => badgeOf(c.state) === "red") ? "red" : "grey";
}
export function worstState(cases: readonly Pick<NumericalHealthCase, "state">[]): NumericalHealthState {
  return NUMERICAL_HEALTH_ORDER.find((s) => cases.some((c) => c.state === s)) ?? "not_assessed";
}
/** The header's counts, load cases each counted once. */
/** The results line's state: the worst case state of the health the route shows, and "not
 * assessed" where there is none or it has no case. */
export function gatedState(health: Pick<NumericalHealthView, "cases"> | null | undefined): NumericalHealthState {
  return health && health.cases.length > 0 ? worstState(health.cases) : "not_assessed";
}

export function stateCounts(cases: readonly Pick<NumericalHealthCase, "state">[]): [NumericalHealthState, number][] {
  return NUMERICAL_HEALTH_ORDER.map((s) => [s, cases.filter((c) => c.state === s).length]);
}

/** rcond's exact binary value m·2^e (m a positive integer) and the bit length of m, for a finite
 * positive rcond; a subnormal's m has fewer than 53 bits. */
function exactBinary(rcond: number): readonly [bigint, number, number] {
  const view = new DataView(new ArrayBuffer(8));
  view.setFloat64(0, rcond);
  const high = view.getUint32(0);
  const biased = (high >>> 20) & 0x7ff;
  const fraction = (BigInt(high & 0xfffff) << 32n) | BigInt(view.getUint32(4));
  const [m, e] = biased === 0 ? [fraction, -1074] : [fraction | (1n << 52n), biased - 1075];
  let bits = 0;
  for (let t = m; t > 0n; t >>= 1n) bits++;
  return [m, e, bits];
}
/** log10(2), written in the source: the start of the search is the product of the half-integer
 * j + 0.5 (at most 1073.5, exact in binary64) and this constant, which IEEE 754 specifies exactly
 * in every engine. */
const LOG10_2 = 0.3010299956639812;
/** Integer comparisons made since the last reset (read by `conditioningFigureComparisons`). */
let comparisons = 0;
/** Whether d = −log10(rcond) ≥ k/q exactly (k ≥ 0, q ≥ 1): rcond^q · 10^k ≤ 1, that is
 * m^q · 10^k · 2^(q·e) ≤ 1, decided on integers. */
function digitsAtLeast(m: bigint, e: number, k: number, q: number): boolean {
  comparisons++;
  const left = m ** BigInt(q) * 10n ** BigInt(k);
  const shift = q * e;
  return shift >= 0 ? left << BigInt(shift) <= 1n : left <= 1n << BigInt(-shift);
}
/** The n with (2n − 1)/(2·scale) ≤ d < (2n + 1)/(2·scale), n ≥ 1: d rounded to 1/scale. `start`
 * (from rcond's exponent, `formatConditioningFigure`) only chooses where to begin; the exact
 * comparisons decide n. Starting t steps from n costs at most t + 2 comparisons. */
function nearestStep(m: bigint, e: number, start: number, scale: number): number {
  const q = 2 * scale;
  let n = (start * scale + 0.5) | 0;
  if (n < 1) n = 1;
  while (n > 1 && !digitsAtLeast(m, e, 2 * n - 1, q)) n--;
  while (digitsAtLeast(m, e, 2 * n + 1, q)) n++;
  return n;
}
/** The conditioning figure printed for rcond (0 < rcond ≤ 1), d = −log10(rcond) exactly: "below
 * 0.1" for d < 0.05 (including rcond = 1, d = 0, so "0.0" never appears); d to two decimals when
 * 7.7 ≤ d ≤ 7.9; otherwise d to one decimal. No maths library function is called (nothing from
 * `Math`); every decision is an integer comparison on rcond's exact binary value
 * (`digitsAtLeast`), so every engine prints the same. An exact tie cannot occur:
 * m^q·2^(q·e) = 10^−k needs 5^k to divide 1, so k = 0. An rcond outside (0, 1] is refused (the
 * parser already refuses it).
 *
 * The start and the bound on the search. With L the bit length of m and j = −(e + L), rcond lies
 * in [2^−(j+1), 2^−j), so d lies in (j·log10 2, (j + 1)·log10 2] and the start (j + 0.5)·LOG10_2
 * is within log10(2)/2 + 10^−13 < 0.1506 of d (j ≤ 1074 for every valid rcond, subnormals
 * included: the constant's error times j and the product's rounding are each below 3·10^−14).
 * At scale s the first n is then at most 0.1506·s + 1 from the answer: 2 steps at one decimal
 * (s = 10), 16 in the band (s = 100). A call makes one comparison for "below 0.1", at most two
 * for the band and at most t + 2 in the search, t the steps from the start: at most 7
 * comparisons outside the band and 21 in it (`CONDITIONING_FIGURE_MAX_COMPARISONS`). */
export function formatConditioningFigure(rcond: number): string {
  if (!(rcond > 0 && rcond <= 1)) throw new RangeError("rcond outside 0 < rcond <= 1");
  const [m, e, bits] = exactBinary(rcond);
  if (!digitsAtLeast(m, e, 1, 20)) return DIGITS_BELOW_FIRST_DECIMAL;
  const start = (-(e + bits) + 0.5) * LOG10_2;
  // 7.7 ≤ d ≤ 7.9; d = 7.9 exactly cannot occur, so "d ≤ 7.9" is "not d ≥ 7.9".
  if (digitsAtLeast(m, e, 77, 10) && !digitsAtLeast(m, e, 79, 10)) {
    const n = nearestStep(m, e, start, 100);
    const hundredths = n % 100;
    return `${(n / 100) | 0}.${hundredths < 10 ? "0" : ""}${hundredths}`;
  }
  const n = nearestStep(m, e, start, 10);
  return `${(n / 10) | 0}.${n % 10}`;
}
/** The derived bound on one call's integer comparisons (outside the band 7; in it 21). */
export const CONDITIONING_FIGURE_MAX_COMPARISONS = Object.freeze({ outsideBand: 7, inBand: 21 });
/** For tests: the integer comparisons one call of `formatConditioningFigure` makes. */
export function conditioningFigureComparisons(rcond: number): number {
  comparisons = 0;
  formatConditioningFigure(rcond);
  return comparisons;
}

export function locationText(location: NumericalHealthLocation): string {
  switch (location.kind) {
    case "node_dof": return nodeDofLocationText(location.node, location.dof);
    case "ref": return location.ref;
    case "text": return location.text;
  }
}
function locationsText(causes: readonly NumericalHealthCause[]): string {
  return causes.flatMap((c) => c.locations).map(locationText).join("; ");
}

/** The detail sentences of one case, in the design's order. `eligible` is the reader's
 * standing (the recovery passed, on the pressure-source route). `recovered`: the case's published
 * values come from the producer's recovery (the method the result records for it,
 * `integrityStatus.ts` `recoveredCaseIds`); an ordinary companion of a mixed pressure-source run was
 * solved by the ordinary solve alone, and its values are not the recovery's. */
export function caseDetailSentences(c: NumericalHealthCase, route: NumericalHealthRoute, eligible: boolean, recovered = false): string[] {
  const of = (kind: NumericalHealthCauseKind) => c.causes.filter((x) => x.kind === kind);
  const sentences: string[] = [];
  switch (c.state) {
    case "checks_passed":
      sentences.push(checksPassedText(c.case_id));
      break;
    case "sensitive": {
      sentences.push(sensitiveLeadText(c.case_id));
      if (!eligible) sentences.push(KEPT_FOR_INSPECTION_TEXT);
      const reasons: string[] = [];
      if (c.conditioning_sensitive || of("conditioning").length > 0) reasons.push(CONDITIONING_CAUSE_TEXT);
      if (of("load_fidelity").length > 0) reasons.push(loadFidelityCauseText(locationsText(of("load_fidelity"))));
      if (of("formation").length > 0) reasons.push(formationCauseText(locationsText(of("formation"))));
      if (of("formation_recovery").length > 0) reasons.push(formationRecoveryCauseText(locationsText(of("formation_recovery"))));
      sentences.push(...(reasons.length > 0 ? reasons : [SEE_DIAGNOSTIC_TEXT]), SENSITIVE_CLOSING_TEXT);
      break;
    }
    case "quality_unresolved":
      sentences.push(qualityUnresolvedLeadText(c.case_id));
      if (of("recovery_basis_unqualified").length > 0 || c.code === "NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED") sentences.push(RECOVERY_BASIS_UNQUALIFIED_TEXT);
      sentences.push(SEE_DIAGNOSTIC_TEXT, QUALITY_UNRESOLVED_CLOSING_TEXT);
      break;
    case "solve_failed":
      sentences.push(solveFailedLeadText(c.case_id));
      sentences.push(of("mechanism").length > 0 ? MECHANISM_TEXT : of("negative_energy").length > 0 ? NEGATIVE_ENERGY_TEXT : SEE_DIAGNOSTIC_TEXT);
      break;
    case "not_assessed":
      sentences.push(notAssessedText(c.case_id));
      break;
  }
  if (route === "pressure_source" && eligible && recovered) sentences.push(ELIGIBLE_RECOVERY_TEXT);
  return sentences;
}

export type NumericalHealthCaseView = Readonly<{
  caseId: string;
  state: NumericalHealthState;
  badge: NumericalHealthBadge;
  headline: string;
  sentences: readonly string[];
  /** The conditioning detail, for checks passed and sensitive cases with a figure. */
  conditioning: string | null;
  locations: readonly NumericalHealthLocation[];
  integrityDiagnosticId: string | null;
  /** The support-state line of the case's confirmation outcome,
   * with the solver's quoted reason where the outcome carries one, for a case with nonlinear supports
   * (`integrityStatus.ts` `supportStatesLine`), or the could-not-be-read line where no outcome could be
   * read for the case; null only where the record gives the case an outcome that takes no line or the
   * model is known to have no nonlinear support (`SupportStates`). */
  supportStates: SupportStatesLine | null;
}>;
export type NumericalHealthCombinationView = Readonly<{
  combinationId: string;
  state: NumericalHealthState;
  badge: NumericalHealthBadge;
  text: string;
}>;
/** The one derived presentation object every surface reads. */
export type NumericalHealthView = Readonly<{
  route: "generic" | "pressure_source";
  badge: NumericalHealthBadge;
  /** The header (count form; "Ordinary solve —" on pressure-source). */
  headline: string;
  /** The rail's short form, "Numerical health: {worst state}". */
  shortHeadline: string;
  /** Present only when the generic result is held back by its verdict alone. */
  outputSentence: string | null;
  /** No row badges on the pressure-source route: its values are the producer's recovery. */
  rowBadges: boolean;
  cases: readonly NumericalHealthCaseView[];
  combinations: readonly NumericalHealthCombinationView[];
  caseState: (caseId: string) => NumericalHealthState | null;
  combinationState: (combinationId: string) => NumericalHealthCombinationView | null;
  /** The reader's standing findings the health was read with (empty where the caller states none):
   * on the pressure-source route the derived summaries state them with the result's standing
   * (`summaryStanding.ts`). */
  findings: readonly string[];
  /** Whether the load case's published values are the producer's recovery (the `recoveredCases` the
   * view was read with): on the pressure-source route the case's detail says so, and the derived
   * summaries say so of that case's values and no other's. */
  caseRecovered: (caseId: string) => boolean;
}>;

/** The presentation of the generic and pressure-source routes; null for the retained and
 * unsupported routes, whose texts are unchanged. `verdictHold` is `numericalHealthHold`'s
 * condition: the generic result is not Current because of its verdict alone. `documentStatus` is the
 * document's own `numerical_quality.status` (undefined where it has none): where it is worse than
 * every case's state, the header, its short form and its badge state it, so the result's overall
 * state never reads better than the document says; each case keeps its own record's state. */
export function numericalHealthView(health: NumericalHealth | null, options: { eligible: boolean; verdictHold: boolean; supportStates?: SupportStates; recoveredCases?: ReadonlySet<string>; documentStatus?: unknown; findings?: readonly string[] }): NumericalHealthView | null {
  if (!health || (health.route !== "generic" && health.route !== "pressure_source")) return null;
  const route = health.route;
  const prefix = route === "pressure_source";
  const caseStates = new Map(health.cases.map((c) => [c.case_id, c.state]));
  const cases = health.cases.map((c): NumericalHealthCaseView => ({
    caseId: c.case_id,
    state: c.state,
    badge: badgeOf(c.state),
    headline: numericalHealthHeadline(c.state, prefix),
    sentences: caseDetailSentences(c, route, options.eligible, options.recoveredCases?.has(c.case_id) ?? false),
    conditioning: c.rcond !== null && (c.state === "checks_passed" || c.state === "sensitive") ? conditioningDetailText(formatConditioningFigure(c.rcond)) : null,
    locations: c.causes.flatMap((x) => x.locations),
    integrityDiagnosticId: c.integrity_diagnostic_id,
    // Fail closed: a caller that states nothing of the confirmations gives every case the could-not-be-read line.
    supportStates: supportStatesOf(options.supportStates ?? SUPPORT_STATES_UNREAD, c.case_id)
  }));
  // A withheld combination (or one with no state) keeps its existing finding and gets
  // no badge or detail of its own.
  const combinations = health.combinations.flatMap((m): NumericalHealthCombinationView[] => m.withheld || m.state === null ? [] : [{
    combinationId: m.combination_id,
    state: m.state,
    badge: badgeOf(m.state),
    // A case missing from numerical_quality reads "not assessed".
    text: combinationText(m.cases.map((caseId) => [caseId, caseStates.get(caseId) ?? "not_assessed"] as const))
  }]);
  const notPassed = health.cases.filter((c) => c.state !== "checks_passed").length;
  const byCombination = new Map(combinations.map((m) => [m.combinationId, m]));
  // The document's own status where it is worse than every case (a status the reader finds
  // contradicting its cases, NUMERICAL_AGGREGATE_CONTRADICTION); a token with no state is not assessed.
  const casesWorst = worstState(health.cases);
  const status = "documentStatus" in options ? documentStatusState(options.documentStatus) : casesWorst;
  const statusWorse = worseState(status, casesWorst) !== casesWorst;
  return Object.freeze({
    route,
    badge: statusWorse ? badgeOf(status) : headerBadge(health.cases),
    headline: statusWorse ? numericalHealthHeadline(status, prefix)
      : health.cases.length === 0 ? numericalHealthHeadline("not_assessed", prefix) : numericalHealthCountHeadline(stateCounts(health.cases), prefix),
    shortHeadline: numericalHealthHeadline(statusWorse ? status : casesWorst),
    outputSentence: route === "generic" && options.verdictHold && notPassed > 0 ? outputSentence(notPassed) : null,
    rowBadges: route === "generic",
    cases,
    combinations,
    caseState: (caseId: string) => caseStates.get(caseId) ?? null,
    combinationState: (combinationId: string) => byCombination.get(combinationId) ?? null,
    findings: Object.freeze([...(options.findings ?? [])]),
    caseRecovered: (caseId: string) => options.recoveredCases?.has(caseId) ?? false
  });
}

/** What the shell chip and the rail show instead of "Needs recompute". */
export type NumericalHealthHold = Readonly<{ headline: string; shortHeadline: string; outputSentence: string | null }>;

/** The chip and rail replacement predicate: every
 * Current requirement other than numerical eligibility holds, the Rust `verdict_only` is
 * true, and some load case is in a state other than the solver's checks passed (red, or grey for
 * not assessed). Anything else, including missing or malformed evidence, keeps "Needs recompute".
 * Admission is not read or changed here. */
export function numericalHealthHold(input: { isCurrent: boolean; otherCurrentRequirementsHold: boolean; health: NumericalHealth | null }): boolean {
  const { isCurrent, otherCurrentRequirementsHold, health } = input;
  return !isCurrent && otherCurrentRequirementsHold && health !== null && health.verdict_only
    && health.cases.some((c) => c.state !== "checks_passed");
}

/** The state the results table badges a row with: its load case's state, or its combination's
 * inherited state. Null where the table shows no row badge: the pressure-source route (its rows
 * are the producer's recovery), a row with no basis, or a basis with no state. */
export function rowHealthState(health: NumericalHealthView | null, row: Readonly<{ basis_ref?: ResultBasisRef }>): NumericalHealthState | null {
  if (!health || !health.rowBadges || !row.basis_ref) return null;
  const { ref_type: refType, ref_id: refId } = row.basis_ref;
  return refType === "load_case" ? health.caseState(refId)
    : refType === "combination" ? health.combinationState(refId)?.state ?? null : null;
}

/** What a result overlay in the viewport (result colour, reaction arrows) is given: the reader's
 * numerical standing of the result and the session's numerical health presentation of it. */
export type ResultOverlayStanding = Readonly<{ eligible: boolean; health: NumericalHealthView | null;
  /** The reader verdict's `integrity_bound` (release exit criterion 18), where the holder reads one. */
  integrityBound?: IntegrityBound | null }>;

/**
 * Whether a row's value may drive a result overlay. It reuses, and adds nothing to, the rules the
 * results surface already applies: the reader's numerical standing admits the result (when it does
 * not, the header says which outputs do not use the run and which carry each case's standing), the
 * numerical health indicator exists for the result's route, and the row's state is the solver's
 * checks passed. Anything missing fails closed.
 * Presentation only.
 */
export function overlayMayShowRow(standing: ResultOverlayStanding | null | undefined, row: Readonly<{ basis_ref?: ResultBasisRef }>): boolean {
  if (!standing || !standing.eligible || !standing.health) return false;
  if (!standing.health.rowBadges) return true;
  return rowHealthState(standing.health, row) === "checks_passed";
}

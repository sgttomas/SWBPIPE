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
  notEligibleCaseText,
  notEligibleHeadline,
  NUMERICAL_HEALTH_LABEL,
  STATED_HEALTH_STATE_TEXT,
  type NumericalHealthState,
  type StatedHealthState
} from "./numericalHealthText";
import type { MechanicsResult, ResultBasisRef } from "../../types";
import { documentStatusState, SUPPORT_STATES_UNREAD, supportStatesOf, worseState, type SupportStates, type SupportStatesLine } from "./integrityStatus";

export type { NumericalHealthState, StatedHealthState } from "./numericalHealthText";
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
  /** Whether the result reader's case check accepts the case's record (`reader_verdict.rs`
   * `ordinary_case_records`, through the Rust projection): false for a case the record does not
   * hold. The one rule (`statedCase`, REQ-023) reads it. */
  record_eligible: boolean;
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
    causes: arr(field(o, "causes")).map(cause),
    record_eligible: bool(field(o, "record_eligible"))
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
 * with takes the neutral grey style a not-assessed case has; there is no green badge. A case that is not
 * numerically eligible is grey too: the reader's finding is about its record or the result, not a
 * numerical trouble the solver found. */
export type NumericalHealthBadge = "red" | "grey";
/** The header's count order, which is also the order of the worst state. */
export const NUMERICAL_HEALTH_ORDER: readonly StatedHealthState[] = ["solve_failed", "quality_unresolved", "sensitive", "not_assessed", "not_eligible", "checks_passed"];

export function badgeOf(state: StatedHealthState): NumericalHealthBadge {
  return state === "checks_passed" || state === "not_assessed" || state === "not_eligible" ? "grey" : "red";
}
/** Red if any case is red, otherwise grey (no case, or every case found no problem or not assessed). */
export function headerBadge(cases: readonly Readonly<{ state: StatedHealthState }>[]): NumericalHealthBadge {
  return cases.some((c) => badgeOf(c.state) === "red") ? "red" : "grey";
}
export function worstState<S extends StatedHealthState>(cases: readonly Readonly<{ state: S }>[]): S {
  return (NUMERICAL_HEALTH_ORDER.find((s) => cases.some((c) => c.state === s)) ?? "not_assessed") as S;
}
/** The results line's state: the worst stated state of the cases of the health the route shows
 * (`statedCase`), and "not assessed" where there is none or it has no case. */
export function gatedState(health: Pick<NumericalHealthView, "cases"> | null | undefined): StatedHealthState {
  return health && health.cases.length > 0 ? worstState(health.cases.map((c) => ({ state: c.stated }))) : "not_assessed";
}

/** The header's counts, load cases each counted once. */
export function stateCounts(cases: readonly Readonly<{ state: StatedHealthState }>[]): [StatedHealthState, number][] {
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
  /** The solve's verdict's state for the case (the Rust projection's). */
  state: NumericalHealthState;
  /** The state the desktop states for the case (`statedCase`, REQ-023). */
  stated: StatedHealthState;
  /** Whether the case is stated as one whose solver checks found no problem. */
  passed: boolean;
  /** The reader's findings a case that is not numerically eligible is stated with; null otherwise. */
  notEligibleFindings: readonly string[] | null;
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
  /** The worst of its load cases' verdict states (the Rust projection's). */
  state: NumericalHealthState;
  /** Its stated state: "not numerically eligible" where its state is checks passed and any of its
   * load cases is stated so (`statedCase`). */
  stated: StatedHealthState;
  passed: boolean;
  notEligibleFindings: readonly string[] | null;
  badge: NumericalHealthBadge;
  /** Its stated state's words, as its badge shows them. */
  words: string;
  text: string;
}>;
/** How the desktop states one case or combination (REQ-023): the one rule every surface takes a
 * case's state from (`statedCase`). */
export type StatedCase = Readonly<{
  /** The solve's verdict's state. */
  state: NumericalHealthState;
  stated: StatedHealthState;
  passed: boolean;
  /** "result": a finding of the whole result; "record": the reader does not find the case's own
   * record eligible (a combination: one of its load cases'); null where the case is not stated
   * "not numerically eligible". */
  notEligible: "result" | "record" | null;
  /** The reader's findings it is stated with (the result's, or the case record's); empty otherwise. */
  findings: readonly string[];
  /** The state's words ("solver checks found no problem", …, "not numerically eligible"). */
  words: string;
  /** "Numerical health: {words}", with the findings where not numerically eligible. */
  headline: string;
  badge: NumericalHealthBadge;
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
  /** The verdict's state of a load case (the viewport's rule reads it, REQ-016); a surface that states a
   * case's state reads `statedCase`. */
  caseState: (caseId: string) => NumericalHealthState | null;
  combinationState: (combinationId: string) => NumericalHealthCombinationView | null;
  /** The stated case or combination of a basis; null where the health gives it no state. */
  statedCase: (basis: ResultBasisRef | null | undefined) => StatedCase | null;
  /** Whether the reader finds, against the result, what its cases' own states and records do not
   * account for: every case the verdict reports checks passed for is then stated with the result's
   * findings (`resultFindings`). Ordinary route only. */
  wholeResult: boolean;
  /** The reader's findings of the result: its standing findings less those a reading made without a
   * model raises of itself (`READING_WITHOUT_MODEL_FINDINGS`, only where the view was read so). */
  resultFindings: readonly string[];
  /** The reader's standing findings the health was read with (empty where the caller states none):
   * on the pressure-source route the derived summaries state them with the result's standing
   * (`summaryStanding.ts`). */
  findings: readonly string[];
  /** Whether the load case's published values are the producer's recovery (the `recoveredCases` the
   * view was read with): on the pressure-source route the case's detail says so, and the derived
   * summaries say so of that case's values and no other's. */
  caseRecovered: (caseId: string) => boolean;
}>;

/** The two reader findings a result's cases can account for (DEL-07-05 REQ-023); every other finding
 * the reader returns is of the whole result. */
export const NOT_QUALIFIED_FINDING = "NUMERICAL_INTEGRITY_NOT_QUALIFIED";
export const CASE_EVIDENCE_INCOMPLETE_FINDING = "NUMERICAL_CASE_EVIDENCE_INCOMPLETE";
/** The findings a reading made WITHOUT a model raises of itself (a reopened or recorded run,
 * `standaloneNumericalHealth`, `nativeReopen.ts` `restoredHistoricalStanding`): they are of the reading,
 * not of the result. Written once, and held by `numericalReadingCorpus.test.ts` and its native twin
 * (`core/model_operations/operation_applier/tests/numerical_reading_corpus.rs`): every committed result
 * document on the ordinary routes read without a model raises exactly these beyond what it raises read
 * with its model. A reading made with a model that raises either is a finding about the result. */
export const READING_WITHOUT_MODEL_FINDINGS: readonly string[] = Object.freeze(["REQUESTED_NUMERICAL_BASIS_UNAVAILABLE", "NUMERICAL_CASE_COVERAGE_INCOMPLETE"]);

/** Whether the reader's case check accepts a case's record: the reader's own check, carried per case
 * by the Rust projection (`reader_verdict.rs` `ordinary_case_records`). It accepts no case whose
 * state is not checks passed. */
function recordAccepted(c: NumericalHealthCase): boolean {
  return c.record_eligible;
}

/** The findings of the result, against its cases, that its cases do not account for (REQ-023):
 * every finding but NUMERICAL_INTEGRITY_NOT_QUALIFIED and NUMERICAL_CASE_EVIDENCE_INCOMPLETE, and either
 * of those where nothing in the cases accounts for it.
 * - NUMERICAL_INTEGRITY_NOT_QUALIFIED is accounted for only where some case is not checks passed or
 *   has a record the case check rejects. A document cannot carry it with every case checks passed and
 *   no NUMERICAL_AGGREGATE_CONTRADICTION: the reader raises it where the document's aggregate status is
 *   not checks passed, and the contradiction where that status is not the worst of its cases' states,
 *   which is checks passed when every case is (`reader_verdict.rs` `ordinary_findings`); with no case at
 *   all, no case is stated as passed.
 * - NUMERICAL_CASE_EVIDENCE_INCOMPLETE is accounted for only where some case's record is rejected,
 *   which includes every case not checks passed. A document cannot carry it otherwise: the reader
 *   raises it exactly where its case check rejects some case's record, the check this view reads. */
function unaccountedFindings(findings: readonly string[], cases: readonly NumericalHealthCase[]): string[] {
  const anyRejected = cases.some((c) => !recordAccepted(c));
  const anyNotPassed = cases.some((c) => c.state !== "checks_passed");
  return findings.filter((f) => !(f === NOT_QUALIFIED_FINDING && (anyNotPassed || anyRejected)) && !(f === CASE_EVIDENCE_INCOMPLETE_FINDING && anyRejected));
}

/** A stated case: the verdict's state, and whether and why it is stated "not numerically eligible". */
export function statedCaseOf(state: NumericalHealthState, notEligible: "result" | "record" | null = null, findings: readonly string[] = [], prefix = false): StatedCase {
  const s: StatedHealthState = notEligible ? "not_eligible" : state;
  return Object.freeze({
    state, stated: s, passed: s === "checks_passed", notEligible, findings: notEligible ? Object.freeze([...findings]) : Object.freeze([]),
    words: STATED_HEALTH_STATE_TEXT[s],
    headline: notEligible ? notEligibleHeadline(findings, prefix) : numericalHealthHeadline(state, prefix),
    badge: badgeOf(s)
  });
}

/** The presentation of the generic and pressure-source routes; null for the retained and
 * unsupported routes, whose texts are unchanged. `verdictHold` is `numericalHealthHold`'s
 * condition: the generic result is not Current because of its verdict alone. `documentStatus` is the
 * document's own `numerical_quality.status` (undefined where it has none): where it is worse than
 * every case's state, the header, its short form and its badge state it, so the result's overall
 * state never reads better than the document says; each case keeps its own record's state.
 * `readWithoutModel`: the standing and findings were read without a model (a reopened or recorded
 * run), so the findings that reading raises of itself are the reading's, not the result's.
 *
 * REQ-023, the one rule (`statedCase`): on the ordinary route a case the verdict reports checks passed
 * for is stated "not numerically eligible", grey, with the reader's findings, where the result is not
 * numerically eligible and the reader finds against it what its cases' own states and records do not
 * account for (`wholeResult`, the result's findings), or where the reader's case check rejects the
 * case's own record (the record's finding). A combination takes it from any of its load cases. */
export function numericalHealthView(health: NumericalHealth | null, options: { eligible: boolean; verdictHold: boolean; supportStates?: SupportStates; recoveredCases?: ReadonlySet<string>; documentStatus?: unknown; findings?: readonly string[]; readWithoutModel?: boolean }): NumericalHealthView | null {
  if (!health || (health.route !== "generic" && health.route !== "pressure_source")) return null;
  const route = health.route;
  const prefix = route === "pressure_source";
  const caseStates = new Map(health.cases.map((c) => [c.case_id, c.state]));
  const findings = Object.freeze([...(options.findings ?? [])]);
  const readingOwn = new Set(options.readWithoutModel ? READING_WITHOUT_MODEL_FINDINGS : []);
  const resultFindings = Object.freeze(findings.filter((f) => !readingOwn.has(f)));
  const wholeResult = route === "generic" && !options.eligible && unaccountedFindings(resultFindings, health.cases).length > 0;
  const statedOf = (c: NumericalHealthCase): StatedCase => {
    if (route !== "generic" || c.state !== "checks_passed") return statedCaseOf(c.state, null, [], prefix);
    if (wholeResult) return statedCaseOf(c.state, "result", resultFindings, prefix);
    if (!recordAccepted(c)) return statedCaseOf(c.state, "record", [CASE_EVIDENCE_INCOMPLETE_FINDING], prefix);
    return statedCaseOf(c.state, null, [], prefix);
  };
  const statedCases = new Map(health.cases.map((c) => [c.case_id, statedOf(c)]));
  const cases = health.cases.map((c): NumericalHealthCaseView => {
    const s = statedCases.get(c.case_id)!;
    return {
      caseId: c.case_id,
      state: c.state,
      stated: s.stated,
      passed: s.passed,
      notEligibleFindings: s.notEligible ? s.findings : null,
      badge: s.badge,
      headline: s.headline,
      sentences: s.notEligible ? [notEligibleCaseText(c.case_id, s.findings, s.notEligible)] : caseDetailSentences(c, route, options.eligible, options.recoveredCases?.has(c.case_id) ?? false),
      conditioning: c.rcond !== null && (c.state === "checks_passed" || c.state === "sensitive") ? conditioningDetailText(formatConditioningFigure(c.rcond)) : null,
      locations: c.causes.flatMap((x) => x.locations),
      integrityDiagnosticId: c.integrity_diagnostic_id,
      // Fail closed: a caller that states nothing of the confirmations gives every case the could-not-be-read line.
      supportStates: supportStatesOf(options.supportStates ?? SUPPORT_STATES_UNREAD, c.case_id)
    };
  });
  // A case missing from numerical_quality reads "not assessed".
  const caseStated = (caseId: string): StatedHealthState => statedCases.get(caseId)?.stated ?? caseStates.get(caseId) ?? "not_assessed";
  // A withheld combination (or one with no state) keeps its existing finding and gets
  // no badge or detail of its own.
  const statedCombinations = new Map<string, StatedCase>();
  const combinations = health.combinations.flatMap((m): NumericalHealthCombinationView[] => {
    if (m.withheld || m.state === null) return [];
    // A combination takes "not numerically eligible" from any of its load cases (where its own state is checks passed).
    const from = m.state === "checks_passed" ? m.cases.map((caseId) => statedCases.get(caseId)).find((s) => s?.notEligible) ?? null : null;
    const s = statedCaseOf(m.state, from?.notEligible ?? null, from?.findings ?? [], false);
    statedCombinations.set(m.combination_id, s);
    return [{
      combinationId: m.combination_id,
      state: m.state,
      stated: s.stated,
      passed: s.passed,
      notEligibleFindings: s.notEligible ? s.findings : null,
      badge: s.badge,
      words: s.words,
      text: combinationText(m.cases.map((caseId) => [caseId, caseStated(caseId)] as const))
    }];
  });
  const notPassed = health.cases.filter((c) => c.state !== "checks_passed").length;
  const byCombination = new Map(combinations.map((m) => [m.combinationId, m]));
  // The document's own status where it is worse than every case (a status the reader finds
  // contradicting its cases, NUMERICAL_AGGREGATE_CONTRADICTION); a token with no state is not assessed.
  const statedList = cases.map((c) => ({ state: c.stated }));
  const casesWorst = worstState(health.cases);
  const status = "documentStatus" in options ? documentStatusState(options.documentStatus) : casesWorst;
  const statusWorse = worseState(status, casesWorst) !== casesWorst;
  return Object.freeze({
    route,
    badge: statusWorse ? badgeOf(status) : headerBadge(statedList),
    headline: statusWorse ? numericalHealthHeadline(status, prefix)
      : health.cases.length === 0 ? numericalHealthHeadline("not_assessed", prefix) : numericalHealthCountHeadline(stateCounts(statedList), prefix),
    shortHeadline: statusWorse ? numericalHealthHeadline(status) : `${NUMERICAL_HEALTH_LABEL}: ${STATED_HEALTH_STATE_TEXT[worstState(statedList)]}`,
    outputSentence: route === "generic" && options.verdictHold && notPassed > 0 ? outputSentence(notPassed) : null,
    rowBadges: route === "generic",
    cases,
    combinations,
    caseState: (caseId: string) => caseStates.get(caseId) ?? null,
    combinationState: (combinationId: string) => byCombination.get(combinationId) ?? null,
    statedCase: (basis: ResultBasisRef | null | undefined) => !basis ? null
      : basis.ref_type === "load_case" ? statedCases.get(basis.ref_id) ?? null
      : basis.ref_type === "combination" ? statedCombinations.get(basis.ref_id) ?? null : null,
    wholeResult,
    resultFindings,
    findings,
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

/** The verdict's state of a row's load case, or its combination's inherited state, as the viewport's
 * rule reads it (`overlayMayShowRow`, REQ-016, REQ-017). Null where the table shows no row badge: the
 * pressure-source route (its rows are the producer's recovery), a row with no basis, or a basis with
 * no state. A surface that states a row's case reads `rowStatedCase`. */
export function rowHealthState(health: NumericalHealthView | null, row: Readonly<{ basis_ref?: ResultBasisRef }>): NumericalHealthState | null {
  if (!health || !health.rowBadges || !row.basis_ref) return null;
  const { ref_type: refType, ref_id: refId } = row.basis_ref;
  return refType === "load_case" ? health.caseState(refId)
    : refType === "combination" ? health.combinationState(refId)?.state ?? null : null;
}

/** A load case as Analyze's load/reference-state block states it: the worse of its published record's
 * own `solve_quality` and its stated state (`statedCase`, REQ-023), with whether that is a pass and its
 * words; "not assessed" where the health gives the case no state. */
export function statedAgainstRecord(health: NumericalHealthView | null | undefined, caseId: string, solveQuality: unknown): Readonly<{ passed: boolean; words: string }> {
  const s = health?.statedCase({ ref_type: "load_case", ref_id: caseId })?.stated ?? "not_assessed";
  const effective = worseState<StatedHealthState>(documentStatusState(solveQuality), s);
  return Object.freeze({ passed: effective === "checks_passed", words: STATED_HEALTH_STATE_TEXT[effective] });
}

/** How the results table states a row's case (`statedCase`, REQ-023): its badge, its Numerical
 * health and Standing cells, on the screen and in each CSV export. Null where the table shows no row
 * badge (as `rowHealthState`). */
export function rowStatedCase(health: NumericalHealthView | null, row: Readonly<{ basis_ref?: ResultBasisRef }>): StatedCase | null {
  if (!health || !health.rowBadges || !row.basis_ref) return null;
  return health.statedCase(row.basis_ref);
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

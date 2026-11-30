// DEL-07-05 REQ-019 and AC-005, by enumeration: every state AC-005 names, and the reader's aggregate
// contradiction, against every summary that states a standing (the support load summary, the
// displacement extremes, the headline values and Key results' support-state rows), on the screen and
// in its CSV. Each cell asserts the whole words: the standing beside the governing value, the second
// value or why none is given, and the line above the summary. One rule decides them all
// (`summaryStanding.ts`); this table is its check across the surfaces. Invented data only.
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { overlayModel, overlayResult, reaction, row } from "../../test-support/resultOverlayFixtures";
import demoDocument from "../../../../../fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json";
import type { MechanicsResult, PreviewModel, ResultBasisRef } from "../../types";
import { numericField, readCsv, textField, type ReadCsv } from "../../test/csvRead";
import { DisplacementExtremesPanel } from "./DisplacementExtremesPanel";
import { KeyResultsPanel } from "./KeyResultsPanel";
import { SUPPORT_STATE_ROW_KIND, supportStateRowStandings } from "./keyResults";
import { gatedState, numericalHealthView, parseNumericalHealth, type NumericalHealthState, type ResultOverlayStanding } from "./numericalHealth";
import { ResultsHeadline } from "./ResultsHeadline";
import { ResultsPanel, resultViewIdentity } from "./ResultsPanel";
import { SupportLoadSummaryPanel } from "./SupportLoadSummaryPanel";

const saved: string[] = [];
vi.mock("../result-export/csvSave", () => ({
  saveCsvTable: vi.fn(async (input: { text: string; fileName: string }) => {
    saved.push(input.text);
    return { mode: "browser", file_name: input.fileName, byte_count: new TextEncoder().encode(input.text).length };
  })
}));
afterEach(() => { cleanup(); saved.length = 0; });

const L1 = { ref_type: "load_case", ref_id: "load:L-1" } as const;
const L2 = { ref_type: "load_case", ref_id: "load:L-2" } as const;
const C1 = { ref_type: "combination", ref_id: "comb:C1" } as const;
const PASSED = "solver checks found no problem";

function model(): PreviewModel {
  return { ...overlayModel(), combinations: [{ id: "comb:C1", label: "Invented combination", factors: [] }] } as unknown as PreviewModel;
}

/** At support S-A and its node A, for each case: Fx, My, ux and one support-state row. L-2 governs the
 * maxima over the load cases, and C1, where present, over all; L-1 governs every minimum. The producer,
 * contract evidence, numerical quality and formulation basis are the committed demo document's, so the
 * reader routes the result as preview physics and the Results panel shows the numerical health it is
 * given, as the application's does (a result the reader cannot route shows none). */
function result(withCombination: boolean, documentStatus: string = "checks_passed"): MechanicsResult {
  type Case = readonly [ResultBasisRef, string, number, number, number];
  const cases: Case[] = [[L1, "L1", 10, 3, 1], [L2, "L2", 50, 7, 4], ...(withCombination ? [[C1, "C1", 80, 9, 6] as Case] : [])];
  return {
    ...overlayResult(cases.flatMap(([basis, key, force, moment, movement]) => [
      reaction("support:S-A", "Fx", force, "N", { id: `fx:${key}`, basis_ref: basis }),
      reaction("support:S-A", "My", moment, "N*m", { id: `my:${key}`, basis_ref: basis }),
      row(`ux:${key}`, "global_nodal_displacement_x", "node:A", movement, "mm", { basis_ref: basis }),
      row(`state:${key}`, SUPPORT_STATE_ROW_KIND, "support:S-A", 1, "state_code", { basis_ref: basis })
    ]), demoDocument.contract_evidence as Record<string, unknown>),
    producer: demoDocument.producer, numerical_quality: { ...demoDocument.numerical_quality, status: documentStatus }, formulation_basis: demoDocument.formulation_basis
  } as unknown as MechanicsResult;
}
/** The document's own numerical quality status a state's result carries: the worst of its cases, as the
 * solver writes it, or the status its health view was read with (the aggregate contradiction's). */
const DOCUMENT_STATUS: Readonly<Record<NumericalHealthState, string>> = { checks_passed: "checks_passed", not_assessed: "not_assessed", sensitive: "sensitive", quality_unresolved: "unresolved", solve_failed: "failed" };
function health(options: {
  route?: "generic" | "pressure_source"; eligible: boolean; states: Record<string, NumericalHealthState>;
  combination?: NumericalHealthState | null; findings?: string[]; recovered?: string[]; documentStatus?: string;
}): ResultOverlayStanding {
  const parsed = parseNumericalHealth({
    route: options.route ?? "generic", verdict_only: false,
    cases: Object.entries(options.states).map(([caseId, state]) => ({ case_id: caseId, state, code: null, integrity_diagnostic_id: null, rcond: null, digits: null, conditioning_sensitive: false, causes: [] })),
    combinations: options.combination === undefined ? [] : [{ combination_id: "comb:C1", state: options.combination, cases: ["load:L-1", "load:L-2"], withheld: false }]
  });
  return {
    eligible: options.eligible,
    health: numericalHealthView(parsed, {
      eligible: options.eligible, verdictHold: false, findings: options.findings ?? [], recoveredCases: new Set(options.recovered ?? []),
      ...(options.documentStatus ? { documentStatus: options.documentStatus } : {})
    })
  };
}

const LABEL = { L1: "Invented one (load:L-1)", L2: "Invented two (load:L-2)", C1: "Invented combination (comb:C1)" };
/** A case as a summary's cell names it: by its id (its whole name is the cell's title). */
const REF: Readonly<Record<string, string>> = { [LABEL.L1]: "load:L-1", [LABEL.L2]: "load:L-2", [LABEL.C1]: "comb:C1", L1: "load:L-1", L2: "load:L-2", C1: "comb:C1" };
/** What a cell shows: its words without those given to a screen reader alone. */
function shown(element: Element): string {
  const copy = element.cloneNode(true) as Element;
  copy.querySelectorAll(".visually-hidden").forEach((item) => item.remove());
  return (copy.textContent ?? "").replace(/\s+/gu, " ").trim();
}
const someNotPassed = (n: number, total: number) =>
  `${n} of ${total} cases here ${n === 1 ? "does" : "do"} not have "${PASSED}": each value is shown with its case's numerical health, and where such a case governs a value, the value among cases with "${PASSED}" is given beside it.`;
const RESULT_LINE = (finding: string) => `Result standing: not numerically eligible (${finding}). Every value here carries this standing.`;
const UNAVAILABLE = "Numerical standing unavailable: no numerical health is available for this result, so its values are historical.";

/** The second value as the screen gives it (its case, and the force, moment and movement values), or the
 * reason the CSV gives where none is given (none on screen). */
type Second = Readonly<{ screen: string; force: string; moment: string; movement: string }> | Readonly<{ csv: string }>;
type Standing = Readonly<{ text: string; short: string }>;
type Row = Readonly<{
  state: string;
  combination: boolean;
  standing: ResultOverlayStanding | null;
  /** The document's own numerical quality status, where it is not the worst of its cases'. */
  documentStatus?: string;
  /** The standing beside each maximum (of the governing case) and each minimum (L-1's). */
  max: Standing;
  min: Standing;
  /** Each case's standing, as its row in the support load summary states it, by case key. */
  cases: Readonly<Record<string, string>>;
  /** Beside each maximum: the value among the checks-passed cases, or why none is given. */
  maxSecond: Second;
  /** Beside each minimum (L-1 governs it, and no value is ever given beside it here): why none is given. */
  minSecond: string;
  /** The line above each summary. */
  line: string | null;
  /** The standing written beside each support-state row (Key results), by case key. */
  marks: Readonly<Record<string, string>>;
  /** Each support-state row's Numerical health cell in the row table's CSV, by case key. */
  rowHealth: Readonly<Record<string, string>>;
}>;

const P = (text: string, short: string): Standing => ({ text, short });
const CASE_PASSED = P(`Numerical health: ${PASSED}`, PASSED);
const NOT_NEEDED_MAX = `not needed: the maximum is of a case with "${PASSED}"`;
const NOT_NEEDED_MIN = `not needed: the minimum is of a case with "${PASSED}"`;
const NO_CASE = `not given: no case here has "${PASSED}"`;
const RESULT_REASON = "not given: each value here carries the result's standing";
const UNAVAILABLE_REASON = "not given: the numerical standing is unavailable";
const NOT_ELIGIBLE = (finding: string) => P(`Result standing: not numerically eligible (${finding}).`, "result not numerically eligible");
const NO_CASE_LINE = `No case here has "${PASSED}": each value is shown with its case's numerical health, and there is no value among such cases to give beside it.`;
const SENSITIVE = P("Numerical health: sensitive", "sensitive");
const UNRESOLVED = P("Numerical health: quality unresolved", "quality unresolved");
const NO_STATE = P("Numerical health: not assessed (the numerical health gives this combination no state)", "not assessed (no state given)");
const ELIGIBLE_RECOVERED = P("Result standing: numerically eligible; the values are the producer's recovery, which passed its own checks.", "result numerically eligible");
const ELIGIBLE = P("Result standing: numerically eligible.", "result numerically eligible");
const NO_HEALTH = P(UNAVAILABLE, "standing unavailable; historical");
const PS_FINDING = "SOURCE_BLOCKS_VALIDATED_INVOCATION_REQUIRED";
const CONTRADICTION = "NUMERICAL_AGGREGATE_CONTRADICTION";

const TABLE: readonly Row[] = [
  {
    state: "checks passed", combination: false, standing: health({ eligible: true, states: { "load:L-1": "checks_passed", "load:L-2": "checks_passed" } }),
    max: CASE_PASSED, min: CASE_PASSED, cases: { L1: CASE_PASSED.text, L2: CASE_PASSED.text },
    maxSecond: { csv: NOT_NEEDED_MAX }, minSecond: NOT_NEEDED_MIN, line: null, marks: {}, rowHealth: { L1: PASSED, L2: PASSED }
  },
  {
    state: "sensitive", combination: false, standing: health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive" } }),
    max: SENSITIVE, min: CASE_PASSED, cases: { L1: CASE_PASSED.text, L2: SENSITIVE.text },
    maxSecond: { screen: LABEL.L1, force: "10", moment: "3", movement: "1" }, minSecond: NOT_NEEDED_MIN,
    line: someNotPassed(1, 2), marks: { L2: SENSITIVE.text }, rowHealth: { L1: PASSED, L2: "sensitive" }
  },
  {
    state: "quality unresolved", combination: false, standing: health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "quality_unresolved" } }),
    max: UNRESOLVED, min: CASE_PASSED, cases: { L1: CASE_PASSED.text, L2: UNRESOLVED.text },
    maxSecond: { screen: LABEL.L1, force: "10", moment: "3", movement: "1" }, minSecond: NOT_NEEDED_MIN,
    line: someNotPassed(1, 2), marks: { L2: UNRESOLVED.text }, rowHealth: { L1: PASSED, L2: "quality unresolved" }
  },
  {
    state: "no case checks passed", combination: false, standing: health({ eligible: false, states: { "load:L-1": "sensitive", "load:L-2": "quality_unresolved" } }),
    max: UNRESOLVED, min: SENSITIVE, cases: { L1: SENSITIVE.text, L2: UNRESOLVED.text },
    maxSecond: { csv: NO_CASE }, minSecond: NO_CASE,
    line: NO_CASE_LINE, marks: { L1: SENSITIVE.text, L2: UNRESOLVED.text }, rowHealth: { L1: "sensitive", L2: "quality unresolved" }
  },
  {
    state: "a combination of cases in different states", combination: true,
    standing: health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive" }, combination: "sensitive" }),
    max: SENSITIVE, min: CASE_PASSED, cases: { L1: CASE_PASSED.text, L2: SENSITIVE.text, C1: SENSITIVE.text },
    maxSecond: { screen: LABEL.L1, force: "10", moment: "3", movement: "1" }, minSecond: NOT_NEEDED_MIN,
    line: someNotPassed(2, 3), marks: { L2: SENSITIVE.text, C1: SENSITIVE.text }, rowHealth: { L1: PASSED, L2: "sensitive", C1: "sensitive" }
  },
  {
    state: "a combination with no state", combination: true,
    standing: health({ eligible: true, states: { "load:L-1": "checks_passed", "load:L-2": "checks_passed" }, combination: null }),
    max: NO_STATE, min: CASE_PASSED, cases: { L1: CASE_PASSED.text, L2: CASE_PASSED.text, C1: NO_STATE.text },
    maxSecond: { screen: LABEL.L2, force: "50", moment: "7", movement: "4" }, minSecond: NOT_NEEDED_MIN,
    line: someNotPassed(1, 3), marks: { C1: NO_STATE.text }, rowHealth: { L1: PASSED, L2: PASSED, C1: "" }
  },
  {
    state: "the pressure-source route, eligible", combination: false,
    standing: health({ route: "pressure_source", eligible: true, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive" }, recovered: ["load:L-2"] }),
    max: ELIGIBLE_RECOVERED, min: ELIGIBLE, cases: { L1: ELIGIBLE.text, L2: ELIGIBLE_RECOVERED.text },
    maxSecond: { csv: RESULT_REASON }, minSecond: RESULT_REASON, line: null, marks: {}, rowHealth: { L1: "", L2: "" }
  },
  {
    state: "the pressure-source route, not eligible", combination: false,
    standing: health({ route: "pressure_source", eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "checks_passed" }, findings: [PS_FINDING] }),
    max: NOT_ELIGIBLE(PS_FINDING), min: NOT_ELIGIBLE(PS_FINDING), cases: { L1: NOT_ELIGIBLE(PS_FINDING).text, L2: NOT_ELIGIBLE(PS_FINDING).text },
    maxSecond: { csv: RESULT_REASON }, minSecond: RESULT_REASON, line: RESULT_LINE(PS_FINDING),
    marks: { L1: NOT_ELIGIBLE(PS_FINDING).text, L2: NOT_ELIGIBLE(PS_FINDING).text }, rowHealth: { L1: "", L2: "" }
  },
  {
    state: "no indicator", combination: false, standing: { eligible: true, health: null },
    max: NO_HEALTH, min: NO_HEALTH, cases: { L1: UNAVAILABLE, L2: UNAVAILABLE },
    maxSecond: { csv: UNAVAILABLE_REASON }, minSecond: UNAVAILABLE_REASON, line: UNAVAILABLE,
    marks: { L1: UNAVAILABLE, L2: UNAVAILABLE }, rowHealth: { L1: "", L2: "" }
  },
  {
    state: "the reader's aggregate contradiction", combination: false,
    standing: health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "checks_passed" }, findings: [CONTRADICTION], documentStatus: "unresolved" }), documentStatus: "unresolved",
    max: NOT_ELIGIBLE(CONTRADICTION), min: NOT_ELIGIBLE(CONTRADICTION), cases: { L1: NOT_ELIGIBLE(CONTRADICTION).text, L2: NOT_ELIGIBLE(CONTRADICTION).text },
    maxSecond: { csv: RESULT_REASON }, minSecond: RESULT_REASON, line: RESULT_LINE(CONTRADICTION),
    marks: { L1: NOT_ELIGIBLE(CONTRADICTION).text, L2: NOT_ELIGIBLE(CONTRADICTION).text }, rowHealth: { L1: "", L2: "" }
  }
];

const governing = (item: Row) => (item.combination ? { key: "C1" as const, force: "80", moment: "9", movement: "6" } : { key: "L2" as const, force: "50", moment: "7", movement: "4" });
const MAX_NAME = `Largest among cases with "${PASSED}"`;
const MIN_NAME = `Smallest among cases with "${PASSED}"`;
const SECOND_COLUMN = (label: string) => `${label}, ${label.endsWith("min") ? "smallest" : "largest"} among cases with "${PASSED}"`;
const CASE_KEYS: Readonly<Record<string, string>> = { L1: "load_case:load:L-1", L2: "load_case:load:L-2", C1: "combination:comb:C1" };

/** A standing note: its title is the whole statement; its visible span the short form. */
function note(element: HTMLElement): Standing {
  return { text: element.getAttribute("title") ?? "", short: element.querySelector("[aria-hidden='true']")!.textContent ?? "" };
}

/** The CSV a panel's export button saves. */
async function exported(button: HTMLElement): Promise<string> {
  const before = saved.length;
  await act(async () => { fireEvent.click(button); });
  await waitFor(() => expect(saved.length).toBe(before + 1));
  return saved[saved.length - 1];
}
const lineOf = (csv: ReadCsv, name: string) => csv.rows.find((cells) => textField(csv, cells, "Row") === name) ?? null;
/** A row of the results table's CSV, by its result id. */
const rowOf = (csv: ReadCsv, id: string) => csv.rows.find((cells) => textField(csv, cells, "Result id") === id) ?? null;

describe.each(TABLE)("$state", (item) => {
  const data = result(item.combination, item.documentStatus ?? DOCUMENT_STATUS[gatedState(item.standing?.health)]);
  const at = governing(item);
  const keys = ["L1", "L2", ...(item.combination ? ["C1"] : [])];

  it("support load summary: screen", () => {
    const view = render(<SupportLoadSummaryPanel model={model()} result={data} standing={item.standing} />);
    const panel = within(view.container);
    for (const [column, max, min] of [["Fx", at.force, "10"], ["My", at.moment, "3"]] as const) {
      // The cell's number (its unit is the column's), then its case's id; the whole name is its title.
      expect(shown(panel.getByTestId(`support-load-extreme-max-${column}`)).startsWith(`${max}${REF[at.key]}`), column).toBe(true);
      expect(panel.getByTestId(`support-load-extreme-max-${column}`).querySelector(".summary-case")!.getAttribute("title")).toBe(LABEL[at.key]);
      expect(note(panel.getByTestId(`support-load-extreme-max-${column}-standing`))).toEqual(item.max);
      expect(shown(panel.getByTestId(`support-load-extreme-min-${column}`)).startsWith(`${min}${REF.L1}`), column).toBe(true);
      expect(note(panel.getByTestId(`support-load-extreme-min-${column}-standing`))).toEqual(item.min);
      expect(panel.queryByTestId(`support-load-extreme-min-${column}-checks-passed`)).toBeNull();
      const second = panel.queryByTestId(`support-load-extreme-max-${column}-checks-passed`);
      if ("screen" in item.maxSecond) expect(shown(second!)).toBe(`${MAX_NAME}: ${column === "Fx" ? `${item.maxSecond.force} N` : `${item.maxSecond.moment} N*m`}, ${REF[item.maxSecond.screen]}`);
      else expect(second).toBeNull();
    }
    for (const key of keys) expect(panel.getByTestId(`support-load-row-standing-${CASE_KEYS[key]}`).getAttribute("title"), key).toBe(item.cases[key]);
    const line = panel.queryByTestId("support-load-standing-line");
    if (item.line === null) expect(line).toBeNull(); else expect(line).toHaveTextContent(item.line);
  });

  it("support load summary: the shown support's CSV and every support's", async () => {
    const view = render(<SupportLoadSummaryPanel model={model()} result={data} standing={item.standing} />);
    const csv = readCsv(await exported(within(view.container).getByTestId("support-load-export-csv")));
    for (const [which, standing, force, moment] of [["maximum", item.max, at.force, at.moment], ["minimum", item.min, "10", "3"]] as const) {
      const line = lineOf(csv, which)!;
      expect(numericField(csv, line, "Fx").field).toBe(force);
      expect(numericField(csv, line, "My").field).toBe(moment);
      expect(textField(csv, line, "Fx standing")).toBe(standing.text);
      expect(textField(csv, line, "My standing")).toBe(standing.text);
    }
    // Both lines of the values among the checks-passed cases are always there: a value, or why none is given.
    const maxSecond = lineOf(csv, "maximum, checks passed")!;
    const minSecond = lineOf(csv, "minimum, checks passed")!;
    expect(textField(csv, maxSecond, "Case")).toBe(MAX_NAME);
    expect(textField(csv, minSecond, "Case")).toBe(MIN_NAME);
    expect(numericField(csv, maxSecond, "Fx").field).toBe("screen" in item.maxSecond ? item.maxSecond.force : item.maxSecond.csv);
    expect(numericField(csv, maxSecond, "My").field).toBe("screen" in item.maxSecond ? item.maxSecond.moment : item.maxSecond.csv);
    expect(numericField(csv, minSecond, "Fx").field).toBe(item.minSecond);
    expect(numericField(csv, minSecond, "My").field).toBe(item.minSecond);
    for (const key of keys) {
      const caseLine = csv.rows.find((cells) => textField(csv, cells, "Row") === "case" && textField(csv, cells, "Case key") === CASE_KEYS[key])!;
      expect(textField(csv, caseLine, "Standing"), key).toBe(item.cases[key]);
    }
    // Every support in one file: support S-A's case rows carry the same standing.
    const all = readCsv(await exported(within(view.container).getByTestId("support-load-export-csv-all")));
    const rows = all.rows.filter((cells) => textField(all, cells, "Support id") === "support:S-A");
    expect(rows.map((cells) => textField(all, cells, "Case key"))).toEqual(keys.map((key) => CASE_KEYS[key]));
    expect(rows.map((cells) => textField(all, cells, "Standing"))).toEqual(keys.map((key) => item.cases[key]));
  });

  it("displacement extremes: screen", () => {
    const view = render(<DisplacementExtremesPanel model={model()} result={data} standing={item.standing} />);
    const panel = within(view.container);
    expect(shown(panel.getByTestId("displacement-extremes-cell-node:A-ux-max")).startsWith(`${at.movement}${REF[at.key]}`)).toBe(true);
    expect(panel.getByTestId("displacement-extremes-cell-node:A-ux-max").querySelector(".summary-case")!.getAttribute("title")).toBe(LABEL[at.key]);
    expect(note(panel.getByTestId("displacement-extremes-cell-node:A-ux-max-standing"))).toEqual(item.max);
    expect(shown(panel.getByTestId("displacement-extremes-cell-node:A-ux-min")).startsWith(`1${REF.L1}`)).toBe(true);
    expect(note(panel.getByTestId("displacement-extremes-cell-node:A-ux-min-standing"))).toEqual(item.min);
    expect(panel.queryByTestId("displacement-extremes-cell-node:A-ux-min-checks-passed")).toBeNull();
    const second = panel.queryByTestId("displacement-extremes-cell-node:A-ux-max-checks-passed");
    if ("screen" in item.maxSecond) expect(shown(second!)).toBe(`${MAX_NAME}: ${item.maxSecond.movement} mm, ${REF[item.maxSecond.screen]}`);
    else expect(second).toBeNull();
    for (const key of keys) expect(panel.getByTestId(`displacement-extremes-case-standing-${CASE_KEYS[key]}`).getAttribute("title"), key).toBe(item.cases[key]);
    const line = panel.queryByTestId("displacement-extremes-standing-line");
    if (item.line === null) expect(line).toBeNull(); else expect(line).toHaveTextContent(item.line);
  });

  it("displacement extremes: CSV", async () => {
    const view = render(<DisplacementExtremesPanel model={model()} result={data} standing={item.standing} />);
    const csv = readCsv(await exported(within(view.container).getByTestId("displacement-extremes-export-csv")));
    const nodeA = csv.rows.find((cells) => textField(csv, cells, "Node id") === "node:A")!;
    expect(numericField(csv, nodeA, "ux max").field).toBe(at.movement);
    expect(textField(csv, nodeA, "ux max standing")).toBe(item.max.text);
    expect(numericField(csv, nodeA, "ux min").field).toBe("1");
    expect(textField(csv, nodeA, "ux min standing")).toBe(item.min.text);
    expect(numericField(csv, nodeA, SECOND_COLUMN("ux max")).field).toBe("screen" in item.maxSecond ? item.maxSecond.movement : item.maxSecond.csv);
    expect(textField(csv, nodeA, `${SECOND_COLUMN("ux max")} case`)).toBe("screen" in item.maxSecond ? item.maxSecond.screen : "");
    expect(numericField(csv, nodeA, SECOND_COLUMN("ux min")).field).toBe(item.minSecond);
    expect(textField(csv, nodeA, `${SECOND_COLUMN("ux min")} case`)).toBe("");
  });

  it("headline values: screen", () => {
    const view = render(<ResultsHeadline model={model()} result={data} standing={item.standing} />);
    const panel = within(view.container);
    const values = [
      ["support-force", `${at.force} N`, "Fx at support support:S-A", "force", "N"],
      ["support-moment", `${at.moment} N*m`, "My at support support:S-A", "moment", "N*m"],
      ["displacement", `${at.movement} mm`, "ux at node node:A", "movement", "mm"]
    ] as const;
    for (const [id, value, place, key, unit] of values) {
      expect(panel.getByTestId(`results-headline-${id}-value`)).toHaveTextContent(value);
      expect(note(panel.getByTestId(`results-headline-${id}-standing`))).toEqual(item.max);
      const second = panel.queryByTestId(`results-headline-${id}-checks-passed`);
      if ("screen" in item.maxSecond) expect(second).toHaveTextContent(`${MAX_NAME}: ${item.maxSecond[key]} ${unit}, ${place}, ${item.maxSecond.screen}`, { normalizeWhitespace: true });
      else expect(second).toBeNull();
    }
    const line = panel.queryByTestId("results-headline-standing-line");
    if (item.line === null) expect(line).toBeNull(); else expect(line).toHaveTextContent(item.line);
    // What the headline is of, and what it leaves out, in its own words.
    expect(panel.getByTestId("results-headline-basis").textContent).toBe("The largest magnitudes among the emitted global components (each a component, not the resultant) of the solved cases, "
      + "each with the numerical standing that applies to it; range envelopes and unsigned or bounded combinations are left out. A maximum of values, not a check: no limit is applied.");
  });

  it("Key results' support-state rows: screen and CSV, with the numerical health the application gives the Results panel", async () => {
    const standings = supportStateRowStandings(data, item.standing);
    expect(standings).toEqual(Object.fromEntries(Object.entries(item.marks).map(([key, text]) => [`state:${key}`, text])));
    const view = render(<ResultsPanel result={data} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => undefined}
      numericalHealth={item.standing?.health ?? null}
      viewRequest={{ viewKey: resultViewIdentity(data)!, serial: 1, runId: data.run_id, kind: SUPPORT_STATE_ROW_KIND, standings }} />);
    const panel = within(view.container);
    for (const key of keys) {
      // The words are said once: not beside a badge that already says them.
      const mark = panel.queryByTestId(`result-row-standing-state:${key}`);
      const badged = item.marks[key] !== undefined && item.marks[key] === `Numerical health: ${item.rowHealth[key]}`;
      if (item.marks[key] && !badged) expect(mark, key).toHaveTextContent(item.marks[key]); else expect(mark, key).toBeNull();
    }
    const buttons = [...view.container.querySelectorAll<HTMLElement>("[data-testid^='result-group-'][data-testid$='-export-csv']")];
    const tables: ReadCsv[] = [];
    for (const button of buttons) tables.push(readCsv(await exported(button)));
    for (const key of keys) {
      const found = tables.flatMap((csv) => { const cells = rowOf(csv, `state:${key}`); return cells ? [{ csv, cells }] : []; });
      expect(found, key).toHaveLength(1);
      const { csv, cells } = found[0];
      expect(textField(csv, cells, "Standing"), key).toBe(item.marks[key] ?? "");
      expect(textField(csv, cells, "Numerical health"), key).toBe(item.rowHealth[key]);
    }
  });

  it("Key results' line", () => {
    const view = render(<KeyResultsPanel model={model()} result={data} standing={item.standing} everySolve={false} onEverySolveChange={() => undefined}
      onShowRatioContour={() => undefined} onShowDeflectedShape={() => undefined} onShowSupport={() => undefined} onShowContactStatus={() => undefined}
      onOpenTable={() => undefined} onBackToEditing={() => undefined} onOpenRuleChecks={() => undefined} onClose={() => undefined} />);
    const line = within(view.container).queryByTestId("key-results-standing");
    const whole = item.line !== null && (item.line.startsWith("Result standing") || item.line === UNAVAILABLE) ? item.line : null;
    if (item.standing?.health) {
      expect(line).toHaveTextContent([item.standing.health.headline, whole].filter(Boolean).join(". "));
    } else {
      expect(line).toHaveTextContent(UNAVAILABLE);
    }
  });
});
describe("a document whose own numerical quality is worse than every case's", () => {
  const contradiction = TABLE.find((item) => item.state === "the reader's aggregate contradiction")!;
  it("reads as a pass on none of the four summaries and in none of their CSVs", async () => {
    const data = result(false, "unresolved");
    const view = render(
      <>
        <ResultsHeadline model={model()} result={data} standing={contradiction.standing} />
        <SupportLoadSummaryPanel model={model()} result={data} standing={contradiction.standing} />
        <DisplacementExtremesPanel model={model()} result={data} standing={contradiction.standing} />
        <KeyResultsPanel model={model()} result={data} standing={contradiction.standing} everySolve={false} onEverySolveChange={() => undefined}
          onShowRatioContour={() => undefined} onShowDeflectedShape={() => undefined} onShowSupport={() => undefined} onShowContactStatus={() => undefined}
          onOpenTable={() => undefined} onBackToEditing={() => undefined} onOpenRuleChecks={() => undefined} onClose={() => undefined} />
        <ResultsPanel result={data} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => undefined}
          numericalHealth={contradiction.standing!.health}
          viewRequest={{ viewKey: resultViewIdentity(data)!, serial: 1, runId: data.run_id, kind: SUPPORT_STATE_ROW_KIND, standings: supportStateRowStandings(data, contradiction.standing) }} />
      </>
    );
    // Every title and every word on screen, the hidden statements included, but for the Results panel's
    // numerical health detail: there each case's detail is its own state's sentence (REQ-023's words), on
    // main and left by this change; one rule for the indicator, the row tables and the summaries is the
    // lane's next results piece. The row table, the headline line and the standing statement are read.
    const screenRead = view.container.cloneNode(true) as Element;
    screenRead.querySelectorAll("[data-testid='numerical-health-detail']").forEach((element) => element.remove());
    expect(view.container.querySelectorAll("[data-testid='result-row-standing-state:L1'], [data-testid='numerical-result-standing']")).toHaveLength(2);
    const titles = [...screenRead.querySelectorAll("[title]")].map((element) => element.getAttribute("title")).join("\n");
    expect(screenRead.textContent).not.toContain(PASSED);
    expect(titles).not.toContain(PASSED);
    const buttons = [...view.container.querySelectorAll<HTMLElement>("button[data-testid$='export-csv'], button[data-testid$='export-csv-all']")];
    expect(buttons.length).toBeGreaterThanOrEqual(4);
    expect(buttons.some((button) => button.getAttribute("data-testid")?.startsWith("result-group-"))).toBe(true);
    // Names that say which cases a second value is taken over, never a value's standing: the displacement
    // CSV's second-value columns and the support CSV's lines of them (each cell beside them says why
    // none is given here).
    const naming = /^(Largest|Smallest) among cases with |^(ux|uy|uz|rx|ry|rz) (max|min), (largest|smallest) among cases with /u;
    for (const button of buttons) {
      const csv = readCsv(await exported(button));
      // Every column of every row, the row tables' Numerical health and Standing included.
      const cells = csv.rows.flatMap((cells) => cells.filter((cell) => !naming.test(cell)));
      expect(cells.join("\n"), button.getAttribute("data-testid") ?? "").not.toContain(PASSED);
      expect(csv.header.filter((name) => !naming.test(name)).join("\n")).not.toContain(PASSED);
    }
    expect(screen.getByTestId("support-load-standing-line")).toHaveTextContent(RESULT_LINE("NUMERICAL_AGGREGATE_CONTRADICTION"));
  });
});

describe("given case from round two's reviews", () => {
  it("reader C's document: the committed demo result with only its status changed to sensitive; no column of the contact rows' CSV states the case's own pass", async () => {
    const { readFileSync } = await import("node:fs");
    const { resolve } = await import("node:path");
    const { numericalResultStanding } = await import("./resultStanding");
    const { rememberReceivedText } = await import("./resultReader");
    const { readNumericalHealth } = await import("./numericalHealth");
    const root = resolve(__dirname, "../../../../..");
    const source = JSON.parse(readFileSync(resolve(root, "fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json"), "utf8"));
    source.numerical_quality.status = "sensitive";
    const text = JSON.stringify(source);
    const demo = JSON.parse(text) as MechanicsResult;
    rememberReceivedText(demo, text);
    const demoModel = JSON.parse(readFileSync(resolve(root, "fixtures/product_preview/invented_demo_model.json"), "utf8")) as PreviewModel;
    const verdict = numericalResultStanding(demo, demoModel);
    expect(verdict.eligible).toBe(false);
    expect(verdict.findings).toEqual(["NUMERICAL_INTEGRITY_NOT_QUALIFIED", "NUMERICAL_AGGREGATE_CONTRADICTION"]);
    const demoHealth = numericalHealthView(readNumericalHealth(demo, verdict.findings), { eligible: false, verdictHold: false, documentStatus: "sensitive", findings: verdict.findings })!;
    expect(demoHealth.cases.map((item) => item.state)).toEqual(["checks_passed", "checks_passed"]);
    const standings = supportStateRowStandings(demo, { eligible: false, health: demoHealth });
    const words = "Result standing: not numerically eligible (NUMERICAL_INTEGRITY_NOT_QUALIFIED, NUMERICAL_AGGREGATE_CONTRADICTION).";
    // Reader C's four rows: state codes 3 and 1 at NL-130-FRIC and NL-140, in load:L-100 and load:L-200.
    expect(standings).toEqual({
      "result:nonlinear-support:support-NL-130-FRIC:state-code": words,
      "result:nonlinear-support:support-NL-140:state-code": words,
      "result:loadcase:load-L-200:nonlinear-support:support-NL-130-FRIC:state-code": words,
      "result:loadcase:load-L-200:nonlinear-support:support-NL-140:state-code": words
    });
    const view = render(<ResultsPanel result={demo} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => undefined} numericalHealth={demoHealth}
      viewRequest={{ viewKey: resultViewIdentity(demo)!, serial: 1, runId: demo.run_id, kind: SUPPORT_STATE_ROW_KIND, standings }} />);
    let found = 0;
    for (const button of [...view.container.querySelectorAll<HTMLElement>("[data-testid^='result-group-'][data-testid$='-export-csv']")]) {
      const csv = readCsv(await exported(button));
      for (const cells of csv.rows) {
        const id = textField(csv, cells, "Result id");
        if (!(id in standings)) continue;
        // Reader C captured ["solver checks found no problem", <words>] here at f512164690.
        expect([textField(csv, cells, "Numerical health"), textField(csv, cells, "Standing")], id).toEqual(["", words]);
        expect(cells.join("\n")).not.toContain(PASSED);
        found += 1;
      }
    }
    expect(found).toBe(4);
  });
});

describe("given cases from round one's reviews", () => {
  it("reader A's edge: a support whose only rows are of a case that is not checks passed is given \"none\" beside its value, on screen and in its CSV", async () => {
    // S-A has L-1 (checks passed) rows; S-C has only an L-2 (sensitive) Fz row, and no L-1 row.
    const data = overlayResult([
      reaction("support:S-A", "Fy", 10, "N", { id: "fy:A:L1", basis_ref: L1 }),
      reaction("support:S-A", "Fy", -10, "N", { id: "fy:A:L2", basis_ref: L2 }),
      reaction("support:S-C", "Fz", -19, "N", { id: "fz:C:L2", basis_ref: L2 })
    ]);
    const standing = health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive" } });
    const view = render(<SupportLoadSummaryPanel model={model()} result={data} standing={standing} focusSupportId="support:S-C" focusRequest={1} />);
    const panel = within(view.container);
    expect(panel.getByTestId("support-load-standing-line")).toHaveTextContent(someNotPassed(1, 2));
    expect(note(panel.getByTestId("support-load-extreme-max-Fz-standing"))).toEqual({ text: "Numerical health: sensitive", short: "sensitive" });
    expect(panel.getByTestId("support-load-extreme-max-Fz-checks-passed")).toHaveTextContent(`${MAX_NAME}: none`);
    expect(panel.getByTestId("support-load-extreme-min-Fz-checks-passed")).toHaveTextContent(`Smallest among cases with "${PASSED}": none`);
    const csv = readCsv(await exported(panel.getByTestId("support-load-export-csv")));
    expect(textField(csv, csv.rows[0], "Support id")).toBe("support:S-C");
    expect(numericField(csv, lineOf(csv, "maximum, checks passed")!, "Fz").field).toBe(`none among cases with "${PASSED}"`);
    expect(numericField(csv, lineOf(csv, "minimum, checks passed")!, "Fz").field).toBe(`none among cases with "${PASSED}"`);
  });

  it("reader B's probe 4: the line counts only the cases that can enter the extremes, never a range envelope", () => {
    const envelope = { coordinate_system: "global", component: "Fx", location: "node", basis: "explicit_user_range_envelope", sign_convention: "invented" };
    const data = overlayResult([
      reaction("support:S-A", "Fx", 10, "N", { id: "fx:L2", basis_ref: L2 }),
      reaction("support:S-A", "Fx", 99, "N", { id: "fx:ENV", basis_ref: C1, metadata: envelope })
    ]);
    // The envelope reads checks passed; L-2, the only case that can enter the extremes, does not.
    const standing = health({ eligible: false, states: { "load:L-2": "sensitive" }, combination: "checks_passed" });
    const view = render(<SupportLoadSummaryPanel model={model()} result={data} standing={standing} />);
    expect(within(view.container).getByTestId("support-load-standing-line")).toHaveTextContent(`No case here has "${PASSED}": each value is shown with its case's numerical health, and there is no value among such cases to give beside it.`);
    expect(within(view.container).queryByTestId("support-load-extreme-max-Fx-checks-passed")).toBeNull();
  });

  it("reader B's probe 2: on the committed mixed pressure-source run, only the recovered case is said to be the producer's recovery", async () => {
    const { readFileSync } = await import("node:fs");
    const { resolve } = await import("node:path");
    const { recoveredCaseIds } = await import("./integrityStatus");
    const { summaryStanding } = await import("./summaryStanding");
    const raw = JSON.parse(readFileSync(resolve(__dirname, "../../../../../fixtures/product_preview/pressure_source/physics_source/mixed-sparse_interactive.raw.json"), "utf8")) as MechanicsResult;
    const recovered = [...recoveredCaseIds(raw)];
    expect(recovered).toEqual(["case"]);
    const standing = health({ route: "pressure_source", eligible: true, states: { "case": "sensitive", "case:ordinary-pressure": "checks_passed" }, recovered });
    expect(summaryStanding(standing, { ref_type: "load_case", ref_id: "case" }).text).toBe("Result standing: numerically eligible; the values are the producer's recovery, which passed its own checks.");
    expect(summaryStanding(standing, { ref_type: "load_case", ref_id: "case:ordinary-pressure" }).text).toBe("Result standing: numerically eligible.");
  });
});

describe("the screen: a standing that is not a pass is unmistakable, and a cell is no taller than its words", () => {
  it("gives each standing that is not a pass the health badge's tone, a pass none, and breaks no line after a block of its own", () => {
    const expected: Readonly<Record<string, string | null>> = {
      "checks passed": null, "sensitive": "red", "quality unresolved": "red", "a combination of cases in different states": "red",
      "no case checks passed": "red", "a combination with no state": "grey", "the pressure-source route, eligible": null, "the pressure-source route, not eligible": "red",
      "no indicator": "grey", "the reader's aggregate contradiction": "red"
    };
    for (const item of TABLE) {
      const data = result(item.combination);
      const view = render(
        <>
          <SupportLoadSummaryPanel model={model()} result={data} standing={item.standing} />
          <DisplacementExtremesPanel model={model()} result={data} standing={item.standing} />
          <ResultsHeadline model={model()} result={data} standing={item.standing} />
        </>
      );
      for (const id of ["support-load-extreme-max-Fx-standing", "displacement-extremes-cell-node:A-ux-max-standing", "results-headline-support-force-standing"]) {
        const shown = within(view.container).getByTestId(id).querySelector("[aria-hidden='true']")!;
        expect(shown.getAttribute("data-badge"), `${item.state}: ${id}`).toBe(expected[item.state]);
        expect(shown.classList.contains("numerical-health-badge"), `${item.state}: ${id}`).toBe(expected[item.state] !== null);
      }
      // In a summary's cells each small is a block of its own (styles.css): a line break after one adds a blank line.
      expect(view.container.querySelectorAll("td small + br, td small ~ br").length, item.state).toBe(0);
      // The headline sets the standing apart from the words around it: a line of its own (styles.css),
      // with no punctuation beside its badge.
      const standingLine = within(view.container).getByTestId("results-headline-support-force-standing").closest(".results-headline-standing")!;
      expect(standingLine.textContent).toBe(`Standing: ${item.max.short}${item.max.text}`);
      expect(standingLine.nextSibling?.textContent ?? "").not.toMatch(/^[.;,]/u);
      // A number and its unit never wrap apart: in every second value given they are one span, which the
      // stylesheet keeps on one line.
      for (const second of view.container.querySelectorAll(".summary-checks-passed")) {
        if (/: none$/u.test(second.textContent ?? "")) continue;
        expect(second.querySelector(".summary-quantity")?.textContent, item.state).toMatch(/^-?[0-9.e+-]+ \S+$/u);
      }
      cleanup();
    }
  });
});

describe("the stylesheet", () => {
  it("keeps a summary's number and its unit on one line, and gives a headline value's standing a line of its own", async () => {
    const { readFileSync } = await import("node:fs");
    const { resolve } = await import("node:path");
    const css = readFileSync(resolve(__dirname, "../../styles.css"), "utf8");
    expect(css).toContain(".summary-quantity { white-space: nowrap; }");
    expect(css).toContain(".app-shell .results-headline-standing { display: block; }");
  });
});

describe("a case's name as long as the reference system's longest, in every summary's cell", () => {
  // RS-OPE-REF's name, 99 characters, the reference system's longest; and one twice as long.
  const LONG = "RS-OPE-REF operating thermal state on the 20 degC modulus: W + P + T (210 degC, modulus at 20 degC)";
  for (const name of [LONG, `${LONG} ${LONG}`]) {
    it(`names the case in each cell by its id, the name whole in its title and to a screen reader (${name.length} characters)`, () => {
      const long = { ...model(), load_cases: [{ ...overlayModel().load_cases[0], label: name }, overlayModel().load_cases[1]] } as unknown as PreviewModel;
      const data = result(false);
      const standing = health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive" } });
      // L-2 governs each maximum, so each minimum, and the value beside each maximum, is L-1's: the long-named case.
      const view = render(
        <>
          <SupportLoadSummaryPanel model={long} result={data} standing={standing} />
          <DisplacementExtremesPanel model={long} result={data} standing={standing} />
        </>
      );
      const cells = [...view.container.querySelectorAll("td")].filter((cell) => cell.querySelector(".summary-case, .summary-checks-passed"));
      expect(cells.length).toBeGreaterThanOrEqual(4);
      for (const cell of cells) {
        // The cell shows no case's name, only its id; each name is the title of the place naming it.
        expect(shown(cell)).not.toContain(name);
        expect(cell.textContent).toContain("load:L-");
      }
      const named = [...view.container.querySelectorAll("td [title]")].map((element) => element.getAttribute("title"));
      expect(named).toContain(`${name} (load:L-1)`);
      // Every place in a cell naming the long-named case gives its whole name to a screen reader.
      for (const cell of cells) for (const ref of cell.querySelectorAll(".summary-case, .summary-checks-passed [title]")) {
        if (ref.textContent?.includes("load:L-1")) expect(ref.querySelector(".visually-hidden")?.textContent).toBe(`${name} (load:L-1)`);
      }
    });
  }
});

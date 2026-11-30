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
const L3 = { ref_type: "load_case", ref_id: "load:L-3" } as const;
const PASSED = "solver checks found no problem";

/** The model; with `low`, a third load case, L-3 (the state that has it states its rows). */
function model(low = false): PreviewModel {
  const base = overlayModel();
  const three = { id: "load:L-3", label: "Invented three", kind: "invented", status: "draft", provenance: "invented" };
  return { ...base, load_cases: [...base.load_cases, ...(low ? [three] : [])], combinations: [{ id: "comb:C1", label: "Invented combination", factors: [] }] } as unknown as PreviewModel;
}

/** At support S-A and its node A, for each case: Fx, My, ux and one support-state row. L-2 governs the
 * maxima over the load cases, and C1, where present, over all; L-1 governs every minimum, but where L-3
 * is present (`low`: Fx -20 N, My -4 N*m, ux -2 mm, each smaller in magnitude than every maximum, so
 * no headline value moves), L-3 governs every minimum. The producer,
 * contract evidence, numerical quality and formulation basis are the committed demo document's, so the
 * reader routes the result as preview physics and the Results panel shows the numerical health it is
 * given, as the application's does (a result the reader cannot route shows none). */
function result(withCombination: boolean, documentStatus: string = "checks_passed", low = false): MechanicsResult {
  type Case = readonly [ResultBasisRef, string, number, number, number];
  const cases: Case[] = [[L1, "L1", 10, 3, 1], [L2, "L2", 50, 7, 4], ...(low ? [[L3, "L3", -20, -4, -2] as Case] : []), ...(withCombination ? [[C1, "C1", 80, 9, 6] as Case] : [])];
  return routed(cases.flatMap(([basis, key, force, moment, movement]) => [
    reaction("support:S-A", "Fx", force, "N", { id: `fx:${key}`, basis_ref: basis }),
    reaction("support:S-A", "My", moment, "N*m", { id: `my:${key}`, basis_ref: basis }),
    row(`ux:${key}`, "global_nodal_displacement_x", "node:A", movement, "mm", { basis_ref: basis }),
    row(`state:${key}`, SUPPORT_STATE_ROW_KIND, "support:S-A", 1, "state_code", { basis_ref: basis })
  ]), documentStatus);
}
/** `rows` as a result the reader routes as preview physics: the committed demo document's producer,
 * contract evidence, numerical quality (with `documentStatus`) and formulation basis. */
function routed(rows: Parameters<typeof overlayResult>[0], documentStatus: string = "checks_passed"): MechanicsResult {
  return {
    ...overlayResult(rows, demoDocument.contract_evidence as Record<string, unknown>),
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

const LABEL = { L1: "Invented one (load:L-1)", L2: "Invented two (load:L-2)", L3: "Invented three (load:L-3)", C1: "Invented combination (comb:C1)" };
/** A case as a summary's cell names it: by its id (its whole name is the cell's title). */
const REF: Readonly<Record<string, string>> = { [LABEL.L1]: "load:L-1", [LABEL.L2]: "load:L-2", [LABEL.L3]: "load:L-3", [LABEL.C1]: "comb:C1", L1: "load:L-1", L2: "load:L-2", L3: "load:L-3", C1: "comb:C1" };
/** A case's key in the table (L1, L2, L3, C1), from its name. */
const KEY_OF: Readonly<Record<string, "L1" | "L2" | "L3" | "C1">> = { [LABEL.L1]: "L1", [LABEL.L2]: "L2", [LABEL.L3]: "L3", [LABEL.C1]: "C1" };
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
  /** L-3 is a case of this state's result, and governs every minimum (`result`). */
  low?: boolean;
  /** The standing beside each maximum (of the governing case) and each minimum (L-1's, or L-3's). */
  max: Standing;
  min: Standing;
  /** Each case's standing, as its row in the support load summary states it, by case key. */
  cases: Readonly<Record<string, string>>;
  /** Beside each maximum: the value among the checks-passed cases, or why none is given. */
  maxSecond: Second;
  /** Beside each minimum: the value among the checks-passed cases, or why none is given. */
  minSecond: Second;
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
    maxSecond: { csv: NOT_NEEDED_MAX }, minSecond: { csv: NOT_NEEDED_MIN }, line: null, marks: {}, rowHealth: { L1: PASSED, L2: PASSED }
  },
  {
    state: "sensitive", combination: false, standing: health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive" } }),
    max: SENSITIVE, min: CASE_PASSED, cases: { L1: CASE_PASSED.text, L2: SENSITIVE.text },
    maxSecond: { screen: LABEL.L1, force: "10", moment: "3", movement: "1" }, minSecond: { csv: NOT_NEEDED_MIN },
    line: someNotPassed(1, 2), marks: { L2: SENSITIVE.text }, rowHealth: { L1: PASSED, L2: "sensitive" }
  },
  {
    state: "quality unresolved", combination: false, standing: health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "quality_unresolved" } }),
    max: UNRESOLVED, min: CASE_PASSED, cases: { L1: CASE_PASSED.text, L2: UNRESOLVED.text },
    maxSecond: { screen: LABEL.L1, force: "10", moment: "3", movement: "1" }, minSecond: { csv: NOT_NEEDED_MIN },
    line: someNotPassed(1, 2), marks: { L2: UNRESOLVED.text }, rowHealth: { L1: PASSED, L2: "quality unresolved" }
  },
  {
    state: "no case checks passed", combination: false, standing: health({ eligible: false, states: { "load:L-1": "sensitive", "load:L-2": "quality_unresolved" } }),
    max: UNRESOLVED, min: SENSITIVE, cases: { L1: SENSITIVE.text, L2: UNRESOLVED.text },
    maxSecond: { csv: NO_CASE }, minSecond: { csv: NO_CASE },
    line: NO_CASE_LINE, marks: { L1: SENSITIVE.text, L2: UNRESOLVED.text }, rowHealth: { L1: "sensitive", L2: "quality unresolved" }
  },
  {
    // L-3 (quality unresolved) governs every minimum: beside it, the smallest over L-1, the one checks-passed case.
    state: "a combination of cases in different states", combination: true, low: true,
    standing: health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive", "load:L-3": "quality_unresolved" }, combination: "sensitive" }),
    max: SENSITIVE, min: UNRESOLVED, cases: { L1: CASE_PASSED.text, L2: SENSITIVE.text, L3: UNRESOLVED.text, C1: SENSITIVE.text },
    maxSecond: { screen: LABEL.L1, force: "10", moment: "3", movement: "1" }, minSecond: { screen: LABEL.L1, force: "10", moment: "3", movement: "1" },
    line: someNotPassed(3, 4), marks: { L2: SENSITIVE.text, L3: UNRESOLVED.text, C1: SENSITIVE.text }, rowHealth: { L1: PASSED, L2: "sensitive", L3: "quality unresolved", C1: "sensitive" }
  },
  {
    state: "a combination with no state", combination: true,
    standing: health({ eligible: true, states: { "load:L-1": "checks_passed", "load:L-2": "checks_passed" }, combination: null }),
    max: NO_STATE, min: CASE_PASSED, cases: { L1: CASE_PASSED.text, L2: CASE_PASSED.text, C1: NO_STATE.text },
    maxSecond: { screen: LABEL.L2, force: "50", moment: "7", movement: "4" }, minSecond: { csv: NOT_NEEDED_MIN },
    line: someNotPassed(1, 3), marks: { C1: NO_STATE.text }, rowHealth: { L1: PASSED, L2: PASSED, C1: "" }
  },
  {
    state: "the pressure-source route, eligible", combination: false,
    standing: health({ route: "pressure_source", eligible: true, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive" }, recovered: ["load:L-2"] }),
    max: ELIGIBLE_RECOVERED, min: ELIGIBLE, cases: { L1: ELIGIBLE.text, L2: ELIGIBLE_RECOVERED.text },
    maxSecond: { csv: RESULT_REASON }, minSecond: { csv: RESULT_REASON }, line: null, marks: {}, rowHealth: { L1: "", L2: "" }
  },
  {
    state: "the pressure-source route, not eligible", combination: false,
    standing: health({ route: "pressure_source", eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "checks_passed" }, findings: [PS_FINDING] }),
    max: NOT_ELIGIBLE(PS_FINDING), min: NOT_ELIGIBLE(PS_FINDING), cases: { L1: NOT_ELIGIBLE(PS_FINDING).text, L2: NOT_ELIGIBLE(PS_FINDING).text },
    maxSecond: { csv: RESULT_REASON }, minSecond: { csv: RESULT_REASON }, line: RESULT_LINE(PS_FINDING),
    marks: { L1: NOT_ELIGIBLE(PS_FINDING).text, L2: NOT_ELIGIBLE(PS_FINDING).text }, rowHealth: { L1: "", L2: "" }
  },
  {
    state: "no indicator", combination: false, standing: { eligible: true, health: null },
    max: NO_HEALTH, min: NO_HEALTH, cases: { L1: UNAVAILABLE, L2: UNAVAILABLE },
    maxSecond: { csv: UNAVAILABLE_REASON }, minSecond: { csv: UNAVAILABLE_REASON }, line: UNAVAILABLE,
    marks: { L1: UNAVAILABLE, L2: UNAVAILABLE }, rowHealth: { L1: "", L2: "" }
  },
  {
    state: "the reader's aggregate contradiction", combination: false,
    standing: health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "checks_passed" }, findings: [CONTRADICTION], documentStatus: "unresolved" }), documentStatus: "unresolved",
    max: NOT_ELIGIBLE(CONTRADICTION), min: NOT_ELIGIBLE(CONTRADICTION), cases: { L1: NOT_ELIGIBLE(CONTRADICTION).text, L2: NOT_ELIGIBLE(CONTRADICTION).text },
    maxSecond: { csv: RESULT_REASON }, minSecond: { csv: RESULT_REASON }, line: RESULT_LINE(CONTRADICTION),
    marks: { L1: NOT_ELIGIBLE(CONTRADICTION).text, L2: NOT_ELIGIBLE(CONTRADICTION).text }, rowHealth: { L1: "", L2: "" }
  }
];

const governing = (item: Row) => (item.combination ? { key: "C1" as const, force: "80", moment: "9", movement: "6" } : { key: "L2" as const, force: "50", moment: "7", movement: "4" });
/** The case of every minimum and its values: L-3's where the state has it, else L-1's. */
const governingMin = (item: Row) => (item.low ? { key: "L3" as const, force: "-20", moment: "-4", movement: "-2" } : { key: "L1" as const, force: "10", moment: "3", movement: "1" });
const MAX_NAME = `Largest among cases with "${PASSED}"`;
const MIN_NAME = `Smallest among cases with "${PASSED}"`;
const SECOND_COLUMN = (label: string) => `${label}, ${label.endsWith("min") ? "smallest" : "largest"} among cases with "${PASSED}"`;
const CASE_KEYS: Readonly<Record<string, string>> = { L1: "load_case:load:L-1", L2: "load_case:load:L-2", L3: "load_case:load:L-3", C1: "combination:comb:C1" };
/** A second value's case key and name in a CSV: those of its case where a value is given, else empty. */
const secondCase = (second: Second) => ("screen" in second ? { key: CASE_KEYS[KEY_OF[second.screen]], name: second.screen } : { key: "", name: "" });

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
  const data = result(item.combination, item.documentStatus ?? DOCUMENT_STATUS[gatedState(item.standing?.health)], item.low);
  const theModel = () => model(item.low);
  const at = governing(item);
  const low = governingMin(item);
  const keys = ["L1", "L2", ...(item.low ? ["L3"] : []), ...(item.combination ? ["C1"] : [])];

  it("support load summary: screen", () => {
    const view = render(<SupportLoadSummaryPanel model={theModel()} result={data} standing={item.standing} />);
    const panel = within(view.container);
    for (const [column, unit, max, min] of [["Fx", "N", at.force, low.force], ["My", "N*m", at.moment, low.moment]] as const) {
      // The cell's number (its unit is the column's), then its case's id; the whole name is its title.
      expect(shown(panel.getByTestId(`support-load-extreme-max-${column}`)).startsWith(`${max}${REF[at.key]}`), column).toBe(true);
      expect(panel.getByTestId(`support-load-extreme-max-${column}`).querySelector(".summary-case")!.getAttribute("title")).toBe(LABEL[at.key]);
      expect(note(panel.getByTestId(`support-load-extreme-max-${column}-standing`))).toEqual(item.max);
      expect(shown(panel.getByTestId(`support-load-extreme-min-${column}`)).startsWith(`${min}${REF[low.key]}`), column).toBe(true);
      expect(panel.getByTestId(`support-load-extreme-min-${column}`).querySelector(".summary-case")!.getAttribute("title")).toBe(LABEL[low.key]);
      expect(note(panel.getByTestId(`support-load-extreme-min-${column}-standing`))).toEqual(item.min);
      const value = (second: Second) => ("screen" in second ? (column === "Fx" ? second.force : second.moment) : "");
      const second = panel.queryByTestId(`support-load-extreme-max-${column}-checks-passed`);
      if ("screen" in item.maxSecond) expect(shown(second!)).toBe(`${MAX_NAME}: ${value(item.maxSecond)} ${unit}, ${REF[item.maxSecond.screen]}`);
      else expect(second).toBeNull();
      const secondMin = panel.queryByTestId(`support-load-extreme-min-${column}-checks-passed`);
      if ("screen" in item.minSecond) expect(shown(secondMin!)).toBe(`${MIN_NAME}: ${value(item.minSecond)} ${unit}, ${REF[item.minSecond.screen]}`);
      else expect(secondMin).toBeNull();
    }
    for (const key of keys) expect(panel.getByTestId(`support-load-row-standing-${CASE_KEYS[key]}`).getAttribute("title"), key).toBe(item.cases[key]);
    const line = panel.queryByTestId("support-load-standing-line");
    if (item.line === null) expect(line).toBeNull(); else expect(line).toHaveTextContent(item.line);
  });

  it("support load summary: the shown support's CSV and every support's", async () => {
    const view = render(<SupportLoadSummaryPanel model={theModel()} result={data} standing={item.standing} />);
    const csv = readCsv(await exported(within(view.container).getByTestId("support-load-export-csv")));
    for (const [which, standing, key, force, moment] of [["maximum", item.max, at.key, at.force, at.moment], ["minimum", item.min, low.key, low.force, low.moment]] as const) {
      const line = lineOf(csv, which)!;
      expect(numericField(csv, line, "Fx").field).toBe(force);
      expect(numericField(csv, line, "My").field).toBe(moment);
      // The governing case beside each value, by its key.
      expect(textField(csv, line, "Fx case key"), which).toBe(CASE_KEYS[key]);
      expect(textField(csv, line, "My case key"), which).toBe(CASE_KEYS[key]);
      expect(textField(csv, line, "Fx standing")).toBe(standing.text);
      expect(textField(csv, line, "My standing")).toBe(standing.text);
    }
    // Both lines of the values among the checks-passed cases are always there: a value with its case, or why none is given.
    for (const [which, name, second] of [["maximum, checks passed", MAX_NAME, item.maxSecond], ["minimum, checks passed", MIN_NAME, item.minSecond]] as const) {
      const line = lineOf(csv, which)!;
      expect(textField(csv, line, "Case")).toBe(name);
      expect(numericField(csv, line, "Fx").field, which).toBe("screen" in second ? second.force : second.csv);
      expect(numericField(csv, line, "My").field, which).toBe("screen" in second ? second.moment : second.csv);
      expect(textField(csv, line, "Fx case key"), which).toBe(secondCase(second).key);
      expect(textField(csv, line, "My case key"), which).toBe(secondCase(second).key);
    }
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
    const view = render(<DisplacementExtremesPanel model={theModel()} result={data} standing={item.standing} />);
    const panel = within(view.container);
    expect(shown(panel.getByTestId("displacement-extremes-cell-node:A-ux-max")).startsWith(`${at.movement}${REF[at.key]}`)).toBe(true);
    expect(panel.getByTestId("displacement-extremes-cell-node:A-ux-max").querySelector(".summary-case")!.getAttribute("title")).toBe(LABEL[at.key]);
    expect(note(panel.getByTestId("displacement-extremes-cell-node:A-ux-max-standing"))).toEqual(item.max);
    expect(shown(panel.getByTestId("displacement-extremes-cell-node:A-ux-min")).startsWith(`${low.movement}${REF[low.key]}`)).toBe(true);
    expect(panel.getByTestId("displacement-extremes-cell-node:A-ux-min").querySelector(".summary-case")!.getAttribute("title")).toBe(LABEL[low.key]);
    expect(note(panel.getByTestId("displacement-extremes-cell-node:A-ux-min-standing"))).toEqual(item.min);
    const second = panel.queryByTestId("displacement-extremes-cell-node:A-ux-max-checks-passed");
    if ("screen" in item.maxSecond) expect(shown(second!)).toBe(`${MAX_NAME}: ${item.maxSecond.movement} mm, ${REF[item.maxSecond.screen]}`);
    else expect(second).toBeNull();
    const secondMin = panel.queryByTestId("displacement-extremes-cell-node:A-ux-min-checks-passed");
    if ("screen" in item.minSecond) expect(shown(secondMin!)).toBe(`${MIN_NAME}: ${item.minSecond.movement} mm, ${REF[item.minSecond.screen]}`);
    else expect(secondMin).toBeNull();
    for (const key of keys) expect(panel.getByTestId(`displacement-extremes-case-standing-${CASE_KEYS[key]}`).getAttribute("title"), key).toBe(item.cases[key]);
    const line = panel.queryByTestId("displacement-extremes-standing-line");
    if (item.line === null) expect(line).toBeNull(); else expect(line).toHaveTextContent(item.line);
  });

  it("displacement extremes: CSV", async () => {
    const view = render(<DisplacementExtremesPanel model={theModel()} result={data} standing={item.standing} />);
    const csv = readCsv(await exported(within(view.container).getByTestId("displacement-extremes-export-csv")));
    const nodeA = csv.rows.find((cells) => textField(csv, cells, "Node id") === "node:A")!;
    for (const [which, value, key, standing, second] of [["ux max", at.movement, at.key, item.max, item.maxSecond], ["ux min", low.movement, low.key, item.min, item.minSecond]] as const) {
      expect(numericField(csv, nodeA, which).field).toBe(value);
      // The governing case beside the value: its key and its name.
      expect(textField(csv, nodeA, `${which} case key`)).toBe(CASE_KEYS[key]);
      expect(textField(csv, nodeA, `${which} case`)).toBe(LABEL[key]);
      expect(textField(csv, nodeA, `${which} standing`)).toBe(standing.text);
      expect(numericField(csv, nodeA, SECOND_COLUMN(which)).field, which).toBe("screen" in second ? second.movement : second.csv);
      expect(textField(csv, nodeA, `${SECOND_COLUMN(which)} case key`), which).toBe(secondCase(second).key);
      expect(textField(csv, nodeA, `${SECOND_COLUMN(which)} case`), which).toBe(secondCase(second).name);
    }
  });

  it("headline values: screen", () => {
    const view = render(<ResultsHeadline model={theModel()} result={data} standing={item.standing} />);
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
    const view = render(<KeyResultsPanel model={theModel()} result={data} standing={item.standing} everySolve={false} onEverySolveChange={() => undefined}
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
    await readsAsPassOnNone(model(), result(false, "unresolved"), contradiction.standing!);
  });
  // Reader F's input F1, round three: the reverse contradiction, the document's own status checks
  // passed while L-2 and C1 are sensitive, and the reader's finding is the aggregate contradiction.
  it("reads as a pass nowhere either where the document's own status is the better (reader F's F1)", async () => {
    const data = routed([
      reaction("support:S-A", "Fx", 25, "N", { id: "fx:L1", basis_ref: L1 }),
      reaction("support:S-A", "Fx", -80, "N", { id: "fx:L2", basis_ref: L2 }),
      reaction("support:S-A", "Fx", 110, "N", { id: "fx:C1", basis_ref: C1 }),
      row("ux:L1", "global_nodal_displacement_x", "node:A", 2, "mm", { basis_ref: L1 }),
      row("ux:L2", "global_nodal_displacement_x", "node:A", -7, "mm", { basis_ref: L2 }),
      row("ux:C1", "global_nodal_displacement_x", "node:A", 9, "mm", { basis_ref: C1 }),
      row("state:L1", SUPPORT_STATE_ROW_KIND, "support:S-A", 1, "state_code", { basis_ref: L1 }),
      row("state:L2", SUPPORT_STATE_ROW_KIND, "support:S-A", 3, "state_code", { basis_ref: L2 }),
      row("state:C1", SUPPORT_STATE_ROW_KIND, "support:S-A", 3, "state_code", { basis_ref: C1 })
    ], "checks_passed");
    await readsAsPassOnNone(model(), data, health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive" }, combination: "sensitive", findings: [CONTRADICTION], documentStatus: "checks_passed" }));
  });
});

/** Nothing on screen (but the Results panel's numerical health detail, below) and no cell of any CSV
 * its summaries and the Results panel export reads "solver checks found no problem", for a result whose
 * values carry the reader's aggregate contradiction. */
async function readsAsPassOnNone(theModel: PreviewModel, data: MechanicsResult, standing: ResultOverlayStanding) {
  const view = render(
    <>
      <ResultsHeadline model={theModel} result={data} standing={standing} />
      <SupportLoadSummaryPanel model={theModel} result={data} standing={standing} />
      <DisplacementExtremesPanel model={theModel} result={data} standing={standing} />
      <KeyResultsPanel model={theModel} result={data} standing={standing} everySolve={false} onEverySolveChange={() => undefined}
        onShowRatioContour={() => undefined} onShowDeflectedShape={() => undefined} onShowSupport={() => undefined} onShowContactStatus={() => undefined}
        onOpenTable={() => undefined} onBackToEditing={() => undefined} onOpenRuleChecks={() => undefined} onClose={() => undefined} />
      <ResultsPanel result={data} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => undefined}
        numericalHealth={standing.health}
        viewRequest={{ viewKey: resultViewIdentity(data)!, serial: 1, runId: data.run_id, kind: SUPPORT_STATE_ROW_KIND, standings: supportStateRowStandings(data, standing) }} />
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
}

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
      const data = result(item.combination, "checks_passed", item.low);
      const view = render(
        <>
          <SupportLoadSummaryPanel model={model(item.low)} result={data} standing={item.standing} />
          <DisplacementExtremesPanel model={model(item.low)} result={data} standing={item.standing} />
          <ResultsHeadline model={model(item.low)} result={data} standing={item.standing} />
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

describe("given cases from round three's reviews", () => {
  const NONE_AMONG = `none among cases with "${PASSED}"`;
  const NOT_ASSESSED = P("Numerical health: not assessed", "not assessed");
  const FAILED = P("Numerical health: solve failed", "solve failed");
  type Extreme = Readonly<{ value: string; key: "L1" | "L2" | "L3" | "C1"; standing: Standing }>;
  /** The second value: its number and case, or the reason a CSV gives where none is given. */
  type Beside = Readonly<{ value: string; key: "L1" | "L2" | "L3" | "C1" }> | Readonly<{ reason: string }>;
  type Input = Readonly<{
    name: string; standing: ResultOverlayStanding; rows: Readonly<Record<"L1" | "L2" | "L3", readonly [number, number]>>; cases: Readonly<Record<"L1" | "L2" | "L3", string>>;
    force: Readonly<{ max: Extreme; min: Extreme; maxBeside: Beside; minBeside: Beside; headline: Extreme }>;
    movement: Readonly<{ max: Extreme; min: Extreme; maxBeside: Beside; minBeside: Beside; headline: Extreme }>;
  }>;
  // Reader E's three inputs: Fx at support S-A (N) and ux at node A (mm), in L-1, L-2 and L-3. Each answer
  // is read off the rows by hand: the signed largest and smallest, the largest and smallest over the
  // checks-passed cases, and the largest magnitude for the headline.
  const READER_E: readonly Input[] = [
    {
      name: "a sensitive maximum and an unresolved minimum, with a checks-passed case between them",
      standing: health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "quality_unresolved", "load:L-3": "sensitive" } }),
      rows: { L1: [17, 4], L2: [-30, -8], L3: [50, 13] }, cases: { L1: CASE_PASSED.text, L2: UNRESOLVED.text, L3: SENSITIVE.text },
      force: { max: { value: "50", key: "L3", standing: SENSITIVE }, min: { value: "-30", key: "L2", standing: UNRESOLVED }, maxBeside: { value: "17", key: "L1" }, minBeside: { value: "17", key: "L1" }, headline: { value: "50", key: "L3", standing: SENSITIVE } },
      movement: { max: { value: "13", key: "L3", standing: SENSITIVE }, min: { value: "-8", key: "L2", standing: UNRESOLVED }, maxBeside: { value: "4", key: "L1" }, minBeside: { value: "4", key: "L1" }, headline: { value: "13", key: "L3", standing: SENSITIVE } }
    },
    {
      name: "no checks-passed case, the headline's largest magnitude a minimum",
      standing: health({ eligible: false, states: { "load:L-1": "sensitive", "load:L-2": "not_assessed", "load:L-3": "quality_unresolved" } }),
      rows: { L1: [-60, -9], L2: [7, 1], L3: [22, 6] }, cases: { L1: SENSITIVE.text, L2: NOT_ASSESSED.text, L3: UNRESOLVED.text },
      force: { max: { value: "22", key: "L3", standing: UNRESOLVED }, min: { value: "-60", key: "L1", standing: SENSITIVE }, maxBeside: { reason: NO_CASE }, minBeside: { reason: NO_CASE }, headline: { value: "-60", key: "L1", standing: SENSITIVE } },
      movement: { max: { value: "6", key: "L3", standing: UNRESOLVED }, min: { value: "-9", key: "L1", standing: SENSITIVE }, maxBeside: { reason: NO_CASE }, minBeside: { reason: NO_CASE }, headline: { value: "-9", key: "L1", standing: SENSITIVE } }
    },
    {
      name: "the pressure-source route, eligible: no case's own state is applied to a value",
      standing: health({ route: "pressure_source", eligible: true, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive", "load:L-3": "quality_unresolved" } }),
      rows: { L1: [10, 2], L2: [-20, -5], L3: [-6, 4] }, cases: { L1: ELIGIBLE.text, L2: ELIGIBLE.text, L3: ELIGIBLE.text },
      force: { max: { value: "10", key: "L1", standing: ELIGIBLE }, min: { value: "-20", key: "L2", standing: ELIGIBLE }, maxBeside: { reason: RESULT_REASON }, minBeside: { reason: RESULT_REASON }, headline: { value: "-20", key: "L2", standing: ELIGIBLE } },
      movement: { max: { value: "4", key: "L3", standing: ELIGIBLE }, min: { value: "-5", key: "L2", standing: ELIGIBLE }, maxBeside: { reason: RESULT_REASON }, minBeside: { reason: RESULT_REASON }, headline: { value: "-5", key: "L2", standing: ELIGIBLE } }
    }
  ];

  it.each(READER_E)("reader E's input: $name", async (input) => {
    const basis = { L1, L2, L3 } as const;
    const data = overlayResult((["L1", "L2", "L3"] as const).flatMap((key) => [
      reaction("support:S-A", "Fx", input.rows[key][0], "N", { id: `fx:${key}`, basis_ref: basis[key] }),
      row(`ux:${key}`, "global_nodal_displacement_x", "node:A", input.rows[key][1], "mm", { basis_ref: basis[key] })
    ]));
    const view = render(
      <>
        <SupportLoadSummaryPanel model={model(true)} result={data} standing={input.standing} />
        <DisplacementExtremesPanel model={model(true)} result={data} standing={input.standing} />
        <ResultsHeadline model={model(true)} result={data} standing={input.standing} />
      </>
    );
    const panel = within(view.container);
    const support = readCsv(await exported(panel.getByTestId("support-load-export-csv")));
    const all = readCsv(await exported(panel.getByTestId("support-load-export-csv-all")));
    const displacement = readCsv(await exported(panel.getByTestId("displacement-extremes-export-csv")));
    const nodeA = displacement.rows.find((cells) => textField(displacement, cells, "Node id") === "node:A")!;
    // Every support's file: S-A's case rows, each with its value and its case's standing.
    const rows = all.rows.filter((cells) => textField(all, cells, "Support id") === "support:S-A");
    expect(rows.map((cells) => textField(all, cells, "Case key"))).toEqual([CASE_KEYS.L1, CASE_KEYS.L2, CASE_KEYS.L3]);
    expect(rows.map((cells) => numericField(all, cells, "Fx").field)).toEqual(["L1", "L2", "L3"].map((key) => String(input.rows[key as "L1"][0])));
    expect(rows.map((cells) => textField(all, cells, "Standing"))).toEqual([input.cases.L1, input.cases.L2, input.cases.L3]);
    for (const [kind, unit, cell, headline] of [["force", "N", "support-load-extreme-%-Fx", "results-headline-support-force"], ["movement", "mm", "displacement-extremes-cell-node:A-ux-%", "results-headline-displacement"]] as const) {
      const answers = input[kind];
      for (const [which, extreme, beside, name] of [["max", answers.max, answers.maxBeside, MAX_NAME], ["min", answers.min, answers.minBeside, MIN_NAME]] as const) {
        const id = cell.replace("%", which);
        // On screen: the value, its case's id (the whole name its title), its standing, and the value beside it.
        expect(shown(panel.getByTestId(id)).startsWith(`${extreme.value}${REF[extreme.key]}`), `${kind} ${which}`).toBe(true);
        expect(panel.getByTestId(id).querySelector(".summary-case")!.getAttribute("title")).toBe(LABEL[extreme.key]);
        expect(note(panel.getByTestId(`${id}-standing`)), `${kind} ${which}`).toEqual(extreme.standing);
        const second = panel.queryByTestId(`${id}-checks-passed`);
        if ("value" in beside) expect(shown(second!)).toBe(`${name}: ${beside.value} ${unit}, ${REF[beside.key]}`); else expect(second).toBeNull();
        // In the CSV: the value, its case's key, its standing, and the value beside it with its case's key, or why none is given.
        const [csv, line, field, secondField] = kind === "force"
          ? [support, lineOf(support, which === "max" ? "maximum" : "minimum")!, "Fx", "Fx"]
          : [displacement, nodeA, `ux ${which}`, SECOND_COLUMN(`ux ${which}`)];
        const secondLine = kind === "force" ? lineOf(support, which === "max" ? "maximum, checks passed" : "minimum, checks passed")! : nodeA;
        expect(numericField(csv, line, field).field, `${kind} ${which}`).toBe(extreme.value);
        expect(textField(csv, line, `${field} case key`), `${kind} ${which}`).toBe(CASE_KEYS[extreme.key]);
        expect(textField(csv, line, `${field} standing`)).toBe(extreme.standing.text);
        expect(numericField(csv, secondLine, secondField).field, `${kind} ${which} beside`).toBe("value" in beside ? beside.value : beside.reason);
        expect(textField(csv, secondLine, `${secondField} case key`)).toBe("value" in beside ? CASE_KEYS[beside.key] : "");
      }
      expect(panel.getByTestId(`${headline}-value`).textContent).toBe(`${answers.headline.value} ${unit}`);
      expect(panel.getByTestId(`${headline}-case`)).toHaveTextContent(REF[answers.headline.key]);
      expect(note(panel.getByTestId(`${headline}-standing`))).toEqual(answers.headline.standing);
    }
  });

  // Reader F's input F3: four cases in four states, a case that is not checks passed governing both
  // the maximum and the minimum, a sparse support (S-C) and a sparse node (B).
  it("reader F's input F3: the value beside a maximum and a minimum of a case not checks passed, in both summaries, on screen and in each CSV", async () => {
    const data = overlayResult([
      reaction("support:S-A", "Fx", 20, "N", { id: "fx:A:1", basis_ref: L1 }),
      reaction("support:S-A", "Fx", 95, "N", { id: "fx:A:2", basis_ref: L2 }),
      reaction("support:S-A", "Fx", -60, "N", { id: "fx:A:3", basis_ref: L3 }),
      reaction("support:S-A", "Fx", -120, "N", { id: "fx:A:c", basis_ref: C1 }),
      reaction("support:S-A", "My", 5, "N*m", { id: "my:A:1", basis_ref: L1 }),
      reaction("support:S-A", "My", -40, "N*m", { id: "my:A:2", basis_ref: L2 }),
      reaction("support:S-A", "My", 30, "N*m", { id: "my:A:3", basis_ref: L3 }),
      reaction("support:S-A", "My", 55, "N*m", { id: "my:A:c", basis_ref: C1 }),
      reaction("support:S-C", "Fx", -15, "N", { id: "fx:C:2", basis_ref: L2 }),
      row("ux:A:1", "global_nodal_displacement_x", "node:A", 2, "mm", { basis_ref: L1 }),
      row("ux:A:2", "global_nodal_displacement_x", "node:A", 12, "mm", { basis_ref: L2 }),
      row("ux:A:3", "global_nodal_displacement_x", "node:A", -9, "mm", { basis_ref: L3 }),
      row("ux:A:c", "global_nodal_displacement_x", "node:A", -14, "mm", { basis_ref: C1 }),
      row("ux:B:1", "global_nodal_displacement_x", "node:B", 1, "mm", { basis_ref: L1 }),
      row("ux:B:2", "global_nodal_displacement_x", "node:B", -8, "mm", { basis_ref: L2 }),
      row("uz:B:2", "global_nodal_displacement_z", "node:B", 3.5, "mm", { basis_ref: L2 })
    ]);
    const standing = health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive", "load:L-3": "quality_unresolved" }, combination: "solve_failed" });
    const support = render(<SupportLoadSummaryPanel model={model(true)} result={data} standing={standing} />);
    const sp = within(support.container);
    // S-A. Fx: 20 (L-1), 95 (L-2), -60 (L-3), -120 (C1). My: 5, -40, 30, 55. Over L-1 alone: Fx 20, My 5.
    for (const [column, unit, max, min, passed] of [["Fx", "N", ["95", "L2", SENSITIVE], ["-120", "C1", FAILED], "20"], ["My", "N*m", ["55", "C1", FAILED], ["-40", "L2", SENSITIVE], "5"]] as const) {
      for (const [which, [value, key, state], name] of [["max", max, MAX_NAME], ["min", min, MIN_NAME]] as const) {
        expect(shown(sp.getByTestId(`support-load-extreme-${which}-${column}`)).startsWith(`${value}${REF[key]}`), `${column} ${which}`).toBe(true);
        expect(note(sp.getByTestId(`support-load-extreme-${which}-${column}-standing`))).toEqual(state);
        expect(shown(sp.getByTestId(`support-load-extreme-${which}-${column}-checks-passed`))).toBe(`${name}: ${passed} ${unit}, ${REF.L1}`);
      }
    }
    const csv = readCsv(await exported(sp.getByTestId("support-load-export-csv")));
    for (const [line, fx, fxKey, fxState, my, myKey, myState] of [
      ["maximum", "95", "L2", SENSITIVE, "55", "C1", FAILED], ["minimum", "-120", "C1", FAILED, "-40", "L2", SENSITIVE],
      ["maximum, checks passed", "20", "L1", CASE_PASSED, "5", "L1", CASE_PASSED], ["minimum, checks passed", "20", "L1", CASE_PASSED, "5", "L1", CASE_PASSED]
    ] as const) {
      const cells = lineOf(csv, line)!;
      expect([numericField(csv, cells, "Fx").field, textField(csv, cells, "Fx case key"), textField(csv, cells, "Fx standing")], line).toEqual([fx, CASE_KEYS[fxKey], fxState.text]);
      expect([numericField(csv, cells, "My").field, textField(csv, cells, "My case key"), textField(csv, cells, "My standing")], line).toEqual([my, CASE_KEYS[myKey], myState.text]);
    }
    cleanup();
    // S-C: only L-2 (sensitive) states Fx, so none among the checks-passed cases is beside it.
    const sparse = render(<SupportLoadSummaryPanel model={model(true)} result={data} standing={standing} focusSupportId="support:S-C" focusRequest={1} />);
    const sc = readCsv(await exported(within(sparse.container).getByTestId("support-load-export-csv")));
    expect(numericField(sc, lineOf(sc, "maximum, checks passed")!, "Fx").field).toBe(NONE_AMONG);
    expect(numericField(sc, lineOf(sc, "minimum, checks passed")!, "Fx").field).toBe(NONE_AMONG);
    cleanup();
    // Node A ux: 2 (L-1), 12 (L-2), -9 (L-3), -14 (C1); over L-1 alone, 2. Node B ux: 1 (L-1), -8 (L-2); uz: 3.5 (L-2) alone.
    const extremes = render(<DisplacementExtremesPanel model={model(true)} result={data} standing={standing} />);
    const dp = within(extremes.container);
    expect(note(dp.getByTestId("displacement-extremes-cell-node:A-ux-min-standing"))).toEqual(FAILED);
    expect(shown(dp.getByTestId("displacement-extremes-cell-node:A-ux-max-checks-passed"))).toBe(`${MAX_NAME}: 2 mm, ${REF.L1}`);
    expect(shown(dp.getByTestId("displacement-extremes-cell-node:A-ux-min-checks-passed"))).toBe(`${MIN_NAME}: 2 mm, ${REF.L1}`);
    expect(dp.queryByTestId("displacement-extremes-cell-node:B-ux-max-checks-passed")).toBeNull();
    expect(shown(dp.getByTestId("displacement-extremes-cell-node:B-ux-min-checks-passed"))).toBe(`${MIN_NAME}: 1 mm, ${REF.L1}`);
    expect(shown(dp.getByTestId("displacement-extremes-cell-node:B-uz-max-checks-passed"))).toBe(`${MAX_NAME}: none`);
    const dcsv = readCsv(await exported(dp.getByTestId("displacement-extremes-export-csv")));
    const nodeOf = (id: string) => dcsv.rows.find((cells) => textField(dcsv, cells, "Node id") === id)!;
    const read = (node: string, which: string) => [numericField(dcsv, nodeOf(node), which).field, textField(dcsv, nodeOf(node), `${which} case key`)];
    expect(read("node:A", "ux max")).toEqual(["12", CASE_KEYS.L2]);
    expect(read("node:A", SECOND_COLUMN("ux max"))).toEqual(["2", CASE_KEYS.L1]);
    expect(read("node:A", "ux min")).toEqual(["-14", CASE_KEYS.C1]);
    expect(textField(dcsv, nodeOf("node:A"), "ux min standing")).toBe(FAILED.text);
    expect(read("node:A", SECOND_COLUMN("ux min"))).toEqual(["2", CASE_KEYS.L1]);
    expect(read("node:B", "ux max")).toEqual(["1", CASE_KEYS.L1]);
    expect(read("node:B", SECOND_COLUMN("ux max"))).toEqual([NOT_NEEDED_MAX, ""]);
    expect(read("node:B", "ux min")).toEqual(["-8", CASE_KEYS.L2]);
    expect(read("node:B", SECOND_COLUMN("ux min"))).toEqual(["1", CASE_KEYS.L1]);
    expect(read("node:B", SECOND_COLUMN("uz max"))).toEqual([NONE_AMONG, ""]);
    expect(read("node:B", SECOND_COLUMN("uz min"))).toEqual([NONE_AMONG, ""]);
  });

  // Reader F's Q3: two committed documents, each extreme's value and case read off the raw rows.
  it("reader F's committed documents: each CSV's extreme and its case as the raw rows give them", async () => {
    const { readFileSync } = await import("node:fs");
    const { resolve } = await import("node:path");
    const { numericalResultStanding } = await import("./resultStanding");
    const { rememberReceivedText } = await import("./resultReader");
    const { readNumericalHealth } = await import("./numericalHealth");
    const { recoveredCaseIds } = await import("./integrityStatus");
    const root = resolve(__dirname, "../../../../..");
    const load = (path: string) => { const text = readFileSync(resolve(root, path), "utf8"); const data = JSON.parse(text) as MechanicsResult; rememberReceivedText(data, text); return data; };
    type Item = MechanicsResult["results"][number];
    // The first row of the largest, and of the smallest, value, as each summary takes it.
    const maxOf = (rows: readonly Item[]) => rows.reduce((a, b) => (b.value > a.value ? b : a));
    const minOf = (rows: readonly Item[]) => rows.reduce((a, b) => (b.value < a.value ? b : a));
    const keyOf = (item: Item) => `${item.basis_ref!.ref_type}:${item.basis_ref!.ref_id}`;
    const global = (item: Item) => item.metadata?.coordinate_system === "global";

    // The demo document, as committed (ordinary route, every case checks passed): S-120's Fz and N-130's uz.
    const demo = load("fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json");
    const demoModel = JSON.parse(readFileSync(resolve(root, "fixtures/product_preview/invented_demo_model.json"), "utf8")) as PreviewModel;
    const verdict = numericalResultStanding(demo, demoModel);
    const demoStanding: ResultOverlayStanding = { eligible: verdict.eligible, health: numericalHealthView(readNumericalHealth(demo, verdict.findings), { eligible: verdict.eligible, verdictHold: false, documentStatus: demo.numerical_quality?.status, findings: verdict.findings }) };
    const fz = demo.results.filter((item) => item.entity_ref === "support:S-120" && item.kind === "support_reaction_component_v2" && item.metadata?.component === "Fz" && global(item));
    const uz = demo.results.filter((item) => item.entity_ref === "node:N-130" && item.kind === "global_nodal_displacement_z" && global(item));
    expect(fz.length).toBeGreaterThan(1);
    expect(uz.length).toBeGreaterThan(1);
    const view = render(
      <>
        <SupportLoadSummaryPanel model={demoModel} result={demo} standing={demoStanding} focusSupportId="support:S-120" focusRequest={1} />
        <DisplacementExtremesPanel model={demoModel} result={demo} standing={demoStanding} />
      </>
    );
    const support = readCsv(await exported(within(view.container).getByTestId("support-load-export-csv")));
    const displacement = readCsv(await exported(within(view.container).getByTestId("displacement-extremes-export-csv")));
    for (const [which, item] of [["maximum", maxOf(fz)], ["minimum", minOf(fz)]] as const) {
      expect([Number(numericField(support, lineOf(support, which)!, "Fz").field), textField(support, lineOf(support, which)!, "Fz case key")], which).toEqual([item.value, keyOf(item)]);
    }
    expect(numericField(support, lineOf(support, "maximum, checks passed")!, "Fz").field).toBe(NOT_NEEDED_MAX);
    expect(numericField(support, lineOf(support, "minimum, checks passed")!, "Fz").field).toBe(NOT_NEEDED_MIN);
    const n130 = displacement.rows.find((cells) => textField(displacement, cells, "Node id") === "node:N-130")!;
    for (const [which, item] of [["uz max", maxOf(uz)], ["uz min", minOf(uz)]] as const) {
      expect([Number(numericField(displacement, n130, which).field), textField(displacement, n130, `${which} case key`)], which).toEqual([item.value, keyOf(item)]);
    }
    expect(numericField(displacement, n130, SECOND_COLUMN("uz max")).field).toBe(NOT_NEEDED_MAX);
    expect(numericField(displacement, n130, SECOND_COLUMN("uz min")).field).toBe(NOT_NEEDED_MIN);
    cleanup();

    // The committed mixed pressure-source run, eligible: each value carries the result's standing, the
    // producer's recovery named only for a case the result records as recovered.
    const source = load("fixtures/product_preview/pressure_source/physics_source/mixed-sparse_interactive.raw.json");
    const supports = [...new Set(source.results.filter((item) => item.kind === "support_reaction_component_v2").map((item) => item.entity_ref))];
    const nodes = [...new Set(source.results.filter((item) => item.kind === "global_nodal_displacement_x").map((item) => item.entity_ref))];
    const caseIds = [...new Set(source.results.filter((item) => item.basis_ref?.ref_type === "load_case").map((item) => item.basis_ref!.ref_id))];
    const sourceModel = {
      ...overlayModel(), nodes: nodes.map((id, index) => ({ id, label: id, position: { x: index, y: 0, z: 0 } })),
      supports: supports.map((id) => ({ id, label: id, node: nodes[0], family: "anchor", restraints: [] })), load_cases: caseIds.map((id) => ({ id, label: id }))
    } as unknown as PreviewModel;
    const recovered = recoveredCaseIds(source);
    const sourceStanding: ResultOverlayStanding = { eligible: true, health: numericalHealthView(readNumericalHealth(source, []), { eligible: true, verdictHold: false, recoveredCases: recovered }) };
    const standingOf = (item: Item) => (recovered.has(item.basis_ref!.ref_id) ? ELIGIBLE_RECOVERED.text : ELIGIBLE.text);
    const at = supports[0];
    const node = nodes[nodes.length - 1];
    const fx = source.results.filter((item) => item.entity_ref === at && item.kind === "support_reaction_component_v2" && item.metadata?.component === "Fx" && global(item));
    const ux = source.results.filter((item) => item.entity_ref === node && item.kind === "global_nodal_displacement_x" && global(item));
    const sourceView = render(
      <>
        <SupportLoadSummaryPanel model={sourceModel} result={source} standing={sourceStanding} focusSupportId={at} focusRequest={1} />
        <DisplacementExtremesPanel model={sourceModel} result={source} standing={sourceStanding} />
      </>
    );
    const sourceSupport = readCsv(await exported(within(sourceView.container).getByTestId("support-load-export-csv")));
    const sourceDisplacement = readCsv(await exported(within(sourceView.container).getByTestId("displacement-extremes-export-csv")));
    for (const [which, item] of [["maximum", maxOf(fx)], ["minimum", minOf(fx)]] as const) {
      const line = lineOf(sourceSupport, which)!;
      expect([Number(numericField(sourceSupport, line, "Fx").field), textField(sourceSupport, line, "Fx case key"), textField(sourceSupport, line, "Fx standing")], which).toEqual([item.value, keyOf(item), standingOf(item)]);
      expect(numericField(sourceSupport, lineOf(sourceSupport, `${which}, checks passed`)!, "Fx").field).toBe(RESULT_REASON);
    }
    const sourceNode = sourceDisplacement.rows.find((cells) => textField(sourceDisplacement, cells, "Node id") === node)!;
    for (const [which, item] of [["ux max", maxOf(ux)], ["ux min", minOf(ux)]] as const) {
      expect([Number(numericField(sourceDisplacement, sourceNode, which).field), textField(sourceDisplacement, sourceNode, `${which} case key`), textField(sourceDisplacement, sourceNode, `${which} standing`)], which).toEqual([item.value, keyOf(item), standingOf(item)]);
      expect(numericField(sourceDisplacement, sourceNode, SECOND_COLUMN(which)).field).toBe(RESULT_REASON);
    }
  });

  // Reader F's Q1d: a row table's Numerical health cell, beside each kind of standing its row can carry.
  it("reader F's row cells: a row's own state only where the row carries no other standing", async () => {
    const { rowHealthCell } = await import("./summaryStanding");
    expect(rowHealthCell(null, undefined)).toBe("");
    expect(rowHealthCell(null, "Result standing: not numerically eligible (F).")).toBe("");
    expect(rowHealthCell("checks_passed", undefined)).toBe(PASSED);
    expect(rowHealthCell("checks_passed", `Numerical health: ${PASSED}`)).toBe(PASSED);
    expect(rowHealthCell("checks_passed", `Result standing: not numerically eligible (${CONTRADICTION}).`)).toBe("");
    expect(rowHealthCell("sensitive", "Numerical health: sensitive")).toBe("sensitive");
    expect(rowHealthCell("sensitive", `Result standing: not numerically eligible (${CONTRADICTION}).`)).toBe("");
    expect(rowHealthCell("checks_passed", UNAVAILABLE)).toBe("");
  });
});

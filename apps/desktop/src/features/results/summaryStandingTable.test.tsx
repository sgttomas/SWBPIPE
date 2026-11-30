// DEL-07-05 REQ-019 and AC-005, by enumeration: every state AC-005 names, and the reader's aggregate
// contradiction, against every summary that states a standing (the support load summary, the
// displacement extremes, the headline values and Key results' support-state rows), on the screen and
// in its CSV. Each cell asserts the whole words: the standing beside the governing value, the second
// value or why none is given, and the line above the summary. One rule decides them all
// (`summaryStanding.ts`); this table is its check across the surfaces. Invented data only.
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { overlayModel, overlayResult, reaction, row } from "../../test-support/resultOverlayFixtures";
import type { MechanicsResult, PreviewModel, ResultBasisRef } from "../../types";
import { numericField, readCsv, textField, type ReadCsv } from "../../test/csvRead";
import { DisplacementExtremesPanel } from "./DisplacementExtremesPanel";
import { KeyResultsPanel } from "./KeyResultsPanel";
import { SUPPORT_STATE_ROW_KIND, supportStateRowStandings } from "./keyResults";
import { numericalHealthView, parseNumericalHealth, type NumericalHealthState, type ResultOverlayStanding } from "./numericalHealth";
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

/** At support S-A and its node A, for each case: Fx, ux and one support-state row. L-2 governs the
 * maxima over the load cases; C1, where present, governs over all. */
function result(withCombination: boolean): MechanicsResult {
  type Case = readonly [ResultBasisRef, string, number, number];
  const cases: Case[] = [[L1, "L1", 10, 1], [L2, "L2", 50, 4], ...(withCombination ? [[C1, "C1", 80, 6] as Case] : [])];
  return overlayResult(cases.flatMap(([basis, key, force, movement]) => [
    reaction("support:S-A", "Fx", force, "N", { id: `fx:${key}`, basis_ref: basis }),
    row(`ux:${key}`, "global_nodal_displacement_x", "node:A", movement, "mm", { basis_ref: basis }),
    row(`state:${key}`, SUPPORT_STATE_ROW_KIND, "support:S-A", 1, "state_code", { basis_ref: basis })
  ]));
}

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

/** The second value as the screen gives it, or why the CSV says none is given. */
type Second = Readonly<{ screen: string; force: string; movement: string }> | Readonly<{ csv: string }>;
type Row = Readonly<{
  state: string;
  combination: boolean;
  standing: ResultOverlayStanding | null;
  /** The governing case's standing: in words, and its short form beside the value. */
  text: string;
  short: string;
  /** The value among the cases whose solver checks found no problem: its case, and the force and
   * movement values (screen and CSV); or the CSV's words where none is given (none on screen). */
  second: Second;
  /** The line above each summary. */
  line: string | null;
  /** The standing of each support-state row marked (Key results), by case key. */
  marks: Readonly<Record<string, string>>;
}>;

const TABLE: readonly Row[] = [
  {
    state: "checks passed", combination: false, standing: health({ eligible: true, states: { "load:L-1": "checks_passed", "load:L-2": "checks_passed" } }),
    text: `Numerical health: ${PASSED}`, short: PASSED, second: { csv: `not needed: the maximum is of a case with "${PASSED}"` }, line: null, marks: {}
  },
  {
    state: "sensitive", combination: false, standing: health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive" } }),
    text: "Numerical health: sensitive", short: "sensitive", second: { screen: LABEL.L1, force: "10", movement: "1" }, line: someNotPassed(1, 2),
    marks: { L2: "Numerical health: sensitive" }
  },
  {
    state: "quality unresolved", combination: false, standing: health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "quality_unresolved" } }),
    text: "Numerical health: quality unresolved", short: "quality unresolved", second: { screen: LABEL.L1, force: "10", movement: "1" }, line: someNotPassed(1, 2),
    marks: { L2: "Numerical health: quality unresolved" }
  },
  {
    state: "a combination of cases in different states", combination: true,
    standing: health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive" }, combination: "sensitive" }),
    text: "Numerical health: sensitive", short: "sensitive", second: { screen: LABEL.L1, force: "10", movement: "1" }, line: someNotPassed(2, 3),
    marks: { L2: "Numerical health: sensitive", C1: "Numerical health: sensitive" }
  },
  {
    state: "a combination with no state", combination: true,
    standing: health({ eligible: true, states: { "load:L-1": "checks_passed", "load:L-2": "checks_passed" }, combination: null }),
    text: "Numerical health: not assessed (the numerical health gives this combination no state)", short: "not assessed (no state given)",
    second: { screen: LABEL.L2, force: "50", movement: "4" }, line: someNotPassed(1, 3),
    marks: { C1: "Numerical health: not assessed (the numerical health gives this combination no state)" }
  },
  {
    state: "the pressure-source route, eligible", combination: false,
    standing: health({ route: "pressure_source", eligible: true, states: { "load:L-1": "checks_passed", "load:L-2": "sensitive" }, recovered: ["load:L-2"] }),
    text: "Result standing: numerically eligible; the values are the producer's recovery, which passed its own checks.", short: "result numerically eligible",
    second: { csv: "not given: each value here carries the result's standing" }, line: null, marks: {}
  },
  {
    state: "the pressure-source route, not eligible", combination: false,
    standing: health({ route: "pressure_source", eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "checks_passed" }, findings: ["SOURCE_BLOCKS_VALIDATED_INVOCATION_REQUIRED"] }),
    text: "Result standing: not numerically eligible (SOURCE_BLOCKS_VALIDATED_INVOCATION_REQUIRED).", short: "result not numerically eligible",
    second: { csv: "not given: each value here carries the result's standing" }, line: RESULT_LINE("SOURCE_BLOCKS_VALIDATED_INVOCATION_REQUIRED"),
    marks: { L1: "Result standing: not numerically eligible (SOURCE_BLOCKS_VALIDATED_INVOCATION_REQUIRED).", L2: "Result standing: not numerically eligible (SOURCE_BLOCKS_VALIDATED_INVOCATION_REQUIRED)." }
  },
  {
    state: "no indicator", combination: false, standing: { eligible: true, health: null },
    text: UNAVAILABLE, short: "standing unavailable; historical", second: { csv: "not given: the numerical standing is unavailable" }, line: UNAVAILABLE,
    marks: { L1: UNAVAILABLE, L2: UNAVAILABLE }
  },
  {
    state: "the reader's aggregate contradiction", combination: false,
    standing: health({ eligible: false, states: { "load:L-1": "checks_passed", "load:L-2": "checks_passed" }, findings: ["NUMERICAL_AGGREGATE_CONTRADICTION"], documentStatus: "unresolved" }),
    text: "Result standing: not numerically eligible (NUMERICAL_AGGREGATE_CONTRADICTION).", short: "result not numerically eligible",
    second: { csv: "not given: each value here carries the result's standing" }, line: RESULT_LINE("NUMERICAL_AGGREGATE_CONTRADICTION"),
    marks: { L1: "Result standing: not numerically eligible (NUMERICAL_AGGREGATE_CONTRADICTION).", L2: "Result standing: not numerically eligible (NUMERICAL_AGGREGATE_CONTRADICTION)." }
  }
];

const governing = (item: Row) => (item.combination ? { key: "C1" as const, force: "80", movement: "6" } : { key: "L2" as const, force: "50", movement: "4" });
const MAX_NAME = `Largest among cases with "${PASSED}"`;
const SECOND_COLUMN = (label: string) => `${label}, largest among cases with "${PASSED}"`;

/** A standing note: its title is the whole statement; its visible span the short form. */
function note(element: HTMLElement): { text: string | null; short: string } {
  return { text: element.getAttribute("title"), short: element.querySelector("[aria-hidden='true']")!.textContent ?? "" };
}

/** The CSV a panel's export button saves. */
async function exported(button: HTMLElement): Promise<string> {
  const before = saved.length;
  await act(async () => { fireEvent.click(button); });
  await waitFor(() => expect(saved.length).toBe(before + 1));
  return saved[saved.length - 1];
}
const lineOf = (csv: ReadCsv, name: string) => csv.rows.find((cells) => textField(csv, cells, "Row") === name) ?? null;

describe.each(TABLE)("$state", (item) => {
  const data = result(item.combination);
  const at = governing(item);

  it("support load summary: screen", () => {
    const view = render(<SupportLoadSummaryPanel model={model()} result={data} standing={item.standing} />);
    const panel = within(view.container);
    // The cell's number (its unit is the column's), then its case.
    expect(shown(panel.getByTestId("support-load-extreme-max-Fx")).startsWith(`${at.force}${REF[at.key]}`)).toBe(true);
    expect(panel.getByTestId("support-load-extreme-max-Fx").querySelector(".summary-case")!.getAttribute("title")).toBe(LABEL[at.key]);
    expect(note(panel.getByTestId("support-load-extreme-max-Fx-standing"))).toEqual({ text: item.text, short: item.short });
    expect(note(panel.getByTestId(`support-load-row-standing-${data.results.find((r) => r.id === `fx:${at.key}`)!.basis_ref!.ref_type}:${data.results.find((r) => r.id === `fx:${at.key}`)!.basis_ref!.ref_id}`))).toEqual({ text: item.text, short: item.short });
    const second = panel.queryByTestId("support-load-extreme-max-Fx-checks-passed");
    if ("screen" in item.second) expect(shown(second!)).toBe(`${MAX_NAME}: ${item.second.force} N, ${REF[item.second.screen]}`);
    else expect(second).toBeNull();
    const line = panel.queryByTestId("support-load-standing-line");
    if (item.line === null) expect(line).toBeNull(); else expect(line).toHaveTextContent(item.line);
  });

  it("support load summary: CSV", async () => {
    const view = render(<SupportLoadSummaryPanel model={model()} result={data} standing={item.standing} />);
    const csv = readCsv(await exported(within(view.container).getByTestId("support-load-export-csv")));
    const maximum = lineOf(csv, "maximum")!;
    expect(numericField(csv, maximum, "Fx").field).toBe(at.force);
    expect(textField(csv, maximum, "Fx standing")).toBe(item.text);
    const governingCase = csv.rows.find((cells) => textField(csv, cells, "Case key").endsWith(at.key === "C1" ? "comb:C1" : "load:L-2"))!;
    expect(textField(csv, governingCase, "Standing")).toBe(item.text);
    const second = lineOf(csv, "maximum, checks passed");
    if ("screen" in item.second) {
      expect(numericField(csv, second!, "Fx").field).toBe(item.second.force);
      expect(textField(csv, second!, "Case")).toBe(MAX_NAME);
    } else {
      // No column gives a second value, so there is no such line; why is said in the displacement
      // CSV's column and on no line here.
      expect(second).toBeNull();
    }
  });

  it("displacement extremes: screen", () => {
    const view = render(<DisplacementExtremesPanel model={model()} result={data} standing={item.standing} />);
    const panel = within(view.container);
    expect(shown(panel.getByTestId("displacement-extremes-cell-node:A-ux-max")).startsWith(`${at.movement}${REF[at.key]}`)).toBe(true);
    expect(panel.getByTestId("displacement-extremes-cell-node:A-ux-max").querySelector(".summary-case")!.getAttribute("title")).toBe(LABEL[at.key]);
    expect(note(panel.getByTestId("displacement-extremes-cell-node:A-ux-max-standing"))).toEqual({ text: item.text, short: item.short });
    const second = panel.queryByTestId("displacement-extremes-cell-node:A-ux-max-checks-passed");
    if ("screen" in item.second) expect(shown(second!)).toBe(`${MAX_NAME}: ${item.second.movement} mm, ${REF[item.second.screen]}`);
    else expect(second).toBeNull();
    const line = panel.queryByTestId("displacement-extremes-standing-line");
    if (item.line === null) expect(line).toBeNull(); else expect(line).toHaveTextContent(item.line);
  });

  it("displacement extremes: CSV", async () => {
    const view = render(<DisplacementExtremesPanel model={model()} result={data} standing={item.standing} />);
    const csv = readCsv(await exported(within(view.container).getByTestId("displacement-extremes-export-csv")));
    const nodeA = csv.rows.find((cells) => textField(csv, cells, "Node id") === "node:A")!;
    expect(numericField(csv, nodeA, "ux max").field).toBe(at.movement);
    expect(textField(csv, nodeA, "ux max standing")).toBe(item.text);
    const second = numericField(csv, nodeA, SECOND_COLUMN("ux max")).field;
    expect(second).toBe("screen" in item.second ? item.second.movement : item.second.csv);
    expect(textField(csv, nodeA, `${SECOND_COLUMN("ux max")} case`)).toBe("screen" in item.second ? item.second.screen : "");
  });

  it("headline values: screen", () => {
    const view = render(<ResultsHeadline model={model()} result={data} standing={item.standing} />);
    const panel = within(view.container);
    expect(panel.getByTestId("results-headline-support-force-value")).toHaveTextContent(`${at.force} N`);
    expect(note(panel.getByTestId("results-headline-support-force-standing"))).toEqual({ text: item.text, short: item.short });
    expect(note(panel.getByTestId("results-headline-displacement-standing"))).toEqual({ text: item.text, short: item.short });
    const force = panel.queryByTestId("results-headline-support-force-checks-passed");
    const movement = panel.queryByTestId("results-headline-displacement-checks-passed");
    if ("screen" in item.second) {
      expect(force).toHaveTextContent(`${MAX_NAME}: ${item.second.force} N, Fx at support support:S-A, ${item.second.screen}`, { normalizeWhitespace: true });
      expect(movement).toHaveTextContent(`${MAX_NAME}: ${item.second.movement} mm, ux at node node:A, ${item.second.screen}`, { normalizeWhitespace: true });
    } else {
      expect(force).toBeNull();
      expect(movement).toBeNull();
    }
    const line = panel.queryByTestId("results-headline-standing-line");
    if (item.line === null) expect(line).toBeNull(); else expect(line).toHaveTextContent(item.line);
  });

  it("Key results' support-state rows: screen and CSV", async () => {
    const standings = supportStateRowStandings(data, item.standing);
    expect(standings).toEqual(Object.fromEntries(Object.entries(item.marks).map(([key, text]) => [`state:${key}`, text])));
    const view = render(<ResultsPanel result={data} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => undefined}
      viewRequest={{ viewKey: resultViewIdentity(data)!, serial: 1, runId: data.run_id, kind: SUPPORT_STATE_ROW_KIND, standings }} />);
    const panel = within(view.container);
    for (const key of ["L1", "L2", ...(item.combination ? ["C1"] : [])]) {
      const mark = panel.queryByTestId(`result-row-standing-state:${key}`);
      if (item.marks[key]) expect(mark).toHaveTextContent(item.marks[key]); else expect(mark).toBeNull();
    }
    const buttons = [...view.container.querySelectorAll<HTMLElement>("[data-testid^='result-group-'][data-testid$='-export-csv']")];
    const text = (await Promise.all(buttons.map((button) => exported(button)))).join("\n");
    for (const key of ["L1", "L2"]) {
      const line = text.split(/\r?\n/u).find((entry) => entry.includes(`state:${key}`))!;
      expect(line).toBeDefined();
      if (item.marks[key]) expect(line).toContain(item.marks[key]);
    }
  });

  it("Key results' line", () => {
    const view = render(<KeyResultsPanel model={model()} result={data} standing={item.standing} everySolve={false} onEverySolveChange={() => undefined}
      onShowRatioContour={() => undefined} onShowDeflectedShape={() => undefined} onShowSupport={() => undefined} onShowContactStatus={() => undefined}
      onOpenTable={() => undefined} onBackToEditing={() => undefined} onOpenRuleChecks={() => undefined} onClose={() => undefined} />);
    const line = within(view.container).queryByTestId("key-results-standing");
    const whole = item.line !== null && !item.line.includes("cases here") ? item.line : null;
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
    const data = result(false);
    const view = render(
      <>
        <ResultsHeadline model={model()} result={data} standing={contradiction.standing} />
        <SupportLoadSummaryPanel model={model()} result={data} standing={contradiction.standing} />
        <DisplacementExtremesPanel model={model()} result={data} standing={contradiction.standing} />
        <KeyResultsPanel model={model()} result={data} standing={contradiction.standing} everySolve={false} onEverySolveChange={() => undefined}
          onShowRatioContour={() => undefined} onShowDeflectedShape={() => undefined} onShowSupport={() => undefined} onShowContactStatus={() => undefined}
          onOpenTable={() => undefined} onBackToEditing={() => undefined} onOpenRuleChecks={() => undefined} onClose={() => undefined} />
        <ResultsPanel result={data} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => undefined}
          viewRequest={{ viewKey: resultViewIdentity(data)!, serial: 1, runId: data.run_id, kind: SUPPORT_STATE_ROW_KIND, standings: supportStateRowStandings(data, contradiction.standing) }} />
      </>
    );
    // Every title and every word on screen, the hidden statements included.
    const titles = [...view.container.querySelectorAll("[title]")].map((element) => element.getAttribute("title")).join("\n");
    expect(view.container.textContent).not.toContain(PASSED);
    expect(titles).not.toContain(PASSED);
    const buttons = [...view.container.querySelectorAll<HTMLElement>("button[data-testid$='export-csv'], button[data-testid$='export-csv-all']")];
    expect(buttons.length).toBeGreaterThanOrEqual(4);
    for (const button of buttons) {
      const csv = readCsv(await exported(button));
      // The cells, and the column names other than the displacement CSV's second-value columns,
      // whose names say which cases they are taken over (each cell under them says why none is given).
      expect(csv.rows.flat().join("\n")).not.toContain(PASSED);
      expect(csv.header.filter((name) => !/^(ux|uy|uz|rx|ry|rz) (max|min), (largest|smallest) among cases with /u.test(name)).join("\n")).not.toContain(PASSED);
    }
    expect(screen.getByTestId("support-load-standing-line")).toHaveTextContent(RESULT_LINE("NUMERICAL_AGGREGATE_CONTRADICTION"));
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
      "a combination with no state": "grey", "the pressure-source route, eligible": null, "the pressure-source route, not eligible": "red",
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
      // The headline sets the standing apart from the words around it, as its own clause.
      const force = within(view.container).getByTestId("results-headline-support-force");
      expect(force.textContent).toContain(`; standing: ${item.short}${item.text}.`);
      cleanup();
    }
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

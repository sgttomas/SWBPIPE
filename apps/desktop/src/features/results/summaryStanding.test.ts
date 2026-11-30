// DEL-07-05 REQ-019, AC-005: the derived summaries' own rule, apart from the viewport overlays'
// (`overlayMayShowRow`, REQ-016 and REQ-017): which standing applies on which route, the line above a
// summary, and the standing and the checks-passed value the summaries' CSV exports carry. Invented
// data only (`resultOverlayFixtures`); the answers are worked by hand beside each case.
import { describe, expect, it } from "vitest";
import { healthStanding, overlayModel, overlayResult, reaction, row } from "../../test-support/resultOverlayFixtures";
import type { MechanicsResult, PreviewModel } from "../../types";
import { serializeCsvTable, CSV_NOT_RECORDED, type CsvProvenance } from "../result-export/csvTable";
import { CSV_SOFTWARE_VERSION, CSV_UNIT_BASIS_DISPLAY_RULE } from "../result-export/csvProvenance";
import { numericField, readCsv, textField } from "../../test/csvRead";
import { buildDisplacementExtremes, displacementExtremesView, FILTER_ALL } from "./displacementExtremes";
import { displacementExtremesCsv } from "./displacementExtremesCsv";
import { numericalHealthView, overlayMayShowRow, parseNumericalHealth, statedCaseOf, type ResultOverlayStanding } from "./numericalHealth";
import { buildSupportLoadSummaries } from "./supportLoadSummary";
import { supportLoadCsv } from "./supportLoadSummaryCsv";
import {
  CHECKS_PASSED_NO_CASE,
  CHECKS_PASSED_VALUE_NONE,
  SUMMARY_COMBINATION_NOT_ASSESSED,
  SUMMARY_NO_CASE_PASSED,
  SUMMARY_RESULT_ELIGIBLE,
  SUMMARY_STANDING_UNAVAILABLE,
  checksPassedNotNeededText,
  checksPassedValueName,
  rowStandingWords,
  summaryStanding,
  summaryStandingLine,
  summarySomeCasesNotPassedText
} from "./summaryStanding";

type Row = MechanicsResult["results"][number];
type State = "checks_passed" | "sensitive" | "quality_unresolved" | "solve_failed" | "not_assessed";
const L1 = { ref_type: "load_case", ref_id: "load:L-1" } as const;
const L2 = { ref_type: "load_case", ref_id: "load:L-2" } as const;
const C1 = { ref_type: "combination", ref_id: "comb:C1" } as const;
const C2 = { ref_type: "combination", ref_id: "comb:C2" } as const;
const PROVENANCE: CsvProvenance = { modelHash: CSV_NOT_RECORDED, resultHash: CSV_NOT_RECORDED, analysisRoutes: ["invented"] };
const CONTEXT = { provenance: PROVENANCE, softwareVersion: CSV_SOFTWARE_VERSION, unitBasis: CSV_UNIT_BASIS_DISPLAY_RULE };

function generic(cases: Record<string, State>, combinations: Record<string, State | null> = {}, eligible = false, findings: string[] = []): ResultOverlayStanding {
  const parsed = parseNumericalHealth({
    route: "generic",
    verdict_only: false,
    cases: Object.entries(cases).map(([caseId, state]) => ({ case_id: caseId, state, code: null, integrity_diagnostic_id: null, rcond: null, digits: null, conditioning_sensitive: false, causes: [], record_eligible: state === "checks_passed" })),
    combinations: Object.entries(combinations).map(([id, state]) => ({ combination_id: id, state, cases: Object.keys(cases), withheld: false }))
  });
  return { eligible, health: numericalHealthView(parsed, { eligible, verdictHold: false, findings }) };
}

describe("summaryStanding: which standing applies", () => {
  it("on the ordinary routes, the case's own state, each in the indicator's words", () => {
    const standing = generic({ "load:L-1": "checks_passed", "load:L-2": "sensitive", "load:L-3": "quality_unresolved", "load:L-4": "solve_failed", "load:L-5": "not_assessed" });
    const of = (id: string) => summaryStanding(standing, { ref_type: "load_case", ref_id: id });
    expect(of("load:L-1")).toEqual({ basis: "case_health", state: "checks_passed", checksPassed: true, text: "Numerical health: solver checks found no problem", short: "solver checks found no problem" });
    expect(of("load:L-2")).toEqual({ basis: "case_health", state: "sensitive", checksPassed: false, text: "Numerical health: sensitive", short: "sensitive" });
    expect(of("load:L-3").text).toBe("Numerical health: quality unresolved");
    expect(of("load:L-4").text).toBe("Numerical health: solve failed");
    expect(of("load:L-5").text).toBe("Numerical health: not assessed");
    // A case the health does not name is not assessed.
    expect(of("load:L-9")).toMatchObject({ state: "not_assessed", checksPassed: false });
  });

  it("for a combination, the worst of its cases as the health gives it, and not assessed where it gives none", () => {
    const standing = generic({ "load:L-1": "checks_passed", "load:L-2": "sensitive" }, { "comb:C1": "sensitive", "comb:C2": null });
    expect(summaryStanding(standing, C1)).toMatchObject({ state: "sensitive", checksPassed: false, text: "Numerical health: sensitive" });
    expect(summaryStanding(standing, C2)).toEqual({ basis: "case_health", state: "not_assessed", checksPassed: false, text: SUMMARY_COMBINATION_NOT_ASSESSED, short: "not assessed (no state given)" });
  });

  it("on the pressure-source route, the result's standing and findings, never a case's health", () => {
    const sensitive = { "load:L-1": "sensitive" as const };
    // That the values are the producer's recovery is said only of a load case the health view holds
    // as recovered; an ordinary companion of a mixed run, and a combination, take the result's standing alone.
    const parsedSensitive = parseNumericalHealth({ route: "pressure_source", verdict_only: false, combinations: [], cases: [
      { case_id: "load:L-1", state: "sensitive", code: null, integrity_diagnostic_id: null, rcond: null, digits: null, conditioning_sensitive: false, causes: [], record_eligible: false },
      { case_id: "load:L-2", state: "checks_passed", code: null, integrity_diagnostic_id: null, rcond: null, digits: null, conditioning_sensitive: false, causes: [], record_eligible: true }
    ] });
    const mixed = { eligible: true, health: numericalHealthView(parsedSensitive, { eligible: true, verdictHold: false, recoveredCases: new Set(["load:L-1"]) }) };
    expect(summaryStanding(mixed, L1)).toEqual({ basis: "result_standing", state: null, checksPassed: true, text: SUMMARY_RESULT_ELIGIBLE, short: "result numerically eligible" });
    expect(summaryStanding(mixed, L2)).toEqual({ basis: "result_standing", state: null, checksPassed: true, text: "Result standing: numerically eligible.", short: "result numerically eligible" });
    expect(summaryStanding(mixed, { ref_type: "combination", ref_id: "comb:C" }).text).toBe("Result standing: numerically eligible.");
    expect(summaryStanding(healthStanding({ eligible: true, route: "pressure_source", states: sensitive }), L1).text).toBe("Result standing: numerically eligible.");
    const parsed = parseNumericalHealth({ route: "pressure_source", verdict_only: false, cases: [], combinations: [] });
    const notEligible = { eligible: false, health: numericalHealthView(parsed, { eligible: false, verdictHold: false, findings: ["F-1", "F-2"] }) };
    expect(summaryStanding(notEligible, L1).text).toBe("Result standing: not numerically eligible (F-1, F-2).");
    const noFindings = { eligible: false, health: numericalHealthView(parsed, { eligible: false, verdictHold: false }) };
    expect(summaryStanding(noFindings, L1).text).toBe("Result standing: not numerically eligible (no finding stated).");
  });

  it("with no health view, the standing unavailable and the values historical", () => {
    for (const standing of [null, undefined, { eligible: true, health: null }, { eligible: false, health: null }]) {
      expect(summaryStanding(standing, L1)).toEqual({ basis: "unavailable", state: null, checksPassed: false, text: SUMMARY_STANDING_UNAVAILABLE, short: "standing unavailable; historical" });
    }
  });

  it("is not the viewport overlays' rule, which stays as it was", () => {
    // A checks-passed case of a result the reader does not find eligible: the summaries state its
    // own state; the overlays still draw nothing for it.
    const standing = generic({ "load:L-1": "checks_passed", "load:L-2": "quality_unresolved" });
    expect(summaryStanding(standing, L1).checksPassed).toBe(true);
    expect(overlayMayShowRow(standing, { basis_ref: L1 })).toBe(false);
    expect(overlayMayShowRow(standing, { basis_ref: L2 })).toBe(false);
  });
});

describe("summaryStandingLine: the line above a summary", () => {
  const passed = summaryStanding(generic({ "load:L-1": "checks_passed" }), L1);
  const sensitive = summaryStanding(generic({ "load:L-2": "sensitive" }), L2);
  it("is none where every case is checks passed, and says how many are not otherwise", () => {
    expect(summaryStandingLine([])).toBeNull();
    expect(summaryStandingLine([passed, passed])).toBeNull();
    expect(summaryStandingLine([passed, sensitive, sensitive])).toBe(summarySomeCasesNotPassedText(2, 3));
    expect(summarySomeCasesNotPassedText(1, 2)).toBe("1 of 2 cases here does not have \"solver checks found no problem\": each value is shown with its case's numerical health, and where such a case governs a value, the value among cases with \"solver checks found no problem\" is given beside it.");
    expect(summaryStandingLine([sensitive, sensitive])).toBe(SUMMARY_NO_CASE_PASSED);
    expect(summaryStandingLine([passed, summaryStanding(null, L1)])).toBe(SUMMARY_STANDING_UNAVAILABLE);
  });
});

/** Support S-A: Fx 10 N in L-1 (checks passed), 600 N in L-2 (sensitive), -5 N in C1 (sensitive).
 * Maximum 600 N (L-2, sensitive): beside it, the largest over L-1 alone, 10 N. Minimum -5 N (C1,
 * sensitive): beside it, the smallest over L-1 alone, 10 N. Fy is stated by L-1 alone (2 N), so its
 * extremes are L-1's own and need no second value. */
function supportRows(): Row[] {
  return [
    reaction("support:S-A", "Fx", 10, "N", { id: "fx:1" }),
    reaction("support:S-A", "Fx", 600, "N", { id: "fx:2", basis_ref: L2 }),
    reaction("support:S-A", "Fx", -5, "N", { id: "fx:c", basis_ref: C1 }),
    reaction("support:S-A", "Fy", 2, "N", { id: "fy:1" })
  ];
}
const supportModel = () => ({ ...overlayModel(), combinations: [{ id: "comb:C1", label: "Combined" }] }) as unknown as PreviewModel;

describe("the support load summary CSV carries the standing the panel states", () => {
  const standing = generic({ "load:L-1": "checks_passed", "load:L-2": "sensitive" }, { "comb:C1": "sensitive" });
  const summary = () => buildSupportLoadSummaries({ model: supportModel(), result: overlayResult(supportRows()), standing }).supports.find((item) => item.supportId === "support:S-A")!;

  it("states each case row's standing, each extreme's, and the checks-passed lines beside them", () => {
    const csv = readCsv(serializeCsvTable(supportLoadCsv({ summary: summary(), ...CONTEXT }).table));
    expect(csv.rows.map((line) => textField(csv, line, "Row"))).toEqual(["case", "case", "case", "maximum", "minimum", "maximum, checks passed", "minimum, checks passed"]);
    expect(csv.rows.slice(0, 3).map((line) => textField(csv, line, "Standing"))).toEqual(["Numerical health: solver checks found no problem", "Numerical health: sensitive", "Numerical health: sensitive"]);
    // Every case row lists its values: none is withheld.
    expect(numericField(csv, csv.rows[1], "Fx").field).toBe("600");
    expect(csv.rows.every((line) => !textField(csv, line, "Standing").startsWith("Withheld") && textField(csv, line, "Status") === "")).toBe(true);
    const [max, min, passedMax, passedMin] = csv.rows.slice(3);
    expect(numericField(csv, max, "Fx").field).toBe("600");
    expect(textField(csv, max, "Fx standing")).toBe("Numerical health: sensitive");
    expect(numericField(csv, min, "Fx").field).toBe("-5");
    expect(textField(csv, min, "Fx standing")).toBe("Numerical health: sensitive");
    expect(textField(csv, passedMax, "Case")).toBe(checksPassedValueName("max"));
    expect(numericField(csv, passedMax, "Fx").field).toBe("10");
    expect(textField(csv, passedMax, "Fx result id")).toBe("fx:1");
    expect(textField(csv, passedMax, "Fx standing")).toBe("Numerical health: solver checks found no problem");
    expect(numericField(csv, passedMin, "Fx").field).toBe("10");
    // Fy's extremes are L-1's own: the checks-passed lines say none is needed.
    expect(textField(csv, max, "Fy standing")).toBe("Numerical health: solver checks found no problem");
    expect(numericField(csv, passedMax, "Fy").field).toBe(checksPassedNotNeededText("max"));
  });

  it("gives the checks-passed lines where no case is checks passed, each saying why none is given", () => {
    const unresolved = generic({ "load:L-1": "quality_unresolved", "load:L-2": "quality_unresolved" }, { "comb:C1": "quality_unresolved" });
    const all = buildSupportLoadSummaries({ model: supportModel(), result: overlayResult(supportRows()), standing: unresolved });
    expect(all.standingLine).toBe(SUMMARY_NO_CASE_PASSED);
    const csv = readCsv(serializeCsvTable(supportLoadCsv({ summary: all.supports.find((item) => item.supportId === "support:S-A")!, ...CONTEXT }).table));
    expect(csv.rows.map((line) => textField(csv, line, "Row"))).toEqual(["case", "case", "case", "maximum", "minimum", "maximum, checks passed", "minimum, checks passed"]);
    expect(textField(csv, csv.rows[3], "Fx standing")).toBe("Numerical health: quality unresolved");
    expect(numericField(csv, csv.rows[5], "Fx").field).toBe(CHECKS_PASSED_NO_CASE);
    expect(numericField(csv, csv.rows[6], "Fx").field).toBe(CHECKS_PASSED_NO_CASE);
  });
});

describe("the displacement extremes CSV carries the standing the panel states", () => {
  /** Node A: ux 1 mm in L-1 (checks passed), 4 mm in L-2 (sensitive). Node B: ux in L-2 only (3 mm). */
  const rows = (): Row[] => [
    row("ux:A:1", "global_nodal_displacement_x", "node:A", 1, "mm"),
    row("ux:A:2", "global_nodal_displacement_x", "node:A", 4, "mm", { basis_ref: L2 }),
    row("ux:B:2", "global_nodal_displacement_x", "node:B", 3, "mm", { basis_ref: L2 })
  ];
  const csvOf = (standing: ResultOverlayStanding | null) => {
    const data = buildDisplacementExtremes({ model: overlayModel(), result: overlayResult(rows()), standing });
    const view = displacementExtremesView(data, { caseKeys: null, filter: FILTER_ALL, sort: "model" });
    return { view, csv: readCsv(serializeCsvTable(displacementExtremesCsv({ view, ...CONTEXT }).table)) };
  };

  it("states each extreme's standing and the checks-passed extreme beside one that is not", () => {
    const { csv } = csvOf(generic({ "load:L-1": "checks_passed", "load:L-2": "sensitive" }));
    const [a, b] = csv.rows;
    expect(numericField(csv, a, "ux max").field).toBe("4");
    expect(textField(csv, a, "ux max standing")).toBe("Numerical health: sensitive");
    const second = `ux max, ${checksPassedValueName("max").toLowerCase()}`;
    expect(numericField(csv, a, second).field).toBe("1");
    expect(textField(csv, a, `${second} result id`)).toBe("ux:A:1");
    expect(textField(csv, a, "ux min standing")).toBe("Numerical health: solver checks found no problem");
    expect(numericField(csv, a, `ux min, ${checksPassedValueName("min").toLowerCase()}`).field).toBe(checksPassedNotNeededText("min"));
    // Node B has no checks-passed value.
    expect(numericField(csv, b, second).field).toBe(CHECKS_PASSED_VALUE_NONE);
  });

  it("states the standing unavailable, and gives no second value, with no health view", () => {
    const { csv, view } = csvOf(null);
    expect(view.standingLine).toBe(SUMMARY_STANDING_UNAVAILABLE);
    expect(numericField(csv, csv.rows[0], "ux max").field).toBe("4");
    expect(textField(csv, csv.rows[0], "ux max standing")).toBe(SUMMARY_STANDING_UNAVAILABLE);
    expect(numericField(csv, csv.rows[0], `ux max, ${checksPassedValueName("max").toLowerCase()}`).field).toBe("not given: the numerical standing is unavailable");
  });
});

describe("a results-table row's standing beside its badge", () => {
  it("is said once: by the badge where the badge says it, by the words elsewhere", () => {
    expect(rowStandingWords("Numerical health: sensitive", statedCaseOf("sensitive"))).toBeNull();
    expect(rowStandingWords("Numerical health: not assessed (the numerical health gives this combination no state)", null)).toBe("Numerical health: not assessed (the numerical health gives this combination no state)");
    expect(rowStandingWords("Result standing: not numerically eligible (F).", null)).toBe("Result standing: not numerically eligible (F).");
    expect(rowStandingWords("Result standing: not numerically eligible (NUMERICAL_AGGREGATE_CONTRADICTION).", statedCaseOf("checks_passed"))).toBe("Result standing: not numerically eligible (NUMERICAL_AGGREGATE_CONTRADICTION).");
    expect(rowStandingWords("Result standing: not numerically eligible (NUMERICAL_AGGREGATE_CONTRADICTION).", statedCaseOf("sensitive"))).toBe("Result standing: not numerically eligible (NUMERICAL_AGGREGATE_CONTRADICTION).");
    expect(rowStandingWords(undefined, statedCaseOf("sensitive"))).toBeNull();
  });
});

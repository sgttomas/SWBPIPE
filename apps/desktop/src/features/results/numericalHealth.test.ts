// DEL-07-05 numerical health §2.6, §3 and §7: the presentation over hand-written
// fixtures of `numerical_health_json`'s output shape (the Rust export is exercised by
// its own tests). States, header counts, combination inheritance, the pressure-source
// wording, the output sentence, the chip/rail hold predicate, the figure's format and
// the fail-closed reading.
import { afterEach, describe, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { loadedWasmEngine, type WasmOperationEngine } from "../../services/wasmEngine/loadWasmEngine";
import { readerSourceText } from "./resultReader";
import {
  CONDITIONING_FIGURE_MAX_COMPARISONS,
  conditioningFigureComparisons,
  formatConditioningFigure,
  headerBadge,
  numericalHealthHold,
  numericalHealthView,
  overlayMayShowRow,
  parseNumericalHealth,
  readNumericalHealth,
  rowHealthState,
  type NumericalHealth
} from "./numericalHealth";
import type { MechanicsResult } from "../../types";

type Raw = Record<string, unknown>;
function healthCase(caseId: string, state: string, extra: Raw = {}): Raw {
  return { case_id: caseId, state, code: null, integrity_diagnostic_id: `diagnostic:numerical-integrity:${caseId}`, rcond: null, conditioning_sensitive: false, causes: [], record_eligible: state === "checks_passed", ...extra };
}
function raw(route: string, verdictOnly: boolean, cases: Raw[], combinations: Raw[] = []): Raw {
  return { route, verdict_only: verdictOnly, cases, combinations };
}
function health(route: string, verdictOnly: boolean, cases: Raw[], combinations: Raw[] = []): NumericalHealth {
  const parsed = parseNumericalHealth(raw(route, verdictOnly, cases, combinations));
  expect(parsed).not.toBeNull();
  return parsed!;
}

describe("parseNumericalHealth (fail closed)", () => {
  it("reads the published shape", () => {
    const parsed = health("generic", true, [healthCase("LC1", "sensitive", {
      code: "NUMERICAL_INTEGRITY_SENSITIVE", rcond: 1e-11, conditioning_sensitive: true,
      causes: [{ kind: "formation", diagnostic_id: "diagnostic:numerical-integrity:LC1", locations: [{ kind: "node_dof", node: "N1", dof: "UX" }] }]
    })], [{ combination_id: "C1", state: "sensitive", cases: ["LC1"], withheld: false }]);
    expect(parsed.cases[0]).toMatchObject({ case_id: "LC1", state: "sensitive", rcond: 1e-11, conditioning_sensitive: true });
    // The projection carries no figure: the window forms it from rcond.
    expect(Object.hasOwn(parsed.cases[0], "digits")).toBe(false);
    expect(parsed.combinations[0].cases).toEqual(["LC1"]);
  });

  it("refuses any other shape", () => {
    const good = raw("generic", false, [healthCase("LC1", "checks_passed")]);
    expect(parseNumericalHealth(good)).not.toBeNull();
    for (const bad of [
      null, [], "x",
      { ...good, route: "exact" },
      { ...good, verdict_only: "true" },
      { ...good, cases: {} },
      raw("generic", false, [healthCase("LC1", "unresolved")]),
      raw("generic", false, [healthCase("LC1", "checks_passed"), healthCase("LC1", "sensitive")]),
      // rcond outside 0 < rcond <= 1 (the figure is printed from it): refused, as the native reader refuses it.
      raw("generic", false, [healthCase("LC1", "checks_passed", { rcond: 0 })]),
      raw("generic", false, [healthCase("LC1", "checks_passed", { rcond: -0 })]),
      raw("generic", false, [healthCase("LC1", "checks_passed", { rcond: -1e-5 })]),
      raw("generic", false, [healthCase("LC1", "checks_passed", { rcond: 1.0000000000000002 })]),
      raw("generic", false, [healthCase("LC1", "checks_passed", { rcond: 2 })]),
      raw("generic", false, [healthCase("LC1", "checks_passed", { causes: [{ kind: "stiffness_contrast", locations: [] }] })]),
      raw("generic", false, [healthCase("LC1", "checks_passed", { causes: [{ kind: "formation", locations: [{ kind: "dof_index", index: 3 }] }] })]),
      raw("generic", false, [healthCase("", "checks_passed")]),
      raw("generic", false, [healthCase("LC1", null as unknown as string)]),
      raw("generic", false, [], [{ combination_id: "C", state: "withheld", cases: [], withheld: true }]),
      // verdict_only is the generic route's flag only.
      raw("pressure_source", true, [healthCase("LC1", "sensitive")]),
      raw("retained", true, [healthCase("LC1", "sensitive")])
    ]) {
      expect(parseNumericalHealth(bad)).toBeNull();
    }
  });
});

describe("parseNumericalHealth requires the complete response", () => {
  const cause = { kind: "formation", diagnostic_id: "diagnostic:numerical-integrity:LC1", locations: [{ kind: "node_dof", node: "N1", dof: "UX" }] };
  const complete = () => raw("generic", true, [healthCase("LC1", "sensitive", { causes: [structuredClone(cause)] })],
    [{ combination_id: "C1", state: null, cases: [], withheld: true }]) as { cases: Raw[]; combinations: Raw[] } & Raw;
  it("reads the complete response", () => {
    expect(parseNumericalHealth(complete())).not.toBeNull();
  });
  it("gives no indicator for the bare case of a partial response", () => {
    expect(parseNumericalHealth({ route: "generic", verdict_only: true, cases: [{ case_id: "LC1", state: "sensitive" }] })).toBeNull();
    expect(parseNumericalHealth({ route: "generic", verdict_only: true, cases: [{ case_id: "LC1", state: "sensitive" }], combinations: [] })).toBeNull();
  });
  it.each(["route", "verdict_only", "cases", "combinations"])("gives no indicator without the response's %s", (key) => {
    const value = complete();
    delete value[key];
    expect(parseNumericalHealth(value)).toBeNull();
  });
  it.each(["case_id", "state", "code", "integrity_diagnostic_id", "rcond", "conditioning_sensitive", "causes", "record_eligible"])("gives no indicator without a case's %s", (key) => {
    const value = complete();
    delete value.cases[0][key];
    expect(parseNumericalHealth(value)).toBeNull();
  });
  it.each(["kind", "diagnostic_id", "locations"])("gives no indicator without a cause's %s", (key) => {
    const value = complete();
    delete ((value.cases[0].causes as Raw[])[0])[key];
    expect(parseNumericalHealth(value)).toBeNull();
  });
  it.each(["kind", "node", "dof"])("gives no indicator without a location's %s", (key) => {
    const value = complete();
    delete (((value.cases[0].causes as Raw[])[0].locations as Raw[])[0])[key];
    expect(parseNumericalHealth(value)).toBeNull();
  });
  it.each(["combination_id", "state", "cases", "withheld"])("gives no indicator without a combination's %s", (key) => {
    const value = complete();
    delete value.combinations[0][key];
    expect(parseNumericalHealth(value)).toBeNull();
  });
  it("gives no indicator for ill-typed members", () => {
    for (const mutate of [
      (v: ReturnType<typeof complete>) => { v.cases[0].conditioning_sensitive = "false"; },
      (v: ReturnType<typeof complete>) => { v.cases[0].rcond = "1e-11"; },
      (v: ReturnType<typeof complete>) => { v.cases[0].code = 7; },
      (v: ReturnType<typeof complete>) => { v.cases[0].causes = null; },
      (v: ReturnType<typeof complete>) => { v.combinations[0].withheld = 0; },
      (v: ReturnType<typeof complete>) => { v.combinations[0].cases = [{ case_id: "LC1" }]; },
      (v: ReturnType<typeof complete>) => { (v as Raw).combinations = null; }
    ]) {
      const value = complete();
      mutate(value);
      expect(parseNumericalHealth(value)).toBeNull();
    }
  });
});

describe("numericalHealthView", () => {
  it("is absent for the retained and unsupported routes, whose texts are unchanged", () => {
    expect(numericalHealthView(health("retained", false, [healthCase("LC1", "checks_passed")]), { eligible: true, verdictHold: false })).toBeNull();
    expect(numericalHealthView(health("unsupported", false, []), { eligible: false, verdictHold: false })).toBeNull();
    expect(numericalHealthView(null, { eligible: false, verdictHold: false })).toBeNull();
  });

  it("maps each state to its badge and headline", () => {
    const view = numericalHealthView(health("generic", false, [
      healthCase("A", "checks_passed"), healthCase("B", "sensitive"), healthCase("C", "quality_unresolved"),
      healthCase("D", "solve_failed"), healthCase("E", "not_assessed")
    ]), { eligible: false, verdictHold: false })!;
    expect(view.cases.map((c) => [c.caseId, c.badge, c.headline])).toEqual([
      ["A", "grey", "Numerical health: solver checks found no problem"],
      ["B", "red", "Numerical health: sensitive"],
      ["C", "red", "Numerical health: quality unresolved"],
      ["D", "red", "Numerical health: solve failed"],
      ["E", "grey", "Numerical health: not assessed"]
    ]);
    expect(view.headline).toBe("Numerical health: 1 solve failed, 1 quality unresolved, 1 sensitive, 1 not assessed, 1 no problem found");
    expect(view.shortHeadline).toBe("Numerical health: solve failed");
    expect(view.badge).toBe("red");
  });

  it("counts load cases once and colours the header red, otherwise grey (no state is styled as success)", () => {
    const passing = numericalHealthView(health("generic", false, [healthCase("A", "checks_passed"), healthCase("B", "checks_passed")]), { eligible: true, verdictHold: false })!;
    expect([passing.badge, passing.headline, passing.shortHeadline]).toEqual(["grey", "Numerical health: solver checks found no problem", "Numerical health: solver checks found no problem"]);
    const grey = numericalHealthView(health("generic", false, [healthCase("A", "checks_passed"), healthCase("B", "not_assessed")]), { eligible: false, verdictHold: false })!;
    expect([grey.badge, grey.headline, grey.shortHeadline]).toEqual(["grey", "Numerical health: 1 not assessed, 1 no problem found", "Numerical health: not assessed"]);
    const red = numericalHealthView(health("generic", false, [healthCase("A", "sensitive"), healthCase("B", "sensitive"), healthCase("C", "not_assessed")],
      [{ combination_id: "C1", state: "sensitive", cases: ["A", "B"], withheld: false }]), { eligible: false, verdictHold: false })!;
    expect([red.badge, red.headline]).toEqual(["red", "Numerical health: 2 sensitive, 1 not assessed"]);
    expect(headerBadge([])).toBe("grey");
    const none = numericalHealthView(health("generic", false, []), { eligible: false, verdictHold: false })!;
    expect([none.badge, none.headline]).toEqual(["grey", "Numerical health: not assessed"]);
  });

  it("gives combinations their inherited state and text, with no badge when withheld", () => {
    const view = numericalHealthView(health("generic", false, [healthCase("LC1", "sensitive"), healthCase("LC2", "checks_passed")], [
      { combination_id: "C1", state: "sensitive", cases: ["LC1", "LC2"], withheld: false },
      { combination_id: "C2", state: "not_assessed", cases: ["LC2", "LC9"], withheld: false },
      { combination_id: "C3", state: null, cases: [], withheld: true },
      { combination_id: "C4", state: "sensitive", cases: ["LC1"], withheld: true }
    ]), { eligible: false, verdictHold: false })!;
    expect(view.combinations).toEqual([
      { combinationId: "C1", state: "sensitive", stated: "sensitive", passed: false, notEligibleFindings: null, badge: "red", words: "sensitive", text: "Inherited from its load cases: LC1: sensitive; LC2: solver checks found no problem." },
      // A case missing from numerical_quality reads "not assessed".
      { combinationId: "C2", state: "not_assessed", stated: "not_assessed", passed: false, notEligibleFindings: null, badge: "grey", words: "not assessed", text: "Inherited from its load cases: LC2: solver checks found no problem; LC9: not assessed." },
    ]);
    // Withheld combinations keep their existing finding: no badge and no detail of their own.
    expect(view.combinationState("C3")).toBeNull();
    expect(view.combinationState("C4")).toBeNull();
    expect(view.caseState("LC1")).toBe("sensitive");
    expect(view.caseState("LC9")).toBeNull();
  });

  it("writes the sensitive detail with its causes in the design's order", () => {
    const view = numericalHealthView(health("generic", true, [healthCase("LC1", "sensitive", {
      rcond: 1.0578136350861028e-11, conditioning_sensitive: true,
      causes: [
        { kind: "formation_recovery", diagnostic_id: null, locations: [{ kind: "text", text: "member end forces" }] },
        { kind: "formation", diagnostic_id: null, locations: [{ kind: "node_dof", node: "N1", dof: "UX" }, { kind: "node_dof", node: "N2", dof: "RZ" }] },
        { kind: "load_fidelity", diagnostic_id: "diagnostic:load", locations: [{ kind: "ref", ref: "load:weight" }] },
        { kind: "curved_bend_short", diagnostic_id: null, locations: [{ kind: "ref", ref: "pipe:bend-1" }] }
      ]
    })]), { eligible: false, verdictHold: true })!;
    expect(view.cases[0].sentences).toEqual([
      "The solver's checks flagged LC1 as numerically sensitive.",
      "Its values are kept for inspection.",
      "The scaled stiffness is poorly conditioned.",
      "The solver could not confirm that every applied load was carried at full precision (load:weight).",
      "The solver's formation check could not confirm some stiffness or load terms at full precision (node N1, UX; node N2, RZ).",
      "The solver could not confirm some recovered member or support quantities at full precision (member end forces).",
      "Solving the unchanged model again in the same solver mode gives the same result. A very short or very stiff element next to flexible ones, stiffnesses that differ by many orders of magnitude, or a weakly restrained direction are common causes."
    ]);
    expect(view.cases[0].conditioning).toBe(
      "Estimated sensitivity of the scaled linear solve: rounding can be magnified by roughly 11.0 of the about 16 decimal digits the computer carries (the solver marks a case sensitive at about 7.8). This is an estimate; it does not estimate the error in individual results."
    );
    expect(view.cases[0].locations).toHaveLength(5);
    const unnamed = numericalHealthView(health("generic", true, [healthCase("LC1", "sensitive", {
      causes: [{ kind: "formation_recovery", diagnostic_id: null, locations: [] }]
    })]), { eligible: false, verdictHold: true })!;
    expect(unnamed.cases[0].sentences[2]).toBe("The solver could not confirm some recovered member or support quantities at full precision.");
    const bare = numericalHealthView(health("generic", true, [healthCase("LC1", "sensitive")]), { eligible: false, verdictHold: true })!;
    expect(bare.cases[0].sentences.slice(2)).toEqual([
      "See the solver diagnostic for the reason.",
      "Solving the unchanged model again in the same solver mode gives the same result. A very short or very stiff element next to flexible ones, stiffnesses that differ by many orders of magnitude, or a weakly restrained direction are common causes."
    ]);
    expect(bare.cases[0].conditioning).toBeNull();
  });

  it("writes the passed, unresolved, failed and not-assessed details", () => {
    const view = numericalHealthView(health("generic", false, [
      healthCase("P", "checks_passed", { rcond: 1 }),
      healthCase("U", "quality_unresolved", { rcond: 1e-9 }),
      healthCase("R", "quality_unresolved", { code: "NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED", causes: [{ kind: "recovery_basis_unqualified", diagnostic_id: null, locations: [] }] }),
      healthCase("M", "solve_failed", { integrity_diagnostic_id: null, causes: [{ kind: "mechanism", diagnostic_id: null, locations: [{ kind: "text", text: "UX" }] }] }),
      healthCase("N", "solve_failed", { causes: [{ kind: "negative_energy", diagnostic_id: null, locations: [] }] }),
      healthCase("F", "solve_failed"),
      healthCase("X", "not_assessed", { integrity_diagnostic_id: null })
    ]), { eligible: false, verdictHold: false })!;
    const byId = Object.fromEntries(view.cases.map((c) => [c.caseId, c]));
    expect(byId.P.sentences).toEqual(["The solver's residual and conditioning checks found no problem with P."]);
    expect(byId.P.conditioning).toContain("roughly below 0.1 of the about 16");
    // The figure shows for passed and sensitive cases only.
    expect(byId.U.conditioning).toBeNull();
    expect(byId.U.sentences).toEqual([
      "The solver could not confirm the numerical quality of U at working precision.",
      "See the solver diagnostic for the reason.",
      "A near-mechanism or extreme stiffness contrast are common causes."
    ]);
    expect(byId.R.sentences[1]).toBe("Its support-state solution is kept for inspection, but its numerical quality could not be confirmed.");
    expect(byId.M.sentences).toEqual(["The solver could not complete a solution for M.", "The model can move without resistance (a mechanism). Review connectivity, member releases and supports."]);
    expect(byId.M.integrityDiagnosticId).toBeNull();
    expect(byId.N.sentences[1]).toBe("The assembled stiffness is not positive in some direction. Review element and support properties.");
    expect(byId.F.sentences[1]).toBe("See the solver diagnostic for the reason.");
    expect(byId.X.sentences).toEqual(["No numerical quality is stated for X."]);
  });

  it("prefixes the pressure-source route, adds the eligible wording and places no row badges", () => {
    const eligible = numericalHealthView(health("pressure_source", false, [healthCase("case", "sensitive", { rcond: 6.3e-11, conditioning_sensitive: true }), healthCase("case:ordinary", "checks_passed")]), { eligible: true, verdictHold: false, recoveredCases: new Set(["case"]) })!;
    expect(eligible.headline).toBe("Ordinary solve — Numerical health: 1 sensitive, 1 no problem found");
    expect(eligible.cases[0].headline).toBe("Ordinary solve — Numerical health: sensitive");
    expect(eligible.rowBadges).toBe(false);
    expect(eligible.outputSentence).toBeNull();
    expect(eligible.cases[0].sentences).toEqual([
      "The solver's checks flagged case as numerically sensitive.",
      "The scaled stiffness is poorly conditioned.",
      "Solving the unchanged model again in the same solver mode gives the same result. A very short or very stiff element next to flexible ones, stiffnesses that differ by many orders of magnitude, or a weakly restrained direction are common causes.",
      "The values shown come from the producer's recovery of this case, which passed its own checks. This badge describes the ordinary solve only."
    ]);
    // An ordinary companion of a mixed run was solved by the ordinary solve alone: its values are not the recovery's.
    expect(eligible.cases[1].sentences).toEqual(["The solver's residual and conditioning checks found no problem with case:ordinary."]);
    const notEligible = numericalHealthView(health("pressure_source", false, [healthCase("case", "sensitive")]), { eligible: false, verdictHold: false, recoveredCases: new Set(["case"]) })!;
    expect(notEligible.cases[0].sentences).toContain("Its values are kept for inspection.");
    expect(notEligible.cases[0].sentences).not.toContain("The values shown come from the producer's recovery of this case, which passed its own checks. This badge describes the ordinary solve only.");
    // The generic route's rows carry badges.
    expect(numericalHealthView(health("generic", false, [healthCase("LC1", "checks_passed")]), { eligible: true, verdictHold: false })!.rowBadges).toBe(true);
  });

  it("adds the output sentence only under the verdict-only hold on the generic route", () => {
    const cases = [healthCase("LC1", "sensitive"), healthCase("LC2", "not_assessed"), healthCase("LC3", "checks_passed")];
    expect(numericalHealthView(health("generic", true, cases), { eligible: false, verdictHold: true })!.outputSentence)
      .toBe("Rule checks, the result JSON and stress-neutral exports and the report package do not use this run while 2 load case(s) are sensitive, quality unresolved, solve failed or not assessed; results tables, CSV export and, for an exact-route result, the rendered report carry each case's standing.");
    expect(numericalHealthView(health("generic", true, cases), { eligible: false, verdictHold: false })!.outputSentence).toBeNull();
    expect(numericalHealthView(health("generic", false, cases), { eligible: false, verdictHold: false })!.outputSentence).toBeNull();
    expect(numericalHealthView(health("pressure_source", false, cases), { eligible: false, verdictHold: true })!.outputSentence).toBeNull();
  });
});

describe("numericalHealthHold (chip and rail predicate)", () => {
  const sensitive = [healthCase("LC1", "sensitive")];
  it("holds only for a non-Current result whose other requirements hold, with verdict_only and a red or grey case", () => {
    expect(numericalHealthHold({ isCurrent: false, otherCurrentRequirementsHold: true, health: health("generic", true, sensitive) })).toBe(true);
    expect(numericalHealthHold({ isCurrent: false, otherCurrentRequirementsHold: true, health: health("generic", true, [healthCase("LC1", "not_assessed")]) })).toBe(true);
    expect(numericalHealthHold({ isCurrent: true, otherCurrentRequirementsHold: true, health: health("generic", true, sensitive) })).toBe(false);
    expect(numericalHealthHold({ isCurrent: false, otherCurrentRequirementsHold: false, health: health("generic", true, sensitive) })).toBe(false);
    expect(numericalHealthHold({ isCurrent: false, otherCurrentRequirementsHold: true, health: health("generic", true, [healthCase("LC1", "checks_passed")]) })).toBe(false);
  });
  it("keeps Needs recompute for missing evidence, pressure-source and retained results, and no indicator", () => {
    // Missing or malformed evidence findings: Rust gives verdict_only false.
    expect(numericalHealthHold({ isCurrent: false, otherCurrentRequirementsHold: true, health: health("generic", false, sensitive) })).toBe(false);
    expect(numericalHealthHold({ isCurrent: false, otherCurrentRequirementsHold: true, health: health("pressure_source", false, sensitive) })).toBe(false);
    expect(numericalHealthHold({ isCurrent: false, otherCurrentRequirementsHold: true, health: health("retained", false, sensitive) })).toBe(false);
    expect(numericalHealthHold({ isCurrent: false, otherCurrentRequirementsHold: true, health: null })).toBe(false);
  });
});

describe("formatConditioningFigure", () => {
  // rcond (as the projection parses it), the figure d = 0 - log10(rcond) the projection carried before
  // this change as its committed bits (macOS), and the sentence's figure: every committed case
  // (fixtures/results/result_summary_outcomes.json and the documents of the numerical health
  // parity record). The figure before is the removed formatter's output on those bits.
  const COMMITTED: ReadonlyArray<readonly [number, string, string]> = [
  [1.0, "0000000000000000", "below 0.1"],
  [0.75, "3fbffbfc2bbc7803", "0.1"],
  [0.7499999999999999, "3fbffbfc2bbc7808", "0.1"],
  [0.6462818071800123, "3fc844181bcfc964", "0.2"],
  [0.23703703703703705, "3fe401816f9952ff", "0.6"],
  [0.06122448979591837, "3ff368c125e4d6c0", "1.2"],
  [0.04743690780204038, "3ff52ea0997c497f", "1.3"],
  [0.03703703703703705, "3ff6e6ddb0bbe07d", "1.4"],
  [0.03703703703703704, "3ff6e6ddb0bbe07e", "1.4"],
  [0.037037037037037035, "3ff6e6ddb0bbe07e", "1.4"],
  [0.037037037037037014, "3ff6e6ddb0bbe07f", "1.4"],
  [0.0073891625615763465, "40010d1df2ddd986", "2.1"],
  [0.002425222312045266, "4004ec07606e686b", "2.6"],
  [0.0006086693999980505, "4009b9963560e117", "3.2"],
  [0.00015994466862159526, "400e5e4519181601", "3.8"],
  [0.00012800568960814063, "400f2464fa84785b", "3.9"],
  [0.00012619644681357496, "400f310e342e70dc", "3.9"],
  [7.935901584799667e-05, "401066d03c08ece1", "4.1"],
  [6.4262703927986e-05, "4010c4a665af163d", "4.2"],
  [7.0715113344569385e-06, "40149a19767f745a", "5.2"],
  [2.606477892402732e-08, "401e55f5eda1abdd", "7.6"],
  [2.606477882912165e-08, "401e55f5edbcd6a0", "7.6"],
  [1.1184897593773584e-11, "4025e719b474824e", "11.0"],
  [1.0578185609230605e-11, "4025f380609e319e", "11.0"],
  [1.0578136350861028e-11, "4025f380a479f650", "11.0"],
  [1.0578136350371478e-11, "4025f380a47a2282", "11.0"],
  [1.0578136350371473e-11, "4025f380a47a2283", "11.0"],
  ];
  /** The formatter this change removed, on the figure the projection carried. */
  function before(d: number): string {
    if (d < 0.05) return "below 0.1";
    return d >= 7.7 && d <= 7.9 ? d.toFixed(2) : d.toFixed(1);
  }
  function fromBits(hex: string): number {
    const view = new DataView(new ArrayBuffer(8));
    view.setBigUint64(0, BigInt(`0x${hex}`));
    return view.getFloat64(0);
  }
  it.each(COMMITTED)("prints the same figure as before for the committed rcond %s", (rcond, digitsBits, printed) => {
    expect(before(fromBits(digitsBits))).toBe(printed);
    expect(formatConditioningFigure(rcond)).toBe(printed);
  });
  it("prints rcond = 1 (d = 0) as below 0.1, and never 0.0", () => {
    expect(formatConditioningFigure(1)).toBe("below 0.1");
    expect(formatConditioningFigure(1 - 2 ** -53)).toBe("below 0.1");
  });
  it("prints the smallest rcond, a subnormal, from its exact value", () => {
    expect(formatConditioningFigure(Number.MIN_VALUE)).toBe("323.3");
    expect(formatConditioningFigure(2 ** -1022)).toBe("307.7");
  });
  it("refuses rcond = 0, where the figure is unbounded, and any rcond outside 0 < rcond <= 1", () => {
    for (const rcond of [0, -0, -1e-5, 1 + 2 ** -52, 2, Number.POSITIVE_INFINITY, Number.NaN]) {
      expect(() => formatConditioningFigure(rcond), String(rcond)).toThrow(RangeError);
    }
  });
  it("calls no logarithm or power on a Number: only integer comparisons decide the figure", () => {
    const source = readFileSync(resolve(__dirname, "numericalHealth.ts"), "utf8");
    const code = source
      .slice(source.indexOf("function exactBinary"), source.indexOf("export const CONDITIONING_FIGURE_MAX_COMPARISONS"))
      .replace(/\/\*[\s\S]*?\*\//g, "")
      .replace(/\/\/.*$/gm, "");
    expect(code).toContain("export function formatConditioningFigure");
    expect(code).not.toMatch(/\bMath\b/);
    expect(code).not.toMatch(/\blog(?:10|2|1p)?\s*\(/);
    expect(code).not.toMatch(/\bpow\s*\(/);
    // `**` only on BigInt operands.
    expect(code.match(/[^\s=]+\s*\*\*\s*[^\s;]+/g)).toEqual(["m ** BigInt(q)", "10n ** BigInt(k)"]);
  });
  it("completes the worst cases by construction within the stated bound and time", () => {
    // The least subnormal (bits 0000000000000001; d = 323.306…, the largest d and the longest
    // integers), the largest double below 1 (d = 4.8e-17) and a value in the two-decimal band
    // (d = 7.8, where the integers are rcond^200: the slowest call). Measured on macOS: about
    // 0.06 ms, 0.001 ms and 0.2 ms a call; the bound stated here, 5 ms a call, leaves room for a
    // slow runner.
    const cases = [
      [Number.MIN_VALUE, "323.3", CONDITIONING_FIGURE_MAX_COMPARISONS.outsideBand],
      [1 - 2 ** -53, "below 0.1", 1],
      [1.5848931924611143e-8, "7.80", CONDITIONING_FIGURE_MAX_COMPARISONS.inBand]
    ] as const;
    for (const [rcond, printed, bound] of cases) {
      expect(formatConditioningFigure(rcond)).toBe(printed);
      expect(conditioningFigureComparisons(rcond)).toBeLessThanOrEqual(bound);
      const calls = 200;
      const t0 = performance.now();
      for (let i = 0; i < calls; i++) formatConditioningFigure(rcond);
      expect((performance.now() - t0) / calls, String(rcond)).toBeLessThan(5);
    }
  });
});

describe("readNumericalHealth", () => {
  const engine = loadedWasmEngine() as WasmOperationEngine;
  const original = Object.getOwnPropertyDescriptor(engine, "numericalHealthJson");
  afterEach(() => {
    if (original) Object.defineProperty(engine, "numericalHealthJson", original);
    else delete (engine as { numericalHealthJson?: unknown }).numericalHealthJson;
  });
  const result = { schema_version: "0.3.0", run_id: "run:invented-health", results: [], diagnostics: [] } as unknown as MechanicsResult;

  it("carries the result text and the reader's findings to the Rust export and reads its answer", () => {
    const binding = vi.fn(() => JSON.stringify(raw("generic", true, [healthCase("LC1", "sensitive")])));
    engine.numericalHealthJson = binding;
    const read = readNumericalHealth(result, ["NUMERICAL_INTEGRITY_NOT_QUALIFIED", "NUMERICAL_CASE_EVIDENCE_INCOMPLETE"]);
    expect(read?.verdict_only).toBe(true);
    expect(binding).toHaveBeenCalledWith(readerSourceText(result), JSON.stringify(["NUMERICAL_INTEGRITY_NOT_QUALIFIED", "NUMERICAL_CASE_EVIDENCE_INCOMPLETE"]));
  });

  it("fails closed without the export, on a throw and on an unexpected shape", () => {
    delete (engine as { numericalHealthJson?: unknown }).numericalHealthJson;
    expect(readNumericalHealth(result, [])).toBeNull();
    engine.numericalHealthJson = () => { throw new Error("WASM-ENGINE-INPUT-JSON-INVALID"); };
    expect(readNumericalHealth(result, [])).toBeNull();
    engine.numericalHealthJson = () => JSON.stringify({ route: "generic", verdict_only: true });
    expect(readNumericalHealth(result, [])).toBeNull();
    engine.numericalHealthJson = () => "not json";
    expect(readNumericalHealth(result, [])).toBeNull();
  });
});

describe("the row rule the results table and the viewport overlays share", () => {
  const view = (route: string, eligible: boolean) => numericalHealthView(health(route, false,
    [healthCase("load:L-1", "checks_passed"), healthCase("load:L-2", "sensitive")],
    [{ combination_id: "combination:C-1", state: "sensitive", cases: ["load:L-1", "load:L-2"], withheld: false }]
  ), { eligible, verdictHold: !eligible })!;
  const at = (ref_type: string, ref_id: string) => ({ basis_ref: { ref_type, ref_id } });

  it("badges a row with its case's state, or its combination's inherited state, on the generic route only", () => {
    const generic = view("generic", false);
    expect(rowHealthState(generic, at("load_case", "load:L-1"))).toBe("checks_passed");
    expect(rowHealthState(generic, at("load_case", "load:L-2"))).toBe("sensitive");
    expect(rowHealthState(generic, at("combination", "combination:C-1"))).toBe("sensitive");
    expect(rowHealthState(generic, {})).toBeNull();
    expect(rowHealthState(view("pressure_source", true), at("load_case", "load:L-2"))).toBeNull();
    expect(rowHealthState(null, at("load_case", "load:L-1"))).toBeNull();
  });

  it("lets an overlay show a row only under an eligible standing and a checks-passed badge, failing closed", () => {
    expect(overlayMayShowRow({ eligible: true, health: view("generic", true) }, at("load_case", "load:L-1"))).toBe(true);
    expect(overlayMayShowRow({ eligible: true, health: view("generic", true) }, at("load_case", "load:L-2"))).toBe(false);
    expect(overlayMayShowRow({ eligible: true, health: view("generic", true) }, at("combination", "combination:C-1"))).toBe(false);
    expect(overlayMayShowRow({ eligible: true, health: view("generic", true) }, at("load_case", "load:L-9"))).toBe(false);
    expect(overlayMayShowRow({ eligible: false, health: view("generic", false) }, at("load_case", "load:L-1"))).toBe(false);
    expect(overlayMayShowRow({ eligible: true, health: null }, at("load_case", "load:L-1"))).toBe(false);
    expect(overlayMayShowRow(null, at("load_case", "load:L-1"))).toBe(false);
    // Pressure source: no row badge; the recovery standing decides.
    expect(overlayMayShowRow({ eligible: true, health: view("pressure_source", true) }, at("load_case", "load:L-2"))).toBe(true);
    expect(overlayMayShowRow({ eligible: false, health: view("pressure_source", false) }, at("load_case", "load:L-2"))).toBe(false);
  });
});

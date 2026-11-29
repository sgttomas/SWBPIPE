import { describe, expect, it } from "vitest";
import { overlayModel, overlayResult, row } from "../../test-support/resultOverlayFixtures";
import type { MechanicsResult, PreviewModel } from "../../types";
import { buildDisplacementExtremes } from "./displacementExtremes";
import { numericalHealthView, parseNumericalHealth, type ResultOverlayStanding } from "./numericalHealth";
import { largestDisplacement, largestSupportLoad } from "./resultsHeadlineValues";
import { buildSupportLoadSummaries } from "./supportLoadSummary";

// The headline numbers, over invented rows whose answers are worked by hand below.

type Row = MechanicsResult["results"][number];
const L1 = { ref_type: "load_case", ref_id: "load:L-1" } as const;
const L2 = { ref_type: "load_case", ref_id: "load:L-2" } as const;

function model(): PreviewModel {
  return {
    ...overlayModel(),
    supports: [
      { id: "support:S-A", label: "Anchor A", node: "node:A", family: "anchor", restraints: [] },
      { id: "support:S-C", label: "Guide C", node: "node:C", family: "guide", restraints: [] }
    ]
  } as unknown as PreviewModel;
}

function standing(l2: "checks_passed" | "sensitive"): ResultOverlayStanding {
  const parsed = parseNumericalHealth({
    route: "generic",
    verdict_only: false,
    cases: [["load:L-1", "checks_passed"], ["load:L-2", l2]].map(([caseId, state]) => ({ case_id: caseId, state, code: null, integrity_diagnostic_id: null, rcond: null, digits: null, conditioning_sensitive: false, causes: [] })),
    combinations: []
  });
  return { eligible: true, health: numericalHealthView(parsed, { eligible: true, verdictHold: false }) };
}

const meta = (component: string) => ({ component, coordinate_system: "global", location: "node", basis: "invented", sign_convention: "invented" });
function u(node: string, basis: Row["basis_ref"], values: [number, number, number], unit = "mm"): Row[] {
  return (["x", "y", "z"] as const).map((axis, index) => row(`u:${node}:${axis}:${basis!.ref_id}`, `global_nodal_displacement_${axis}`, node, values[index], unit, { basis_ref: basis, metadata: meta(`nodal_displacement_${axis}`) }));
}
function reactions(support: string, basis: Row["basis_ref"], f: [number, number, number], m: [number, number, number]): Row[] {
  return (["Fx", "Fy", "Fz", "Mx", "My", "Mz"] as const).map((component, index) =>
    row(`r:${support}:${component}:${basis!.ref_id}`, "support_reaction_component_v2", support, index < 3 ? f[index] : m[index - 3], index < 3 ? "N" : "N*m", { basis_ref: basis, metadata: meta(component) }));
}

/** Node A: ux 7 mm in L-1, tying node C's uz -7 mm, node A first in model order, so A's ux. Node D's
 * -50 mm is in L-2, which is sensitive and so withheld. Forces: S-A Fy -250 N in L-1 beats S-C's
 * -249 N; S-C's -9 000 N is L-2's. Moments: S-A My -6 N*m ties S-C Mz -6, S-A first. */
function rows(): Row[] {
  return [
    ...u("node:A", L1, [7, -2, 0.5]),
    ...u("node:C", L1, [0, 3, -7]),
    ...u("node:D", L2, [0, 0, -50]),
    ...reactions("support:S-A", L1, [100, -250, 10], [5, -6, 1]),
    ...reactions("support:S-C", L1, [-249, 0, 0], [0, 0, -6]),
    ...reactions("support:S-C", L2, [0, 0, -9000], [0, 0, 0])
  ];
}

function headlines(input: Row[], standingInput: ResultOverlayStanding | null) {
  const result = overlayResult(input);
  const extremes = buildDisplacementExtremes({ model: model(), result, standing: standingInput });
  const supports = buildSupportLoadSummaries({ model: model(), result, standing: standingInput });
  return { displacement: largestDisplacement(extremes), force: largestSupportLoad(supports, "force"), moment: largestSupportLoad(supports, "moment") };
}

describe("the headline numbers", () => {
  it("are the largest magnitudes of the admitted global components, first in order on a tie, with place and case", () => {
    const { displacement, force, moment } = headlines(rows(), standing("sensitive"));
    expect(displacement).toMatchObject({ state: "available", value: { value: 7, unit: "mm", component: "ux", dimension: "displacement", caseKey: "load_case:load:L-1", place: { kind: "node", id: "node:A" }, resultId: "u:node:A:x:load:L-1" } });
    expect(force).toMatchObject({ state: "available", value: { value: -250, unit: "N", component: "Fy", dimension: "force", caseKey: "load_case:load:L-1", place: { kind: "support", id: "support:S-A", nodeId: "node:A" } } });
    expect(moment).toMatchObject({ state: "available", value: { value: -6, unit: "N*m", component: "My", place: { id: "support:S-A" } } });
  });

  it("take the admitted case once its standing admits it", () => {
    const { displacement, force } = headlines(rows(), standing("checks_passed"));
    expect(displacement).toMatchObject({ state: "available", value: { value: -50, place: { id: "node:D" }, caseKey: "load_case:load:L-2" } });
    expect(force).toMatchObject({ state: "available", value: { value: -9000, component: "Fz", place: { id: "support:S-C" } } });
  });

  it("say why in words where nothing is admitted", () => {
    const { displacement, force, moment } = headlines(rows(), null);
    for (const headline of [displacement, force, moment]) {
      expect(headline.state).toBe("unavailable");
      expect(headline.state === "unavailable" && headline.reason).toMatch(/^No solved case is admitted: Withheld: numerical health is not available/);
    }
  });

  it("compare values only within one unit", () => {
    const mixed = [...rows().filter((item) => !item.id.startsWith("u:node:C")), ...u("node:C", L1, [0, 3, -0.007], "m")];
    const { displacement } = headlines(mixed, standing("sensitive"));
    expect(displacement).toMatchObject({ state: "unavailable" });
    expect(displacement.state === "unavailable" && displacement.reason).toContain("different units (m, mm)");
  });

  it("state a result that is not solved", () => {
    const result = { ...overlayResult(rows()), status: { mechanics: "MECHANICS_NOT_SOLVED" } } as unknown as MechanicsResult;
    const headline = largestDisplacement(buildDisplacementExtremes({ model: model(), result, standing: standing("checks_passed") }));
    expect(headline).toEqual({ state: "unavailable", reason: "Mechanics not solved" });
  });
});

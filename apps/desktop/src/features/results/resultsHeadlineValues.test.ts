import { describe, expect, it } from "vitest";
import { overlayModel, overlayResult, row } from "../../test-support/resultOverlayFixtures";
import type { MechanicsResult, PreviewModel } from "../../types";
import { buildDisplacementExtremes } from "./displacementExtremes";
import { numericalHealthView, parseNumericalHealth, type ResultOverlayStanding } from "./numericalHealth";
import { headlineStandingLine, largestDisplacement, largestSupportLoad } from "./resultsHeadlineValues";
import { SUMMARY_STANDING_UNAVAILABLE, summarySomeCasesNotPassedText } from "./summaryStanding";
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

function standing(l2: "checks_passed" | "sensitive", combinations: string[] = []): ResultOverlayStanding {
  const parsed = parseNumericalHealth({
    route: "generic",
    verdict_only: false,
    cases: [["load:L-1", "checks_passed"], ["load:L-2", l2]].map(([caseId, state]) => ({ case_id: caseId, state, code: null, integrity_diagnostic_id: null, rcond: null, digits: null, conditioning_sensitive: false, causes: [], record_eligible: state === "checks_passed" })),
    combinations: combinations.map((id) => ({ combination_id: id, state: "checks_passed", cases: ["load:L-1", "load:L-2"], withheld: false }))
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

/** Node A: ux 7 mm in L-1, tying node C's uz -7 mm, node A first in model order, so A's ux among the
 * L-1 values. Node D's -50 mm is in L-2. Forces: S-A Fy -250 N in L-1 beats S-C's -249 N; S-C's
 * -9 000 N is L-2's. Moments: S-A My -6 N*m ties S-C Mz -6, S-A first; L-2's moments are 0. Where L-2
 * is sensitive, the largest values are L-2's with that standing, and beside each the largest among
 * the L-1 values (the checks-passed case), 7 mm and -250 N (REQ-019). */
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
  it("are the largest magnitudes of every solved case's global components with their standing, and beside a sensitive one the largest among the checks-passed cases", () => {
    const { displacement, force, moment } = headlines(rows(), standing("sensitive"));
    expect(displacement).toMatchObject({ state: "available", value: { value: -50, unit: "mm", component: "uz", dimension: "displacement", caseKey: "load_case:load:L-2", place: { kind: "node", id: "node:D" }, standing: { state: "sensitive", checksPassed: false } } });
    expect(displacement).toMatchObject({ checksPassed: { value: { value: 7, unit: "mm", component: "ux", caseKey: "load_case:load:L-1", place: { kind: "node", id: "node:A" }, resultId: "u:node:A:x:load:L-1", standing: { checksPassed: true } } } });
    expect(force).toMatchObject({ state: "available", value: { value: -9000, component: "Fz", caseKey: "load_case:load:L-2", place: { id: "support:S-C" }, standing: { state: "sensitive" } } });
    expect(force).toMatchObject({ checksPassed: { value: { value: -250, unit: "N", component: "Fy", dimension: "force", caseKey: "load_case:load:L-1", place: { kind: "support", id: "support:S-A", nodeId: "node:A" } } } });
    // The moment's own case is checks passed: no second value.
    expect(moment).toMatchObject({ state: "available", value: { value: -6, unit: "N*m", component: "My", place: { id: "support:S-A" }, standing: { checksPassed: true } }, checksPassed: null });
  });

  it("give no second value where the governing case is checks passed", () => {
    const { displacement, force } = headlines(rows(), standing("checks_passed"));
    expect(displacement).toMatchObject({ state: "available", value: { value: -50, place: { id: "node:D" }, caseKey: "load_case:load:L-2" }, checksPassed: null });
    expect(force).toMatchObject({ state: "available", value: { value: -9000, component: "Fz", place: { id: "support:S-C" } }, checksPassed: null });
  });

  it("show the values with the standing unavailable where there is no health view, and one line says so", () => {
    const result = overlayResult(rows());
    const extremes = buildDisplacementExtremes({ model: model(), result, standing: null });
    const supports = buildSupportLoadSummaries({ model: model(), result, standing: null });
    const { displacement, force, moment } = headlines(rows(), null);
    for (const headline of [displacement, force, moment]) expect(headline).toMatchObject({ state: "available", value: { standing: { basis: "unavailable" } }, checksPassed: null });
    expect(displacement).toMatchObject({ value: { value: -50 } });
    expect(headlineStandingLine(extremes, supports)).toBe(SUMMARY_STANDING_UNAVAILABLE);
  });

  it("state one line over the cases the headline values are taken from", () => {
    const result = overlayResult(rows());
    const of = (input: ResultOverlayStanding) => headlineStandingLine(buildDisplacementExtremes({ model: model(), result, standing: input }), buildSupportLoadSummaries({ model: model(), result, standing: input }));
    expect(of(standing("sensitive"))).toBe(summarySomeCasesNotPassedText(1, 2));
    expect(of(standing("checks_passed"))).toBeNull();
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

  // PR 626 review finding 1: a node or support whose admitted values of a compared component are
  // stored in different units across cases forms no extreme; the headline never leaves it out silently.
  it("count and name a node left out because its units differ, beside the value they show", () => {
    const mixed = [...u("node:A", L1, [10, 0, 0]), ...u("node:A", L2, [0.5, 0, 0], "m").filter((item) => item.kind.endsWith("_x")), ...u("node:B", L1, [5, 0, 0])];
    const { displacement } = headlines(mixed, standing("checks_passed"));
    expect(displacement).toMatchObject({ state: "available", value: { value: 5, place: { id: "node:B" } }, leftOut: { count: 1, kind: "node", components: ["ux"], units: ["m", "mm"], places: [{ id: "node:A", label: "node:A", components: ["ux"] }] } });
    expect(displacement.state === "available" && displacement.leftOut!.text).toBe("Not compared, at 1 node: ux at node node:A, whose translations are stored in different units across cases (m, mm), so no extreme is formed there; each is listed with its note in the Displacement Extremes table.");
  });

  it("say that units differ, not that nothing was admitted, where every node was left out", () => {
    const mixed = [...u("node:A", L1, [300, 0, 0]), ...u("node:A", L2, [2, 0, 0], "m")].filter((item) => item.kind.endsWith("_x"));
    const { displacement } = headlines(mixed, standing("checks_passed"));
    expect(displacement.state).toBe("unavailable");
    expect(displacement.state === "unavailable" && displacement.reason).toBe("No largest is formed: Not compared, at 1 node: ux at node node:A, whose translations are stored in different units across cases (m, mm), so no extreme is formed there; each is listed with its note in the Displacement Extremes table.");
  });

  it("name a component left out on the node whose other component it shows", () => {
    const mixed = [...u("node:A", L1, [300, 1, 0]), ...u("node:A", L2, [2, 0, 0], "m")].map((item) => (item.kind.endsWith("_y") || item.kind.endsWith("_z") ? { ...item, unit: "mm" } : item));
    const { displacement } = headlines(mixed, standing("checks_passed"));
    expect(displacement).toMatchObject({ state: "available", value: { value: 1, component: "uy", place: { id: "node:A" } }, leftOut: { count: 1, components: ["ux"] } });
  });

  // The reviewers' support input: support A with Fx 200 N in one case and 50 kN in another,
  // support B with 100 N.
  const fx = (support: string, basis: Row["basis_ref"], value: number, unit: string) =>
    row(`r:${support}:Fx:${basis!.ref_id}`, "support_reaction_component_v2", support, value, unit, { basis_ref: basis, metadata: meta("Fx") });

  it("count and name a support left out because its units differ, beside the value they show", () => {
    const { force } = headlines([fx("support:S-A", L1, 200, "N"), fx("support:S-A", L2, 50, "kN"), fx("support:S-C", L1, 100, "N")], standing("checks_passed"));
    expect(force).toMatchObject({ state: "available", value: { value: 100, unit: "N", component: "Fx", place: { id: "support:S-C" } }, leftOut: { count: 1, kind: "support", components: ["Fx"], units: ["N", "kN"], places: [{ id: "support:S-A", label: "Anchor A", components: ["Fx"] }] } });
    expect(force.state === "available" && force.leftOut!.text).toBe("Not compared, at 1 support: Fx at support Anchor A, whose support forces are stored in different units across cases (N, kN), so no extreme is formed there; each is listed with its note under Maximum and Minimum in that support's Support Load Summary.");
  });

  it("say that units differ, not that nothing was admitted, where every support was left out", () => {
    const { force } = headlines([fx("support:S-A", L1, 200, "N"), fx("support:S-A", L2, 50, "kN"), fx("support:S-C", L1, 100, "N"), fx("support:S-C", L2, 1, "kN")], standing("checks_passed"));
    expect(force.state).toBe("unavailable");
    expect(force.state === "unavailable" && force.reason).toBe("No largest is formed: Not compared, at 2 supports: Fx at support Anchor A; Fx at support Guide C, whose support forces are stored in different units across cases (N, kN), so no extreme is formed there; each is listed with its note under Maximum and Minimum in that support's Support Load Summary.");
  });

  it("say that units differ where every one of several nodes was left out", () => {
    const mixed = [...u("node:A", L1, [10, 0, 0]), ...u("node:A", L2, [0.5, 0, 0], "m"), ...u("node:B", L1, [5, 0, 0]), ...u("node:B", L2, [0.2, 0, 0], "m")].filter((item) => item.kind.endsWith("_x"));
    const { displacement } = headlines(mixed, standing("checks_passed"));
    expect(displacement.state === "unavailable" && displacement.reason).toBe("No largest is formed: Not compared, at 2 nodes: ux at node node:A; ux at node node:B, whose translations are stored in different units across cases (m, mm), so no extreme is formed there; each is listed with its note in the Displacement Extremes table.");
  });

  it("say, for support loads as for displacements, that the only cases are range envelopes", () => {
    const ENV = { ref_type: "combination", ref_id: "combination:ENV" } as const;
    const envelope = reactions("support:S-A", ENV, [999, 0, 0], [0, 0, 0]).map((item) => ({ ...item, metadata: { ...item.metadata!, basis: "explicit_user_range_envelope", sign_convention: "max mode-selected" } }));
    const theModel = { ...model(), combinations: [{ id: "combination:ENV", label: "Range", basis: "range_envelope", terms: [], provenance: "invented" }] } as unknown as PreviewModel;
    const summaries = buildSupportLoadSummaries({ model: theModel, result: overlayResult(envelope), standing: standing("checks_passed", ["combination:ENV"]) });
    const force = largestSupportLoad(summaries, "force");
    expect(force.state === "unavailable" && force.reason).toBe("No solved case: the cases are range envelopes or unsigned or bounded combinations, which are not one solved state.");
  });

  // Second-round review item D: the places left out are named, the first three by label with the
  // components left out there, then "and k more"; every one is in `places`, in model order.
  it("name the first three places left out and count the rest, keeping every one listed", () => {
    const ids = ["A", "B", "C", "D", "E"];
    const theModel = { ...model(), nodes: ids.map((id, index) => ({ id: `node:${id}`, label: `N-${id}`, position: { x: index, y: 0, z: 0 } })) } as unknown as PreviewModel;
    // Each node's ux is in mm in L-1 and in m in L-2; node B's uy too.
    const mixed = ids.flatMap((id) => [...u(`node:${id}`, L1, [1, 2, 0]), ...u(`node:${id}`, L2, [0.002, 0.001, 0], "m")])
      .filter((item) => item.kind.endsWith("_x") || (item.entity_ref === "node:B" && item.kind.endsWith("_y")));
    const headline = largestDisplacement(buildDisplacementExtremes({ model: theModel, result: overlayResult(mixed), standing: standing("checks_passed") }));
    expect(headline.state === "unavailable" && headline.reason).toBe("No largest is formed: Not compared, at 5 nodes: ux at node N-A; ux, uy at node N-B; ux at node N-C; and 2 more nodes, whose translations are stored in different units across cases (m, mm), so no extreme is formed there; each is listed with its note in the Displacement Extremes table.");
    const kept = largestDisplacement(buildDisplacementExtremes({ model: theModel, result: overlayResult([...mixed, ...u("node:E", L1, [0, 0, 4]).filter((item) => item.kind.endsWith("_z"))]), standing: standing("checks_passed") }));
    expect(kept).toMatchObject({ state: "available", value: { value: 4, component: "uz", place: { id: "node:E" } } });
    expect(kept.state === "available" && kept.leftOut!.places.map((place) => [place.label, place.components.join(" ")])).toEqual([["N-A", "ux"], ["N-B", "ux uy"], ["N-C", "ux"], ["N-D", "ux"], ["N-E", "ux"]]);
  });

  // Second-round review item J: a value with no stated unit is named as such, never dropped.
  it("say that a value with no stated unit is not comparable with one that has a unit", () => {
    const mixed = [...u("node:A", L1, [10, 0, 0]), ...u("node:A", L2, [3, 0, 0], ""), ...u("node:B", L1, [5, 0, 0])].filter((item) => item.kind.endsWith("_x"));
    const { displacement } = headlines(mixed, standing("checks_passed"));
    expect(displacement).toMatchObject({ state: "available", value: { value: 5, place: { id: "node:B" } }, leftOut: { count: 1, units: ["mm", "no stated unit"] } });
    expect(displacement.state === "available" && displacement.leftOut!.text).toBe("Not compared, at 1 node: ux at node node:A, whose translations are stored with a unit in some cases and none in others (mm, no stated unit): a value with no stated unit is not comparable with one that has a unit, so no extreme is formed there; each is listed with its note in the Displacement Extremes table.");
  });

  // Third-round review items 2 and 3: an empty unit is no stated unit, wherever units are listed,
  // and values that all state none form no largest (no bare number is a headline).
  it("name an empty unit as no stated unit where units differ across nodes", () => {
    const split = [...u("node:A", L1, [10, 0, 0], ""), ...u("node:B", L1, [5, 0, 0])].filter((item) => item.kind.endsWith("_x"));
    const { displacement } = headlines(split, standing("checks_passed"));
    expect(displacement.state === "unavailable" && displacement.reason).toBe("The translations are stated in different units (no stated unit, mm), so no largest is formed; the tables list each.");
  });

  it("form no largest where every compared value states no unit", () => {
    const unitless = [...u("node:A", L1, [10, 0, 0], ""), ...u("node:B", L1, [5, 0, 0], "")].filter((item) => item.kind.endsWith("_x"));
    const { displacement } = headlines(unitless, standing("checks_passed"));
    expect(displacement).toEqual({ state: "unavailable", reason: "No largest is formed: the translations state no unit, so there is no stated unit to compare within; the tables list each." });
    const forces = headlines([fx("support:S-A", L1, 80, ""), fx("support:S-C", L1, 200, "")], standing("checks_passed")).force;
    expect(forces.state === "unavailable" && forces.reason).toBe("No largest is formed: the support forces state no unit, so there is no stated unit to compare within; the tables list each.");
  });

  // Third-round review item 4: where every place is left out, the full list is still given.
  it("keep the full list of places left out where every place was left out", () => {
    const ids = ["A", "B", "C", "D", "E"];
    const theModel = { ...model(), nodes: ids.map((id, index) => ({ id: `node:${id}`, label: `N-${id}`, position: { x: index, y: 0, z: 0 } })) } as unknown as PreviewModel;
    const mixed = ids.flatMap((id) => [...u(`node:${id}`, L1, [1, 0, 0]), ...u(`node:${id}`, L2, [0.002, 0, 0], "m")]).filter((item) => item.kind.endsWith("_x"));
    const headline = largestDisplacement(buildDisplacementExtremes({ model: theModel, result: overlayResult(mixed), standing: standing("checks_passed") }));
    expect(headline.state === "unavailable" && headline.leftOut!.places.map((place) => place.label)).toEqual(["N-A", "N-B", "N-C", "N-D", "N-E"]);
  });
});

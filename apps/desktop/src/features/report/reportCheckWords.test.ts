import { describe, expect, it } from "vitest";
import type { ControlledRouteEvidence } from "./controlledRouteEvidence";
import { packageCheckWords, renderWithheldWords, unitBasisWords, type ReportNextSteps } from "./reportCheckWords";

// Invented summaries of the export check (DEL-12-02); the words read them and decide nothing.
function evidence(overrides: Omit<Partial<ControlledRouteEvidence["summary"]>, "local_first"> & { blocked: boolean; local_first?: Record<string, unknown> }): ControlledRouteEvidence {
  const { blocked, ...summary } = overrides;
  return {
    blocked,
    summary: {
      decision_count: 10, finding_count: 10, redacted_count: 0, omitted_count: 0, warning_count: 10, blocking_count: 0,
      cloud_transmission_attempted: false, professional_claims_made: false, route_id: "DREP-IPC-003", materialization_withheld: false,
      ...summary
    } as ControlledRouteEvidence["summary"]
  };
}

const NO_CLAIM = /passed|verified|approved|compliant/i;
const DESKTOP: ReportNextSteps = { renderer: true, localPrivateRender: true, shareablePackage: true };
const BLANKED_PUBLIC = evidence({ blocked: true, redacted_count: 7, materialization_withheld: true });
const SHAREABLE = /Save Shareable Report Package/;
const LOCAL_BOX = /Include known private values in this local rendered report/;
const text = (words: { lines: string[] } | null) => (words?.lines ?? []).join(" ");

describe("the export check's decision in words", () => {
  it("says nothing of a render the check did not withhold", () => {
    expect(renderWithheldWords(evidence({ blocked: false }), "local_private", DESKTOP)).toBeNull();
  });

  it("names the part of a shareable render that is not cleared for sharing, and the steps this page offers", () => {
    const words = renderWithheldWords(BLANKED_PUBLIC, "public_report", DESKTOP)!;
    expect(words.lines[0]).toContain("7 of the report's 10 values are not: they are this project's own data, or carry no label that clears them.");
    expect(words.lines[1]).toBe("To render a copy for your own review, tick “Include known private values in this local rendered report” and render again. That copy carries this project's values and is not for sharing.");
    expect(words.lines[2]).toMatch(SHAREABLE);
    expect(text(renderWithheldWords(evidence({ blocked: true, redacted_count: 10, materialization_withheld: true }), "public_report", DESKTOP)))
      .toContain("All 10 values of the report are not:");
    for (const line of words.lines) expect(line).not.toMatch(NO_CLAIM);
  });

  it("agrees in number with one value", () => {
    const one = text(renderWithheldWords(evidence({ blocked: true, decision_count: 1, redacted_count: 1, materialization_withheld: true }), "public_report", DESKTOP));
    expect(one).toContain("The report's one value is not: it is this project's own data, or carries no label that clears it.");
    expect(text(renderWithheldWords(evidence({ blocked: true, blocking_count: 1 }), "public_report", DESKTOP))).toContain("1 of the report's 10 values is of a kind");
  });

  // Review of #625, finding 1: a next step is named only where the page offers it.
  it("names Save Shareable Report Package… only where the page offers it (not for a numerically ineligible result)", () => {
    const words = text(renderWithheldWords(BLANKED_PUBLIC, "public_report", { ...DESKTOP, shareablePackage: false }));
    expect(words).not.toMatch(SHAREABLE);
    expect(words).toMatch(LOCAL_BOX);
  });

  it("names the local private render only where Render report can be asked for", () => {
    const words = text(renderWithheldWords(BLANKED_PUBLIC, "public_report", { ...DESKTOP, localPrivateRender: false }));
    expect(words).not.toMatch(LOCAL_BOX);
  });

  it("in the browser preview names no render or save, and says there is no renderer", () => {
    for (const summary of [BLANKED_PUBLIC, evidence({ blocked: true, blocking_count: 2 })]) {
      const words = text(renderWithheldWords(summary, "public_report", { renderer: false, localPrivateRender: true, shareablePackage: true }));
      expect(words).not.toMatch(SHAREABLE);
      expect(words).not.toMatch(LOCAL_BOX);
      expect(words).toContain("This browser preview has no report renderer");
    }
  });

  // Finding 4: a step says what the action does, never what its outcome will be.
  it("promises no outcome of the local private render", () => {
    expect(text(renderWithheldWords(BLANKED_PUBLIC, "public_report", DESKTOP))).not.toMatch(/shows every value|every value/);
  });

  it("does not offer the local private box for a local private render the check withheld", () => {
    const words = renderWithheldWords(evidence({ blocked: true, redacted_count: 1, materialization_withheld: true }), "local_private", DESKTOP)!;
    expect(words.lines).toEqual([
      "Not rendered: 1 of the report's 10 values would have to be blanked even in a local private copy (for example a file location on this computer), and a report is rendered whole or not at all. Nothing was rendered and nothing was sent to the renderer."
    ]);
  });

  it("says a value of a kind no report may carry stops the render, and offers no way around it", () => {
    const words = renderWithheldWords(evidence({ blocked: true, blocking_count: 2 }), "public_report", DESKTOP)!;
    expect(words.lines[0]).toMatch(/^Not rendered: 2 of the report's 10 values are of a kind no report may carry/);
    expect(text(words)).not.toMatch(SHAREABLE);
    expect(text(words)).not.toMatch(LOCAL_BOX);
  });

  // Findings 7 and 8: the check's sentence says what the check found, never that a package exists
  // (the save's outcome line says that), and states no count that does not apply.
  it("says what the package check found, without saying a package was written", () => {
    const kept = packageCheckWords(evidence({ blocked: false }));
    expect(kept).toBe("Export check for a local report package: it may carry all 10 values, which include this project's private values; such a package is not for sharing.");
    expect(kept).not.toMatch(/your local copy|holds|saved|written/);
    expect(packageCheckWords(evidence({ blocked: true, local_first: { reason_code: "LOCAL_PRIVATE_INTENT_REQUIRED", blocked: true } })))
      .toBe("Export check for a local report package: a package carries this project's own values, so it is saved only with “Include known private values in this local package” ticked. Nothing was saved.");
    expect(packageCheckWords(evidence({ blocked: true, redacted_count: 3, materialization_withheld: true })))
      .toBe("Export check for a local report package: 3 values would have had to be blanked, and a package is saved whole or not at all. Nothing was saved.");
    expect(packageCheckWords(evidence({ blocked: true, blocking_count: 1 }))).toBe("Export check for a local report package: 1 value in it is of a kind no package may carry. Nothing was saved.");
  });

  it("names a closed package route by its reason, with no count of blanked values", () => {
    const words = packageCheckWords(evidence({ blocked: true, local_first: { reason_code: "LOCAL_FIRST_ROUTE_UNKNOWN", blocked: true } }));
    expect(words).toBe("Export check for a local report package: this package route is closed here (LOCAL_FIRST_ROUTE_UNKNOWN); the check's counts are under Details. Nothing was saved.");
    expect(words).not.toMatch(/\d+ values? would/);
    expect(packageCheckWords(evidence({ blocked: true }))).not.toMatch(/0 values/);
  });

  // Finding 6: DEL-08-01 REQ-019 names the act "user release", "user-released" or "release your
  // project data", never "release" alone.
  it("names the user release only in the words DEL-08-01 REQ-019 fixes", () => {
    const words = [
      ...renderWithheldWords(BLANKED_PUBLIC, "public_report", DESKTOP)!.lines,
      packageCheckWords(evidence({ blocked: false })),
      packageCheckWords(evidence({ blocked: true, redacted_count: 1, materialization_withheld: true }))
    ].join(" ");
    const bare = words.replace(/user release|user-released|release your project data/g, "").match(/\breleas\w*/gi);
    expect(bare).toBeNull();
    expect(words).toContain("release your project data");
    expect(words).not.toMatch(/\b(issue|issued|approv\w*|accept\w*)\b/i);
  });

  // Finding 2: only the units a person sees in the report; codes, counts and flags are not units.
  it("states the units the report shows results in, a pascal value in megapascals, and nothing that is not a unit", () => {
    const words = unitBasisWords({
      storage_convention: "entered_units_preserved", quantity_display_policy: "invented", conversion_performed: true,
      model_units: { force: "N", length: "m", pressure: "Pa" },
      result_units: ["MPa", "N", "N*m", "Pa", "boolean", "count", "m", "mm", "mode_code", "rad", "record", "state_code", "unitless"]
    });
    expect(words).toBe("Units: the report shows results in MPa, N, N*m, m, mm, rad. A value stored in pascals is shown in megapascals.");
    expect(words).not.toMatch(/\bPa\b|boolean|count|code|record|unitless|entered/);
    expect(unitBasisWords({ storage_convention: "x", quantity_display_policy: "x", conversion_performed: false, model_units: {}, result_units: ["m"] }))
      .toBe("Units: the report shows results in m.");
  });
});

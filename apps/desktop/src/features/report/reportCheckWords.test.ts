import { describe, expect, it } from "vitest";
import type { ControlledRouteEvidence } from "./controlledRouteEvidence";
import { packageCheckWords, renderWithheldWords, unitBasisWords } from "./reportCheckWords";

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

describe("the export check's decision in words", () => {
  it("says nothing of a render the check did not withhold", () => {
    expect(renderWithheldWords(evidence({ blocked: false }), "local_private")).toBeNull();
  });

  it("names the part of a shareable render that is not cleared for sharing, and the two ways on", () => {
    const words = renderWithheldWords(evidence({ blocked: true, redacted_count: 7, materialization_withheld: true }), "public_report")!;
    expect(words.lines[0]).toContain("7 of the report's 10 values are not:");
    expect(words.lines[1]).toContain("tick “Include known private values in this local rendered report”");
    expect(words.lines[2]).toContain("Save Shareable Report Package…");
    expect(renderWithheldWords(evidence({ blocked: true, redacted_count: 10, materialization_withheld: true }), "public_report")!.lines[0])
      .toContain("All 10 values of the report are not:");
    for (const line of words.lines) expect(line).not.toMatch(NO_CLAIM);
  });

  it("does not offer the local private box for a local private render the check withheld", () => {
    const words = renderWithheldWords(evidence({ blocked: true, redacted_count: 1, materialization_withheld: true }), "local_private")!;
    expect(words.lines).toEqual([
      "Not rendered: 1 of the report's 10 values would have to be blanked even in a local private copy (for example a file location on this computer), and a report is rendered whole or not at all. Nothing was rendered and nothing was sent to the renderer."
    ]);
  });

  it("says a value of a kind no report may carry stops the render", () => {
    const words = renderWithheldWords(evidence({ blocked: true, blocking_count: 2 }), "public_report")!;
    expect(words.lines[0]).toMatch(/^Not rendered: 2 of the report's 10 values are of a kind no report may carry/);
  });

  it("says why a package was not saved, and what a kept package holds", () => {
    expect(packageCheckWords(evidence({ blocked: true, local_first: { reason_code: "LOCAL_PRIVATE_INTENT_REQUIRED", blocked: true } })))
      .toBe("Report package not saved: a report package carries this project's own values, so it is saved only with “Include known private values in this local package” ticked.");
    expect(packageCheckWords(evidence({ blocked: false })))
      .toBe("Report package: the export check kept all 10 values for your local copy. It holds this project's private values and is not for sharing.");
    expect(packageCheckWords(evidence({ blocked: true, redacted_count: 3, materialization_withheld: true })))
      .toBe("Report package not saved: 3 values would have been blanked, and a package is saved whole or not at all.");
  });

  it("states the unit basis, leaving out result kinds that are not units", () => {
    expect(unitBasisWords({
      storage_convention: "entered_units_preserved", quantity_display_policy: "invented", conversion_performed: true,
      model_units: { force: "N", length: "m" }, result_units: ["MPa", "N", "mode_code", "record", "unitless"]
    })).toBe("Units: the model's values are reported as entered (force N, length m); results in MPa, N; values stored in Pa are shown in MPa.");
  });
});

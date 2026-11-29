import { describe, expect, it } from "vitest";
import type { ControlledRouteEvidence } from "./controlledRouteEvidence";
import { controlReportRendererInput } from "./reportRedactionProjector";
import {
  checkReasonLines,
  checkReasonsOf,
  countWords,
  NO_CHECK_REASONS,
  packageCheckWords,
  packetSummaryWords,
  packetWithheldWords,
  renderWithheldWords,
  unitBasisWords,
  type CheckReasons,
  type ReportNextSteps
} from "./reportCheckWords";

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
const OWN = (n: number): CheckReasons => ({ counts: { PRIVATE_DATA_REDACTED: n } });
const BLANKED_PUBLIC = evidence({ blocked: true, redacted_count: 7, materialization_withheld: true });
const SHAREABLE = /Save Shareable Report Package/;
const LOCAL_BOX = /Include known private values in this local rendered report/;
const text = (words: { lines: string[] } | null) => (words?.lines ?? []).join(" ");

// Report inputs of one invented value each, decided by the real projector (DREP-IPC-003).
const PUBLIC = { privacy_classification: "invented_public_example", redistribution_status: "invented_non_engineering_example", review_status: "accepted" };
const inputs = {
  own: { report_title: { field_class: "report_title", value: "Invented", privacy_classification: "private_project_data", redistribution_status: "private_only", review_status: "accepted" } },
  unlabelled: { report_title: { field_class: "report_title", value: "Invented", privacy_classification: "unknown", redistribution_status: "unknown", review_status: "pending" } },
  fileLocation: { report_title: { field_class: "report_title", value: "Invented", ...PUBLIC, file_path: "/invented/place/model.json" } },
  protectedContent: { report_title: { field_class: "report_title", value: "Invented", privacy_classification: "protected_suspected", redistribution_status: "unknown", review_status: "pending" } },
  // The third-round reviewer's case: a material marked only as rejected.
  rejectedMaterial: { materials: [{ field_class: "material", value: "Invented steel", ...PUBLIC, review_status: "rejected" }] },
  // Names and values a project supplies, which may appear in a decision's path or value.
  projectNamed: {
    "ProjectNamedKey-MARKER": { field_class: "unit", value: "VALUE-MARKER", privacy_classification: "private_project_data", redistribution_status: "private_only", review_status: "accepted" },
    "__route_key__Reserved-MARKER": { field_class: "unit", value: "VALUE-MARKER-2", ...PUBLIC, file_path: "/PATH-MARKER/model.json" }
  }
};
function decided(input: unknown, local: boolean) {
  const controlled = controlReportRendererInput(input, local);
  return { evidence: { summary: controlled.summary, blocked: controlled.blocked } as ControlledRouteEvidence, reasons: checkReasonsOf(controlled) };
}

describe("the export check's decision in words", () => {
  it("says nothing of a render the check did not withhold", () => {
    expect(renderWithheldWords(evidence({ blocked: false }), "local_private", DESKTOP, NO_CHECK_REASONS)).toBeNull();
  });

  it("names the part of a shareable render that is not cleared for sharing, and the steps this page offers", () => {
    const words = renderWithheldWords(BLANKED_PUBLIC, "public_report", DESKTOP, OWN(7))!;
    expect(words.lines[0]).toContain("7 of the report's 10 values are not: they are this project's own data, or carry no label that clears them.");
    expect(words.lines[1]).toBe("To render a copy for your own review, tick “Include known private values in this local rendered report” and render again. That copy carries this project's values and is not for sharing.");
    expect(words.lines[2]).toMatch(SHAREABLE);
    for (const line of words.lines) expect(line).not.toMatch(NO_CLAIM);
  });

  // Review of #625, finding 1: a next step is named only where the page offers it and it can be used.
  it("names Save Shareable Report Package… only where it is shown and enabled", () => {
    const words = text(renderWithheldWords(BLANKED_PUBLIC, "public_report", { ...DESKTOP, shareablePackage: false }, OWN(7)));
    expect(words).not.toMatch(SHAREABLE);
    expect(words).toMatch(LOCAL_BOX);
  });

  it("names the local private render only where Render report can be asked for", () => {
    expect(text(renderWithheldWords(BLANKED_PUBLIC, "public_report", { ...DESKTOP, localPrivateRender: false }, OWN(7)))).not.toMatch(LOCAL_BOX);
  });

  it("in the browser preview names no render or save, and says there is no renderer", () => {
    const browser = { renderer: false, localPrivateRender: true, shareablePackage: true };
    for (const [summary, reasons] of [[BLANKED_PUBLIC, OWN(7)], [evidence({ blocked: true, blocking_count: 2 }), NO_CHECK_REASONS]] as const) {
      const words = text(renderWithheldWords(summary, "public_report", browser, reasons));
      expect(words).not.toMatch(SHAREABLE);
      expect(words).not.toMatch(LOCAL_BOX);
      expect(words).toContain("This browser preview has no report renderer");
    }
  });

  it("promises no outcome of the local private render", () => {
    expect(text(renderWithheldWords(BLANKED_PUBLIC, "public_report", DESKTOP, OWN(7)))).not.toMatch(/every value/);
  });

  // Review of #625 (second round): the cause comes from the reason the check gave, with the real projector.
  describe("from the reason the check gave", () => {
    it("own or unlabelled values: the local private render is the next step", () => {
      for (const input of [inputs.own, inputs.unlabelled]) {
        const { evidence: shown, reasons } = decided(input, false);
        expect(shown.blocked).toBe(true);
        const words = text(renderWithheldWords(shown, "public_report", DESKTOP, reasons));
        expect(words).toContain("The report's one value is not: it is this project's own data, or carries no label that clears it.");
        expect(words).toMatch(LOCAL_BOX);
      }
    });

    it("a file location: withheld from a local render as well, named as such, with no retry offered", () => {
      for (const local of [false, true]) {
        const { evidence: shown, reasons } = decided(inputs.fileLocation, local);
        expect(shown.blocked).toBe(true);
        expect(reasons.counts.CONCRETE_PATH_REDACTED).toBe(1);
        const words = renderWithheldWords(shown, local ? "local_private" : "public_report", DESKTOP, reasons)!;
        expect(words.lines[0]).toBe("Not rendered: the report's one value would be withheld from every report, a local private one included, and a report is rendered whole or not at all. The check's reason: a file location on this computer. Which reasons, and how many values each, is under Details. Nothing was rendered and nothing was sent to the renderer.");
        expect(text(words)).not.toMatch(LOCAL_BOX);
        expect(text(words)).not.toMatch(SHAREABLE);
        expect(text(words)).not.toMatch(/own data|no label/);
        expect(checkReasonLines(reasons)).toEqual(["A file location on this computer (CONCRETE_PATH_REDACTED): 1 value"]);
      }
    });

    it("a blocking finding: names the kind of value and offers no way around it", () => {
      const { evidence: shown, reasons } = decided(inputs.protectedContent, false);
      expect(shown.summary.blocking_count).toBe(1);
      const words = text(renderWithheldWords(shown, "public_report", DESKTOP, reasons));
      expect(words).toContain("Not rendered: the report's one value stops every report. The check's reason: content the check marks as suspected protected, rejected or quarantined.");
      expect(words).not.toMatch(SHAREABLE);
      expect(words).not.toMatch(LOCAL_BOX);
    });

    it("a reason these words do not know: says the check withheld the render, names no cause and no retry", () => {
      const reasons: CheckReasons = { counts: { USER_RELEASE_VALUE_UNBOUND: 2, PRIVATE_DATA_REDACTED: 3 }};
      const words = text(renderWithheldWords(evidence({ blocked: true, redacted_count: 5, materialization_withheld: true }), "public_report", DESKTOP, reasons));
      expect(words).toBe("Not rendered: the export check withheld this report. Its reasons are under Details. Nothing was rendered and nothing was sent to the renderer.");
      const blocking = text(renderWithheldWords(evidence({ blocked: true, blocking_count: 2 }), "public_report", DESKTOP, { counts: { EXPORT_INPUT_RESERVED_NAME: 2 }}));
      expect(blocking).toBe("Not rendered: 2 of the report's 10 values stop every report. Which reasons, and how many values each, is under Details. Nothing was rendered and nothing was sent to the renderer.");
    });
  });

  // Round three, item 2: one code covers suspected protection, rejection and quarantine, so the words
  // say what the code means and no more.
  it("says of a rejected material only what the check's code means", () => {
    const { evidence: shown, reasons } = decided(inputs.rejectedMaterial, false);
    expect(reasons.counts.PROTECTED_CONTENT_BLOCKED).toBe(1);
    const words = text(renderWithheldWords(shown, "public_report", DESKTOP, reasons));
    expect(words).toContain("The check's reason: content the check marks as suspected protected, rejected or quarantined.");
    expect(words).not.toMatch(/: protected content|is protected/);
    expect(checkReasonLines(reasons)).toEqual(["Content the check marks as suspected protected, rejected or quarantined (PROTECTED_CONTENT_BLOCKED): 1 value"]);
  });

  // Round three, item 1: Details lists each reason in words and its count, nothing taken from a
  // decision's path or value, which can carry names a project supplied.
  it("puts nothing from a decision's path or value on the page", () => {
    for (const local of [false, true]) {
      const controlled = controlReportRendererInput(inputs.projectNamed, local);
      expect(controlled.decisions.some((decision) => decision.path.includes("MARKER"))).toBe(true);
      const reasons = checkReasonsOf(controlled);
      const shown = [
        ...checkReasonLines(reasons),
        ...(renderWithheldWords({ summary: controlled.summary, blocked: controlled.blocked }, local ? "local_private" : "public_report", DESKTOP, reasons)?.lines ?? []),
        JSON.stringify(reasons)
      ].join(" ");
      expect(shown).not.toMatch(/MARKER|ProjectNamedKey|Reserved|model\.json|\$\./);
    }
  });

  // Findings 7 and 8: the check's sentence says what the check found, never that a package exists,
  // and states no count that does not apply.
  it("says what the package check found, without saying a package was written", () => {
    const kept = packageCheckWords(evidence({ blocked: false }));
    expect(kept).toBe("Export check for a local report package: it may carry 10 values. A local report package may hold this project's private values and is not for sharing.");
    expect(kept).not.toMatch(/your local copy|holds|saved|written/);
    expect(packageCheckWords(evidence({ blocked: true, local_first: { reason_code: "LOCAL_PRIVATE_INTENT_REQUIRED", blocked: true } })))
      .toBe("Export check for a local report package: a package carries this project's own values, so it is saved only with “Include known private values in this local package” ticked. Nothing was saved.");
  });

  it("names a closed package route by its reason, with no count of blanked values", () => {
    const words = packageCheckWords(evidence({ blocked: true, local_first: { reason_code: "LOCAL_FIRST_ROUTE_UNKNOWN", blocked: true } }));
    expect(words).toBe("Export check for a local report package: this package route is closed here (LOCAL_FIRST_ROUTE_UNKNOWN); the check's counts are under Details. Nothing was saved.");
    expect(packageCheckWords(evidence({ blocked: true }))).not.toMatch(/0 values|no values would/);
  });

  // Finding 8: every sentence that takes a count, at 0, 1 and 2.
  describe("counts agree at 0, 1 and 2", () => {
    it("the counting words", () => {
      expect([0, 1, 2].map((n) => countWords(n, "value"))).toEqual(["no values", "1 value", "2 values"]);
    });

    it("the withheld render", () => {
      const at = (n: number) => text(renderWithheldWords(evidence({ blocked: true, decision_count: 2, redacted_count: n, materialization_withheld: true }), "public_report", DESKTOP, OWN(n)));
      expect(at(1)).toContain("1 of the report's 2 values is not: it is this project's own data, or carries no label that clears it.");
      expect(at(2)).toContain("All 2 values of the report are not: they are this project's own data, or carry no label that clears them.");
      const one = text(renderWithheldWords(evidence({ blocked: true, decision_count: 1, redacted_count: 1, materialization_withheld: true }), "public_report", DESKTOP, OWN(1)));
      expect(one).toContain("The report's one value is not: it is");
      const blocking = (n: number) => text(renderWithheldWords(evidence({ blocked: true, decision_count: 2, blocking_count: n }), "public_report", DESKTOP, { counts: { PROTECTED_CONTENT_BLOCKED: n }}));
      expect(blocking(1)).toContain("1 of the report's 2 values stops every report. The check's reason: content the check marks as suspected protected, rejected or quarantined.");
      expect(blocking(2)).toContain("all 2 values of the report stop every report. The check's reason:");
      // Round three, item 4: a count and a reason in separate clauses agree for 1 and 2.
      const fileLocations = (n: number) => text(renderWithheldWords(evidence({ blocked: true, decision_count: 2, redacted_count: n, materialization_withheld: true }), "public_report", DESKTOP, { counts: { CONCRETE_PATH_REDACTED: n } }));
      expect(fileLocations(1)).toContain("1 of the report's 2 values would be withheld from every report, a local private one included, and a report is rendered whole or not at all. The check's reason: a file location on this computer.");
      expect(fileLocations(2)).toContain("all 2 values of the report would be withheld from every report, a local private one included, and a report is rendered whole or not at all. The check's reason: a file location on this computer.");
      expect(fileLocations(2)).not.toMatch(/values (is|are) a file location/);
      // No count of zero produces a withheld sentence: with nothing blanked it names no cause.
      expect(text(renderWithheldWords(evidence({ blocked: true, decision_count: 2, materialization_withheld: true }), "public_report", DESKTOP, NO_CHECK_REASONS)))
        .toBe("Not rendered: the export check withheld this report. Its reasons are under Details. Nothing was rendered and nothing was sent to the renderer.");
    });

    it("the package check", () => {
      const kept = (n: number) => packageCheckWords(evidence({ blocked: false, decision_count: n }));
      expect(kept(0)).toBe("Export check for a local report package: it may carry no values. A local report package may hold this project's private values and is not for sharing.");
      expect(kept(1)).toBe("Export check for a local report package: it may carry 1 value. A local report package may hold this project's private values and is not for sharing.");
      expect(kept(2)).toContain("it may carry 2 values.");
      expect(packageCheckWords(evidence({ blocked: true, blocking_count: 1 }))).toContain("1 value in it is of a kind no package may carry.");
      expect(packageCheckWords(evidence({ blocked: true, blocking_count: 2 }))).toContain("2 values in it are of a kind no package may carry.");
      expect(packageCheckWords(evidence({ blocked: true, redacted_count: 1, materialization_withheld: true }))).toContain("1 value would have had to be blanked");
      expect(packageCheckWords(evidence({ blocked: true, redacted_count: 2, materialization_withheld: true }))).toContain("2 values would have had to be blanked");
      expect(packageCheckWords(evidence({ blocked: true, materialization_withheld: true }))).toBe("Export check for a local report package: the check withheld the package; its counts are under Details. Nothing was saved.");
    });

    it("the Report packet", () => {
      expect(packetSummaryWords(0, 0, 0)).toBe("Packet: no result references and no diagnostics; no private values.");
      expect(packetSummaryWords(1, 1, 1)).toBe("Packet: 1 result reference and 1 diagnostic; 1 private or unlabelled value blanked.");
      expect(packetSummaryWords(2, 2, 2)).toBe("Packet: 2 result references and 2 diagnostics; 2 private or unlabelled values blanked.");
      expect(packetWithheldWords(1, true)).toContain("1 of its values is this project's own data or carries no label that clears it for sharing");
      expect(packetWithheldWords(2, false)).toContain("2 of its values are this project's own data or carry no label that clears them for sharing");
    });

    it("the reasons under Details", () => {
      expect(checkReasonLines({ counts: { PRIVATE_DATA_REDACTED: 1, CONCRETE_PATH_REDACTED: 2 } }))
        .toEqual(["This project's own data, withheld from a shareable report (PRIVATE_DATA_REDACTED): 1 value", "A file location on this computer (CONCRETE_PATH_REDACTED): 2 values"]);
      expect(checkReasonLines({ counts: { EXPORT_INPUT_RESERVED_NAME: 0 } })).toEqual(["EXPORT_INPUT_RESERVED_NAME: no values"]);
    });
  });

  it("names the user release only in the words DEL-08-01 REQ-019 fixes", () => {
    const words = [
      ...renderWithheldWords(BLANKED_PUBLIC, "public_report", DESKTOP, OWN(7))!.lines,
      packageCheckWords(evidence({ blocked: false })),
      packageCheckWords(evidence({ blocked: true, redacted_count: 1, materialization_withheld: true }))
    ].join(" ");
    const bare = words.replace(/user release|user-released|release your project data/g, "").match(/\breleas\w*/gi);
    expect(bare).toBeNull();
    expect(words).toContain("release your project data");
    expect(words).not.toMatch(/\b(issue|issued|approv\w*|accept\w*)\b/i);
  });

  // Review of #625, finding 2 (second round): the units line names the units of the result's rows,
  // never a unit the report itself will show, so it is true whatever Report sections choose.
  it("states the units of the result's rows, a pascal value in megapascals, nothing that is not a unit, and no claim about the report's own units", () => {
    const whole = unitBasisWords({
      storage_convention: "entered_units_preserved", quantity_display_policy: "invented", conversion_performed: true,
      model_units: { force: "N", length: "m", pressure: "Pa" },
      result_units: ["MPa", "N", "N*m", "Pa", "boolean", "count", "m", "mm", "mode_code", "rad", "record", "state_code", "unitless"]
    });
    expect(whole).toBe("Units: each result row is shown in its own unit; this result's rows use MPa, N, N*m, m, mm, rad (a value stored in pascals is shown in megapascals). The report shows the rows chosen under Report sections.");
    expect(whole).not.toMatch(/\bPa\b|boolean|count|code|record|unitless|entered|the report shows results in/);
    // The same words hold under the default, one section, or a section whose rows are all one unit:
    // they speak of the result's rows and leave which rows the report carries to Report sections.
    const oneUnit = unitBasisWords({ storage_convention: "x", quantity_display_policy: "x", conversion_performed: false, model_units: {}, result_units: ["mm"] });
    expect(oneUnit).toBe("Units: each result row is shown in its own unit; this result's rows use mm. The report shows the rows chosen under Report sections.");
    expect(unitBasisWords({ storage_convention: "x", quantity_display_policy: "x", conversion_performed: false, model_units: {}, result_units: ["count"] }))
      .toBe("Units: this result's rows carry no unit of measure.");
  });
});

/** What the Review stage's report controls tell a person about the export check's decision
 * (DEL-08-01; the check itself is DEL-12-02's `redactionExportControls.ts`). These functions
 * read the decision's counts and flags and say it in words; they decide nothing. The check's
 * own key=value line stays beside them, under a closed Details. */
import type { ControlledRouteEvidence } from "./controlledRouteEvidence";
import type { ReportExportContext, UnitDisplaySummary } from "./renderableReportInput";

export const LOCAL_PRIVATE_RENDER_CHOICE = "Include known private values in this local rendered report";
export const LOCAL_PRIVATE_PACKAGE_CHOICE = "Include known private values in this local package";

/** While a render is prepared and checked, before any answer. */
export const RENDERING_WORDS =
  "Rendering the report. The export check reads every value of the report before anything is rendered; on a large model this takes a minute or more.";

function valuesWord(count: number): string {
  return `${count} ${count === 1 ? "value" : "values"}`;
}

/** "All 420 of its 420 values" reads badly; "all 420 of its values" does not. */
function partOf(part: number, whole: number): string {
  return part === whole ? `All ${valuesWord(whole)} of the report` : `${part} of the report's ${valuesWord(whole)}`;
}

function lowerFirst(text: string): string {
  return text.charAt(0).toLowerCase() + text.slice(1);
}

/**
 * What the window says when the export check withheld a render, or null when it did not.
 * `lines[0]` says what was withheld and why; the rest say what the person can do.
 */
export function renderWithheldWords(evidence: ControlledRouteEvidence, context: ReportExportContext): { lines: string[] } | null {
  if (!evidence.blocked) return null;
  const summary = evidence.summary;
  const blanked = summary.redacted_count + summary.omitted_count;
  const total = summary.decision_count;
  const notSent = "Nothing was rendered and nothing was sent to the renderer.";
  if (summary.local_first?.blocked) {
    return { lines: [`Not rendered: this report cannot be made in the ${context === "local_private" ? "local private" : "shareable"} form from here (${summary.local_first.reason_code}). ${notSent}`] };
  }
  if (summary.blocking_count > 0) {
    return {
      lines: [
        `Not rendered: ${lowerFirst(partOf(summary.blocking_count, total))} are of a kind no report may carry, such as protected content, a secret or a claim of professional acceptance. ${notSent}`,
        "The export check's counts are under Details."
      ]
    };
  }
  if (summary.materialization_withheld && context === "public_report") {
    return {
      lines: [
        `Not rendered: without the box ticked, Render report makes a report you could share, and a shared report may carry only values marked as cleared for sharing. ${partOf(blanked, total)} are not: they are this project's own data, or carry no label that clears them. A report is rendered whole or not at all, never with values blanked out. ${notSent}`,
        `To read the report yourself, tick “${LOCAL_PRIVATE_RENDER_CHOICE}” and render again. That copy shows every value and is for your own review, not for sharing.`,
        "To give a report to someone else, use Save Shareable Report Package…, where you release this project's data for that one package; it says there whether it can."
      ]
    };
  }
  if (summary.materialization_withheld) {
    return {
      lines: [
        `Not rendered: ${lowerFirst(partOf(blanked, total))} would have to be blanked even in a local private copy (for example a file location on this computer), and a report is rendered whole or not at all. ${notSent}`
      ]
    };
  }
  return { lines: [`Not rendered: the export check withheld this report. ${notSent}`] };
}

/** What the window says of the local report package's export check, after a save was asked for. */
export function packageCheckWords(evidence: ControlledRouteEvidence): string {
  const summary = evidence.summary;
  if (!evidence.blocked) {
    return `Report package: the export check kept all ${valuesWord(summary.decision_count)} for your local copy. It holds this project's private values and is not for sharing.`;
  }
  if (summary.local_first?.reason_code === "LOCAL_PRIVATE_INTENT_REQUIRED") {
    return `Report package not saved: a report package carries this project's own values, so it is saved only with “${LOCAL_PRIVATE_PACKAGE_CHOICE}” ticked.`;
  }
  if (summary.blocking_count > 0) {
    return `Report package not saved: ${valuesWord(summary.blocking_count)} in it are of a kind no package may carry.`;
  }
  return `Report package not saved: ${valuesWord(summary.redacted_count + summary.omitted_count)} would have been blanked, and a package is saved whole or not at all.`;
}

/** Result "units" that name a kind of value, not a unit; the full list stays under Details. */
const NOT_UNITS = new Set(["mode_code", "record", "unitless"]);

/** The unit basis of the report in words. */
export function unitBasisWords(summary: UnitDisplaySummary): string {
  const model = Object.entries(summary.model_units).map(([dimension, unit]) => `${dimension} ${unit}`).join(", ");
  const results = summary.result_units.filter((unit) => !NOT_UNITS.has(unit));
  return [
    `Units: the model's values are reported as entered${model ? ` (${model})` : ""}`,
    results.length > 0 ? `; results in ${results.join(", ")}` : "",
    summary.conversion_performed ? "; values stored in Pa are shown in MPa." : "."
  ].join("");
}

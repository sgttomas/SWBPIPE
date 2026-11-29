/** What the Review stage's report controls tell a person about the export check's decision
 * (DEL-08-01; the check itself is DEL-12-02's `redactionExportControls.ts`). These functions
 * read the decision's counts and flags and say it in words; they decide nothing. The check's
 * own key=value line stays beside them, under a closed Details.
 *
 * A sentence that names a next step names only a step the page offers in that state: the
 * caller passes what the page offers (`ReportNextSteps`), worked out from the same facts that
 * show or enable those controls. A next step says what the action does, never what its outcome
 * will be: the export check decides that again when the person acts. */
import type { ControlledRouteEvidence } from "./controlledRouteEvidence";
import type { ReportExportContext, UnitDisplaySummary } from "./renderableReportInput";

export const LOCAL_PRIVATE_RENDER_CHOICE = "Include known private values in this local rendered report";
export const LOCAL_PRIVATE_PACKAGE_CHOICE = "Include known private values in this local package";

/** While a render is prepared and checked, before any answer. */
export const RENDERING_WORDS =
  "Rendering the report. The export check reads every value of the report before anything is rendered; on a large model this takes a minute or more.";

/** The steps the page offers beside a withheld render, as the page itself decides them. */
export type ReportNextSteps = {
  /** A report renderer is present (the desktop application, not the browser preview). */
  renderer: boolean;
  /** The local private render can be asked for: the box and an enabled Render report. */
  localPrivateRender: boolean;
  /** Save Shareable Report Package… is shown and enabled. */
  shareablePackage: boolean;
};

function valuesWord(count: number): string {
  return `${count} ${count === 1 ? "value" : "values"}`;
}

/** The part of the report's values a sentence is about, with the verb that agrees with it:
 * "all 420 values of the report are", "the report's one value is", "7 of the report's 10 values are". */
function partOf(part: number, whole: number): { phrase: string; are: string } {
  if (part === whole) {
    return whole === 1 ? { phrase: "the report's one value", are: "is" } : { phrase: `all ${whole} values of the report`, are: "are" };
  }
  return { phrase: `${part} of the report's ${valuesWord(whole)}`, are: part === 1 ? "is" : "are" };
}

function upperFirst(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/**
 * What the window says when the export check withheld a render, or null when it did not.
 * `lines[0]` says what was withheld and why; the rest say what the person can do here.
 */
export function renderWithheldWords(
  evidence: ControlledRouteEvidence,
  context: ReportExportContext,
  offers: ReportNextSteps
): { lines: string[] } | null {
  if (!evidence.blocked) return null;
  const summary = evidence.summary;
  const blanked = summary.redacted_count + summary.omitted_count;
  const total = summary.decision_count;
  const notSent = "Nothing was rendered and nothing was sent to the renderer.";
  const noRenderer = offers.renderer ? [] : ["This browser preview has no report renderer: reports are rendered and saved in the desktop application."];
  if (summary.local_first?.blocked) {
    return { lines: [`Not rendered: this report cannot be made in the ${context === "local_private" ? "local private" : "shareable"} form from here (${summary.local_first.reason_code}). ${notSent}`, ...noRenderer] };
  }
  if (summary.blocking_count > 0) {
    const part = partOf(summary.blocking_count, total);
    return {
      lines: [
        `Not rendered: ${part.phrase} ${part.are} of a kind no report may carry, such as protected content, a secret or a claim of professional acceptance. ${notSent}`,
        "The export check's counts are under Details.",
        ...noRenderer
      ]
    };
  }
  if (summary.materialization_withheld && context === "public_report") {
    const part = partOf(blanked, total);
    const steps: string[] = [];
    if (offers.renderer && offers.localPrivateRender) {
      steps.push(`To render a copy for your own review, tick “${LOCAL_PRIVATE_RENDER_CHOICE}” and render again. That copy carries this project's values and is not for sharing.`);
    }
    if (offers.renderer && offers.shareablePackage) {
      steps.push("To give a report to someone else, use Save Shareable Report Package…: there you can release your project data for that one report package (a user release), and it says whether this result can be.");
    }
    return {
      lines: [
        `Not rendered: without the box ticked, Render report makes a report you could share, and a shared report may carry only values marked as cleared for sharing. ${upperFirst(part.phrase)} ${part.are} not: ${part.are === "is" ? "it is this project's own data, or carries" : "they are this project's own data, or carry"} no label that clears ${part.are === "is" ? "it" : "them"}. A report is rendered whole or not at all, never with values blanked out. ${notSent}`,
        ...steps,
        ...noRenderer
      ]
    };
  }
  if (summary.materialization_withheld) {
    const part = partOf(blanked, total);
    return {
      lines: [
        `Not rendered: ${part.phrase} would have to be blanked even in a local private copy (for example a file location on this computer), and a report is rendered whole or not at all. ${notSent}`,
        ...noRenderer
      ]
    };
  }
  return { lines: [`Not rendered: the export check withheld this report. ${notSent}`, ...noRenderer] };
}

/**
 * What the window says of the local report package's export check, after a save was asked for.
 * It says what the check found for a package, never that a package exists: the check runs before
 * the save chooser opens, so a cancelled or unavailable save follows a passing check, and the
 * save's own outcome line says whether a package was written.
 */
export function packageCheckWords(evidence: ControlledRouteEvidence): string {
  const summary = evidence.summary;
  const head = "Export check for a local report package:";
  if (!evidence.blocked) {
    return `${head} it may carry all ${valuesWord(summary.decision_count)}, which include this project's private values; such a package is not for sharing.`;
  }
  const notSaved = "Nothing was saved.";
  if (summary.local_first?.reason_code === "LOCAL_PRIVATE_INTENT_REQUIRED") {
    return `${head} a package carries this project's own values, so it is saved only with “${LOCAL_PRIVATE_PACKAGE_CHOICE}” ticked. ${notSaved}`;
  }
  if (summary.local_first?.blocked) {
    return `${head} this package route is closed here (${summary.local_first.reason_code}); the check's counts are under Details. ${notSaved}`;
  }
  if (summary.blocking_count > 0) {
    return `${head} ${valuesWord(summary.blocking_count)} in it ${summary.blocking_count === 1 ? "is" : "are"} of a kind no package may carry. ${notSaved}`;
  }
  const blanked = summary.redacted_count + summary.omitted_count;
  if (blanked > 0) {
    return `${head} ${valuesWord(blanked)} would have had to be blanked, and a package is saved whole or not at all. ${notSaved}`;
  }
  return `${head} the check withheld the package; its counts are under Details. ${notSaved}`;
}

/** Result "units" that name a kind of value (a code, a count, a flag), not a unit of measure. */
const NOT_UNITS = new Set(["boolean", "count", "record", "unitless"]);
function isUnitOfMeasure(unit: string): boolean {
  return !NOT_UNITS.has(unit) && !unit.includes("_");
}

/**
 * The units the report shows its results in (DEL-08-01 Design `report-package-current-results.md`
 * §2.3 item 5: a value stored in pascals is shown in megapascals; every other unit as stored).
 * Only what a person sees in the report; the stored basis stays under Details.
 */
export function unitBasisWords(summary: UnitDisplaySummary): string {
  const shown = [...new Set(summary.result_units.filter(isUnitOfMeasure).map((unit) => (unit === "Pa" ? "MPa" : unit)))];
  const results = shown.length > 0 ? `Units: the report shows results in ${shown.join(", ")}.` : "Units: the report's results carry no unit of measure.";
  return summary.conversion_performed ? `${results} A value stored in pascals is shown in megapascals.` : results;
}

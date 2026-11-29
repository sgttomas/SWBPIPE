/** What the Review stage's report controls tell a person about the export check's decision
 * (DEL-08-01; the check itself is DEL-12-02's `redactionExportControls.ts`). These functions
 * read what the check reports (its counts, flags and the reason code of each decision) and say it
 * in words; they decide nothing. The check's own key=value line stays beside them, under a closed
 * Details.
 *
 * A sentence that names a next step names only a step the page offers and can carry out in that
 * state: the caller passes what the page offers (`ReportNextSteps`), worked out from the same facts
 * that show or enable those controls. A next step says what the action does, never what its outcome
 * will be: the export check decides that again when the person acts. A cause is named only from
 * the reason the check gave; a reason these words do not know is not guessed at. */
import type { ControlledRouteExport, RedactionReasonCode } from "../redaction-controls/redactionExportControls";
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

/** What the check reported for each value it did not pass whole: the count of decisions by reason
 * code, read once from the decisions as the render is prepared. Only the check's own codes are kept:
 * nothing from a decision's path or value, which can carry names the project supplied. */
export type CheckReasons = Readonly<{
  counts: Readonly<Partial<Record<RedactionReasonCode, number>>>;
}>;

export const NO_CHECK_REASONS: CheckReasons = { counts: {} };

/** Reads the reason code of every decision that did not pass a value whole (it changes nothing). */
export function checkReasonsOf(controlled: Pick<ControlledRouteExport, "decisions">): CheckReasons {
  const counts: Partial<Record<RedactionReasonCode, number>> = {};
  for (const decision of controlled.decisions) {
    if (decision.action === "include" || decision.action === "warning_only") continue;
    counts[decision.reason_code] = (counts[decision.reason_code] ?? 0) + 1;
  }
  return { counts };
}

/** Values that are the project's own data or carry no label clearing them for sharing: withheld
 * from a shareable report, carried by a local private one rendered with the person's intent. */
const OWN_OR_UNLABELLED: ReadonlySet<string> = new Set([
  "PRIVATE_DATA_REDACTED", "REDISTRIBUTION_STATUS_UNKNOWN", "MISSING_METADATA_REDACTED", "UNKNOWN_PROVENANCE_WARNING"
]);
/** Reasons for which the check withholds a value from every report, a local private one included. */
const WITHHELD_EVERYWHERE: ReadonlySet<string> = new Set(["CONCRETE_PATH_REDACTED"]);
/** Reasons for which the check stops every report. */
const BLOCKING: ReadonlySet<string> = new Set([
  "PROTECTED_CONTENT_BLOCKED", "PROFESSIONAL_BOUNDARY_BLOCKED", "SECRET_MATERIAL_BLOCKED", "CLOUD_OR_NETWORK_REFERENCE_BLOCKED",
  "DIRECT_SQL_ACCESS_BLOCKED", "STORAGE_BYPASS_BLOCKED", "PAYLOAD_METADATA_ONLY_REQUIRED"
]);
/** What each reason code means, in the check's own terms and no more. One code covers several
 * dispositions where the check does: PROTECTED_CONTENT_BLOCKED is given for suspected protection,
 * rejection and quarantine alike. */
const REASON_WORDS: Readonly<Record<string, string>> = {
  PRIVATE_DATA_REDACTED: "this project's own data, withheld from a shareable report",
  REDISTRIBUTION_STATUS_UNKNOWN: "no label saying whether it may be shared",
  MISSING_METADATA_REDACTED: "no privacy or source label",
  UNKNOWN_PROVENANCE_WARNING: "no privacy label the check can act on",
  CONCRETE_PATH_REDACTED: "a file location on this computer",
  PROTECTED_CONTENT_BLOCKED: "content the check marks as suspected protected, rejected or quarantined",
  PROFESSIONAL_BOUNDARY_BLOCKED: "a claim of professional acceptance",
  SECRET_MATERIAL_BLOCKED: "secret material",
  CLOUD_OR_NETWORK_REFERENCE_BLOCKED: "a cloud or network reference",
  DIRECT_SQL_ACCESS_BLOCKED: "direct SQL access",
  STORAGE_BYPASS_BLOCKED: "a storage bypass",
  PAYLOAD_METADATA_ONLY_REQUIRED: "a payload where only metadata may go"
};

/** "1 value", "2 values", "no values". */
export function countWords(count: number, singular: string, plural = `${singular}s`): string {
  return count === 0 ? `no ${plural}` : `${count} ${count === 1 ? singular : plural}`;
}

/** The verb that agrees with a count. */
function be(count: number): string {
  return count === 1 ? "is" : "are";
}

/** "the report's one value", "all 420 values of the report", "7 of the report's 10 values". */
function partOf(part: number, whole: number): string {
  if (part === whole) return whole === 1 ? "the report's one value" : `all ${whole} values of the report`;
  return `${part} of the report's ${countWords(whole, "value")}`;
}

function upperFirst(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

function sum(counts: CheckReasons["counts"], keep: (reason: string) => boolean): number {
  return Object.entries(counts).reduce((total, [reason, count]) => total + (keep(reason) ? count ?? 0 : 0), 0);
}

/** The meaning of each reason in `counts` that `keep` selects, in the check's own terms. */
function reasonWordsOf(counts: CheckReasons["counts"], keep: ReadonlySet<string>): string[] {
  return Object.keys(counts).filter((reason) => keep.has(reason)).map((reason) => REASON_WORDS[reason]);
}

/**
 * What the window says when the export check withheld a render, or null when it did not.
 * `lines[0]` says what was withheld and why, from the reasons the check gave; the rest say what the
 * person can do here. A reason the words do not know names no cause and sends no one to a retry.
 */
export function renderWithheldWords(
  evidence: ControlledRouteEvidence,
  context: ReportExportContext,
  offers: ReportNextSteps,
  reasons: CheckReasons
): { lines: string[] } | null {
  if (!evidence.blocked) return null;
  const summary = evidence.summary;
  const total = summary.decision_count;
  const notSent = "Nothing was rendered and nothing was sent to the renderer.";
  const toDetails = "Which reasons, and how many values each, is under Details.";
  const noRenderer = offers.renderer ? [] : ["This browser preview has no report renderer: reports are rendered and saved in the desktop application."];
  const withheld = (why: string) => ({ lines: [`Not rendered: ${why} ${notSent}`, ...noRenderer] });

  if (summary.local_first?.blocked) {
    return withheld(`this report cannot be made in the ${context === "local_private" ? "local private" : "shareable"} form from here (${summary.local_first.reason_code}). The check's counts are under Details.`);
  }
  const counts = reasons.counts;
  const known = (reason: string) => OWN_OR_UNLABELLED.has(reason) || WITHHELD_EVERYWHERE.has(reason) || BLOCKING.has(reason);
  const unknown = sum(counts, (reason) => !known(reason));
  // The count and the reason are separate clauses, so the sentence agrees in number whatever the
  // reason's own wording.
  if (summary.blocking_count > 0) {
    const kinds = reasonWordsOf(counts, BLOCKING);
    const why = unknown === 0 && kinds.length > 0 ? ` The check's reason: ${kinds.join("; ")}.` : "";
    return withheld(`${partOf(summary.blocking_count, total)} ${summary.blocking_count === 1 ? "stops" : "stop"} every report.${why} ${toDetails}`);
  }
  const everywhere = sum(counts, (reason) => WITHHELD_EVERYWHERE.has(reason));
  if (everywhere > 0) {
    const kinds = reasonWordsOf(counts, WITHHELD_EVERYWHERE).join("; ");
    return withheld(`${partOf(everywhere, total)} would be withheld from every report, a local private one included, and a report is rendered whole or not at all. The check's reason: ${kinds}. ${toDetails}`);
  }
  const own = sum(counts, (reason) => OWN_OR_UNLABELLED.has(reason));
  if (unknown > 0 || own === 0 || context !== "public_report" || !summary.materialization_withheld) {
    return withheld(`the export check withheld this report. Its reasons are under Details.`);
  }
  const steps: string[] = [];
  if (offers.renderer && offers.localPrivateRender) {
    steps.push(`To render a copy for your own review, tick “${LOCAL_PRIVATE_RENDER_CHOICE}” and render again. That copy carries this project's values and is not for sharing.`);
  }
  if (offers.renderer && offers.shareablePackage) {
    steps.push("To give a report to someone else, use Save Shareable Report Package…: there you can release your project data for that one report package (a user release), and it says whether this result can be.");
  }
  return {
    lines: [
      `Not rendered: without the box ticked, Render report makes a report you could share, and a shared report may carry only values marked as cleared for sharing. ${upperFirst(partOf(own, total))} ${be(own)} not: ${own === 1 ? "it is this project's own data, or carries" : "they are this project's own data, or carry"} no label that clears ${own === 1 ? "it" : "them"}. A report is rendered whole or not at all, never with values blanked out. ${notSent}`,
      ...steps,
      ...noRenderer
    ]
  };
}

/** The reasons as Details lists them: each reason in words, its code and its count; nothing else. */
export function checkReasonLines(reasons: CheckReasons): string[] {
  return Object.entries(reasons.counts).map(([reason, count]) =>
    `${REASON_WORDS[reason] ? `${upperFirst(REASON_WORDS[reason])} (${reason})` : reason}: ${countWords(count ?? 0, "value")}`);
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
    return `${head} it may carry ${countWords(summary.decision_count, "value")}. A local report package may hold this project's private values and is not for sharing.`;
  }
  const notSaved = "Nothing was saved.";
  if (summary.local_first?.reason_code === "LOCAL_PRIVATE_INTENT_REQUIRED") {
    return `${head} a package carries this project's own values, so it is saved only with “${LOCAL_PRIVATE_PACKAGE_CHOICE}” ticked. ${notSaved}`;
  }
  if (summary.local_first?.blocked) {
    return `${head} this package route is closed here (${summary.local_first.reason_code}); the check's counts are under Details. ${notSaved}`;
  }
  if (summary.blocking_count > 0) {
    return `${head} ${countWords(summary.blocking_count, "value")} in it ${be(summary.blocking_count)} of a kind no package may carry. ${notSaved}`;
  }
  const blanked = summary.redacted_count + summary.omitted_count;
  if (blanked > 0) {
    return `${head} ${countWords(blanked, "value")} would have had to be blanked, and a package is saved whole or not at all; the check's counts are under Details. ${notSaved}`;
  }
  return `${head} the check withheld the package; its counts are under Details. ${notSaved}`;
}

/** The Report packet's one-line summary: what it holds, and whether values were blanked in it. */
export function packetSummaryWords(refs: number, diagnostics: number, blanked: number): string {
  const references = refs === 0 ? "no result references" : `${refs} result ${refs === 1 ? "reference" : "references"}`;
  return `Packet: ${references} and ${countWords(diagnostics, "diagnostic")}; ${
    blanked > 0 ? `${countWords(blanked, "private or unlabelled value")} blanked` : "no private values"
  }.`;
}

/** Why the packet's details are not listed, and what the person can do there. The packet's JSON is
 * offered only where this result's output gate admits it (`LoadReferenceOutputGate`). */
export function packetWithheldWords(blanked: number, jsonOffered: boolean): string {
  const which = blanked === 1 ? "1 of its values is this project's own data or carries no label that clears it" : `${blanked} of its values are this project's own data or carry no label that clears them`;
  return [
    `The packet's details are not listed here: ${which} for sharing, and this column shows only what could be shared.`,
    jsonOffered
      ? "Local JSON above saves the packet with those values blanked."
      : "This result's packet cannot be saved from the desktop; the notice above says why."
  ].join(" ");
}

/** Result "units" that name a kind of value (a code, a count, a flag), not a unit of measure. */
const NOT_UNITS = new Set(["boolean", "count", "record", "unitless"]);
function isUnitOfMeasure(unit: string): boolean {
  return !NOT_UNITS.has(unit) && !unit.includes("_");
}

/**
 * The units of this result's rows as the report shows them (DEL-08-01 Design
 * `report-package-current-results.md` §2.3 item 5: a value stored in pascals is shown in
 * megapascals; every other unit as stored). It names the units of the whole result, not of the
 * report, which shows only the rows chosen under Report sections, so it is true under every
 * composition. The stored basis stays under Details.
 */
export function unitBasisWords(summary: UnitDisplaySummary): string {
  const shown = [...new Set(summary.result_units.filter(isUnitOfMeasure).map((unit) => (unit === "Pa" ? "MPa" : unit)))];
  if (shown.length === 0) return "Units: this result's rows carry no unit of measure.";
  const pascals = summary.conversion_performed ? " (a value stored in pascals is shown in megapascals)" : "";
  return `Units: each result row is shown in its own unit; this result's rows use ${shown.join(", ")}${pascals}. The report shows the rows chosen under Report sections.`;
}

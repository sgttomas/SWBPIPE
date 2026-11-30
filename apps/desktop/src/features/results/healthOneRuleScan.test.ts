// DEL-07-05 REQ-023: one rule states a case's state (`numericalHealth.ts` `statedCase`; its native twin
// `result_summary_tables.rs` `summary_standing`). This scan holds that no other source compares a case's
// state with checks passed, or turns a raw state into words, outside the places named below, each with
// the reason it may: the parsers, the text module, the one function and its words, and what Agent 0
// left outside the rule (the report's lines and package, the pressure-source panel, the viewport's
// withheld reason). Comments are not read. A new place fails the test, and so does a named place that
// no longer has a match, or whose count of matching lines is not the pinned one (the list is kept
// exact). The state is matched in any quoting, and a call of the raw accessors and word-makers
// (checksPassedText, caseState, rowHealthState, leadStateText, numericalHealthLead,
// numericalHealthCountText, numericalHealthCountHeadline; natively row_health_state and state_text) is a
// match. What stays unseen: the count does not name the lines, so a bypass that replaces an allowed line
// with another in an allowed file is not seen; nor is a state compared through a name the patterns do
// not list (a variable holding the token, or another accessor). The before-and-after and the given
// documents' rows hold those.
import { readdirSync, readFileSync } from "node:fs";
import { relative, resolve } from "node:path";
import { describe, expect, it } from "vitest";

const DESKTOP = resolve(__dirname, "../../..");
/** A case's state compared with checks passed, or a state turned into words. */
const TS_PATTERNS = [
  // The state in any quoting: double, single or a template literal.
  /["'`]checks_passed["'`]/u,
  /\bNUMERICAL_HEALTH_STATE_TEXT\b/u, /\bSTATED_HEALTH_STATE_TEXT\b/u, /\bnumericalHealthHeadline\s*\(/u, /\breportLineText\s*\(/u, /solver checks found no problem/u,
  // A call of the raw accessors and word-makers, which state a case's state without the one rule.
  /\b(?:checksPassedText|caseState|rowHealthState|leadStateText|numericalHealthLead|numericalHealthCountText|numericalHealthCountHeadline)\s*\(/u
];
const RS_PATTERNS = [/"checks_passed"/u, /solver checks found no problem/u, /\b(?:row_health_state|state_text)\s*\(/u];

/** Every place allowed, with the number of its matching lines (pinned: one more raw comparison or
 * raw state turned into words in an allowed file fails the scan, and must be allowed here by count,
 * with its reason) and its reason. */
const ALLOWED: Readonly<Record<string, readonly [number, string]>> = {
  "src/types.ts": [1, "the result document's own vocabulary (a type)"],
  "src/features/results/numericalHealthText.ts": [15, "the text module: every state's words"],
  "src/features/results/numericalHealth.ts": [22, "the parser of the projection, the one rule (`statedCase`), and the viewport's own rule (REQ-016)"],
  "src/features/results/ResultsPanel.tsx": [1, "the results line: `numericalHealthLead` given `gatedState`, the one rule's worst stated state"],
  "src/features/results/NativeResultsPanel.tsx": [1, "the results line: `numericalHealthLead` given `gatedState`, the one rule's worst stated state"],
  "src/features/results/integrityStatus.ts": [9, "the parser of a document's status token and the results line's ranking of stated states"],
  "src/features/results/summaryStanding.ts": [5, "the summaries' and row cells' words for the one rule's stated case, and the names of the state in their lines"],
  "src/features/results/supportLoadSummary.ts": [4, "the withheld reason of the viewport's and stress table's own rule (REQ-016), which never states a pass"],
  "src/features/results/PhysicsSourceEvidencePanel.tsx": [4, "the pressure-source panel's \"Ordinary case attempt\", left outside the rule by Agent 0 (c)"],
  "src/features/report/ReportPanel.tsx": [1, "the report preview's lines, left outside the rule by Agent 0 (a): DEL-08-01's format"],
  "src/features/report/renderableReportInput.ts": [1, "the rendered report's lines, left outside the rule by Agent 0 (a): DEL-08-01's format"],
  "src/features/report/reportPackageRequest.ts": [1, "the report package's refusal ground, left outside the rule by Agent 0 (a)"],
  "src-tauri/src/result_summary_tables.rs": [13, "the native twin of the one rule and its words"],
  "src-tauri/src/lib.rs": [2, "test modules only (every match follows the file's first #[cfg(test)])"]
};

function files(dir: string, extensions: readonly string[]): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = resolve(dir, entry.name);
    if (entry.isDirectory()) { if (!["node_modules", "test-support", "test", "target", "gen"].includes(entry.name)) out.push(...files(path, extensions)); continue; }
    if (!extensions.some((ext) => entry.name.endsWith(ext))) continue;
    if (/\.test\.[tj]sx?$|_tests?\.rs$|\/tests\.rs$/u.test(path)) continue;
    out.push(path);
  }
  return out;
}
/** The source without its comments (line and block), strings kept. */
function code(text: string): string {
  return text.replace(/\/\*[\s\S]*?\*\//gu, (m) => m.replace(/[^\n]/gu, " ")).replace(/(^|[^:"'`\\])\/\/.*$/gmu, "$1");
}
function scan(root: string, extensions: readonly string[], patterns: readonly RegExp[]): Map<string, number[]> {
  const found = new Map<string, number[]>();
  for (const path of files(resolve(DESKTOP, root), extensions)) {
    const lines = code(readFileSync(path, "utf8")).split("\n");
    const hits = lines.flatMap((line, index) => (patterns.some((p) => p.test(line)) ? [index + 1] : []));
    if (hits.length > 0) found.set(relative(DESKTOP, path), hits);
  }
  return found;
}

describe("REQ-023: no surface states a case's state but through the one rule", () => {
  const found = new Map([...scan("src", [".ts", ".tsx"], TS_PATTERNS), ...scan("src-tauri/src", [".rs"], RS_PATTERNS)]);

  it("finds a case's state compared with checks passed, or turned into words, only where it is allowed, in every place it is allowed, and as many times as it is allowed", () => {
    const outside = [...found.keys()].filter((path) => !(path in ALLOWED)).map((path) => `${path}: lines ${found.get(path)!.join(", ")}`);
    expect(outside).toEqual([]);
    expect(Object.keys(ALLOWED).filter((path) => !found.has(path))).toEqual([]);
    const counted = Object.keys(ALLOWED).filter((path) => found.get(path)?.length !== ALLOWED[path][0]).map((path) => `${path}: ${found.get(path)?.length ?? 0} matching lines (${found.get(path)?.join(", ")}), ${ALLOWED[path][0]} allowed`);
    expect(counted).toEqual([]);
  });

  it("finds lib.rs's matches only in its test modules", () => {
    const lines = readFileSync(resolve(DESKTOP, "src-tauri/src/lib.rs"), "utf8").split("\n");
    const firstTest = lines.findIndex((line) => line.trim() === "#[cfg(test)]") + 1;
    expect(firstTest).toBeGreaterThan(0);
    expect(found.get("src-tauri/src/lib.rs")!.every((line) => line > firstTest)).toBe(true);
  });
});

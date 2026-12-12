import { randomBytes } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";

/** A fresh nonce for one run's plan; the driver hands it back in its report. */
export function newNonce() {
  return randomBytes(16).toString("hex");
}

/** The report at `file`: { report } when it parses, { report: null, problem } otherwise. */
export function readReport(file) {
  if (!existsSync(file)) return { report: null, problem: "no report" };
  try {
    const report = JSON.parse(readFileSync(file, "utf8"));
    if (report === null || typeof report !== "object" || Array.isArray(report)) return { report: null, problem: "the report is not a JSON object" };
    return { report, problem: null };
  } catch (error) {
    return { report: null, problem: `the report does not parse (${error.message})` };
  }
}

/**
 * The named failures of one launch; empty when it passed. An orderly launch must end with status 0 and no
 * signal; a launch the runner ends by force must end on exactly the runner's SIGKILL. Either way no process of
 * the private copy may remain, and the report must be this launch's: its nonce, the checked head, the launch's
 * number, and a completed run of the plan.
 */
export function launchFailures({ ending, status, signal, timedOut, census, report, problem = null, nonce, head, launch }) {
  const failures = [];
  if (timedOut) failures.push("LAUNCH-TIMED-OUT: the window was killed at the runner's time limit");
  if (ending === "kill") {
    if (signal !== "SIGKILL" || status !== null) failures.push(`LAUNCH-NOT-KILLED: expected the runner's SIGKILL, saw status ${status ?? "none"} and signal ${signal ?? "none"}`);
  } else if (ending === "quit") {
    if (signal !== null && signal !== undefined) failures.push(`LAUNCH-SIGNALLED: the window ended on ${signal}`);
    if (status !== 0) failures.push(`LAUNCH-EXIT-NOT-ZERO: the window ended with status ${status ?? "none"}`);
  } else {
    failures.push(`LAUNCH-ENDING-UNKNOWN: ${JSON.stringify(ending ?? null)}`);
  }
  if (census?.resolved !== true) failures.push(`LAUNCH-CENSUS-UNRESOLVED: ${census?.reason ?? "no census"}`);
  if (report === null || report === undefined) failures.push(`LAUNCH-NO-REPORT: ${problem ?? "no report"}`);
  else if (typeof nonce !== "string" || nonce.length === 0) failures.push("LAUNCH-NO-NONCE: the runner gave this launch no nonce");
  else if (report.nonce !== nonce) failures.push(`LAUNCH-REPORT-NOT-THIS-RUN: the report's nonce ${JSON.stringify(report.nonce ?? null)} is not this launch's`);
  else if (report.head !== head) failures.push(`LAUNCH-REPORT-OTHER-REVISION: the report names ${JSON.stringify(report.head ?? null)}, not the checked head`);
  else if (report.launch !== launch) failures.push(`LAUNCH-REPORT-OTHER-LAUNCH: the report names launch ${JSON.stringify(report.launch ?? null)}, not ${launch}`);
  else if (report.completed !== true) failures.push(`LAUNCH-PLAN-INCOMPLETE: ${report.error ?? report.steps?.find((step) => step.error)?.error ?? "the driver did not complete the plan"}`);
  return failures;
}

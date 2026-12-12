import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { launchFailures, newNonce, readReport, recordedCensusFailures, recordedOutcome, windowLaunchFailures } from "./launch-outcome.mjs";

const HEAD = "a".repeat(40);
const nonce = "f".repeat(32);
const report = { nonce, head: HEAD, launch: 2, completed: true, steps: [] };
const counted = { resolved: true };
const quit = { ending: "quit", status: 0, signal: null, timedOut: false, census: counted, report, nonce, head: HEAD, launch: 2 };

test("an orderly launch passes only with status 0, no signal and a completed report of this launch", () => {
  assert.deepEqual(windowLaunchFailures(quit), []);
  assert.match(windowLaunchFailures({ ...quit, status: 1 }).join(), /LAUNCH-EXIT-NOT-ZERO/);
  assert.match(windowLaunchFailures({ ...quit, status: null, signal: "SIGKILL" }).join(), /LAUNCH-SIGNALLED/);
  assert.match(windowLaunchFailures({ ...quit, timedOut: true }).join(), /LAUNCH-TIMED-OUT/);
});

test("a forced ending passes only on the runner's SIGKILL", () => {
  const kill = { ...quit, ending: "kill", status: null, signal: "SIGKILL" };
  assert.deepEqual(windowLaunchFailures(kill), []);
  assert.match(windowLaunchFailures({ ...kill, status: 0, signal: null }).join(), /LAUNCH-NOT-KILLED/);
  assert.match(windowLaunchFailures({ ...kill, signal: "SIGTERM" }).join(), /LAUNCH-NOT-KILLED/);
  assert.match(windowLaunchFailures({ ...quit, ending: "crash" }).join(), /LAUNCH-ENDING-UNKNOWN/);
});

test("a removed, replayed, other-revision, other-launch or incomplete result fails", () => {
  assert.match(windowLaunchFailures({ ...quit, report: null, problem: "no report" }).join(), /LAUNCH-NO-REPORT/);
  assert.match(windowLaunchFailures({ ...quit, report: { ...report, nonce: newNonce() } }).join(), /LAUNCH-REPORT-NOT-THIS-RUN/);
  assert.match(windowLaunchFailures({ ...quit, report: { ...report, head: "b".repeat(40) } }).join(), /LAUNCH-REPORT-OTHER-REVISION/);
  assert.match(windowLaunchFailures({ ...quit, report: { ...report, launch: 1 } }).join(), /LAUNCH-REPORT-OTHER-LAUNCH/);
  assert.match(windowLaunchFailures({ ...quit, report: { ...report, completed: false, error: "label missing" } }).join(), /LAUNCH-PLAN-INCOMPLETE: label missing/);
  assert.match(windowLaunchFailures({ ...quit, nonce: "" }).join(), /LAUNCH-NO-NONCE/);
});

test("a process left running fails the launch", () => {
  assert.match(windowLaunchFailures({ ...quit, census: { resolved: false, reason: "process 7 still ran" } }).join(), /LAUNCH-CENSUS-UNRESOLVED: process 7/);
  assert.match(windowLaunchFailures({ ...quit, census: undefined }).join(), /LAUNCH-CENSUS-UNRESOLVED: no census/);
});

test("a report is read only when it is a JSON object", () => {
  const folder = mkdtempSync(path.join(tmpdir(), "real-window-outcome-"));
  try {
    const file = path.join(folder, "report.json");
    assert.equal(readReport(file).problem, "no report");
    writeFileSync(file, "[1]");
    assert.equal(readReport(file).problem, "the report is not a JSON object");
    writeFileSync(file, "{");
    assert.match(readReport(file).problem, /does not parse/);
    writeFileSync(file, JSON.stringify(report));
    assert.deepEqual(readReport(file).report, report);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("each nonce is new", () => {
  assert.notEqual(newNonce(), newNonce());
  assert.match(newNonce(), /^[0-9a-f]{32}$/);
});

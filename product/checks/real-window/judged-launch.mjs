import { spawn } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { awaitNoProcesses, buildLaunchEnv, refusedLaunchEnv } from "./launch-env.mjs";
import { readReport, windowLaunchFailures } from "./launch-outcome.mjs";
import { marksCheck, marksRefuse } from "./marks-check.mjs";

const STDERR_LIMIT = 64 * 1024;
const CONFIGURATION = new URL("../../app/tauri.conf.json", import.meta.url);

/** The product window opens at the least size the product supports. Its own configuration is the only place that says so. */
export function sizeFailures(plan, report) {
  if (plan.window !== "product" || !report) return [];
  const [{ minWidth, minHeight }] = JSON.parse(readFileSync(CONFIGURATION, "utf8")).app.windows;
  const [width, height] = report.size ?? [];
  return width === minWidth && height === minHeight ? []
    : [`LAUNCH-WINDOW-SIZE: expected ${minWidth} by ${minHeight}, found ${width ?? "none"} by ${height ?? "none"}`];
}

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * One judged launch of the private copy `app`: refused when another agent's marks are present, the report path
 * already exists or the environment is unsafe; otherwise started with the driver and plan, ended by the window
 * itself or, for a plan whose ending is "kill", by the runner's SIGKILL once this launch's report is on disk;
 * then counted until no process of the copy remains and judged by `windowLaunchFailures`.
 */
export async function judgedLaunch({ app, home, tmpdir, driver, plan, reportPath, limitMs = 90000, censusMs = 15000,
  marks = marksCheck, start = spawn, census }) {
  const refusal = (reason) => ({ pid: null, status: null, signal: null, timedOut: false, report: null, stderr: "", failures: [reason] });
  const found = marks();
  if (marksRefuse(found)) return refusal(`LAUNCH-REFUSED-MARKS: ${JSON.stringify(found)}`);
  if (existsSync(reportPath)) return refusal(`LAUNCH-REFUSED-STALE-REPORT: ${reportPath} exists before the launch`);
  const env = buildLaunchEnv({
    parent: process.env, home, tmpdir,
    runner: { SWBPIPE_NATIVE_SMOKE_DRIVER: driver, SWBPIPE_NATIVE_SMOKE_PLAN: JSON.stringify(plan), SWBPIPE_NATIVE_SMOKE_REPORT: reportPath },
  });
  const refused = refusedLaunchEnv(env);
  if (refused.length) return refusal(refused.join("; "));

  const child = start(app, [], { env, stdio: ["ignore", "ignore", "pipe"] });
  let stderr = "";
  child.stderr?.on("data", (chunk) => { if (stderr.length < STDERR_LIMIT) stderr += chunk; });
  const ended = new Promise((resolve) => {
    child.on("exit", (status, signal) => resolve({ status, signal }));
    child.on("error", (error) => resolve({ status: null, signal: null, error }));
  });
  let timedOut = false;
  const timer = setTimeout(() => { timedOut = true; child.kill("SIGKILL"); }, limitMs);
  if (plan.ending === "kill") {
    let running = true;
    ended.then(() => { running = false; });
    while (running && !timedOut && readReport(reportPath).report?.nonce !== plan.nonce) await pause(50);
    if (running && !timedOut) child.kill("SIGKILL");
  }
  const outcome = await ended;
  clearTimeout(timer);
  const counted = await awaitNoProcesses(app, { boundMs: censusMs, ...(census ? { census } : {}) });
  const { report, problem } = readReport(reportPath);
  // Why: A wrong size can fail the first step it hides. The size then has to be the failure that is read.
  const failures = outcome.error ? [`LAUNCH-NOT-STARTED: ${outcome.error.message}`] : [...sizeFailures(plan, report), ...windowLaunchFailures({
    ending: plan.ending, status: outcome.status, signal: outcome.signal, timedOut, census: counted,
    report, problem, nonce: plan.nonce, head: plan.head, launch: plan.launch,
  })];
  return { pid: child.pid ?? null, status: outcome.status, signal: outcome.signal, timedOut, report, stderr, failures };
}

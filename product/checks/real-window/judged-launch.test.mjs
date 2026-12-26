import { test } from "node:test";
import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { judgedLaunch } from "./judged-launch.mjs";

const HEAD = "c".repeat(40);
const clear = () => ({ check_failures: [], sky_computer_use_service_launchd: false, sky_computer_use_service_process: false,
  codex_app_server_stdio: false, app_v4_candidate_bundle: false });
const empty = () => ({ ok: true, pids: [] });

function standIn(behave) {
  return (app, args, options) => {
    const child = new EventEmitter();
    child.pid = 4242;
    child.stderr = new EventEmitter();
    child.killed = null;
    child.kill = (signal) => {
      child.killed = signal;
      setImmediate(() => child.emit("exit", null, signal));
    };
    setImmediate(() => behave(child, options.env));
    return child;
  };
}

const writeReport = (env, extra = {}) => {
  const plan = JSON.parse(env.SWBPIPE_NATIVE_SMOKE_PLAN);
  writeFileSync(env.SWBPIPE_NATIVE_SMOKE_REPORT, JSON.stringify({ nonce: plan.nonce, head: plan.head, launch: plan.launch, completed: true, steps: [], ...extra }));
};

async function launch(t, plan, behave, more = {}) {
  const folder = mkdtempSync(path.join(tmpdir(), "real-window-launch-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const home = path.join(folder, "home");
  return judgedLaunch({ app: "/invented/app", home, tmpdir: path.join(home, "tmp"), driver: "/invented/driver.js",
    plan: { nonce: "1".repeat(32), head: HEAD, launch: 1, ending: "quit", steps: [], ...plan },
    reportPath: path.join(folder, "report.json"), marks: clear, census: empty, start: standIn(behave), limitMs: 2000, censusMs: 100, ...more });
}

test("an orderly launch that reports and exits 0 passes", async (t) => {
  const outcome = await launch(t, {}, (child, env) => { writeReport(env); child.emit("exit", 0, null); });
  assert.deepEqual(outcome.failures, []);
  assert.equal(outcome.pid, 4242);
});

test("a product window of any size but the least supported fails, and says so before a step it hides", async (t) => {
  const [{ minWidth, minHeight, width, height }] = JSON.parse(readFileSync(new URL("../../app/tauri.conf.json", import.meta.url))).app.windows;
  const open = (extra, plan = { window: "product" }) => launch(t, plan, (child, env) => { writeReport(env, extra); child.emit("exit", 0, null); });
  assert.deepEqual((await open({ size: [minWidth, minHeight] })).failures, []);
  const wrong = `LAUNCH-WINDOW-SIZE: expected ${minWidth} by ${minHeight}, found`;
  for (const size of [[width, height], [minWidth, minHeight - 1], [minHeight, minWidth], undefined]) {
    const [width, height] = size ?? ["none", "none"];
    assert.deepEqual((await open({ size })).failures, [`${wrong} ${width} by ${height}`]);
  }
  const hidden = await open({ size: [1024, 642], completed: false, error: "covered or off screen" });
  assert.deepEqual(hidden.failures, [`${wrong} 1024 by 642`, "LAUNCH-PLAN-INCOMPLETE: covered or off screen"]);
  assert.deepEqual((await open({}, { window: "purpose-built" })).failures, []);
});

test("the window is given only its home and the runner's variables", async (t) => {
  let given;
  await launch(t, {}, (child, env) => { given = env; writeReport(env); child.emit("exit", 0, null); });
  assert.deepEqual(Object.keys(given).sort(), ["CFFIXED_USER_HOME", "HOME", "SWBPIPE_NATIVE_SMOKE_DRIVER", "SWBPIPE_NATIVE_SMOKE_PLAN",
    "SWBPIPE_NATIVE_SMOKE_REPORT", "SWBPIPE_NATIVE_SMOKE_STRICT_CHOOSER", "TMPDIR"]);
});

test("a launch is refused, and nothing started, when another agent's marks are present", async (t) => {
  let started = false;
  const outcome = await launch(t, {}, () => { started = true; }, { marks: () => ({ ...clear(), codex_app_server_stdio: true }) });
  assert.match(outcome.failures.join(), /LAUNCH-REFUSED-MARKS/);
  assert.equal(started, false);
});

test("a report present before the launch is refused as stale", async (t) => {
  const folder = mkdtempSync(path.join(tmpdir(), "real-window-stale-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const reportPath = path.join(folder, "report.json");
  writeFileSync(reportPath, "{}");
  const outcome = await launch(t, {}, () => assert.fail("started"), { reportPath });
  assert.match(outcome.failures.join(), /LAUNCH-REFUSED-STALE-REPORT/);
});

test("an exit without a report, or with another launch's report, fails", async (t) => {
  assert.match((await launch(t, {}, (child) => child.emit("exit", 0, null))).failures.join(), /LAUNCH-NO-REPORT/);
  const replayed = await launch(t, {}, (child, env) => { writeReport(env, { nonce: "2".repeat(32) }); child.emit("exit", 0, null); });
  assert.match(replayed.failures.join(), /LAUNCH-REPORT-NOT-THIS-RUN/);
});

test("a window that never ends is killed at the limit and fails", async (t) => {
  const outcome = await launch(t, {}, () => {}, { limitMs: 50 });
  assert.match(outcome.failures.join(), /LAUNCH-TIMED-OUT/);
});

test("a process left after the launch fails it", async (t) => {
  const outcome = await launch(t, {}, (child, env) => { writeReport(env); child.emit("exit", 0, null); },
    { census: () => ({ ok: true, pids: [77] }) });
  assert.match(outcome.failures.join(), /LAUNCH-CENSUS-UNRESOLVED: process 77/);
});

test("a launch with an unsafe environment is refused and nothing started", async (t) => {
  let started = false;
  const outcome = await launch(t, {}, () => { started = true; }, { home: "relative-home", tmpdir: "relative-home/tmp" });
  assert.match(outcome.failures.join(), /LAUNCH-ENV-REFUSED: HOME is not an absolute path/);
  assert.equal(started, false);
});

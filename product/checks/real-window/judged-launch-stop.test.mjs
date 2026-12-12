import { test } from "node:test";
import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { judgedLaunch } from "./judged-launch.mjs";

const clear = () => ({ check_failures: [], sky_computer_use_service_launchd: false, sky_computer_use_service_process: false,
  codex_app_server_stdio: false, app_v4_candidate_bundle: false });

function standIn(behave) {
  const record = { killed: [] };
  const start = (app, args, options) => {
    const child = new EventEmitter();
    child.pid = 5151;
    child.stderr = new EventEmitter();
    child.kill = (signal) => {
      record.killed.push(signal);
      setImmediate(() => child.emit("exit", null, signal));
    };
    setImmediate(() => behave(child, options.env));
    return child;
  };
  return { start, record };
}

function report(env) {
  const plan = JSON.parse(env.SWBPIPE_NATIVE_SMOKE_PLAN);
  writeFileSync(env.SWBPIPE_NATIVE_SMOKE_REPORT, JSON.stringify({ nonce: plan.nonce, head: plan.head, launch: plan.launch, completed: true, steps: [] }));
}

async function stop(t, behave) {
  const folder = mkdtempSync(path.join(tmpdir(), "real-window-stop-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const { start, record } = standIn(behave);
  const outcome = await judgedLaunch({ app: "/invented/app", home: path.join(folder, "h"), tmpdir: path.join(folder, "h", "tmp"),
    driver: "/invented/driver.js", plan: { nonce: "9".repeat(32), head: "d".repeat(40), launch: 3, ending: "kill", steps: [] },
    reportPath: path.join(folder, "report.json"), marks: clear, census: () => ({ ok: true, pids: [] }), start, limitMs: 2000, censusMs: 100 });
  return { outcome, record };
}

test("the runner kills the window with SIGKILL only once this launch's report is on disk", async (t) => {
  const { outcome, record } = await stop(t, (child, env) => setTimeout(() => report(env), 30));
  assert.deepEqual(record.killed, ["SIGKILL"]);
  assert.equal(outcome.signal, "SIGKILL");
  assert.deepEqual(outcome.failures, []);
});

test("a window that ends by itself where it should have been killed fails", async (t) => {
  const { outcome, record } = await stop(t, (child, env) => { report(env); child.emit("exit", 0, null); });
  assert.deepEqual(record.killed, []);
  assert.match(outcome.failures.join(), /LAUNCH-NOT-KILLED/);
});

test("a window killed before it reports fails for want of its report", async (t) => {
  const { outcome } = await stop(t, (child) => child.emit("exit", null, "SIGKILL"));
  assert.match(outcome.failures.join(), /LAUNCH-NO-REPORT/);
});

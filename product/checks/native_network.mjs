import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, realpathSync } from "node:fs";
import { prepareTrial } from "./native_trial.mjs";
import { marksCheck, marksRefuse } from "./real-window/marks-check.mjs";
import { awaitNoProcesses, buildLaunchEnv, refusedLaunchEnv } from "./real-window/launch-env.mjs";
import { newNonce, readReport, windowLaunchFailures } from "./real-window/launch-outcome.mjs";

async function webRequest() {
  await new Promise(resolve => setTimeout(resolve, 2500));
  const response = await fetch("https://example.com/", {
    method: "HEAD", credentials: "omit", mode: "no-cors", referrerPolicy: "no-referrer", cache: "no-store",
  });
  return response.type;
}

const [action, ...args] = process.argv.slice(2);
if (action === "prepare") {
  const [path, folder, label, role] = args;
  assert.equal(marksRefuse(marksCheck()), false);
  assert.match(label, /^swb[a-f0-9]{10}$/);
  const binary = realpathSync(path);
  const head = createHash("sha256").update(readFileSync(binary)).digest("hex");
  const solve = JSON.parse(readFileSync(new URL("../app/tests/fixtures/native-session.json", import.meta.url), "utf8"));
  const plan = { nonce: newNonce(), head, launch: 1, ending: "quit", background_session: true,
    observeNetwork: true, solve, discard: true };
  const trial = prepareTrial(binary, realpathSync(folder), label, plan, role === "web" ? webRequest : undefined);
  const env = buildLaunchEnv({
    parent: {}, home: trial.home, tmpdir: trial.tmpdir,
    runner: { SWBPIPE_NATIVE_SMOKE_PLAN: JSON.stringify(plan),
      SWBPIPE_NATIVE_SMOKE_REPORT: trial.reportPath, SWBPIPE_NATIVE_SMOKE_DRIVER: trial.driver },
  });
  assert.deepEqual(refusedLaunchEnv(env), []);
  process.stdout.write(JSON.stringify({ app: trial.app, env }));
} else {
  assert.equal(action, "judge");
  const { app, env } = JSON.parse(readFileSync(0, "utf8"));
  const { report, problem } = readReport(env.SWBPIPE_NATIVE_SMOKE_REPORT);
  const plan = JSON.parse(env.SWBPIPE_NATIVE_SMOKE_PLAN);
  const census = await awaitNoProcesses(app, { boundMs: 15000 });
  const [status] = args;
  const failures = windowLaunchFailures({ ...plan, status: Number(status), signal: null, timedOut: false,
    census, report, problem });
  assert.deepEqual(failures, []);
  assert.equal(report.openingRevision, 1);
  assert.equal(report.revision, 4);
  assert.equal(report.closingRevision, report.revision);
  assert.ok(Number.isInteger(report.worker) && report.worker > 0);
  process.stdout.write(JSON.stringify(report));
}

import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { awaitNoProcesses, buildLaunchEnv, censusOf, createThrowawayHome, readRunMarker, refusedLaunchEnv, refusedPerfLaunchEnv, refusedPlanPaths,
  refusedSmokeWindows, RUNNER_KEYS, smokeWindows, STRICT_CHOOSER_ENV } from "./launch-env.mjs";

const runner = Object.fromEntries(RUNNER_KEYS.filter((key) => key !== STRICT_CHOOSER_ENV).map((key) => [key, `/invented/${key}`]));

test("the home is new, holding only its temporary and downloads folders", () => {
  const root = mkdtempSync(path.join(tmpdir(), "real-window-env-"));
  try {
    const { home, tmpdir: inside } = createThrowawayHome(root);
    assert.match(path.basename(home), /^swbpipe-native-smoke-home-/);
    assert.deepEqual(readdirSync(home).sort(), ["Downloads", "tmp"]);
    assert.equal(inside, path.join(home, "tmp"));
    assert.throws(() => createThrowawayHome(root, { mkdtemp: () => { const used = path.join(root, "used"); mkdirSync(path.join(used, "x"), { recursive: true }); return used; } }), /HOME-NOT-EMPTY/);
    assert.throws(() => createThrowawayHome(path.join(root, "absent")), /does not exist/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("the window gets nothing from the parent but the home and the runner's own variables", () => {
  const env = buildLaunchEnv({ parent: { PATH: "/bin", OPENAI_API_KEY: "inert", HOME: "/elsewhere" }, home: "/h", tmpdir: "/h/tmp", runner });
  assert.deepEqual(Object.keys(env).sort(), ["CFFIXED_USER_HOME", "HOME", "TMPDIR", ...RUNNER_KEYS].sort());
  assert.equal(env[STRICT_CHOOSER_ENV], "1");
  assert.equal(env.HOME, "/h");
  assert.deepEqual(refusedLaunchEnv(env), []);
});

test("an unsafe environment is refused by name", () => {
  const env = buildLaunchEnv({ parent: {}, home: "/h", tmpdir: "/h/tmp", runner });
  assert.match(refusedLaunchEnv({ ...env, ANTHROPIC_API_KEY: "inert" }).join(), /outside the allowlist.*ANTHROPIC_API_KEY/);
  assert.match(refusedLaunchEnv({ ...env, HOME: "relative" }).join(), /HOME is not an absolute path/);
  assert.match(refusedLaunchEnv({ ...env, CFFIXED_USER_HOME: "/other" }).join(), /HOME and CFFIXED_USER_HOME differ/);
  assert.match(refusedLaunchEnv({ ...env, TMPDIR: "/tmp" }).join(), /TMPDIR is not inside HOME/);
});

test("the census reads lsof's process list and fails closed when it cannot be taken", () => {
  const answer = (result) => () => result;
  const options = { platform: "darwin", lsof: "/usr/sbin/lsof", self: 1 };
  assert.deepEqual(censusOf("/app", { ...options, run: answer({ status: 0, stdout: "p1\np42\n", stderr: "" }) }), { ok: true, pids: [42] });
  assert.deepEqual(censusOf("/app", { ...options, run: answer({ status: 1, stdout: "", stderr: "" }) }), { ok: true, pids: [] });
  assert.equal(censusOf("/app", { ...options, run: answer({ status: 1, stdout: "", stderr: "lsof: status error" }) }).ok, false);
  assert.equal(censusOf("/app", { ...options, run: answer({ error: { code: "ENOENT" } }) }).ok, false);
  assert.equal(censusOf("/app", { ...options, lsof: undefined }).ok, false);
});

test("the wait ends only on an empty census, never on one that could not be taken", async () => {
  const counts = [[7], [7], []];
  const census = () => ({ ok: true, pids: counts.shift() });
  assert.deepEqual(await awaitNoProcesses("/app", { boundMs: 1000, pollMs: 1, census, sleep: async () => {} }), { resolved: true });
  const stuck = await awaitNoProcesses("/app", { boundMs: 0, census: () => ({ ok: true, pids: [9] }), sleep: async () => {} });
  assert.match(stuck.reason, /process 9 still ran/);
  const blind = await awaitNoProcesses("/app", { boundMs: 1000, census: () => ({ ok: false, reason: "lsof was not found" }) });
  assert.match(blind.reason, /could not be taken: lsof was not found/);
});

test("the helpers kept for the performance runner still judge as they did", (t) => {
  const root = mkdtempSync(path.join(tmpdir(), "real-window-perf-helpers-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  assert.deepEqual(refusedSmokeWindows(smokeWindows([{ title: "w" }])), []);
  assert.match(refusedSmokeWindows([{ title: "w" }]).join(), /WEBVIEW-STORE-REFUSED/);
  assert.match(refusedSmokeWindows([]).join(), /declares no window/);
  assert.deepEqual(refusedPlanPaths({ answer: path.join(root, "inside") }, root), []);
  assert.match(refusedPlanPaths({ answer: "/elsewhere/file" }, root).join(), /\/elsewhere\/file/);
  const env = buildLaunchEnv({ parent: {}, home: root, tmpdir: path.join(root, "tmp"), runner });
  assert.match(refusedPerfLaunchEnv(env, { inject: null, readerDiagnostics: false }).join(), /PLAN/);
  assert.equal(readRunMarker(path.join(root, "absent-marker")), null);
});

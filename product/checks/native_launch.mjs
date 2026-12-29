import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { prepareTrial } from "./native_trial.mjs";
import { judgedLaunch } from "./real-window/judged-launch.mjs";
import { newNonce } from "./real-window/launch-outcome.mjs";

const binary = realpathSync(process.argv[2]);
const mode = process.argv[3];
assert.ok(["native-smoke", "engine", "default"].includes(mode));
const program = readFileSync(binary);
const symbols = execFileSync("nm", ["-j", binary], { maxBuffer: 128 * 1024 * 1024 });
if (mode === "default") {
  for (const marker of ["SWBPIPE_NATIVE_SMOKE_", "native_smoke", "take_chosen_path", "scripted_choice", "native_smoke_question", "native_smoke_press_quit"]) {
    assert.ok(!program.includes(marker) && !symbols.includes(marker), "Test hook in default binary: " + marker);
  }
  process.exit(0);
}
assert.ok(!program.includes("native_smoke_assistant"), "Retired assistant connection in the test application");
for (const marker of ["SWBPIPE_NATIVE_SMOKE_DRIVER", "native_smoke_tool", "native_smoke_finish", "native_smoke_supplied", "native_smoke_question", "native_smoke_press_quit"]) {
  assert.ok(program.includes(marker), "Test hook missing: " + marker);
}
const operations = realpathSync(new URL("../crates/operations/declarations", import.meta.url));
const files = readdirSync(operations);
const definitions = files.map(file => JSON.parse(readFileSync(join(operations, file), "utf8")));
const [node] = definitions.filter(row => row.effect.action === "create" && row.effect.record === "node");
assert.ok(node);
const head = createHash("sha256").update(program).digest("hex");
const fixture = JSON.parse(readFileSync(new URL("../app/tests/fixtures/native-session.json", import.meta.url), "utf8"));
const engine = mode === "engine";
const LOST = "Quitting will discard unsaved model changes.";
const ways = ["menu", "key", "dock", "logout", "restart", "shutdown"];
const launches = engine ? [
  { ending: "quit", edit: true, discard: true },
  { ending: "quit", solve: fixture, discard: true },
  { ending: "quit", history: fixture, discard: true },
] : [
  { ending: "quit" },
  { ending: "quit", action: "quit" },
  { ending: "kill", edit: true, discard: false, ways },
  ...ways.slice(0, 4).flatMap(quit => [{ ending: "quit", quit }, { ending: "quit", edit: true, discard: true, quit }]),
  { ending: "quit", action: "window" },
  { ending: "quit", edit: true, discard: true },
  { ending: "quit", edit: true, discard: true, action: "window" },
  { ending: "quit", solve: fixture, discard: true },
];
for (const [index, scenario] of launches.entries()) {
  const base = mkdtempSync(join(realpathSync(tmpdir()), "native-start-"));
  try {
    const plan = { nonce: newNonce(), head, launch: index + 1, node, engine, background_session: true, ...scenario };
    const trial = prepareTrial(binary, base, "session-check", plan);
    const result = await judgedLaunch({ ...trial, limitMs: 30000 });
    assert.deepEqual(result.failures, [], JSON.stringify(result));
    assert.equal(result.report.title, "SWBPIPE");
    const asked = [...result.stderr.matchAll(/asked before closing: (.*)/g)].map(match => match[1]);
    if (plan.ways) {
      assert.deepEqual(result.report.asked, Object.fromEntries(ways.map(way => [way, LOST])));
      assert.deepEqual(asked, Array(2 * ways.length).fill(LOST));
    } else if (plan.quit) assert.deepEqual(asked, plan.edit ? [LOST] : [], plan.quit);
    if (engine) assert.ok(Number.isSafeInteger(result.report.engineTurns) && result.report.engineTurns >= 4);
    else assert.equal(result.report.engineTurns, 0);
    if (plan.solve || plan.history) {
      assert.ok(Number.isInteger(result.report.worker) && result.report.worker > 0);
      assert.notEqual(result.report.worker, result.pid);
      assert.equal(result.report.revision, plan.history ? 8 : 4);
    }
    assert.equal(result.report.node, scenario.edit ? node.example.target : undefined);
  } finally {
    rmSync(base, { recursive: true, force: true });
  }
}

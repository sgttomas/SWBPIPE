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
// Why: The short cantilever can finish before the application receives Quit.
function longCantilever() {
  const changes = fixture.slice(0, -1);
  const node = changes.find(row => row.id === "b");
  const pipe = changes.find(row => row.id === "element");
  let from = node.arguments.target;
  for (let i = 1; i <= 500; i++) {
    const next = structuredClone(node);
    const span = structuredClone(pipe);
    next.id = next.arguments.target = "n" + i;
    next.arguments.values.x.value = node.arguments.values.x.value + i / 2;
    span.id = span.arguments.target = "e" + i;
    span.arguments.values.from_node = from;
    from = span.arguments.values.to_node = next.id;
    changes.push(next, span);
  }
  return changes;
}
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
  ...ways.slice(0, 4).map(quit => ({ ending: "quit", running: true, discard: true, quit })),
  { ending: "quit", running: true, discard: true, action: "window" },
];
for (const [index, scenario] of launches.entries()) {
  const base = mkdtempSync(join(realpathSync(tmpdir()), "native-start-"));
  try {
    const plan = { nonce: newNonce(), head, launch: index + 1, node, engine, background_session: true, ...scenario };
    if (plan.running) {
      plan.changes = longCantilever();
      plan.destination = join(base, "home", "Before.swbpipe");
    }
    const trial = prepareTrial(binary, base, "session-check", plan);
    const result = await judgedLaunch({ ...trial, limitMs: 30000 });
    assert.deepEqual(result.failures, [], JSON.stringify(result));
    assert.equal(result.report.title, "SWBPIPE");
    const asked = [...result.stderr.matchAll(/asked before closing: (.*)/g)].map(match => match[1]);
    if (plan.running) {
      const act = plan.quit ? "Quitting" : "Closing the window";
      assert.deepEqual(asked, [act + " will discard a solve that is still running."], plan.quit ?? plan.action);
      const { job, status, saved } = result.report.running;
      assert.ok(typeof job === "string" && job.trim());
      assert.equal(status.solve, job);
      assert.equal(status.report.job_id, job);
      assert.equal(status.current, true);
      assert.equal(status.revision, 2);
      assert.equal(status.report.revision, 2);
      assert.equal(status.report.state, "running");
      assert.equal(status.report.cancellation_requested, false);
      assert.equal(status.report.result_available, false);
      const worker = status.report.resource.worker_pid;
      assert.ok(Number.isSafeInteger(worker) && worker > 0 && worker !== result.pid);
      const before = readFileSync(plan.destination);
      assert.ok(before.length > 0);
      assert.equal(before.length, saved.bytes);
      assert.equal(createHash("sha256").update(before).digest("hex"), saved.sha256);
    } else if (plan.ways) {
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

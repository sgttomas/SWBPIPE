import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { buildCapture, captureControls } from "./capture.mjs";
import assert from "node:assert/strict";
import { rack, root } from "./rack.mjs";
import { checkReport, checkTurn } from "./perf.mjs";
import { standIn } from "./stand-in.mjs";

const here = import.meta.dirname;
const run = (program, args) => execFileSync(program, args, {cwd:root, encoding:"utf8"});
const head = () => run("git", ["rev-parse", "HEAD"]).trim();
const revision = head();
const tests = readdirSync(here).filter(name => name.endsWith(".test.mjs")).sort();
for (const name of ["capture", "drawing", "measure", "rack", "stand-in"]) {
  assert.ok(tests.includes(name + ".test.mjs"), "Missing instrument tests for " + name);
}

// Why: A passing sibling can hide an empty test file in an aggregate count.
const reporter = new URL("../node-reporter.mjs", import.meta.url);
let passed = 0;
for (const name of tests) {
  const verdict = run(process.execPath, ["--test", "--test-concurrency=1", "--test-reporter=" + reporter, join(here,name)]);
  const count = verdict.match(/^SWBPIPE node ([1-9]\d*)\n$/);
  assert.ok(count, "Missing or unsuccessful instrument tests in " + name);
  passed += Number(count[1]);
}
console.log("Instrument tests passed", passed);
const memory = run("python3", ["-B",join(here,"memory_controls.py")]);
const modes = ["child","grandchild","mapped","service","brief","short","request","overlap"];
assert.equal(memory.trimEnd().split("\n").at(-1), "Memory controls passed " + modes.join(" "));
process.stdout.write(memory);
const scratch = mkdtempSync(join(tmpdir(),"rack-images-"));
try {
  await buildCapture(scratch);
  const request = rack("HEAD");
  const {report} = await standIn(request);
  assert.equal(report.completed,true,report.error);
  checkReport(report,request,10);
  const images = await captureControls(scratch,report.turn);
  assert.deepEqual(Object.keys(images).sort(), ["blank","pan","reverse","rotate","still"]);
  for (const [name, result] of Object.entries(images)) {
    if (name === "rotate") assert.equal(checkTurn(report,result,true).within,120);
    else assert.throws(() => checkTurn(report,result,true), /No captured turn/);
    console.log(name, "rotates", result.rotates);
  }
  for (const readyMs of [undefined, report.turn.region.startMs]) {
    assert.throws(() => checkTurn(report,{...images.rotate,readyMs},true), /not ready/);
  }
} finally {
  rmSync(scratch, {recursive:true});
}
// Why: The external reader reserves the final JSON line for the result of the whole command.
const history = JSON.parse(run("python3", ["-B", "-m", "product.checks.performance.history"]));
assert.equal(history.head, revision);
assert.equal(head(), revision);
assert.ok(Number.isSafeInteger(history.checked) && history.checked > 0);
assert.deepEqual(Object.keys(history.moves).sort(), ["perf-driver.js","perf-sampler.py","perf.mjs"]);
console.log("Instrument history", JSON.stringify(history));
console.log(JSON.stringify({passed, failed:0, skipped:0}));

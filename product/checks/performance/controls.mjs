import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { buildCapture, captureControls } from "./capture.mjs";
import assert from "node:assert/strict";
import { rack, root } from "./rack.mjs";
import { checkReport, checkTurn } from "./perf.mjs";
import { standIn } from "./stand-in.mjs";

const command = (file, args) => execFileSync(file, args, {cwd:root,stdio:"inherit"});
const here = import.meta.dirname;
const tests = readdirSync(here).filter(name => name.endsWith(".test.mjs")).map(name => join(here,name));
if (!tests.length) throw Error("Missing instrument tests");
const reporter=new URL("../node-reporter.mjs",import.meta.url);
const verdict=execFileSync(process.execPath,["--test","--test-concurrency=1","--test-reporter="+reporter,...tests],{cwd:root,encoding:"utf8"});
const count=verdict.match(/^SWBPIPE node ([1-9]\d*)\n$/);
if (!count) throw Error("Missing or unsuccessful instrument tests");
console.log("Instrument tests passed",count[1]);
command("python3", ["-B",join(here,"memory_controls.py")]);
const scratch = mkdtempSync(join(tmpdir(),"rack-images-"));
try {
  await buildCapture(scratch);
  const request = rack("HEAD");
  const {report} = await standIn(request);
  assert.equal(report.completed,true,report.error);
  checkReport(report,request,10);
  const images = await captureControls(scratch,report.turn);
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
command("python3", ["-B","-m","product.checks.performance.history"]);

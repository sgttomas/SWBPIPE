import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { buildCapture, captureControls } from "./capture.mjs";
import { root } from "./rack.mjs";

const command = (file, args) => execFileSync(file, args, {cwd:root,stdio:"inherit"});
const here = import.meta.dirname;
const tests = readdirSync(here).filter(name => name.endsWith(".test.mjs")).map(name => join(here,name));
if (!tests.length) throw Error("Missing instrument tests");
const reporter=new URL("../node-reporter.mjs",import.meta.url);
const verdict=execFileSync(process.execPath,["--test","--test-reporter="+reporter,...tests],{cwd:root,encoding:"utf8"});
const count=verdict.match(/^SWBPIPE node ([1-9]\d*)\n$/);
if (!count) throw Error("Missing or unsuccessful instrument tests");
console.log("Instrument tests passed",count[1]);
command("python3", ["-B",join(here,"memory_controls.py")]);
const scratch = mkdtempSync(join(tmpdir(),"rack-images-"));
try {
  await buildCapture(scratch);
  const images = await captureControls(scratch);
  for (const [name, result] of Object.entries(images)) console.log(name, "rotates", result.rotates);
} finally {
  rmSync(scratch, {recursive:true});
}
command("python3", ["-B","-m","product.checks.performance.selection_trials","--controls"]);
command("python3", ["-B","-m","product.checks.performance.history"]);

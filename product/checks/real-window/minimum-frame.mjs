import { readFileSync } from "node:fs";
import { join } from "node:path";
import { judgedLaunch } from "./judged-launch.mjs";
import { createThrowawayHome } from "./launch-env.mjs";
import { newNonce } from "./launch-outcome.mjs";
import { installProduct } from "./product.mjs";

// Why: This launch uses the same binary but has no step records or coverage claims.
const root = process.argv[2];
const build = JSON.parse(readFileSync(0, "utf8"));
const app = installProduct(build, root).path;
const plan = { window: "minimum-frame", head: build.head, nonce: newNonce(), launch: 1, ending: "quit", steps: [] };
const { report, failures, stderr } = await judgedLaunch({
  app, plan, ...createThrowawayHome(root), driver: join(import.meta.dirname, "driver.js"),
  reportPath: join(root, "minimum-frame.json"),
});
if (failures.length) throw Error("Minimum frame: " + failures.join(", ") + "\n" + stderr);
const config = new URL("../../app/tauri.conf.json", import.meta.url);
const [{ minWidth, minHeight }] = JSON.parse(readFileSync(config, "utf8")).app.windows;
const wrongFrame = `Expected ${minWidth} by ${minHeight} frame`;
function problem({frame, size, reached}) {
  if (!Array.isArray(frame) || frame.length !== 2 || frame[0] !== minWidth || frame[1] !== minHeight) {
    return wrongFrame;
  }
  if (!Array.isArray(size) || size.length !== 2 || !size.every(n => Number.isInteger(n) && n > 0)
      || size[0] > minWidth || size[1] > minHeight) return "Invalid page size";
  if (!Array.isArray(reached?.forms) || reached.forms.length !== 2) return "Missing entry forms";
  const readings = [reached, ...reached.forms];
  for (const [i, name] of ["Set shear model", "Pressure case", "Set angle unit"].entries()) {
    if (readings[i]?.control !== name || !Number.isFinite(readings[i].scrolled)) return "Missing " + name;
  }
}
const failure = problem(report);
if (failure) throw Error(failure + ": " + JSON.stringify(report));
const wrong = { ...report, frame: [report.frame[0], report.frame[1] + 1] };
if (problem(wrong) !== wrongFrame) throw Error("Wrong frame height went undetected");
const [width, height] = report.size;
console.log(`Minimum frame ${report.frame.join(" by ")}, page ${width} by ${height}, `
  + [report.reached, ...report.reached.forms].map(r => `scrolled ${r.scrolled} to reach ${r.control}`).join(", "));

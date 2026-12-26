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
const { report, failures } = await judgedLaunch({
  app, plan, ...createThrowawayHome(root), driver: join(import.meta.dirname, "driver.js"),
  reportPath: join(root, "minimum-frame.json"),
});
if (failures.length) throw Error("Minimum frame: " + failures.join(", "));
const config = new URL("../../app/tauri.conf.json", import.meta.url);
const [{ minWidth, minHeight }] = JSON.parse(readFileSync(config, "utf8")).app.windows;
const [width, height] = report.size ?? [];
if (report.frame?.[0] !== minWidth || report.frame?.[1] !== minHeight
    || !Number.isInteger(width) || width <= 0 || width > minWidth
    || !Number.isInteger(height) || height <= 0 || height > minHeight
    || report.reached?.control !== "Set shear model" || !Number.isFinite(report.reached.scrolled)) {
  throw Error(`Expected ${minWidth} by ${minHeight} frame and reachable control, got ${JSON.stringify(report)}`);
}
console.log(`Minimum frame ${report.frame.join(" by ")}, page ${width} by ${height}, `
  + `scrolled ${report.reached.scrolled} to reach ${report.reached.control}`);

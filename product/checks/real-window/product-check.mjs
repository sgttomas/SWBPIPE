import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { firstFailure, HERE, runProduct } from "./run.mjs";

const [head, invocation, output] = process.argv.slice(2);
const build = JSON.parse(readFileSync(0, "utf8"));
const results = await runProduct({ head, invocation, build, stepsDir: join(HERE, "steps") });
writeFileSync(output, JSON.stringify(results), {flag: "wx"});
if (results.launches.some(entry => entry.failures.length) || results.steps.some(step => step.status !== "passed")) {
  console.log(firstFailure(results));
  process.exitCode = 1;
}

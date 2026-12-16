import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, mkdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { isDeepStrictEqual } from "node:util";

export function installProduct(build, runDir) {
  const contents = join(runDir, "SWBPIPE.app/Contents");
  const path = join(contents, "MacOS/swbpipe-app");
  mkdirSync(dirname(path), {recursive: true});
  mkdirSync(join(contents, "Resources"));
  copyFileSync(build.app, path);
  const binary = readFileSync(path);
  if (createHash("sha256").update(binary).digest("hex") !== build.sha256) throw Error("The product executable changed after its build");
  for (const marker of ["SWBPIPE_NATIVE_SMOKE_DRIVER", "native_smoke_assistant", "native_smoke_finish", "read_capabilities"]) {
    if (!binary.includes(marker)) throw Error("Missing product test hook or command " + marker);
  }
  const notices = "THIRD_PARTY_NOTICES.md";
  copyFileSync(join(dirname(build.app), notices), join(contents, "Resources", notices));
  chmodSync(path, 0o755);
  return path;
}

export function productFailures(plan, report) {
  const reasons = [];
  const identity = report?.identity;
  if (identity?.title !== "SWBPIPE" || !Array.isArray(identity.capabilities) || !identity.capabilities.includes("read_capabilities")) {
    reasons.push("PRODUCT-WINDOW: expected SWBPIPE and its native command list");
  }
  if (!Array.isArray(report?.steps) || !isDeepStrictEqual(plan.steps.map(step => step.id), report.steps.map(step => step.id))) {
    reasons.push("PRODUCT-STEPS: missing, extra or out-of-order window observations");
  }
  return reasons;
}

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
  const sha256 = createHash("sha256").update(binary).digest("hex");
  if (sha256 !== build.sha256) throw Error("The product executable changed after its build");
  for (const marker of ["SWBPIPE_NATIVE_SMOKE_DRIVER", "native_smoke_assistant", "native_smoke_finish", "read_capabilities"]) {
    if (!binary.includes(marker)) throw Error("Missing product test hook or command " + marker);
  }
  const notices = "THIRD_PARTY_NOTICES.md";
  copyFileSync(join(dirname(build.app), notices), join(contents, "Resources", notices));
  chmodSync(path, 0o755);
  return { path, sha256 };
}

export function productFailures(plan, report, pid) {
  const reasons = [];
  const identity = report?.identity;
  if (identity?.title !== "SWBPIPE" || !Array.isArray(identity.capabilities) || !identity.capabilities.includes("read_capabilities")) {
    reasons.push("PRODUCT-WINDOW: expected SWBPIPE and its native command list");
  }
  if (!Array.isArray(report?.steps) || !isDeepStrictEqual(plan.steps.map(step => step.id), report.steps.map(step => step.id))) {
    reasons.push("PRODUCT-STEPS: missing, extra or out-of-order window observations");
  }
  if (plan.setup && (!Number.isSafeInteger(report?.opened) || report.opened < 2)) {
    reasons.push("PRODUCT-SETUP: missing opening revision");
  }
  if (plan.supplied || report?.supplied) {
    const sample = report?.supplied;
    const job = sample?.identity?.solve;
    const status = sample?.status;
    const result = status?.report;
    const readings = plan.steps.filter(step => step.read === "Shown value");
    if (plan.supplied !== "cantilever" || typeof job !== "string" || !job || sample.visible !== job ||
        sample.identity.revision !== 1 || !sample.identity.state || status?.solve !== job ||
        status.current !== true || status.revision !== 1 || result?.state !== "completed" ||
        result.job_id !== job || result.revision !== 1 || result.result_available !== true ||
        result.resource?.worker_pid !== null || result.resource.received !== false ||
        !readings.length || !Array.isArray(sample.drawn) || sample.drawn.length !== readings.length ||
        !sample.drawn.every((row,i) => row?.id === readings[i].id && row.job === job) ||
        ![sample.page, sample.stored, sample.si].every(page => page?.current === true &&
          isDeepStrictEqual(page.identity, sample.identity))) {
      reasons.push("PRODUCT-SUPPLIED: the displayed job and native readings disagree");
    }
  }
  let changed;
  for (const [index, step] of plan.steps.entries()) {
    const reply = report?.steps?.[index];
    const choice = step.choice;
    const wanted = choice && {kind: choice.kind, name: choice.name, remaining: 0};
    if (!isDeepStrictEqual(reply?.choice, wanted)) reasons.push("PRODUCT-CHOICE: missing or wrong choice for " + step.id);
    if (choice?.kind === "csv" ? !reply?.table?.rows?.length || !reply.table.columns?.length : reply?.table !== undefined) {
      reasons.push("PRODUCT-TABLE: missing or unexpected displayed results for " + step.id);
    }
    if (step.call) {
      const tool = reply?.tool;
      if (!tool || tool.route !== "interim" || tool.name !== step.call.tool || tool.request !== step.call.arguments.request
        || tool.author !== "assistant" || tool.recorded !== tool.request || !Number.isInteger(tool.model)
        || tool.model !== tool.changed || tool.model <= step.call.arguments.expected.model
        || (plan.setup && changed === undefined && report.opened !== step.call.arguments.expected.model)) {
        reasons.push("PRODUCT-TOOL: missing native change for " + step.id);
      }
      changed = tool?.model;
    }
    if (step.solve) {
      const solve = reply?.solve;
      if (!solve || !solutionMatches(solve, pid) || (changed !== undefined && !followsEdit(solve.native, changed))
        || (plan.setup && changed !== undefined && !(changed > report.opened))) {
        reasons.push("PRODUCT-SOLVE: the displayed solve and native records disagree for " + step.id);
      } else if (!observedPanel(solve)) {
        reasons.push("PRODUCT-SOLVE: missing panel evidence or retained standing display for " + step.id);
      }
    }
  }
  return reasons;
}

function observedPanel({panel, job, outcome}) {
  const standing = /\b(standing|numerical health|not assessed|sensitive|quality unresolved|solve failed|checks passed|checks found no problem|needs recompute|published solve quality|eligible|approved|qualified|compliant)\b/i;
  return typeof panel === "string" && panel.includes(job) && panel.includes(outcome)
    && !standing.test(panel.replace(/[\s_-]+/g, " "));
}

function followsEdit(native, changed) {
  return native.revision === changed || (native.revision > changed && native.laterPersonEdit === native.revision);
}

function solutionMatches({ native, job, revision, progress, outcome }, pid) {
  if (!native || !Number.isInteger(native.revision) || native.revision < 1 || native.solved !== native.revision
    || native.current !== true || native.phase !== "completed" || native.available !== true
    || !Number.isSafeInteger(pid) || pid < 1 || native.worker === pid || !Number.isSafeInteger(native.worker) || native.worker <= 0) return false;
  if (!native.id || job !== native.id || revision !== String(native.revision) || outcome !== "Completed") return false;
  if (!isDeepStrictEqual(native.status, { id: job, revision: native.revision, current: true, phase: native.phase })) return false;
  return Array.isArray(progress) && progress.length > 0 && Array.isArray(native.progress) && progress.length === native.progress.length &&
    native.progress.every((e, i) => e.revision === native.revision && progress[i].toLowerCase() === e.state.replaceAll("_", " "));
}

export function challenge(plan, report, pid) {
  if (plan.supplied) {
    for (const change of [sample => { sample.visible += "-other"; }, sample => { sample.page.identity.state += "-other"; },
      sample => { sample.status.report.resource.worker_pid = pid; }, sample => { sample.status.current = false; },
      sample => { sample.status.report.resource.received = true; }, sample => { sample.status.report.result_available = false; },
      sample => { sample.drawn[0].job += "-other"; }]) {
      const trial = structuredClone(report);
      change(trial.supplied);
      if (!productFailures(plan, trial, pid).length) throw Error("Falsified supplied result passed");
    }
  }
  for (const [index, step] of plan.steps.entries()) {
    const reject = change => {
      const trial = structuredClone(report);
      change(trial.steps[index]);
      if (!productFailures(plan, trial, pid).length) throw Error("Falsified evidence passed for " + step.id);
    };
    if (step.choice) {
      if (step.choice.kind === "csv") reject(entry => { delete entry.table; });
      reject(entry => { delete entry.choice; });
      reject(entry => { entry.choice.remaining = 1; });
      reject(entry => { entry.choice.name += ".other"; });
      reject(entry => { entry.choice.kind = step.choice.kind === "save" ? "reopen" : "save"; });
    }
    if (step.call) {
      reject(entry => { delete entry.tool; });
      reject(entry => { entry.tool.author = "person"; });
      reject(entry => { entry.tool.recorded += "-other"; });
    }
    if (step.solve) {
      reject(entry => { delete entry.solve; });
      reject(entry => { entry.solve.native.worker = pid; });
      reject(entry => { entry.solve.native.solved -= 1; });
      reject(entry => { entry.solve.job += "-other"; });
      reject(entry => { entry.solve.progress = []; });
      reject(entry => { entry.solve.progress[0] = "Missing"; });
      reject(entry => { entry.solve.outcome = "Failed"; });
      reject(entry => { delete entry.solve.panel; });
      reject(entry => { entry.solve.panel += "\nNumerical standing: solver checks found no problem"; });
      reject(entry => { entry.solve.panel += "\nNumerical health: 1 sensitive"; });
      reject(entry => { entry.solve.native.status.current = false; });
    }
  }
}

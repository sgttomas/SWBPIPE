import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, mkdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { isDeepStrictEqual } from "node:util";
import { engineAnswer } from "./engine-action.mjs";

export function installProduct(build, runDir) {
  const contents = join(runDir, "SWBPIPE.app/Contents");
  const path = join(contents, "MacOS/swbpipe-app");
  mkdirSync(dirname(path), {recursive: true});
  mkdirSync(join(contents, "Resources"));
  copyFileSync(build.app, path);
  const binary = readFileSync(path);
  const sha256 = createHash("sha256").update(binary).digest("hex");
  if (sha256 !== build.sha256) throw Error("The product executable changed after its build");
  if (binary.includes("native_smoke_assistant")) throw Error("Retired scripted connection in product window");
  for (const marker of ["SWBPIPE_NATIVE_SMOKE_DRIVER", "native_smoke_tool", "native_smoke_finish", "read_capabilities"]) {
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
  let latest, previous, held;
  let sequence = 0;
  const started = new Map();
  const jobs = new Set();
  function claim(job) {
    if (typeof job !== "string" || !job.trim() || jobs.has(job)) return false;
    jobs.add(job);
    return true;
  }
  for (const [index, step] of plan.steps.entries()) {
    const reply = report?.steps?.[index];
    const choice = step.choice;
    const wanted = choice && {kind: choice.kind, name: choice.name, remaining: 0};
    const {question, ...taken} = reply?.choice ?? {};
    if (!isDeepStrictEqual(reply?.choice && taken, wanted) || (choice && question !== null && typeof question !== "string")
        || (choice && step.asks !== undefined && question !== step.asks)) reasons.push("PRODUCT-CHOICE: missing or wrong choice for " + step.id);
    if (choice?.kind === "csv" ? !reply?.table?.rows?.length || !reply.table.columns?.length : reply?.table !== undefined) {
      reasons.push("PRODUCT-TABLE: missing or unexpected displayed results for " + step.id);
    }
    if (step.call) {
      if (!identity?.capabilities?.includes(step.call.tool) || !engineAnswer(step, reply?.tool, latest, reply?.solve)
          || reply.tool.key.sequence <= sequence || (plan.setup && !sequence && reply.tool.before.revision !== report.opened)) {
        reasons.push("PRODUCT-TOOL: missing or wrong Engine response for " + step.id);
      } else {
        sequence = reply.tool.key.sequence;
        if (reply.tool.events.length) changed = reply.tool.after.revision;
      }
    }
    if (!isDeepStrictEqual(reply?.quit, step.quit && {how: step.quit, question: step.asks})) {
      reasons.push("PRODUCT-QUIT: missing or wrong question for " + step.id);
    }
    if (step.starts) {
      const {job, revision} = reply?.started ?? {};
      const shown = Array.isArray(reply?.observed) ? reply.observed.filter(row => row?.label === "Revision") : [];
      if (!claim(job) || !Number.isSafeInteger(revision) || revision < 1 ||
          (step.read === "Revision" && (shown.length !== 1 || shown[0].value !== String(revision)))) {
        reasons.push("PRODUCT-SOLVE: missing or wrong start for " + step.id);
      } else started.set(job, step.id);
    } else if (reply?.started !== undefined) reasons.push("PRODUCT-SOLVE: unexpected start for " + step.id);
    if (step.ended ? started.get(reply?.ended?.job) !== step.ended || reply.ended.state !== "completed"
        || reply.ended.available !== true || reply.ended.current !== true : reply?.ended !== undefined) {
      reasons.push("PRODUCT-SOLVE: the running solve did not finish for " + step.id);
    } else if (step.ended) started.delete(reply.ended.job);
    if (step.holdOutcome) {
      const pending = reply?.held;
      if (held || !previous || !claim(pending?.job) || pending.revision !== previous.revision
          || pending.modelState !== previous.modelState) reasons.push("PRODUCT-SOLVE: missing distinct held solve");
      held = {...pending, start:step.id};
    } else if (reply?.held !== undefined) reasons.push("PRODUCT-SOLVE: unexpected held job");
    if (step.solve) {
      const solve = reply?.solve;
      const delayed = step.solve.delayed;
      if (delayed ? !lateDelivery(solve, delayed, held) : held || solve?.native?.delivery !== undefined)
        reasons.push("PRODUCT-SOLVE: wrong late delivery for " + step.id);
      held = undefined;
      previous = solve?.native;
      latest = solve?.native?.id;
      if (!solve || (!delayed && !claim(solve.job)) || !solutionMatches(solve, pid, !delayed)
        || (changed !== undefined && !followsEdit(solve.native, changed))
        || (plan.setup && changed !== undefined && !(changed > report.opened))) {
        reasons.push("PRODUCT-SOLVE: the displayed solve and native records disagree for " + step.id);
      } else if (!observedPanel(solve)) {
        reasons.push("PRODUCT-SOLVE: missing panel evidence or retained standing display for " + step.id);
      }
    }
  }
  if (held) reasons.push("PRODUCT-SOLVE: solve outcome was never delivered");
  return reasons;
}

// Why: The outcome was current when emitted. Its status and the displayed preview must change after the edit.
function lateDelivery(solve, delayed, held) {
  const n = solve?.native;
  const d = n?.delivery;
  const q = value => Number.isFinite(value?.value) && typeof value.unit === "string" && value.unit.length > 0;
  return !!held && !!d && held.job === n.id && held.revision === n.revision && held.modelState === n.modelState
    && held.start === delayed.start && d.start === held.start && d.job === held.job
    && Array.isArray(d.order) && d.order.length === 4 && d.order.every((v,i) =>
      Number.isSafeInteger(v) && v >= 0 && (!i || v > d.order[i-1]))
    && d.target === delayed.target && d.field === delayed.field && d.kind === "point_load" && d.author === "person"
    && d.model === n.revision + 1 && d.revision === d.model && d.state && d.state !== n.modelState
    && d.source?.solve === n.id && d.source.current === false && d.source.target === delayed.target
    && d.source.revision === n.revision && d.source.state === n.modelState
    && q(d.entered) && q(d.source.value) && isDeepStrictEqual(d.entered, d.visible)
    && !isDeepStrictEqual(d.source.value, d.entered) && solve.preview === "Earlier revision";
}

function observedPanel({panel, job, outcome}) {
  const standing = /\b(standing|numerical health|not assessed|sensitive|quality unresolved|solve failed|checks passed|checks found no problem|needs recompute|published solve quality|eligible|approved|qualified|compliant)\b/i;
  return typeof panel === "string" && panel.includes(job) && panel.includes(outcome)
    && !standing.test(panel.replace(/[\s_-]+/g, " "));
}

function followsEdit(native, changed) {
  return native.revision === changed || (native.revision > changed && native.laterPersonEdit === native.revision);
}

function solutionMatches({ native, job, revision, progress, outcome }, pid, current) {
  if (!native || !Number.isInteger(native.revision) || native.revision < 1 || native.solved !== native.revision
    || native.current !== true || native.phase !== "completed" || native.available !== true
    || !Number.isSafeInteger(pid) || pid < 1 || native.worker === pid || !Number.isSafeInteger(native.worker) || native.worker <= 0) return false;
  if (!native.id || job !== native.id || revision !== String(native.revision) || outcome !== "Completed") return false;
  if (!isDeepStrictEqual(native.status, { id: job, revision: native.revision, current, phase: native.phase })) return false;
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
    if (step.holdOutcome) reject(entry => { delete entry.held; });
    if (step.quit) {
      reject(entry => { delete entry.quit; });
      reject(entry => { entry.quit.question += " Or not."; });
      reject(entry => { entry.quit.how += "-other"; });
    }
    if (step.starts) {
      reject(entry => { delete entry.started; });
      reject(entry => { delete entry.started.revision; });
      reject(entry => { entry.started.job = " "; });
      if (step.read === "Revision") reject(entry => { entry.started.revision += 1; });
    }
    if (step.ended) {
      reject(entry => { entry.ended.job += "-other"; });
      reject(entry => { entry.ended.state = "cancelled"; });
      reject(entry => { entry.ended.available = false; });
      reject(entry => { entry.ended.current = false; });
    }
    if (step.choice) {
      if (step.choice.kind === "csv") reject(entry => { delete entry.table; });
      reject(entry => { delete entry.choice; });
      reject(entry => { entry.choice.remaining = 1; });
      reject(entry => { entry.choice.name += ".other"; });
      if (step.asks !== undefined) {
        reject(entry => { entry.choice.question = step.asks === null ? "Lose it?" : null; });
        reject(entry => { entry.choice.question += " Or not."; });
      }
      reject(entry => { entry.choice.kind = step.choice.kind === "save" ? "reopen" : "save"; });
    }
    if (step.call) {
      reject(entry => { delete entry.tool; });
      reject(entry => { entry.tool.route = "interim"; });
      reject(entry => { entry.tool.visible = null; });
      reject(entry => { entry.tool.started = null; });
      reject(entry => { entry.tool[step.toolCheck.effect === "refused" ? "refusal" : "result"] = null; });
      if (step.read === "Shown value" && step.call.arguments.arguments.solve === "@last") {
        reject(entry => { entry.tool.tableJob += "-other"; });
      }
      if (step.solve) {
        reject(entry => { entry.tool.result.job_id += "-other"; });
        reject(entry => { entry.tool.result.revision -= 1; });
        reject(entry => { entry.tool.result.resource.received = true; });
      }
      if (["change", "history"].includes(step.toolCheck.effect)) {
        reject(entry => { entry.tool.events[0].author = "person"; });
        reject(entry => { entry.tool.events[0].request += "-other"; });
      }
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
      reject(entry => { entry.solve.native.status.current = !entry.solve.native.status.current; });
      if (step.solve.delayed) {
        reject(entry => { entry.solve.preview = "Current revision"; });
        reject(entry => { entry.solve.native.delivery.order.reverse(); });
        reject(entry => { entry.solve.native.delivery.source.current = true; });
        reject(entry => { entry.solve.native.delivery.visible = entry.solve.native.delivery.source.value; });
        reject(entry => { entry.solve.native.delivery.target += "-other"; });
      }
    }
  }
}

#!/usr/bin/env node
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import path from "node:path";
import { isDeepStrictEqual } from "node:util";
import { createThrowawayHome, refusedSmokeWindows } from "../real-window/launch-env.mjs";
import { newNonce } from "../real-window/launch-outcome.mjs";
import { installProduct } from "../real-window/product.mjs";
import { judgedLaunch } from "../real-window/judged-launch.mjs";
import { buildCapture, startCapture } from "./capture.mjs";
import { challenge, distribution, hostUsage, judgeFrames, measureSolve, regression, revealResults, turnSeries } from "./measure.mjs";
import { digest, rack, rackPath, root, verifyCase, verifyOpen, workload } from "./rack.mjs";
import { auditCase, modelReadings } from "./audit.mjs";
import { chooseDrawing, drawingGroups, inspectDrawing, verifyReading, verifyInventory, verifyWitnesses } from "./drawing.mjs";

const here = import.meta.dirname;
const BINDING = "perf-binding.json";
const instrument = "product/checks/performance/perf.mjs";
const sampler = path.join(here, "perf-sampler.py");
const readJSON = file => JSON.parse(readFileSync(file, "utf8"));
const writeJSON = (file, data) => writeFileSync(file, JSON.stringify(data, null, 2), {flag:"wx"});
const run = (file, ...args) => execFileSync(file, args, {cwd:root, encoding:"utf8"}).trim();
const python = (...args) => run("python3", "-B", sampler, ...args.map(String));

function fresh(directory) {
  const output = path.join(realpathSync(path.dirname(directory)), path.basename(directory));
  if (output === root || output.startsWith(root + path.sep)) throw Error("Choose scratch outside the checkout");
  mkdirSync(output, {mode:0o700});
  return output;
}

export function readPerfBinding(appDir, head) {
  const binding = readJSON(path.join(appDir, BINDING));
  const refused = refusedSmokeWindows(binding.windows);
  if (refused.length) throw Error(refused.join("\n"));
  if (binding.head !== head || binding.windows.some(w => w.backgroundThrottling !== "disabled") ||
      binding.sha256 !== digest(readFileSync(binding.app))) throw Error("Wrong build, revision or smoke configuration");
  return binding;
}

function hardware() {
  const system = JSON.parse(run("/usr/sbin/system_profiler", "SPHardwareDataType", "-json")).SPHardwareDataType[0];
  return {model:system.machine_name, identifier:system.machine_model, chip:system.chip_type,
    bytes:Number(run("/usr/sbin/sysctl", "-n", "hw.memsize")), os:run("/usr/bin/sw_vers", "-productVersion"),
    osBuild:run("/usr/bin/sw_vers","-buildVersion")};
}

export function driver() {
  const helpers = [revealResults,measureSolve,turnSeries,verifyOpen,workload,verifyCase,auditCase,
    modelReadings,chooseDrawing,drawingGroups,inspectDrawing,verifyReading,verifyInventory].join("\n");
  const source = readFileSync(path.join(here, "perf-driver.js"), "utf8");
  return "(() => {\n" + helpers + "\n" + source + "\n})();";
}

export function checkReport(report, request, pid, audit = false) {
  verifyOpen(request, report.open);
  const {time, outcome, display, cases} = report;
  const job = outcome.report;
  if (!Number.isSafeInteger(job.resource.worker_pid) || job.resource.worker_pid <= 0 ||
      job.resource.worker_pid === pid || !job.resource.received || !job.result_available ||
      job.state !== "completed" || !job.job_id || !outcome.current || job.revision !== 2 || outcome.revision !== 2 ||
      !isDeepStrictEqual(report.request, request.cases) || cases.length !== request.cases.length) {
    throw Error("Missing fresh worker results");
  }
  if (!(time.ready > time.requested && time.requested <= time.solved && time.solved <= display.drawn.at &&
      display.drawn.at <= time.ready && time.elapsedMs === time.ready - time.requested &&
      display.drawn.revision === 2 && display.job === job.job_id && display.key.includes(display.basis) &&
      display.table.length === 8 && display.colour)) throw Error("Missing measured displays");
  const bends = new Map(request.bends.map(b => [b.member,b]));
  for (const row of report.bends) {
    const expected = bends.get(row.member);
    if (!expected || row.component !== expected.component || row.value !== expected.value ||
        row.kind !== "curved_bend_macro_element_review" || row.unit !== "unitless" || row.basis !== "unstated") {
      throw Error("Unexpected model-level bend reading " + row.member);
    }
    bends.delete(row.member);
  }
  if (bends.size) throw Error("Missing model-level bend reading");
  let total = request.count.bends;
  const expected = cases.map((result, i) => {
    const item = request.cases[i];
    if (result.id !== item.id || result.converged !== 1) throw Error("Missing converged case " + item.id);
    const selection = workload(request, item, result.iterations);
    total += Object.values(selection.required).reduce((a,b) => a+b);
    if (audit) verifyCase(item, selection, result);
    return { id:item.id, ...selection };
  });
  if (total !== report.total) throw Error("Expected " + total + " published rows, saw " + report.total);
  verifyInventory(request, expected, report.quantities);
  if (audit) verifyWitnesses(report, request, expected);
  return expected;
}

async function launch(build, output, launch, request, mode) {
  const turn = mode === "probe";
  const audit = turn || mode === "exercise";
  const directory = fresh(path.join(output, String(launch)));
  const scratch = fresh(path.join(directory, "window"));
  const {home,tmpdir} = createThrowawayHome(scratch);
  const app = installProduct(build, scratch).path;
  const file = path.join(home,"rack.json");
  const bytes = readFileSync(path.join(root, rackPath));
  if (digest(bytes) !== request.sha256) throw Error("Changed model");
  writeFileSync(file, bytes, {flag:"wx", mode:0o400});
  const script = path.join(scratch, "perf-driver.js");
  writeFileSync(script, driver(), {flag:"wx"});
  const samples = path.join(directory, "samples.jsonl");
  const reportPath = path.join(directory,"window.json");
  const plan = {window:"product", head:build.head, nonce:newNonce(), launch, file, rack:request,
    ending:"quit", turn:audit, audit};
  if (turn) await buildCapture(directory);
  const baseline = python("--baseline");
  let sampling, capture, images, failure;
  function start(...args) {
    const child = spawn(...args);
    if (!child.pid) return child;
    const memory = spawn("python3", ["-B",sampler,"--app-pid",String(child.pid),"--baseline",baseline,"--out",samples],
      {stdio:["ignore","ignore","inherit"]});
    sampling = new Promise(resolve => {
      memory.on("error", e => {failure = e;});
      memory.on("close", code => resolve(code));
      child.on("exit", () => memory.kill("SIGTERM"));
    });
    let pending = "";
    child.stderr.on("data", chunk => {
      pending += chunk;
      const lines = pending.split("\n");
      pending = lines.pop();
      for (const line of lines) {
        if (line === "[native-smoke] rack-sampled") memory.kill("SIGTERM");
        if (line.startsWith("[native-smoke] rack-audit ")) console.log(line);
        if (!turn) continue;
        if (line === "[native-smoke] rack-capture-start") {
          capture = startCapture(child.pid, directory).catch(e => {failure = e;});
        }
        if (line.startsWith("[native-smoke] rack-capture-end ")) {
          images = capture?.then(stop => stop?.(JSON.parse(line.slice(line.indexOf("{")))))
            .catch(e => {failure = e; return e.result;});
        }
      }
    });
    return child;
  }
  const started = Date.now();
  const result = await judgedLaunch({app, home, tmpdir, driver:script, plan, reportPath,
    limitMs:audit ? 1200000 : 330000, start});
  const {report, pid, status, signal, failures, timedOut} = result;
  const sampled = await sampling;
  if (capture && !images) await (await capture)?.(null);
  const captured = await images;
  writeJSON(path.join(directory,"launch.json"), {pid,status,signal,failures,timedOut,sampled,
    nonce:plan.nonce, head:build.head, images:captured, captureError:failure?.message});
  if (failures.length) throw Error(failures.join("\n") + " " + (report?.error ?? ""));
  if (sampled !== 0 || !readFileSync(file).equals(bytes)) throw Error("No sampling or changed file");
  const expected = checkReport(report, request, pid, audit);
  const {worker_pid:worker, worker_peak_footprint_bytes:maximum} = report.outcome.report.resource;
  const startMs = report.origin + report.time.requested;
  const endMs = audit ? report.turn.region.endMs : report.origin + report.time.ready;
  const memory = JSON.parse(python("--summarize", samples, "--start", startMs, "--end", endMs,
    "--worker", worker, ...(maximum ? ["--worker-peak", maximum] : [])));
  const time = {...report.time};
  if (turn) Object.assign(time, {limitMs:60000, verdict:time.elapsedMs > 60000 ? "not met" : "met"});
  const submitted = audit ? judgeFrames(report.turn.frames) : undefined;
  const frames = turn && captured?.rotates ? submitted : undefined;
  writeJSON(path.join(directory,"measurement.json"), {mode,time,memory,frames,expected,pid,worker});
  if (failure) throw failure;
  if (turn && !frames) throw Error("No captured turn");
  rmSync(scratch, {recursive:true});
  return {elapsedMs:Math.ceil(time.elapsedMs), peakBytes:memory.peakBytes,
    peakWithServicesBytes:memory.peakWithServicesBytes, pid, worker, runtimeMs:Date.now() - started};
}

async function main([mode, directory, out, baseline]) {
  const head = run("git", "rev-parse", "HEAD");
  if (mode === "build") {
    execFileSync("python3", ["-B","-m","product.checks.performance.build",fresh(directory)], {cwd:root, stdio:"inherit"});
    return;
  }
  if (!["probe","rehearse","exercise","regress","calibrate"].includes(mode)) throw Error("Unknown measurement");
  const machine = hardware();
  const turn = mode === "probe";
  if (turn && (machine.model !== "MacBook Air" || machine.chip !== "Apple M3" || machine.bytes !== 16 * 2 ** 30)) {
    throw Error("Probe requires a 16 GB M3 MacBook Air");
  }
  if (!["exercise","rehearse"].includes(mode) && run("git","status","--porcelain","--untracked-files=all")) throw Error("Dirty checkout");
  const reference = mode === "regress" ? readJSON(baseline) : null;
  const request = rack(head);
  if (mode === "regress" && (!reference || reference.failure || reference.instrument !== instrument ||
      reference.mode !== "calibrate" || !isDeepStrictEqual(reference.machine, machine) ||
      reference.rack?.sha256 !== request.sha256 ||
      !isDeepStrictEqual(reference.distribution, distribution(reference.samples)))) throw Error("Wrong calibration");
  const output = fresh(out);
  const build = readPerfBinding(directory, head);
  const record = {mode, head, instrument, sha256:build.sha256, machine, rack:request, samples:[]};
  if (turn) record.omitted = {
    combinations:"The three differences await combinations.",
    selectionDuring:"Outside the early probe.", selectionAfter:"Outside the early probe.",
    framesDuring:"Outside the early probe.", sort:"Awaits the largest results table.",
    filter:"Awaits the largest results table.", search:"Awaits the largest results table.",
  };
  const started = Date.now();
  try {
    const count = reference ? reference.samples.length : mode === "calibrate" ? 5 : 1;
    for (let i = 1; i <= count; i++) {
      const before=cpus();
      const sample = await launch(build, output, i, request, mode);
      // Why: The host can run unrelated builds. Its utilisation never filters a sample or changes a limit.
      sample.hostBusyPercent=hostUsage(before,cpus());
      record.samples.push(sample);
      console.log(JSON.stringify(sample));
    }
    if (count > 1) {
      record.distribution = distribution(record.samples);
      record.comparisonControls = challenge(reference?.samples ?? record.samples);
    }
    if (reference) {
      record.comparison = regression(reference.samples, record.samples);
      if (record.comparison.failed.length) throw Error("Regression in " + record.comparison.failed.join(", "));
    }
  } catch (error) {
    record.failure = error.message;
    throw error;
  } finally {
    record.runtimeMs = Date.now() - started;
    writeJSON(path.join(output, "result.json"), record);
  }
}

if (import.meta.main) await main(process.argv.slice(2));

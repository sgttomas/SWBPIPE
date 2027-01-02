#!/usr/bin/env node
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import path from "node:path";
import { isDeepStrictEqual } from "node:util";
import { createThrowawayHome, refusedSmokeWindows } from "../real-window/launch-env.mjs";
import { newNonce } from "../real-window/launch-outcome.mjs";
import { installProduct } from "../real-window/product.mjs";
import { judgedLaunch } from "../real-window/judged-launch.mjs";
import { buildCapture, startCapture, verdict } from "./capture.mjs";
import { finishDisplay, hostUsage, judgeFrames, measureSolve, revealResults, turnSeries } from "./measure.mjs";
import { digest, rack, rackPath, root, verifyCase, verifyOpen, workload } from "./rack.mjs";
import { observeDrawing } from "./observation.mjs";
import { auditCase, modelReadings } from "./audit.mjs";
import { chooseDrawing, drawingGroups, inspectDrawing, selectedDrawing, verifyReading, verifyInventory, verifyWitnesses } from "./drawing.mjs";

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
  const product = path.join(appDir, "source/product");
  const windows = readJSON(path.join(product, "app/tauri.conf.json")).app.windows.map(w =>
    ({...w,incognito:true,backgroundThrottling:"disabled"}));
  const bootstrap = path.join(product, "app/bootstrap");
  const bundle = Object.fromEntries(readdirSync(bootstrap).map(name => [name,digest(readFileSync(path.join(bootstrap,name)))]));
  const refused = refusedSmokeWindows(binding.windows);
  if (refused.length) throw Error(refused.join("\n"));
  if (!isDeepStrictEqual(binding.windows, windows) ||
      !isDeepStrictEqual(binding.bundle,bundle) || !Object.keys(bundle).some(name => name.endsWith(".js")) ||
      binding.head !== head || binding.windows.some(w => w.backgroundThrottling !== "disabled") ||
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
  const helpers = [observeDrawing,revealResults,finishDisplay,measureSolve,turnSeries,verifyOpen,workload,verifyCase,auditCase,
    modelReadings,chooseDrawing,drawingGroups,inspectDrawing,selectedDrawing,verifyReading,verifyInventory].join("\n");
  const source = readFileSync(path.join(here, "perf-driver.js"), "utf8");
  return "(() => {\n" + helpers + "\n" + source + "\n})();";
}

// Why: A live preview alone can exist on a build without project recording.
function checkRecording({history, total}, request, job) {
  const state = history?.states?.[0];
  const run = state?.solves?.[0];
  // Why: Project history lists combinations alongside the requested load cases.
  const cases = run?.cases?.filter(c => c.basis === "load_case");
  function solved(result) {
    if (result?.end === "solved") return Object.keys(result).length === 1;
    return result?.end === "solved_with_warning" && Object.keys(result).length === 2 &&
      Array.isArray(result.warnings) && result.warnings.length > 0 &&
      result.warnings.every(code => typeof code === "string" && code.trim());
  }
  if (history?.revision !== job.revision || history.states?.length !== 1 || state?.state !== request.state ||
      state.solves?.length !== 1 || run?.solve !== job.job_id || run.revision !== job.revision ||
      run.state !== request.state || run.rows !== total || cases?.length !== request.cases.length ||
      !request.cases.every(({id}) => cases.some(c => c.id === id && solved(c.result)))) {
    throw Error("Missing or inconsistent recorded rack solve");
  }
}

export function checkReport(report, request, pid, audit = false) {
  verifyOpen(request, report.open);
  const {time, outcome, display, cases} = report;
  const job = outcome.report;
  if (!Number.isSafeInteger(job.resource.worker_pid) || job.resource.worker_pid <= 0 ||
      job.resource.worker_pid === pid || !job.resource.received || !job.result_available ||
      job.state !== "completed" || typeof job.job_id !== "string" || !job.job_id.trim() ||
      outcome.current !== true || job.revision !== 2 || outcome.revision !== 2 ||
      !isDeepStrictEqual(report.request, request.cases) || cases.length !== request.cases.length) {
    throw Error("Missing fresh worker results");
  }
  if (!(time.ready > time.requested && time.requested <= time.solved && time.solved <= display.drawn.at &&
      display.drawn.at <= time.ready && time.elapsedMs === time.ready - time.requested &&
      report.settings?.grid === true && report.settings.labels === true &&
      display.drawn.grid === true && display.drawn.labels === true && display.drawn.colours > 0 &&
      Number.isSafeInteger(display.drawn.sequence) && Number.isSafeInteger(display.before) &&
      display.drawn.sequence > display.before && display.drawn.revision === 2 && display.job === job.job_id && selectedDrawing(request, display) &&
      display.table.length === 8)) throw Error("Missing measured displays");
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
    if (result.id !== item.id || result.converged !== 1 || result.outcome !== "converged") throw Error("Missing converged case " + item.id);
    const selection = workload(request, item, result.iterations);
    total += Object.values(selection.required).reduce((a,b) => a+b);
    if (audit) verifyCase(item, selection, result);
    return { id:item.id, ...selection };
  });
  if (total !== report.total) throw Error("Expected " + total + " published rows, saw " + report.total);
  verifyInventory(request, expected, report.quantities);
  const selected = expected.find(c => "load_case:" + c.id === display.basis);
  if (!Object.hasOwn(selected.required, display.colour)) throw Error("Unpublished colour for the selected case");
  checkRecording(report, request, job);
  if (audit) verifyWitnesses(report, request, expected);
  return expected;
}

export function privateRack(mode, head, launch, scratch, rack) {
  const {home,tmpdir} = createThrowawayHome(scratch);
  const file = path.join(home,"rack.json");
  const bytes = readFileSync(path.join(root, rackPath));
  if (digest(bytes) !== rack.sha256) throw Error("Changed model");
  writeFileSync(file, bytes, {flag:"wx", mode:0o400});
  const audit = mode === "probe" || mode === "exercise";
  // Why: A solve leaves unsaved work in this launch's disposable project.
  const plan = {window:"product", head, nonce:newNonce(), launch, file, rack, ending:"quit", discard:true,
    turn:audit, audit, background_session:mode === "rehearse-hidden"};
  return {home,tmpdir,plan,bytes};
}

export function checkTurn(report, images, requireCapture) {
  const {frames, region} = report.turn;
  const submitted = judgeFrames(frames);
  if (!(region.startMs === report.origin + frames[0].at && region.endMs === report.origin + frames.at(-1).at &&
        region.inputStartMs >= report.origin + report.time.ready && region.inputStartMs <= region.startMs &&
        frames[0].sequence > report.display.drawn.sequence)) throw Error("Unbound turn");
  if (!requireCapture) return submitted;
  if (!images || !isDeepStrictEqual(images.region,region) || !(images.readyMs > 0 && images.readyMs < region.inputStartMs)) {
    throw Error("Capture was not ready before this turn");
  }
  if (!images.rotates || !images.samples.every(({displayMs},i,all) =>
    displayMs >= region.startMs && displayMs <= region.endMs && (!i || displayMs > all[i-1].displayMs)) ||
      !verdict(images.samples, region).rotates) throw Error("No captured turn");
  return submitted;
}

async function launch(build, output, launch, request, mode) {
  const turn = mode === "probe";
  const directory = fresh(path.join(output, String(launch)));
  const scratch = fresh(path.join(directory, "window"));
  const {home,tmpdir,plan,bytes} = privateRack(mode, build.head, launch, scratch, request);
  const {audit,file} = plan;
  const app = installProduct(build, scratch).path;
  const script = path.join(scratch, "perf-driver.js");
  const source = driver();
  writeFileSync(script, source, {flag:"wx"});
  const samples = path.join(directory, "samples.jsonl");
  const reportPath = path.join(directory,"window.json");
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
    nonce:plan.nonce, head:build.head, driver:digest(source), images:captured, captureError:failure?.message});
  if (failures.length) throw Error(failures.join("\n") + " " + (report?.error ?? ""));
  if (sampled !== 0 || !readFileSync(file).equals(bytes)) throw Error("No sampling or changed file");
  if (report.displayEnd !== (mode === "rehearse-hidden" ? "submission" : "paint")) {
    throw Error("Missing display confirmation for " + mode);
  }
  const expected = checkReport(report, request, pid, audit);
  const {worker_pid:worker, worker_peak_footprint_bytes:maximum} = report.outcome.report.resource;
  const startMs = report.origin + report.time.requested;
  const endMs = audit ? report.turn.region.endMs : report.origin + report.time.ready;
  const memory = JSON.parse(python("--summarize", samples, "--start", startMs, "--end", endMs,
    "--worker", worker, ...(maximum ? ["--worker-peak", maximum] : [])));
  const time = {...report.time};
  if (turn) Object.assign(time, {limitMs:60000, verdict:time.elapsedMs > 60000 ? "not met" : "met"});
  let frames;
  if (audit) {
    try {
      const submitted = checkTurn(report, captured, turn);
      if (turn) frames = submitted;
    } catch (error) { failure ??= error; }
  }
  writeJSON(path.join(directory,"measurement.json"), {mode,time,memory,frames,expected,pid,worker});
  if (failure) throw failure;
  if (turn && !frames) throw Error("No captured turn");
  rmSync(scratch, {recursive:true});
  return {elapsedMs:Math.ceil(time.elapsedMs), peakBytes:memory.peakBytes,
    peakWithServicesBytes:memory.peakWithServicesBytes, pid, worker, runtimeMs:Date.now() - started};
}

async function main([mode, directory, out, ...extra]) {
  if (!directory || extra.length || (mode === "build" ? out !== undefined : !out)) {
    throw Error("Expected build DIRECTORY or MODE BUILD OUTPUT");
  }
  if (mode === "build") {
    execFileSync("python3", ["-B","-m","product.checks.performance.build",fresh(directory)], {cwd:root, stdio:"inherit"});
    return;
  }
  if (!["probe","rehearse","rehearse-hidden","exercise"].includes(mode)) throw Error("Unknown measurement");
  const head = run("git", "rev-parse", "HEAD");
  const machine = hardware();
  const turn = mode === "probe";
  if (turn && (machine.model !== "MacBook Air" || machine.chip !== "Apple M3" || machine.bytes !== 16 * 2 ** 30)) {
    throw Error("Probe requires a 16 GB M3 MacBook Air");
  }
  if (run("git","status","--porcelain","--untracked-files=all")) throw Error("Dirty checkout");
  const request = rack(head);
  const output = fresh(out);
  const build = readPerfBinding(directory, head);
  const record = {mode, head, instrument, sha256:build.sha256, machine, rack:request, samples:[],
    bundle:build.bundle, command:build.command, windows:build.windows, driver:digest(driver())};
  record.qualification = "Instrument diagnostic only. This build contains phase 4 work.";
  if (turn) record.omitted = {
    combinations:"This trial requests the three load cases only.",
    selectionDuring:"Outside the early probe.", selectionAfter:"Outside the early probe.",
    framesDuring:"Outside the early probe.", sort:"Outside this diagnostic.",
    filter:"Outside this diagnostic.", search:"Outside this diagnostic.",
  };
  const started = Date.now();
  try {
    const before = cpus();
    const sample = await launch(build, output, 1, request, mode);
    sample.hostBusyPercent = hostUsage(before,cpus());
    record.samples.push(sample);
    console.log(JSON.stringify(sample));
  } catch (error) {
    record.failure = error.message;
    throw error;
  } finally {
    record.runtimeMs = Date.now() - started;
    writeJSON(path.join(output, "result.json"), record);
  }
}

if (import.meta.main) await main(process.argv.slice(2));

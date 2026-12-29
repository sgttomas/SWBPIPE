#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import { chmodSync, copyFileSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { isDeepStrictEqual } from "node:util";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { callTool } from "./client.mjs";
import { hasEngineCheck } from "./engine-action.mjs";
import { choices, validateChoice, validateQuit } from "./choices.mjs";
import { judgedLaunch } from "./judged-launch.mjs";
import { createThrowawayHome } from "./launch-env.mjs";
import { newNonce } from "./launch-outcome.mjs";
import { productDriver } from "./session.mjs";
import { challenge, installProduct, productFailures } from "./product.mjs";
import { serveStub } from "./stub.mjs";

export const HERE = path.dirname(fileURLToPath(import.meta.url));
export const ROOT = path.resolve(HERE, "../../..");
const PIECE = /^DEL-\d{2}-\d{2}$/;
const ENDINGS = new Set(["quit", "kill"]);
const INVENTORIES = new Set(["controls", "regions", "unclassified"]);
const PRODUCT_INVENTORIES = new Set(["results messages", "layout rows", "drawing nodes", "drawing spans", "drawing symbols", "drawing shape",
  "drawing reactions", "drawing peak", "model selection", "model records", "inspector editor", "result row"]);
const STEP_FIELDS = new Set(["id", "requirements", "items", "expect", "call", "read", "click", "enter", "select", "scroll"]);
const nonempty = value => typeof value === "string" && value.trim() !== "";

const families = ["all", "displacement", "rotation", "force", "moment", "stress", "reaction", "other"];
const object = x => x !== null && typeof x === "object" && !Array.isArray(x);
const kind = x => nonempty(x) && /^[a-z][a-z0-9_]*$/.test(x);
const caseName = x => x === "unstated" || (nonempty(x) && /^(load_case|combination|envelope):\S/.test(x));

function csvView(view) {
  if (!object(view) || Object.keys(view).length !== 5 || !families.includes(view.family)
      || !["si", "stored"].includes(view.units) || typeof view.text !== "string" || !object(view.filters)) return false;
  const filters = { "Entity filter": nonempty, "Case filter": caseName, "Frame filter": nonempty, "Quantity filter": kind };
  if (!Object.entries(view.filters).every(([label, value]) => Object.hasOwn(filters, label) && filters[label](value))) return false;
  const keys = ["quantity", "entity", "case", "station", "frame", "component", "value",
    view.units === "si" ? "si_unit" : "unit", "source_value", "kind", "id", "sign_convention"];
  return view.sort === null || (Array.isArray(view.sort) && view.sort.length === 2
    && keys.includes(view.sort[0]) && ["ascending", "descending"].includes(view.sort[1]));
}

function csvRows(step, turns, references, solve) {
  const {csvRows: rows, csvView: view} = step;
  const selection = { ...view, sort: null, solve };
  if (object(rows)) {
    const original = references.get(rows.from);
    return Object.keys(rows).length === 2 && !!original && isDeepStrictEqual(original.selection, selection)
      && Array.isArray(rows.order) && rows.order.length === original.size && turns === original.turns
      && rows.order.every(i => Number.isSafeInteger(i) && i >= 0 && i < original.size)
      && new Set(rows.order).size === original.size;
  }
  if (Array.isArray(rows)) references.set(step.id, {selection, size:rows.length, turns});
  return Array.isArray(rows) && rows.length > 8 * turns && rows.length <= 8 * (turns + 1)
    && rows.every(row => Array.isArray(row) && row.length === 12 && row.every(cell => typeof cell === "string")
      && [0, 1, 4, 7, 10, 11].every(i => nonempty(row[i])) && caseName(row[2]) && kind(row[9]))
    && new Set(rows.map(row => row[10])).size === rows.length;
}

/** Every step file under `stepsDir`, found by walking it: one folder per piece, named for that piece. */
export function discover(stepsDir) {
  const files = [];
  for (const piece of readdirSync(stepsDir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    if (!piece.isDirectory() || !PIECE.test(piece.name)) throw new Error(`steps/${piece.name}: not a folder named for a piece of work`);
    for (const entry of readdirSync(path.join(stepsDir, piece.name), { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
      if (!entry.isFile() || !entry.name.endsWith(".json")) throw new Error(`steps/${piece.name}/${entry.name}: not a step file`);
      const file = `steps/${piece.name}/${entry.name}`;
      const document = JSON.parse(readFileSync(path.join(stepsDir, piece.name, entry.name), "utf8"));
      const target = document.window ?? "purpose-built";
      if (!["purpose-built", "product"].includes(target)) throw Error(`${file}: unknown window`);
      if (target === "product" && piece.name === "DEL-01-04") throw Error(`${file}: a runner test cannot demonstrate the product`);
      const { setup, supplied } = document;
      if (setup !== undefined && (target !== "product" || !Array.isArray(setup) || !setup.length)) {
        throw Error(`${file}: setup requires a list of product changes`);
      }
      const steps = validSteps(file, document);
      if (supplied !== undefined && (target !== "product" || supplied !== "cantilever" || setup !== undefined ||
        steps.some(step => step.solve || step.call || step.choose || step.restart || step.click === "Solve"))) {
        throw Error(`${file}: supplied results require a separate reader trial`);
      }
      const plan = { piece: piece.name, file, target, setup, supplied, steps };
      if (Object.hasOwn(document, "inspections")) {
        const entries = document.inspections;
        if (target !== "product" || !entries || typeof entries !== "object" || Array.isArray(entries)
          || !Object.keys(entries).length || supplied !== undefined) throw Error(file + ": invalid inspections");
        for (const [id, steps] of Object.entries(entries)) {
          if (!/^[a-z][a-z0-9-]*$/.test(id)) throw Error(file + ": invalid inspection name");
          inspectionSteps(file + " " + id, steps);
        }
        plan.inspections = entries;
      }
      files.push(plan);
    }
  }
  if (!files.length) throw new Error("no step files");
  return files;
}

function inspectionSteps(file, steps) {
  validSteps(file, { window: "product", steps });
  if (steps.some(s => s.restart || s.call || s.choose || s.requirements.length || s.items.length)) {
    throw Error(file + ": a separate inspection cannot use a file, tool, restart or coverage claim");
  }
  return steps;
}

/** Drive the extra observations of a disposable build separately from ordinary coverage. */
export async function inspectProduct({ app, driver, stage, head, pids, reportPath, inspections, id }) {
  if (!Object.hasOwn(inspections, id)) throw Error("Missing inspection " + id);
  const steps = inspectionSteps(id, inspections[id]);
  const plan = { nonce: newNonce(), head, launch: pids.size + 1, window: "product", discard: true,
    ending: "quit", inspection: id, steps: steps.map(actionOf) };
  const { report, pid, failures, stderr } = await judgedLaunch({
    app, driver, plan, ...createThrowawayHome(stage), reportPath,
  });
  if (failures.length) throw Error(id + " " + failures.join(", ") + "\n" + stderr);
  if (!Number.isSafeInteger(pid) || pid <= 0 || pids.has(pid)) throw Error(id + ": expected a fresh launch");
  pids.add(pid);
  const reasons = productFailures(plan, report, pid);
  if (reasons.length) throw Error(id + " " + reasons.join(", "));
  challenge(plan, report, pid);
  for (const [i, step] of steps.entries()) {
    const result = judgeRead(step, report.steps[i], pid, failures);
    if (!result.passed || result.falsified !== "failed") throw Error(id + " " + step.id + " " + result.reason);
  }
  return report;
}

function validSteps(file, document) {
  const steps = document?.steps;
  const saved = new Map();
  const solves = new Set();
  const running = new Set();
  let pending;
  if (!Array.isArray(steps) || !steps.length) throw new Error(`${file}: expected a nonempty "steps" list`);
  const ids = new Set();
  let turns = 0;
  const references = new Map();
  let afterRestart = false;
  let observedSince = false;
  for (const step of steps) {
    if (turns && !Object.hasOwn(step, "csvPage") && !Object.hasOwn(step, "csvView")) {
      throw Error(file + ": interrupted CSV walk");
    }
    if (Object.hasOwn(step, "restart")) {
      if (!ENDINGS.has(step.restart) || Object.keys(step).length !== 1) throw new Error(`${file}: a restart is {"restart": "quit" | "kill"}`);
      if (!observedSince) throw new Error(`${file}: each launch must read the window before it ends`);
      afterRestart = true;
      if (pending) throw Error(file + ": unreleased outcome before restart");
      solves.clear();
      references.clear();
      running.clear();
      observedSince = false;
      continue;
    }
    if (typeof step.id !== "string" || !step.id || ids.has(step.id)) throw new Error(`${file}: each step needs a unique id`);
    ids.add(step.id);
    const product = document.window === "product";
    for (const key of Object.keys(step)) {
      if (!STEP_FIELDS.has(key) && !(product && ["solve", "choose", "asks", "quit", "starts", "ended", "toolCheck", "csvFrom", "csvPage", "csvView", "csvRows", "holdOutcome"].includes(key))) throw new Error(`${file} ${step.id}: unknown step field "${key}"`);
    }
    for (const key of ["requirements", "items"]) if (!Array.isArray(step[key])) throw new Error(`${file} ${step.id}: "${key}" must be a list`);
    if (!Object.hasOwn(step, "expect")) throw new Error(`${file} ${step.id}: a step must state what it expects`);
    if (document.window === "product" && !Object.hasOwn(step, "read")) {
      throw Error(`${file} ${step.id}: a product step requires a window observation`);
    }
    if (!product && Object.hasOwn(step, "call") === Object.hasOwn(step, "read")) throw new Error(`${file} ${step.id}: a step either reads the window or calls a tool`);
    if (product && Object.hasOwn(step, "call") && (!nonempty(step.call?.tool) || !nonempty(step.call?.arguments?.request)
        || !Number.isSafeInteger(step.call?.arguments?.expected?.model))) {
      throw Error(`${file} ${step.id}: the client needs a named tool and request`);
    }
    if (product && (step.call || Object.hasOwn(step, "toolCheck")) && !hasEngineCheck(step)) {
      throw Error(`${file} ${step.id}: the Engine call needs a result check`);
    }
    if (Object.hasOwn(step, "solve") && ((!nonempty(step.click) && step.toolCheck?.effect !== "solve") ||
      !["revision", "job", "progress", "outcome"].every(key => nonempty(step.solve?.[key])))) {
      throw Error(`${file} ${step.id}: a solve observation needs its control and labels`);
    }
    const actions = ["click", "enter", "select", "scroll"].filter(key => Object.hasOwn(step, key));
    if (actions.length > 1 || (actions.length && step.call !== undefined)) throw new Error(`${file} ${step.id}: only one action per step`);
    const action = actions[0];
    if (Object.hasOwn(step, "choose")) validateChoice(step, saved);
    else if (Object.hasOwn(step, "quit")) validateQuit(step);
    else if (Object.hasOwn(step, "asks")) throw Error(`${file} ${step.id}: only a file choice or a quit can be asked about`);
    if (Object.hasOwn(step, "starts")) {
      if (step.starts !== true || step.click !== "Solve" || step.solve || step.holdOutcome) {
        throw Error(`${file} ${step.id}: only a plain Solve click can start a solve to follow`);
      }
      running.add(step.id);
    }
    if (Object.hasOwn(step, "ended") && !running.delete(step.ended)) {
      throw Error(`${file} ${step.id}: no earlier step in this launch started that solve`);
    }
    if (Object.hasOwn(step, "csvPage")) {
      if (step.csvPage !== true || step.click !== "Next" || !solves.size || turns >= 31
          || ["choose", "solve", "ended", "csvView", "csvRows"].some(key => Object.hasOwn(step, key))) {
        throw Error(file + ": expected a forward CSV page in this solve");
      }
      turns++;
    } else if (Object.hasOwn(step, "csvView") || Object.hasOwn(step, "csvRows")) {
      if (!turns || !step.choose?.csv || !csvView(step.csvView) || !csvRows(step, turns, references, step.csvFrom ?? [...solves].at(-1))) {
        throw Error(file + ": expected a complete CSV walk, view and reference rows");
      }
      turns = 0;
    }
    if (Object.hasOwn(step, "csvFrom") && (!step.choose?.csv || !solves.has(step.csvFrom))) {
      throw Error(`${file} ${step.id}: CSV source must name a previous solve in this launch`);
    }
    if (Object.hasOwn(step, "holdOutcome")) {
      if (step.holdOutcome !== true || pending || !solves.size || step.click !== "Solve" || step.solve)
        throw Error(file + ": expected one additional solve to hold");
      pending = step.id;
    }
    if (step.solve && Object.hasOwn(step.solve, "delayed")) {
      const late = step.solve.delayed;
      if (!pending || late?.start !== pending || !nonempty(late.target) || !nonempty(late.field)
          || step.click !== "Solve activity" || step.read !== "Preview" || step.expect !== "Earlier revision")
        throw Error(file + ": missing held solve or stale preview observation");
      pending = undefined;
    } else if (pending && step.solve) throw Error(file + ": solve already pending");
    if (step.solve) solves.add(step.id);
    if (action === "scroll" && (!nonempty(step.scroll) || step.scroll !== step.read)) {
      throw new Error(`${file} ${step.id}: scroll must name the label being read`);
    }
    if (action === "click" && !nonempty(step.click)) throw new Error(`${file} ${step.id}: missing button name`);
    if (action === "enter" || action === "select") {
      const target = step[action];
      if (!nonempty(target?.label) || typeof target.text !== "string" || Object.keys(target).length !== 2) {
        throw new Error(`${file} ${step.id}: ${action} needs a label and text`);
      }
    }
    if (step.read !== undefined) {
      const inventory = INVENTORIES.has(step.read?.list) || (product && PRODUCT_INVENTORIES.has(step.read?.list));
      if (!nonempty(step.read) && !(inventory && Object.keys(step.read).length === 1 && Array.isArray(step.expect))) {
        throw new Error(`${file} ${step.id}: expected a label or a window list with an expected array`);
      }
      if (step.read.list === "result row" && (step.expect.length !== 2 || !step.expect.every(nonempty))) {
        throw Error(`${file} ${step.id}: expected component and sign convention text`);
      }
      observedSince = true;
    }
  }
  if (turns) throw Error(file + ": unfinished CSV walk");
  if (pending) throw Error(file + ": unreleased solve outcome");
  if (afterRestart && !observedSince) throw new Error(`${file}: each launch must read the window before it ends`);
  return steps;
}

/** The scenario's launches: window steps between restarts share one launch, ended as the following restart says. */
export function launches(steps) {
  const found = [{ steps: [], calls: [], ending: "quit" }];
  for (const step of steps) {
    if (step.restart) {
      found.at(-1).ending = step.restart;
      found.push({ steps: [], calls: [], ending: "quit" });
    } else if (step.call && !step.read) {
      found.at(-1).calls.push(step);
    } else {
      found.at(-1).steps.push(step);
    }
  }
  return found;
}

/** Whether `observed` meets `expect`: equal text, or {"process": "launched"}, the launch's own process. */
export function meets(expect, observed, pid) {
  if (observed === undefined) return false;
  if (typeof expect === "string") return observed.value === expect;
  if (expect?.process === "launched") return Number.isInteger(pid) && observed.value === String(pid);
  return false;
}

/** The same expectation made false, so a step that could not fail is found. */
export function falsify(expect, pid) {
  if (typeof expect === "string") return `${expect} (falsified)`;
  return String((pid ?? 0) + 1);
}

/** The webview's instruction. Expected values stay in the parent process. */
export function actionOf({ csvPage, csvView, id, click, enter, select, scroll, read, call, solve, holdOutcome, starts, ended, quit }) {
  return { id, click, enter, select, scroll, read, call, solve, holdOutcome, starts, ended, quit,
    ...(csvPage || csvView ? { capturePage: true } : {}) };
}

export function judgeRead(step, done, pid, failures) {
  const list = step.read?.list;
  const label = list ? `Window ${list}` : step.read;
  const expect = list ? JSON.stringify(step.expect) : step.expect;
  const matching = done?.observed?.filter(entry => entry.label === label) ?? [];
  const observed = matching.length === 1 ? matching[0] : null;
  const reason = failures[0] ?? done?.error ?? (observed ? null : matching.length ? "ambiguous window result" : "nothing read from the window");
  const falsified = observed ? (meets(expect, { ...observed, value: falsify(expect, pid) }, pid) ? "passed" : "failed") : null;
  const met = reason === null && meets(expect, observed, pid);
  const passed = met && falsified === "failed";
  return { passed, falsified,
    reason: reason ?? (passed ? null : met ? "the step does not fail when its outcome is falsified" : `read ${JSON.stringify(observed.value)}`),
    observed: observed ? [{ label, value: observed.value, expected: typeof expect === "string" ? expect : String(pid), falsified }] : [] };
}

/** Build the window, with its test-only hook unless `hook` is false, and return the executable cargo reports. */
export function buildWindow({ targetDir, hook = true }) {
  const result = spawnSync("cargo", ["build", "--locked", ...(hook ? ["--features", "real-window"] : []), "--message-format=json-render-diagnostics",
    "--manifest-path", path.join(HERE, "window", "Cargo.toml")], {
    env: { ...process.env, CARGO_TARGET_DIR: targetDir }, encoding: "utf8", maxBuffer: 256 * 1024 * 1024, stdio: ["ignore", "pipe", "inherit"],
  });
  if (result.status !== 0) throw new Error(`the window did not build (cargo exited ${result.status ?? result.signal})`);
  const executables = result.stdout.split("\n").filter((line) => line.startsWith("{")).map((line) => JSON.parse(line))
    .filter((message) => message.reason === "compiler-artifact" && message.target?.name === "real-window-check" && message.executable)
    .map((message) => message.executable);
  if (executables.length !== 1) throw new Error(`expected one window executable from cargo, found ${executables.length}`);
  return executables[0];
}

async function runCall(step, stub, call) {
  const outcome = { observed: [], error: null, result: undefined };
  const before = stub?.received.length ?? 0;
  try {
    outcome.result = await call({ url: stub?.url ?? "http://127.0.0.1:9/", secret: stub?.secret ?? "none", name: step.call.tool, args: step.call.arguments });
  } catch (error) {
    outcome.error = error.message;
    return outcome;
  }
  const reached = stub?.received.slice(before) ?? [];
  if (reached.length !== 1 || reached[0].name !== step.call.tool || !isDeepStrictEqual(reached[0].arguments, step.call.arguments)) {
    outcome.error = "the stub did not receive, once, the tool name and arguments the client sent";
  } else if (!isDeepStrictEqual(reached[0].result, outcome.result)) {
    outcome.error = "the client reported a result the stub did not return";
  }
  return outcome;
}

/**
 * Run every step file under `stepsDir` against the window executable `app` and return the results document.
 * Each launch gets its own nonce and report path in a fresh run folder; each scenario a fresh home.
 */
export function run(options) {
  return execute(options);
}

export function runProduct({ build, head, invocation, stepsDir, homeRoot, log }) {
  if (build?.head !== head || !/^[0-9a-f]{40}$/.test(head) || !nonempty(invocation) || build.invocation !== invocation) {
    throw Error("The product build belongs to another invocation or revision");
  }
  return execute({ head, invocation, stepsDir, homeRoot, log, withStub: false }, build);
}

async function execute({ app, stepsDir, head, invocation, withStub = true, homeRoot = os.tmpdir(), log = console.log,
  launch = judgedLaunch, limitMs, call = callTool }, build) {
  const window = build ? "product" : "purpose-built";
  const files = discover(stepsDir).filter(file => file.target === window);
  if (!files.length) throw Error("No steps for the " + window + " window");
  if (build) {
    const first = files.findIndex(item => item.file === "steps/DEL-10-06/opening.json");
    if (first < 0) throw Error("Missing the first product step in DEL-10-06/opening.json");
    files.unshift(...files.splice(first, 1));
  }
  const runDir = mkdtempSync(path.join(homeRoot, "swbpipe-real-window-run-"));
  const results = { schema: "swbpipe-real-window-results/v1", window, head, invocation, launches: [], steps: [] };
  let stub;
  try {
    const driver = build ? productDriver(runDir) : path.join(HERE, "driver.js");
    const installed = build && installProduct(build, runDir);
    const copy = installed?.path ?? path.join(runDir, "real-window-check");
    if (!build) {
      copyFileSync(app, copy);
      chmodSync(copy, 0o755);
    }
    if (withStub) stub = await serveStub();
    let number = 0;
    const seen = new Set();
    for (const { piece, file, setup, supplied, steps } of files) {
      const { home, tmpdir } = createThrowawayHome(homeRoot);
      try {
        const chooser = choices(home, path.join(ROOT, "product/app/tests/fixtures"), steps);
        for (const [index, planned] of launches(steps).entries()) {
          let pid = null;
          let failures = [];
          let report = null;
          if (planned.steps.length) {
            number += 1;
            const plan = { nonce: newNonce(), head, launch: number, ending: planned.ending, window,
              ...(build && { discard: true, setup: index ? undefined : setup, supplied }),
              steps: planned.steps.map(step => ({...actionOf(step), choice: chooser.action(step.id)})) };
            const outcome = await launch({ app: copy, home, tmpdir, driver, plan,
              reportPath: path.join(runDir, `report-${number}.json`), ...(limitMs ? { limitMs } : {}) });
            ({ pid, failures, report } = outcome);
            if (build) {
              const checked = {...plan, steps: plan.steps.map((action, i) =>
                ({...action, toolCheck: planned.steps[i].toolCheck, asks: planned.steps[i].asks}))};
              failures = [...failures, ...productFailures(checked, report, pid)];
              if (!failures.length) challenge(checked, report, pid);
            }
            if (pid !== null && seen.has(pid)) failures = [...failures, `LAUNCH-PROCESS-REUSED: process ${pid} served an earlier launch`];
            if (pid !== null) seen.add(pid);
            results.launches.push({ file, launch: number, ending: planned.ending, pid, status: outcome.status, signal: outcome.signal, failures,
              ...(build && { executable: installed.sha256, identity: report?.identity, opened: report?.opened,
                supplied: report?.supplied,
                actions: report?.steps?.map(({ id, tool, solve, held, started, ended, quit, choice, table }) => ({
                  id, tool, solve, held, started, ended, quit, table, choice: failures.length ? undefined : chooser.receipt(id, choice),
                })) }) });
            for (const failure of failures) log(`launch ${number} of ${file}: ${failure}`);
          }
          for (const step of planned.steps) {
            const done = report?.steps?.filter(entry => entry.id === step.id) ?? [];
            record(results, log, { piece, file, step, ...judgeRead(step, done.length === 1 ? done[0] : null, pid, failures) });
          }
          for (const step of planned.calls) {
            const outcome = await runCall(step, stub, call);
            const falsified = outcome.error ? null : (isDeepStrictEqual({ falsified: outcome.result }, step.expect) ? "passed" : "failed");
            const met = outcome.error === null && isDeepStrictEqual(outcome.result, step.expect);
            const passed = met && falsified === "failed";
            record(results, log, { piece, file, step, passed,
              reason: outcome.error ?? (passed ? null : met ? "the step does not fail when its outcome is falsified" : "the result differs from the expected one"),
              observed: outcome.error ? [] : [{ label: `tool ${step.call.tool}`, value: JSON.stringify(outcome.result), expected: JSON.stringify(step.expect), falsified }],
              falsified });
          }
        }
      } finally {
        rmSync(home, { recursive: true, force: true });
      }
    }
  } finally {
    await stub?.close();
    rmSync(runDir, { recursive: true, force: true });
  }
  return results;
}

// Why: The hosted reader retains only the tail. A later success can hide the first failure.
export function firstFailure(results) {
  const step = results.steps.find(entry => entry.status !== "passed");
  const launch = results.launches.find(entry => entry.failures.length);
  const messages = [];
  if (step) messages.push(`step ${step.file} ${step.id}: ${step.reason}`);
  if (launch) messages.push(`launch ${launch.launch} of ${launch.file}: ${launch.failures[0]}`);
  return messages.map(message => message.replace(/[\r\n]+/g, " ").slice(0, 450)).join(" | ");
}

export function record(results, log, { piece, file, step, passed, reason, observed, falsified }) {
  results.steps.push({ file, piece, id: step.id, requirements: step.requirements, items: step.items,
    status: passed ? "passed" : "failed", observed, falsified, reason });
  log(`step ${file} ${step.id}: ${passed ? "passed" : `not met (${reason})`}`);
}

function option(argv, name) {
  const index = argv.indexOf(name);
  if (index === -1) return undefined;
  if (index + 1 >= argv.length) throw new Error(`${name} needs a value`);
  return argv[index + 1];
}

async function main(argv) {
  const head = option(argv, "--head") ?? spawnSync("git", ["rev-parse", "HEAD"], { cwd: ROOT, encoding: "utf8" }).stdout.trim();
  if (!/^[0-9a-f]{40}$/.test(head)) throw new Error("the checked head is not a commit");
  const app = option(argv, "--app") ?? buildWindow({ targetDir: process.env.REAL_WINDOW_TARGET ?? path.join(os.tmpdir(), "swbpipe-real-window-target") });
  const results = await run({ app, head, stepsDir: path.resolve(option(argv, "--steps") ?? path.join(HERE, "steps")),
    invocation: option(argv, "--invocation") ?? newNonce(), withStub: !argv.includes("--without-stub") });
  const out = option(argv, "--results");
  if (out) writeFileSync(out, `${JSON.stringify(results, null, 2)}\n`);
  const failed = results.steps.filter((step) => step.status !== "passed").length + results.launches.filter((entry) => entry.failures.length).length;
  return failed ? 1 : 0;
}

if (import.meta.main) {
  main(process.argv.slice(2)).then((code) => { process.exitCode = code; }, (error) => {
    console.error(`real-window runner: ${error.message}`);
    process.exitCode = 2;
  });
}

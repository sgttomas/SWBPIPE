#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { judgedLaunch } from "./judged-launch.mjs";
import { createThrowawayHome } from "./launch-env.mjs";
import { newNonce, windowLaunchFailures } from "./launch-outcome.mjs";
import { ledger as ledgerRows, registers, report, requirements } from "./report.mjs";
import { buildWindow, discover, HERE, meets, ROOT, run } from "./run.mjs";
import { createHash } from "node:crypto";
import { installProduct } from "./product.mjs";

const checked = [];
const problems = [];

function expect(name, condition, detail = "") {
  if (condition) checked.push(name);
  else problems.push(`${name}${detail ? `: ${detail}` : ""}`);
}

function unitTests() {
  const files = readdirSync(HERE).filter((name) => name.endsWith(".test.mjs")).sort().map((name) => path.join(HERE, name));
  const result = spawnSync(process.execPath, ["--test", "--test-reporter=tap", ...files], { cwd: ROOT, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  const count = (key) => Number(result.stdout.match(new RegExp(`^# ${key} (\\d+)$`, "m"))?.[1] ?? Number.NaN);
  const [tests, pass, fail] = ["tests", "pass", "fail"].map(count);
  console.log(`unit tests: ${pass} of ${tests} passed, ${fail} not passed`);
  expect("unit tests of the runner, driver, client and report", result.status === 0 && pass > 0 && fail === 0 && pass === tests,
    `node --test exited ${result.status}`);
  return Number.isFinite(pass) ? pass : 0;
}

function withSteps(work, extra, { fresh = false } = {}) {
  const folder = path.join(work, `steps-${checked.length + problems.length}`);
  if (fresh) mkdirSync(folder);
  else cpSync(path.join(HERE, "steps"), folder, { recursive: true });
  for (const [file, document] of Object.entries(extra)) {
    mkdirSync(path.dirname(path.join(folder, file)), { recursive: true });
    writeFileSync(path.join(folder, file), JSON.stringify(document));
  }
  return folder;
}

async function evidenceTrials(work, app, head) {
  const { home, tmpdir } = createThrowawayHome(work);
  const launch = async (number, reportPath) => {
    const plan = { nonce: newNonce(), head, launch: number, ending: "quit", steps: [{ id: "count", read: "Count" }] };
    return { plan, outcome: await judgedLaunch({ app, home, tmpdir, driver: path.join(HERE, "driver.js"), plan, reportPath }) };
  };
  const first = await launch(1, path.join(work, "evidence-1.json"));
  const second = await launch(2, path.join(work, "evidence-2.json"));
  expect("two real launches give fresh evidence", !first.outcome.failures.length && !second.outcome.failures.length,
    [...first.outcome.failures, ...second.outcome.failures].join("; "));
  const judge = (report, plan = second.plan) => windowLaunchFailures({ ending: "quit", status: 0, signal: null, timedOut: false, census: { resolved: true },
    report, nonce: plan.nonce, head: plan.head, launch: plan.launch });
  expect("the real evidence passes as it stands", judge(second.outcome.report).length === 0);
  expect("a removed result fails", judge(null).some((reason) => reason.startsWith("LAUNCH-NO-REPORT")));
  expect("a result from another revision fails", judge({ ...second.outcome.report, head: "0".repeat(40) }).some((r) => r.startsWith("LAUNCH-REPORT-OTHER-REVISION")));
  expect("an earlier result replayed at the same revision fails", judge(first.outcome.report).some((r) => r.startsWith("LAUNCH-REPORT-NOT-THIS-RUN")));
  const shown = second.outcome.report?.steps?.[0]?.observed?.[0];
  expect("a changed value fails its step", meets(shown?.value ?? "", shown) && !meets(shown?.value ?? "", { ...shown, value: `${shown?.value}1` }));
  const stale = await judgedLaunch({ app, home, tmpdir, driver: path.join(HERE, "driver.js"), plan: { ...second.plan, nonce: newNonce(), launch: 3 },
    reportPath: path.join(work, "evidence-2.json") });
  expect("a launch whose report path already holds evidence is refused", stale.pid === null && stale.failures.some((r) => r.startsWith("LAUNCH-REFUSED-STALE-REPORT")));
}

function claimEverything(results, rows) {
  const witness = results.steps.find((step) => step.status === "passed" && step.falsified === "failed" && step.observed.length);
  const steps = rows.map((row) => ({ ...witness, id: `claims-${row.item}`, requirements: row.requirements, items: [row.item] }));
  return { ...results, steps };
}

const passedAll = (results) => results.steps.every((step) => step.status === "passed") && results.launches.every((entry) => !entry.failures.length);
const read = (id, label, value) => ({ id, requirements: [], items: [], read: label, expect: value });

async function fieldTrials(work, app, head) {
  const checks = [
    ["button", "Push", "Push", {}, "one label"],
    ["reset", "Reset", "Reset", {}, "one label"],
    ["checkbox", "Agree", "on", {}, "one label"],
    ["radio", "Pick", "on", {}, "one value"],
    ["hidden-label", "Hidden field", "undisplayed label", {}, "one label"],
    ["hidden-id", "Hidden name", "hidden name", {}, "one label"],
    ["ambiguous", "Repeated", "A", {}, "found 2"],
    ["covered", "Behind", "Covered", {}, "covered"],
    ["still-covered", "Behind", "Covered", { scroll: "Behind" }, "covered"],
    ["not-scrolled", "Last value", "End", {}, "off screen"],
    ["read-only", "Locked", "Fixed", { enter: { label: "Locked", text: "Fixed" } }, "editable field"],
    ["number", "Count limit", "", { enter: { label: "Count limit", text: "invalid" } }, "refused the entry"],
    ["multiple", "Several", "One", { select: { label: "Several", text: "One" } }, "single choice"],
    ["hidden-option", "Direction", "East", { select: { label: "Direction", text: "South" } }, "unavailable"],
    ["disabled", "Count", "0", { click: "Unavailable" }, "disabled"],
    ["inert", "Count", "0", { click: "Inactive" }, "disabled"],
    ["unlisted", { list: "unclassified" }, [["main", "Driver trial"], ["h1", "Real-window check"]], {}, "read "],
  ];
  const files = Object.fromEntries(checks.map(([id, label, value, action]) => [`DEL-99-95/${id}.json`, { steps: [
    { ...read("open", "Count", "0"), click: "Details" },
    { ...read("more", "Selection", "Cleared"), click: "Clear" },
    { ...read(id, label, value), ...action },
  ] }]));
  const actual = await run({ app, head, invocation: newNonce(), stepsDir: withSteps(work, files, { fresh: true }) });
  for (const [id, , , , reason] of checks) {
    const step = actual.steps.find(step => step.id === id);
    expect(`the ${id} trial fails on the intended observation`, step?.status === "failed" && step.reason.includes(reason),
      step?.reason ?? "failure not detected");
  }
}

async function main() {
  const head = spawnSync("git", ["rev-parse", "HEAD"], { cwd: ROOT, encoding: "utf8" }).stdout.trim();
  if (!/^[0-9a-f]{40}$/.test(head)) throw new Error("the checked head is not a commit");
  const units = unitTests();
  const work = mkdtempSync(path.join(os.tmpdir(), "swbpipe-real-window-check-"));
  try {
    const targetDir = process.env.REAL_WINDOW_TARGET ?? path.join(os.tmpdir(), "swbpipe-real-window-target");
    const app = path.join(work, "real-window-check");
    copyFileSync(buildWindow({ targetDir }), app);

    let refused = false;
    try {
      installProduct({ app, sha256: createHash("sha256").update(readFileSync(app)).digest("hex") }, path.join(work, "substitution"));
    } catch (error) {
      refused = error.message.includes("Missing product test hook or command");
    }
    expect("the purpose-built application cannot serve as the product", refused);

    const invocation = newNonce();
    const results = await run({ app, stepsDir: path.join(HERE, "steps"), head, invocation });
    expect("every repository step passes in the real window", passedAll(results));
    expect("the results are this invocation's, at the checked head", results.head === head && results.invocation === invocation);
    const pids = results.launches.map((entry) => entry.pid);
    expect("each launch is a new process", pids.every(Number.isInteger) && new Set(pids).size === pids.length);
    expect("a step continues after an orderly quit and after a forced kill",
      results.launches.some((entry) => entry.ending === "quit" && entry.status === 0 && entry.signal === null)
      && results.launches.some((entry) => entry.ending === "kill" && entry.signal === "SIGKILL"));
    expect("each passing step fails when its outcome is falsified", results.steps.every((step) => step.falsified === "failed"));
    expect("the scripted call reaches the stub", results.steps.some((step) => step.observed[0]?.label?.startsWith("tool ") && step.status === "passed"));

    await evidenceTrials(work, app, head);
    await fieldTrials(work, app, head);

    const prd = readFileSync(path.join(ROOT, "docs/PRD.md"), "utf8");
    const { ledger, deliverables } = registers();
    const product = report({ prd, ledger, deliverables, results, window: "product" });
    expect("the product report names every requirement before any product-window step", product.unproved.length === requirements(prd).length);
    const ids = new Set(requirements(prd).map((entry) => entry.id));
    const rows = ledgerRows(ledger).filter((row) => row.requirements.some((id) => ids.has(id)));
    const claimed = claimEverything(results, rows);
    const coverage = Object.fromEntries(rows.map((row) => [row.item, { observe: [claimed.steps[0].observed[0].label] }]));
    const proved = report({ prd, ledger, deliverables, results: claimed, window: "purpose-built", coverage });
    const unearned = report({ prd, ledger, deliverables, results: claimed, window: "product", coverage });
    const undeclared = report({ prd, ledger, deliverables, results: claimed, window: "purpose-built" });
    expect("real-window evidence earns nothing for an item with no declared observation",
      undeclared.unproved.length === requirements(prd).length);
    expect("real-window evidence claiming every item proves them in its own window but earns nothing in the product report",
      proved.unproved.every((entry) => entry.reason === "no assigned items") && unearned.unproved.length === requirements(prd).length,
      `${proved.unproved.length} unproved in its own window`);
    console.log(`product report: ${product.unproved.length} requirements unproved, ${product.missingAssignments.length} missing assignments`);

    const control = await run({ app, head, invocation: newNonce(),
      stepsDir: withSteps(work, { "DEL-99-98/control.json": { steps: [read("built-to-fail", "Count", "999")] } }) });
    const failing = control.steps.filter((step) => step.status !== "passed").map((step) => step.id);
    expect("a step built to fail fails the run, and only it", failing.length === 1 && failing[0] === "built-to-fail", JSON.stringify(failing));

    const adverse = await run({ app, head, invocation: newNonce(), stepsDir: withSteps(work, {
      "DEL-99-96/entry.json": { steps: [
        { ...read("wrong-member", "Member", "D-22"), enter: { label: "Member", text: "C-17" } },
        { ...read("wrong-direction", "Direction", "East"), select: { label: "Direction", text: "West" } },
        read("hidden-control", { list: "controls" }, [["button", "Add one"], ["tab", "Details"], ["menuitem", "Clear"]]),
        read("missing-region", { list: "regions" }, [["region", "Entry"]]),
      ] },
      "DEL-99-96/refusal.json": { steps: [
        { ...read("disabled-choice", "Direction", "East"), select: { label: "Direction", text: "None" } },
      ] },
    }, { fresh: true }) });
    expect("wrong field and option values and wrong lists fail on the readings", adverse.steps.length === 5 &&
      adverse.steps.slice(0, 4).every(step => step.status === "failed" && step.reason?.startsWith("read ")));
    expect("choosing a disabled option fails even with the unchanged value expected",
      adverse.steps.at(-1)?.status === "failed" && adverse.steps.at(-1)?.reason?.includes('option "None" is unavailable'));

    const second = await run({ app, head, invocation: newNonce(),
      stepsDir: withSteps(work, { "DEL-99-99/second.json": { steps: [read("second-file", "Count", "0")] } }) });
    const files = (found) => [...new Set(found.steps.map((step) => step.file))].sort();
    expect("a second step file in its own folder runs with no other file of the runner changed",
      passedAll(second) && JSON.stringify(files(second)) === JSON.stringify([...files(results), "steps/DEL-99-99/second.json"].sort()),
      JSON.stringify(files(second)));

    const unserved = await run({ app, head, invocation: newNonce(), stepsDir: path.join(HERE, "steps"), withStub: false });
    const calls = unserved.steps.filter((step) => step.reason !== null && !step.observed.length);
    expect("the scripted call fails when no stub is served", calls.length > 0 && !passedAll(unserved));

    const hookless = path.join(work, "hookless");
    copyFileSync(buildWindow({ targetDir, hook: false }), hookless);
    const blind = await run({ app: hookless, head, invocation: newNonce(), limitMs: 8000,
      stepsDir: withSteps(work, { "DEL-99-97/one.json": { steps: [read("hookless", "Count", "0")] } }, { fresh: true }) });
    expect("a window built without the test-only hook cannot pass", !passedAll(blind) && blind.launches.every((entry) => entry.failures.length));

    const productFiles = discover(path.join(HERE, "steps")).filter(file => file.target === "product");
    if (productFiles.length) {
      const expected = productFiles.flatMap(file => file.steps.filter(step => !step.restart));
      const result = spawnSync("python3", ["-B", "-m", "product.checks.real-window.product_window"], {
        cwd: ROOT, encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "inherit"],
      });
      const lines = result.stdout.trim().split("\n");
      const summary = lines.pop();
      for (const line of lines) console.log(line);
      if (result.status !== 0) throw Error(`Product-window check failed: ${summary}`);
      const counts = JSON.parse(summary);
      expect("every product step ran at this head", counts.passed === expected.length && counts.failed === 0 && counts.skipped === 0);
    }
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
  for (const problem of problems) console.log(`not met: ${problem}`);
  console.log(JSON.stringify({ passed: units + checked.length, failed: problems.length, skipped: 0 }));
  return problems.length ? 1 : 0;
}

main().then((code) => { process.exitCode = code; }, (error) => {
  console.error(`real-window check: ${error.message}`);
  process.exitCode = 1;
});

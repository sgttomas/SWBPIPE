// The native-smoke driver's wait and solve-failure report, without the app:
// `driver.js` is evaluated against a fake window, DOM and IPC and hands its
// helpers to the test instead of running.
//
//   node --test apps/desktop/native-smoke/driver.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const source = readFileSync(new URL("./driver.js", import.meta.url), "utf8");

function load({ shown = {}, record = null, pool = null, poolError = null, projectRows = [], onMenu = null, commands = {}, clock = Date } = {}) {
  const logs = [];
  const elements = new Map(Object.entries(shown).map(([id, value]) => [id, { textContent: value, getAttribute: () => null }]));
  // The model tree's project rows, `tree-row-project-<encoded id>`, in order; the
  // caller may replace the array's contents to change what the window shows.
  const rowElements = () => projectRows.map((id) => {
    const testId = `tree-row-project-${encodeURIComponent(id)}`;
    return { textContent: id, getAttribute: (name) => (name === "data-testid" ? testId : null) };
  });
  const byPrefix = (selector) => /^\[data-testid\^="(.*)"\]$/.exec(selector)?.[1];
  if (record) {
    const href = `data:application/json;charset=utf-8,${encodeURIComponent(JSON.stringify(record, null, 2))}`;
    elements.set("solve-job-export-link", { textContent: "Solve job JSON", getAttribute: (name) => (name === "href" ? href : null) });
  }
  const invoke = async (command, args) => {
    if (command === "native_smoke_log") { logs.push(args.line); return null; }
    if (command === "get_memory_pool_status") { if (poolError) throw new Error(poolError); return pool; }
    if (command === "native_smoke_menu" && onMenu) { onMenu(args.commandId); return null; }
    if (Object.hasOwn(commands, command)) return commands[command](args);
    throw new Error(`unexpected command ${command}`);
  };
  const hooks = {};
  const context = {
    __SWBPIPE_NATIVE_SMOKE_DRIVER_TEST__: hooks,
    __TAURI_INTERNALS__: { invoke },
    CSS: { escape: (value) => value },
    document: {
      querySelector: (selector) => {
        const prefix = byPrefix(selector);
        if (prefix !== undefined) return rowElements().find((row) => row.getAttribute("data-testid").startsWith(prefix)) ?? null;
        return elements.get(/^\[data-testid="(.*)"\]$/.exec(selector)?.[1]) ?? null;
      },
      querySelectorAll: (selector) => {
        const prefix = byPrefix(selector);
        if (prefix !== undefined) return rowElements().filter((row) => row.getAttribute("data-testid").startsWith(prefix));
        // An exact test id: every element shown with it (a value given as a list is several elements).
        const id = /^\[data-testid="(.*)"\]$/.exec(selector)?.[1];
        const value = id === undefined ? undefined : shown[id];
        return value === undefined ? [] : (Array.isArray(value) ? value : [value]).map((textContent) => ({ textContent, getAttribute: () => null }));
      }
    },
    setTimeout,
    Date: clock,
    performance,
    Promise
  };
  context.window = context;
  vm.runInNewContext(source, context);
  return { hooks, logs, elements };
}

// A refusal as the product shows it (SolvePanel, memoryPool.ts) and records it.
const REFUSAL = { kind: "headroom_insufficient", required_bytes: 266096640, available_bytes: 89243648 };
const POOL = {
  pool_bytes: 17179869184, invocation_budget_bytes: 12884901888, reserved_bytes: 0, running_workers: 0, queued_jobs: 0, running_jobs: 0,
  headroom: { available_bytes: 91000000, pressure: "normal", sample_age_ms: 40 }, last_refusal: REFUSAL
};
const FAILED = {
  "solve-job-summary": "state=failed; events=3; result_rows=0; cancellation_requested=false",
  "solve-job-error": "RESOURCE_UNAVAILABLE: Not enough available memory on this Mac right now (free plus reclaimable file cache and purgeable memory, less the kernel's reserve): needs 253.77 MiB, 85.11 MiB available.",
  "solve-job-resource-refusal": "Refused by the native memory pool: Not enough available memory on this Mac right now (free plus reclaimable file cache and purgeable memory, less the kernel's reserve): needs 253.77 MiB, 85.11 MiB available. No result was published.",
  "solve-job-resource": "budget=12 GiB (intake and solve worker cap); pool=16 GiB; route=not granted; refusal=headroom_insufficient"
};

test("waitFor rethrows a probe's error at once instead of waiting out the timeout", async () => {
  const { hooks } = load();
  const started = Date.now();
  await assert.rejects(hooks.waitFor("x", () => { throw new Error("state=failed"); }, 60000), /^Error: state=failed$/);
  assert.ok(Date.now() - started < 1000);
});

test("waitFor still returns a probe's value and times out with the same message", async () => {
  const { hooks } = load();
  let calls = 0;
  assert.equal(await hooks.waitFor("x", () => (++calls >= 2 ? "seen" : null), 5000), "seen");
  await assert.rejects(hooks.waitFor("never", () => null, 150), { message: "timed out after 150 ms waiting for never" });
});

test("a failed solve is reported with its refusal code, required and headroom bytes and pressure", async () => {
  const { hooks, logs } = load({ shown: FAILED, record: { resource: { queue_reason: null, refusal: REFUSAL } }, pool: POOL });
  const error = await hooks.waitForSolve("demo/sparse solve completed", () => {
    const summary = FAILED["solve-job-summary"];
    if (/state=(failed|cancelled)/.test(summary)) throw Object.assign(new Error(`demo/sparse: ${summary}`), { hard: true });
    return false;
  }, 300000).then(() => null, (caught) => caught);
  assert.ok(error);
  assert.equal(error.hard, true);
  assert.match(error.message, /^demo\/sparse: state=failed; /);
  assert.match(error.message, /error="RESOURCE_UNAVAILABLE: Not enough available memory on this Mac right now \(free plus reclaimable file cache and purgeable memory, less the kernel's reserve\): needs 253\.77 MiB, 85\.11 MiB available\."/);
  assert.match(error.message, /reason code=headroom_insufficient \(job refusal\); required_bytes=266096640; headroom_bytes=89243648/);
  assert.match(error.message, /memory pool now: headroom_bytes=91000000; pressure=normal; sample_age_ms=40; queued_jobs=0; running_jobs=0; running_workers=0/);
  assert.deepEqual(JSON.parse(JSON.stringify(error.solve_job.reason)), { source: "job refusal", code: "headroom_insufficient", required_bytes: 266096640, headroom_bytes: 89243648, pressure: null, typed: REFUSAL });
  assert.equal(logs.length, 1);
  assert.ok(logs[0].startsWith("demo/sparse solve completed: solve job: summary=\"state=failed;"));
});

test("a solve still queued at the timeout names its queue reason", async () => {
  const queued = { kind: "worker_limit_reached", running: 1, limit: 1 };
  const shown = {
    "solve-job-summary": "state=queued; events=1; result_rows=0; cancellation_requested=false",
    "solve-job-queue-reason": "Waiting in the queue: 1 solve worker is already running (limit 1); this solve waits until one finishes."
  };
  const { hooks } = load({ shown, record: { resource: { queue_reason: queued, refusal: null } }, pool: { ...POOL, queued_jobs: 1, running_jobs: 1, running_workers: 1, last_refusal: null } });
  await assert.rejects(hooks.waitForSolve("blank solve", () => false, 150), (error) => {
    assert.match(error.message, /^timed out after 150 ms waiting for blank solve; solve job: summary="state=queued;/);
    assert.match(error.message, /queue_reason="Waiting in the queue: 1 solve worker is already running/);
    assert.match(error.message, /reason code=worker_limit_reached \(job queue reason\); required_bytes=null; headroom_bytes=null/);
    assert.match(error.message, /queued_jobs=1; running_jobs=1; running_workers=1/);
    return true;
  });
});

test("a slow solve with no reason says so, and a failed pool read is reported, not thrown", async () => {
  const shown = { "solve-job-summary": "state=running; events=2; result_rows=0; cancellation_requested=false" };
  const { hooks } = load({ shown, poolError: "no such command" });
  await assert.rejects(hooks.waitForSolve("slow solve", () => false, 150), (error) => {
    assert.match(error.message, /summary="state=running;/);
    assert.match(error.message, /job record not readable; reason: none reported; memory pool status: no such command$/);
    return true;
  });
});

test("a refused worker growth reports the pool's verdict as its cause", () => {
  const { hooks } = load();
  const growth = { kind: "worker_growth_refused", granted_bytes: 100, requested_bytes: 300, cause: { kind: "pressure_elevated", level: "critical" } };
  const { fields, text } = hooks.composeSolveDiagnostics({}, { queue_reason: null, refusal: growth }, POOL);
  assert.equal(fields.reason.code, "worker_growth_refused/pressure_elevated");
  assert.equal(fields.reason.required_bytes, 300);
  assert.match(text, /required_bytes=300; headroom_bytes=null; pressure=critical/);
});

test("a solve job that ended refused, failed or cancelled fails the wait at once, with its refusal and reason code", async () => {
  // As the smoke saw it: the native memory pool refused the solve worker's growth.
  const growth = { kind: "worker_growth_refused", granted_bytes: 0, requested_bytes: 67108864, cause: { kind: "headroom_insufficient", required_bytes: 67108864, available_bytes: 0 } };
  const refused = {
    "solve-job-summary": "state=refused; events=2; result_rows=0; cancellation_requested=false",
    "solve-job-resource-refusal": "Refused by the native memory pool: Not enough available memory on this Mac right now (free plus reclaimable file cache and purgeable memory, less the kernel's reserve): needs 64 MiB, 0 MiB available. No result was published."
  };
  for (const [shown, state] of [[refused, "refused"], [FAILED, "failed"], [{ "solve-job-summary": "state=cancelled; events=2; result_rows=0; cancellation_requested=true" }, "cancelled"]]) {
    const { hooks } = load({ shown, record: { resource: { queue_reason: null, refusal: state === "refused" ? growth : null } }, pool: POOL });
    const started = Date.now();
    // The timeout here is the test's bound: a wait that only times out fails the test.
    await assert.rejects(hooks.waitForSolve("demo/dense_scrutiny solve completed", hooks.solveDone("demo/dense_scrutiny", "project-1", null), 3000), (error) => {
      assert.doesNotMatch(error.message, /timed out/, state);
      assert.match(error.message, new RegExp(`^demo/dense_scrutiny: state=${state}; `), state);
      if (state === "refused") {
        assert.match(error.message, /refusal="Refused by the native memory pool: Not enough available memory on this Mac right now \(free plus reclaimable file cache and purgeable memory, less the kernel's reserve\): needs 64 MiB, 0 MiB available\. No result was published\."/);
        assert.match(error.message, /reason code=worker_growth_refused\/headroom_insufficient \(job refusal\); required_bytes=67108864; headroom_bytes=0/);
        assert.equal(error.solve_job.reason.code, "worker_growth_refused/headroom_insufficient");
      }
      return true;
    });
    assert.ok(Date.now() - started < 1000, `${state}: failed at once`);
  }
  // A job still cancelling has not ended: the wait goes on.
  const { hooks } = load({ shown: { "solve-job-summary": "state=cancelling; events=2; result_rows=0; cancellation_requested=true" } });
  assert.equal(hooks.solveDone("x", "project-1", null)(), false);
});

// Run 2 of the #1634 smoke at 4847f14b13: Create closed the units dialog while the
// blank's native create was still in flight, so the tree still showed the project
// opened before it. The driver read that row as the blank's id and authored at
// once; the first edit landed in the previous project and superseded the create.
test("after New Blank's Create, the blank's id is read only once the blank has replaced the previous project", async () => {
  const previous = "project:exact-pressure-connected-fixture";
  const blank = "project:blank-local-20261025t215818z";
  const projectRows = [previous];
  const { hooks, elements } = load({ shown: { "local-project-message": "Opened model document exact_pressure_authoring_model.json (6826 bytes; schema_version 0.9.0, current)." }, projectRows });
  const status = elements.get("local-project-message");
  const waited = hooks.awaitBlankProject(previous, 5000);
  // The create is still in flight: the tree shows the previous project.
  await new Promise((resolve) => setTimeout(resolve, 300));
  // The create's status line can be seen before the tree's next paint.
  status.textContent = "Created blank local model document without fixture entities, engineering values or external file copies.";
  await new Promise((resolve) => setTimeout(resolve, 300));
  projectRows.splice(0, projectRows.length, blank);
  assert.equal(await waited, blank);
});

test("a blank create that failed ends the wait at once with its message; one that never lands times out naming the tree", async () => {
  const previous = "project:exact-pressure-connected-fixture";
  const { hooks } = load({ shown: { "local-project-message": "Blank create failed: Error: PROJECT-STORE-UNAVAILABLE" }, projectRows: [previous] });
  const started = Date.now();
  await assert.rejects(hooks.awaitBlankProject(previous, 3000), { message: /^Blank create failed: Error: PROJECT-STORE-UNAVAILABLE; message="Blank create failed/ });
  assert.ok(Date.now() - started < 1000);
  // New Blank's other endings that did not create it (PR 644, C) end the wait at once too.
  for (const ending of [
    "Not created: the model's hash could not be computed, so nothing was written. Choose New Blank again.",
    "The create's reply could not be verified: PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the reply's hashes do not match what was written. The store may hold this write, as the new blank project \"Untitled\" (project:blank-local-x); this window did not open it and kept the working model."
  ]) {
    const refused = load({ shown: { "local-project-message": ending }, projectRows: [previous] });
    const at = Date.now();
    await assert.rejects(refused.hooks.awaitBlankProject(previous, 3000), { message: new RegExp(`^${ending.slice(0, 40).replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}`) });
    assert.ok(Date.now() - at < 1000);
  }
  const superseded = load({ shown: { "local-project-message": "Opened model document exact_pressure_authoring_model.json." }, projectRows: [previous] });
  await assert.rejects(superseded.hooks.awaitBlankProject(previous, 150),
    { message: `timed out after 150 ms waiting for blank project in the tree in place of ${previous}; message="Opened model document exact_pressure_authoring_model.json."; tree projects=["${previous}"]` });
});

// Run 1 of the A2 smoke at 594e437a09 (#1668): after the exact-route solve the driver
// chose View > Report twice in a row. Choosing the open page again closes it, so the
// second wait passed only when its first sample ran before the close was drawn; that
// run's did not, and it timed out after 120 s.
function sectionWindow(open) {
  const sections = new Map(["results", "report"].map((id) => [id, { textContent: "", getAttribute: () => null, offsetParent: null }]));
  const sent = [];
  const show = (id) => { for (const [key, element] of sections) element.offsetParent = key === id ? {} : null; };
  show(open);
  // The product's View > section command: a closed page opens, the open page closes.
  const onMenu = (commandId) => {
    sent.push(commandId);
    const id = commandId.slice("view.section.".length);
    show(sections.get(id).offsetParent === null ? id : null);
  };
  const { hooks, elements, logs } = load({ onMenu });
  for (const [id, element] of sections) elements.set(`workspace-section-${id}`, element);
  return { hooks, sections, sent, logs };
}

test("showing a section that is already shown sends no command, so the open page is not closed", async () => {
  const { hooks, sections, sent, logs } = sectionWindow("results");
  await hooks.showSection("report");
  await hooks.showSection("report");
  assert.deepEqual(sent, ["view.section.report"]);
  assert.notEqual(sections.get("report").offsetParent, null);
  assert.deepEqual(logs, ["show section report", "show section report (already shown)"]);
});

test("showing a hidden section sends the command and waits until the section shows", async () => {
  const sent = [];
  const element = { textContent: "", getAttribute: () => null, offsetParent: null };
  const { hooks, elements } = load({ onMenu: (commandId) => { sent.push(commandId); setTimeout(() => { element.offsetParent = {}; }, 250); } });
  elements.set("workspace-section-report", element);
  const started = Date.now();
  await hooks.showSection("report");
  assert.ok(Date.now() - started >= 200);
  assert.deepEqual(sent, ["view.section.report"]);
});

// The from-blank load step of the smoke at 15c1996957 (#1679, run 1): queuing the load case
// opened Review changes itself, but React draws a click's update in a microtask, after the
// driver's synchronous code. showOperations sampled the Load Cases stage before that, found
// no Review changes tab, and sent View > Review changes, which closes the open page: the wait
// timed out after 120 s. The window here draws a queued navigation the way React does.
function reviewWindow() {
  const element = (extra = {}) => ({ textContent: "", getAttribute: () => null, offsetParent: null, disabled: false, ...extra });
  const operations = element();
  const reviewTab = element();
  const sent = [];
  const show = (open) => { operations.offsetParent = open ? {} : null; reviewTab.offsetParent = open ? {} : null; };
  // The product's View > Review changes toggles the page, reading the state when it lands.
  // It lands after the queue's own navigation and, in the failing run, before the driver's
  // first sample (here: a microtask queued when the command is sent).
  const onMenu = (commandId) => {
    sent.push(commandId);
    if (commandId === "view.section.operations") queueMicrotask(() => show(operations.offsetParent === null));
  };
  const { hooks, elements } = load({ onMenu });
  elements.set("workspace-section-operations", operations);
  elements.set("workspace-review", Object.assign(reviewTab, { click: () => { sent.push("click workspace-review"); show(true); } }));
  // The Load Cases stage: no Review changes tab, and the page is closed.
  show(false);
  return { hooks, operations, reviewTab, sent, queueOpensReview: () => queueMicrotask(() => show(true)) };
}

test("Review changes that a queue has just opened is not toggled shut", { timeout: 5000 }, async () => {
  const { hooks, operations, sent, queueOpensReview } = reviewWindow();
  queueOpensReview();
  await hooks.showOperations();
  assert.deepEqual(sent, []);
  assert.notEqual(operations.offsetParent, null);
});

test("Review changes that is closed opens through its tab, once, and is waited for", { timeout: 5000 }, async () => {
  const { hooks, operations, sent, reviewTab } = reviewWindow();
  // The Model stage's tree: the tab is shown, the page is not; the tab only opens, after a while.
  reviewTab.offsetParent = {};
  reviewTab.click = () => { sent.push("click workspace-review"); setTimeout(() => { operations.offsetParent = {}; }, 150); };
  await hooks.showOperations();
  assert.deepEqual(sent, ["click workspace-review"]);
  assert.notEqual(operations.offsetParent, null);
});

test("closing a page waits until it has closed", { timeout: 5000 }, async () => {
  const close = { textContent: "", getAttribute: () => null, disabled: false, offsetParent: {}, click: () => { setTimeout(() => { close.offsetParent = null; }, 400); } };
  const { hooks, elements } = load();
  elements.set("workspace-dock-close", close);
  const started = Date.now();
  await hooks.closeSection();
  assert.equal(close.offsetParent, null);
  assert.ok(Date.now() - started >= 350);
});

test("the Inspector is pressed once and waited for until open", { timeout: 5000 }, async () => {
  let expanded = "false";
  let presses = 0;
  const toggle = { textContent: "", disabled: false, offsetParent: {}, getAttribute: (name) => (name === "aria-expanded" ? expanded : null),
    click: () => { presses += 1; setTimeout(() => { expanded = expanded === "true" ? "false" : "true"; }, 400); } };
  const { hooks, elements } = load();
  elements.set("toggle-inspector", toggle);
  await hooks.ensureInspector();
  assert.equal(expanded, "true");
  assert.equal(presses, 1);
  await hooks.ensureInspector();
  assert.equal(presses, 1);
});

// The first launch from main at 5f9e3959b: since 8f2b8c42e the Solve section's rule checks sit
// behind a gate that reads a native result's full rows only when the person clicks "Load for rule
// checks" (C2ResultGate.tsx, `explicit`). The driver never clicked it, so `rule-check-run` never
// existed and the 30 s wait timed out. Here a section holds its gates' elements as the product
// renders them; a gate's button, once clicked, renders its panel in place.
function gatedWindow({ onMenu = null } = {}) {
  const sent = [];
  const loaded = load({ onMenu: (commandId) => { sent.push(commandId); onMenu?.(commandId); } });
  const element = (testId, extra = {}) => ({ testId, textContent: "", disabled: false, offsetParent: {}, getAttribute: (name) => (name === "data-testid" ? testId : null), ...extra });
  const sections = new Map();
  const section = (name, shown = true) => {
    const children = [];
    const root = element(`workspace-section-${name}`, {
      offsetParent: shown ? {} : null,
      children,
      querySelectorAll: (selector) => { const id = /^\[data-testid="(.*)"\]$/.exec(selector)?.[1]; return children.filter((child) => child.testId === id); },
      querySelector: (selector) => root.querySelectorAll(selector)[0] ?? null
    });
    loaded.elements.set(root.testId, root);
    sections.set(name, root);
    return root;
  };
  // An element shown in a section, found by the section's own query and by its test id.
  const place = (root, child) => { root.children.push(child); loaded.elements.set(child.testId, child); return child; };
  // `which` is a test id or the element itself (a section can hold two gates' elements under one id).
  const remove = (root, which) => {
    const at = root.children.findIndex((child) => child === which || child.testId === which);
    const [gone] = root.children.splice(at, 1);
    if (loaded.elements.get(gone.testId) === gone) loaded.elements.delete(gone.testId);
  };
  // An explicit gate as C2ResultGate renders it before the person asks; the click renders `panel`.
  const explicitGate = (root, feature, panel) => {
    const offer = place(root, element("c2-result-explicit", { textContent: `The full result rows for ${feature} are read on request (they stay native until then). Load for ${feature}` }));
    const button = place(root, element("c2-result-load", { textContent: `Load for ${feature}`, clicks: 0 }));
    button.click = () => {
      button.clicks += 1;
      setTimeout(() => { remove(root, offer); remove(root, button); panel(); }, 150);
    };
    return button;
  };
  return { ...loaded, sent, element, section, sections, place, remove, explicitGate };
}

test("the rule-check gate is opened as a person opens it, and the panel is waited for", { timeout: 5000 }, async () => {
  const w = gatedWindow();
  const solve = w.section("solve");
  // Another feature's gate in the same section is not touched.
  const other = w.explicitGate(solve, "comparisons", () => {});
  const button = w.explicitGate(solve, "rule checks", () => w.place(solve, w.element("rule-check-run-panel")));
  const gate = await w.hooks.openC2Gate("solve", "rule checks", "rule-check-run-panel");
  assert.deepEqual(JSON.parse(JSON.stringify(gate)), { loaded_on_request: true });
  assert.equal(button.clicks, 1);
  assert.equal(other.clicks, 0);
  assert.deepEqual(w.sent, []);
  // Shown again for the same result, the panel is there and nothing is clicked.
  assert.deepEqual(JSON.parse(JSON.stringify(await w.hooks.openC2Gate("solve", "rule checks", "rule-check-run-panel"))), { loaded_on_request: false });
  assert.equal(button.clicks, 1);
});

test("a gate that reads the full copy by itself is waited for without a click", { timeout: 5000 }, async () => {
  const w = gatedWindow();
  const report = w.section("report");
  w.place(report, w.element("c2-result-loading", { textContent: "Reading the full result for the rendered report…" }));
  setTimeout(() => { w.remove(report, "c2-result-loading"); w.place(report, w.element("rendered-report-panel")); }, 300);
  const started = Date.now();
  assert.deepEqual(JSON.parse(JSON.stringify(await w.hooks.openC2Gate("report", "the rendered report", "rendered-report-panel"))), { loaded_on_request: false });
  assert.ok(Date.now() - started >= 250);
});

test("a matching gate that refused ends the wait at once with its own text; another feature's failure does not end it", { timeout: 5000 }, async () => {
  const refused = "This result is too large for rule checks: 80 MiB, and the most it can take is 64 MiB. The results can still be read: the summary, the tables and the model view. To use rule checks for this model, solve fewer load cases at a time: remove the cases and combinations this review does not need, or solve them in groups, each in its own copy of the model (File > Save Model Document…), or split the model into parts.";
  const w = gatedWindow();
  const solve = w.section("solve");
  w.explicitGate(solve, "rule checks", () => w.place(solve, w.element("c2-result-refused", { textContent: refused })));
  const started = Date.now();
  await assert.rejects(w.hooks.openC2Gate("solve", "rule checks", "rule-check-run-panel", 3000), (error) => {
    assert.match(error.message, /^rule checks: This result is too large for rule checks: /);
    assert.match(error.message, /clicked=true$/);
    return true;
  });
  assert.ok(Date.now() - started < 1000);
  const unknownSize = "This result is too large for rule checks. The results can still be read: the summary, the tables and the model view.";
  const u = gatedWindow();
  const uSolve = u.section("solve");
  u.place(uSolve, u.element("c2-result-refused", { textContent: "This result is too large for the report. The results can still be read: the summary, the tables and the model view." }));
  u.explicitGate(uSolve, "rule checks", () => u.place(uSolve, u.element("c2-result-refused", { textContent: unknownSize })));
  const uStarted = Date.now();
  await assert.rejects(u.hooks.openC2Gate("solve", "rule checks", "rule-check-run-panel", 3000), (error) => {
    assert.match(error.message, /^rule checks: This result is too large for rule checks\. /);
    assert.match(error.message, /clicked=true$/);
    return true;
  });
  assert.ok(Date.now() - uStarted < 1000);
  const v = gatedWindow();
  const report = v.section("report");
  v.place(report, v.element("c2-result-failed", { textContent: "the report could not read the full result: boom" }));
  v.place(report, v.element("c2-result-loading", { textContent: "Reading the full result for the rendered report…" }));
  await assert.rejects(v.hooks.openC2Gate("report", "the rendered report", "rendered-report-panel", 300), (error) => {
    assert.match(error.message, /^timed out after 300 ms waiting for the rendered report: rendered-report-panel in the report section; gate: reading=true; offered=false; load button=false; clicked=false$/);
    return true;
  });
});

test("rule checks: with no full-copy gate, the demo pack is loaded, the run made and its outcome read", { timeout: 8000 }, async () => {
  const w = gatedWindow({ onMenu: (commandId) => {
    for (const [name, root] of w.sections) root.offsetParent = commandId === `view.section.${name}` ? {} : null;
  } });
  const solve = w.section("solve");
  const results = w.section("results", false);
  const status = w.element("rule-check-run-status");
  const run = w.element("rule-check-run", { disabled: true });
  // The panel is shown with no full-copy gate: the run reads the held result by its handle.
  w.place(solve, w.element("rule-check-run-panel"));
  w.place(solve, status);
  w.place(solve, run);
  w.place(solve, w.element("rule-check-load-demo", { click: () => setTimeout(() => { status.textContent = "Loaded the bundled invented demonstration rule pack."; run.disabled = false; }, 100) }));
  run.click = () => setTimeout(() => {
    w.place(solve, w.element("rule-check-aggregate-status", { textContent: "Aggregate statusINCOMPLETE — 0 check(s) failed; 1 check(s) blocked (RULE_INPUTS_INCOMPLETE)" }));
    w.place(solve, w.element("rule-check-outcomes", { textContent: "demo_training_check: RULE_INPUTS_INCOMPLETE inputs: demo_actual_quantity=MISSING, demo_limit_quantity=MISSING" }));
  }, 100);
  // The Results section's stress and ratio table, holding the run's rule group.
  const rows = [{ getAttribute: (name) => ({ "data-part": "pinned", "data-status": "RULE_INPUTS_INCOMPLETE" })[name] ?? null }];
  w.place(results, w.element("stress-ratio-panel"));
  w.place(results, w.element("stress-ratio-table", { querySelectorAll: () => rows, querySelector: () => ({}) }));
  w.place(results, w.element("stress-ratio-group", { value: "rule:demo_training_check", querySelectorAll: (selector) => (selector.includes("rule:") ? [{}] : []) }));
  w.place(results, w.element("stress-ratio-mode", { getAttribute: (name) => (name === "data-mode" ? "ratio" : null) }));
  const observation = await w.hooks.runRuleChecks("demo/rule-checks");
  assert.equal(observation.gate.full_copy_offered, false);
  assert.match(observation.aggregate, /RULE_INPUTS_INCOMPLETE/);
  assert.match(observation.outcomes, /demo_actual_quantity=MISSING, demo_limit_quantity=MISSING/);
  assert.equal(observation.stress_ratio.rule_groups, 1);
  assert.equal(observation.stress_ratio.pinned_incomplete, 1);
  assert.deepEqual(w.sent, ["view.section.results"]);
});

// The exact route's run follows the demo's in one session: the panel keeps the demo's pack, so
// Run is enabled before Load demo rule pack is pressed and is disabled while the load is in flight,
// and a press of a disabled Run does nothing. The run is pressed once the load's status shows.
test("rule checks: a pack kept from an earlier run does not let Run be pressed before the load lands", { timeout: 8000 }, async () => {
  const w = gatedWindow({ onMenu: (commandId) => {
    for (const [name, root] of w.sections) root.offsetParent = commandId === `view.section.${name}` ? {} : null;
  } });
  const solve = w.section("solve");
  const results = w.section("results", false);
  const rows = [{ getAttribute: (name) => ({ "data-part": "pinned", "data-status": "RULE_INPUTS_INCOMPLETE" })[name] ?? null }];
  w.place(results, w.element("stress-ratio-panel"));
  w.place(results, w.element("stress-ratio-table", { querySelectorAll: () => rows, querySelector: () => ({}) }));
  w.place(results, w.element("stress-ratio-group", { value: "rule:demo_training_check", querySelectorAll: (selector) => (selector.includes("rule:") ? [{}] : []) }));
  w.place(results, w.element("stress-ratio-mode", { getAttribute: (name) => (name === "data-mode" ? "ratio" : null) }));
  const status = w.element("rule-check-run-status", { textContent: "No rule-check run for the current model and solved-result basis." });
  const run = w.element("rule-check-run", { disabled: false });
  w.place(solve, w.element("rule-check-run-panel"));
  w.place(solve, status);
  w.place(solve, run);
  w.place(solve, w.element("rule-check-load-demo", { click: () => {
    queueMicrotask(() => { run.disabled = true; });
    setTimeout(() => { status.textContent = "Loaded the bundled invented demonstration rule pack."; run.disabled = false; }, 100);
  } }));
  let runs = 0;
  run.click = () => {
    if (run.disabled) return;
    runs += 1;
    setTimeout(() => w.place(solve, w.element("rule-check-aggregate-status", { textContent: "Aggregate statusINCOMPLETE — 0 check(s) failed; 2 check(s) blocked (RULE_INPUTS_INCOMPLETE)" })), 100);
  };
  const observation = await w.hooks.runRuleChecks("exact/rule-checks");
  assert.equal(runs, 1);
  assert.match(observation.aggregate, /RULE_INPUTS_INCOMPLETE/);
});

// A regressed rule check that offers a full-copy gate again fails the step at once, with what the
// gate showed, rather than after the panel's timeout.
test("rule checks: a full-copy gate for rule checks ends the step at once", { timeout: 5000 }, async () => {
  for (const shown of ["explicit", "reading"]) {
    const w = gatedWindow();
    const solve = w.section("solve");
    if (shown === "explicit") w.explicitGate(solve, "rule checks", () => w.place(solve, w.element("rule-check-run-panel")));
    else w.place(solve, w.element("c2-result-loading", { textContent: "Reading the full result for rule checks…" }));
    const started = Date.now();
    await assert.rejects(w.hooks.runRuleChecks("demo/rule-checks"), (error) => {
      assert.match(error.message, /^demo\/rule-checks: a full-copy gate for rule checks appeared /, shown);
      return true;
    });
    assert.ok(Date.now() - started < 1000, shown);
  }
});

// A gate that failed, in each of the product's two failure forms for its feature (C2ResultGate.tsx:68,
// a session with no loader; :79, a loader that threw, its text from nativeFailureText in
// services/nativeIngress.ts): the wait ends at once with that text, not after its timeout.
test("a matching gate that failed, could not read or has no route, ends the wait at once with its own text", { timeout: 5000 }, async () => {
  const failures = [
    "rule checks could not read the full result: Error: RESULT-DETAIL-READ-FAILED: the native result handle was released",
    "rule checks could not read the full result: Refused by the native memory pool: Not enough available memory on this Mac right now: needs 64 MiB, 0 MiB available.",
    "rule checks has no route to the full result here."
  ];
  for (const failed of failures) {
    const w = gatedWindow();
    const solve = w.section("solve");
    w.explicitGate(solve, "rule checks", () => w.place(solve, w.element("c2-result-failed", { textContent: failed })));
    const started = Date.now();
    // The timeout here is the test's bound: a wait that only times out fails the test.
    await assert.rejects(w.hooks.openC2Gate("solve", "rule checks", "rule-check-run-panel", 3000), (error) => {
      assert.doesNotMatch(error.message, /timed out/, failed);
      assert.ok(error.message.startsWith(`rule checks: ${failed}; gate: `), error.message);
      assert.match(error.message, /clicked=true$/);
      return true;
    });
    assert.ok(Date.now() - started < 1000, failed);
  }
});

// The same launch's phase 2: with no blank project, the handoff asked to reopen the stored demo
// while it was the open project, and waited 120 s on a tree that cannot show it both ways.
test("reopening the project already open fails at once, naming it, and asks the window nothing", { timeout: 3000 }, async () => {
  const w = gatedWindow();
  const started = Date.now();
  await assert.rejects(w.hooks.openProjectById("project:invented-demo-loop-01", "project:invented-demo-loop-01"),
    { message: /^reopen project:invented-demo-loop-01: it is already the open project; / });
  assert.ok(Date.now() - started < 500);
  assert.deepEqual(w.sent, []);
});

test("without a blank project, the handoff uses the stored demo it just reopened instead of reopening it", { timeout: 3000 }, async () => {
  const w = gatedWindow();
  const plan = { bundled_project_id: "project:invented-demo-loop-01", handoff: { path: "/tmp/handoff" } };
  // The fake host answers no chooser: the round trip stops at its first save, past the basis step.
  await assert.rejects(w.hooks.handoffRoundTrip(plan, {}, plan.bundled_project_id, plan.bundled_project_id), { message: "unexpected command native_smoke_choose" });
  assert.deepEqual(w.sent, []);
  assert.ok(w.logs.includes("handoff basis: already open: project:invented-demo-loop-01 was the last project reopened from the store in this phase"));
});

// Since e8a322ac6 a Run is withheld while a solve-blocking model-check finding stands: no job
// starts, and the Solve panel says why. The wait ends at once on that statement, not after 300 s.
test("a withheld Run ends the solve wait at once with the Solve panel's reason; a completed solve is not failed by it", async () => {
  const withheld = "Solve is withheld: 1 solve-blocking finding stands for this model, listed in Model checks in the Issues drawer.\n  SUPPORT_MISSING …";
  const { hooks, elements } = load({ shown: { "solve-job-summary": "state=completed; events=3; result_rows=12; cancellation_requested=false", "solve-withheld-notice": withheld } });
  const started = Date.now();
  await assert.rejects(hooks.waitForSolve("blank solve", hooks.solveDone("blank", "project-1", null, true), 3000), (error) => {
    assert.match(error.message, /^blank: Solve is withheld: 1 solve-blocking finding stands for this model, listed in Model checks in the Issues drawer\. SUPPORT_MISSING …; solve job: /);
    assert.equal(error.hard, true);
    return true;
  });
  assert.ok(Date.now() - started < 1000);
  // The new proof of the project is there: the solve completed, whatever else is shown.
  elements.set("status-pill-solve-proof", { textContent: "", getAttribute: () => null, querySelector: () => ({ textContent: "rows=12; project=project-1; identity=match" }) });
  assert.equal(hooks.solveDone("blank", "project-1", null, true)(), true);
});

// Print… of the shown report: earlier records are drained before the press, the record the native print makes after
// it is taken, the print window is closed, and the shown canonical HTML and hash travel with the record for run.mjs.
test("printShownReport drains, presses Print, takes the native record and closes the print window", async () => {
  const calls = [];
  const event = { print_sha256_hex: "c".repeat(64), canonical_sha256_hex: "b".repeat(64), print_html: "<p>derived</p>", served_to_print_window: true, window_label: "report-print-1", dialog_presented: false };
  let pressed = false;
  let takes = 0;
  const w = load({
    commands: {
      native_smoke_take_report_prints: () => { calls.push("take"); takes += 1; return takes === 1 ? [{ stale: true }] : takes === 3 ? [event] : []; },
      native_smoke_close_report_print: () => { calls.push("close"); return true; }
    }
  });
  w.elements.set("rendered-report-preview", { getAttribute: (name) => (name === "srcdoc" ? "<p>canonical</p>" : null) });
  w.elements.set("rendered-report-hash", { textContent: `Canonical HTML SHA-256: ${"b".repeat(64)}`, getAttribute: () => null });
  w.elements.set("rendered-report-print", {
    disabled: false,
    getAttribute: () => null,
    click: () => {
      calls.push("press");
      pressed = true;
      w.elements.set("rendered-report-print-status", { textContent: "Print window opened with the derived print view of SHA-256 bbbb; choose Print or Cancel in its dialog.", getAttribute: () => null });
    }
  });
  const observed = await w.hooks.printShownReport("demo/print");
  assert.equal(pressed, true);
  assert.deepEqual(calls.slice(0, 2), ["take", "press"]);
  assert.equal(calls.at(-1), "close");
  assert.equal(observed.drained_before, 1);
  assert.deepEqual(JSON.parse(JSON.stringify(observed.events)), [event]);
  assert.equal(observed.closed, true);
  assert.equal(observed.canonical_html, "<p>canonical</p>");
  assert.equal(observed.shown_hash, `Canonical HTML SHA-256: ${"b".repeat(64)}`);
  assert.match(observed.status, /^Print window opened/);
});

test("printShownReport takes no record after a refused print, and still closes", async () => {
  const calls = [];
  const w = load({
    commands: {
      native_smoke_take_report_prints: () => { calls.push("take"); return []; },
      native_smoke_close_report_print: () => { calls.push("close"); return false; }
    }
  });
  w.elements.set("rendered-report-print", {
    disabled: false,
    getAttribute: () => null,
    click: () => w.elements.set("rendered-report-print-status", { textContent: "Not printed (REPORT-ROUTE-NOT-CURRENT): No rendered report is current.", getAttribute: () => null })
  });
  const observed = await w.hooks.printShownReport("demo/print");
  assert.deepEqual(calls, ["take", "close"]);
  assert.deepEqual(JSON.parse(JSON.stringify(observed.events)), []);
  assert.equal(observed.closed, false);
  assert.match(observed.status, /^Not printed/);
});

// The export step reports its times: each line is the time since the Exports page was asked for,
// in the page's clock. The timeouts' numbers and the checks are unchanged; the wait for the link
// also ends on a line that states held, not offered or refused.
const TIMED = (label, what) => new RegExp(`^${label} export timing: ${what} at \\d+ ms after the Exports page was asked for$`);
/** The export panel in a fake window. `line` is the empty line's state, or null for none;
 * `later` changes it after `at` ms (its state, held reason and words). */
function exportWindow({ linkAt = 0, line = null, later = null, clock, shown = {}, statusText = "" } = {}) {
  const status = { textContent: statusText, getAttribute: () => null };
  const intent = { checked: false, click() { this.checked = true; } };
  const link = { disabled: false, textContent: "Local result JSON", getAttribute: () => null, click() { setTimeout(() => { status.textContent = "Saved demo.json"; }, 50); } };
  const loaded = load({ clock, shown });
  const { elements } = loaded;
  elements.set("workspace-section-exports", { textContent: "", getAttribute: () => null, offsetParent: {} });
  elements.set("result-export-link-local-private-intent", intent);
  elements.set("result-export-summary", { textContent: "summary", getAttribute: () => null });
  elements.set("result-export-link-native-save-status", status);
  if (line) {
    const shown = { textContent: line.text ?? "Run mechanics to export.", attributes: { "data-state": line.state, "data-held": line.held ?? null } };
    shown.getAttribute = (name) => shown.attributes[name] ?? null;
    elements.set("result-export-empty", shown);
    if (later) setTimeout(() => {
      shown.attributes = { "data-state": later.state, "data-held": later.held ?? null };
      if (later.text) shown.textContent = later.text;
    }, later.at);
  }
  if (linkAt === 0) elements.set("result-export-link", link);
  else if (linkAt > 0) setTimeout(() => elements.set("result-export-link", link), linkAt);
  return loaded;
}

// PR 689 round one's S4 (Astra): where the export's own "Save failed" and the window's fault arrive together, the fault is
// the cause it reports.
test("an export that meets a window that can no longer write reports the fault before its own Save failed", { timeout: 5000 }, async () => {
  const { hooks } = exportWindow({ shown: { "project-notice-band-code": "INGRESS-RAW-BODY-REQUIRED" }, statusText: "Save failed (invoke); cleanup=unknown" });
  await assert.rejects(hooks.exportResult("demo"), /the window can no longer write \(INGRESS-RAW-BODY-REQUIRED\)/);
});

test("the export step prints the time of each of its states, from the Exports page asked for to the save done", async () => {
  const { hooks, logs } = exportWindow();
  const outcome = await hooks.exportResult("demo");
  assert.equal(outcome.available, true);
  const timed = logs.filter((line) => line.startsWith("demo export timing: "));
  ["panel first seen as the link", "link seen", "intent ticked", "export enabled", "export clicked", "save done"]
    .forEach((what, index) => assert.match(timed[index], TIMED("demo", what)));
  assert.equal(timed.length, 6);
  assert.equal(logs.at(-1), "demo export: Saved demo.json");
});

test("an export first shown as the empty line stating assembling prints when the empty line and then the link were seen", async () => {
  const { hooks, logs } = exportWindow({ line: { state: "assembling" }, linkAt: 300 });
  await hooks.exportResult("demo");
  const timed = logs.filter((line) => line.startsWith("demo export timing: "));
  assert.match(timed[0], TIMED("demo", "panel first seen as the empty line"));
  assert.match(timed[1], TIMED("demo", "link seen"));
  assert.ok(Number(/at (\d+) ms/.exec(timed[1])[1]) >= 250);
});

test("a held result ends the wait at once: it prints when the empty line was seen and the state it stated", async () => {
  const { hooks, logs } = exportWindow({ line: { state: "held", held: "not_eligible" }, linkAt: -1 });
  const started = Date.now();
  const outcome = await hooks.exportResult("milestone");
  assert.ok(Date.now() - started < 1000);
  assert.deepEqual({ ...outcome }, { label: "milestone", available: false, reason: "Run mechanics to export." });
  const timed = logs.filter((line) => line.startsWith("milestone export timing: "));
  assert.equal(timed.length, 2);
  assert.match(timed[0], TIMED("milestone", "panel first seen as the empty line"));
  assert.match(timed[1], TIMED("milestone", "the line stated held \\(not_eligible\\)"));
});

test("a line that says assembling and then not offered ends the wait when it says so, with no link", async () => {
  const { hooks, logs } = exportWindow({ line: { state: "assembling" }, later: { at: 300, state: "not_offered" }, linkAt: -1 });
  const started = Date.now();
  const outcome = await hooks.exportResult("demo");
  const took = Date.now() - started;
  assert.ok(took >= 250 && took < 5000, `took ${took} ms`);
  assert.deepEqual({ ...outcome }, { label: "demo", available: false, reason: "Run mechanics to export." });
  const timed = logs.filter((line) => line.startsWith("demo export timing: "));
  assert.equal(timed.length, 2);
  assert.match(timed[0], TIMED("demo", "panel first seen as the empty line"));
  assert.match(timed[1], TIMED("demo", "the line stated not_offered"));
});

test("a line that says assembling and then refused ends the wait, its finding the reason", async () => {
  const { hooks, logs } = exportWindow({ line: { state: "assembling" }, later: { at: 300, state: "refused", text: "Error: CURRENT_MODEL_PAYLOAD_MISMATCH" }, linkAt: -1 });
  const outcome = await hooks.exportResult("demo");
  assert.deepEqual({ ...outcome }, { label: "demo", available: false, reason: "Error: CURRENT_MODEL_PAYLOAD_MISMATCH" });
  const timed = logs.filter((line) => line.startsWith("demo export timing: "));
  assert.match(timed[1], TIMED("demo", "the line stated refused"));
});

test("a line that never leaves assembling is ended by the unchanged timeout, and says what it stated", async () => {
  // A clock that runs 5 s a reading, so the driver's unchanged 30 s wait ends at once.
  let now = 0;
  const clock = { now: () => (now += 5000) };
  const { hooks, logs } = exportWindow({ line: { state: "assembling" }, linkAt: -1, clock });
  const outcome = await hooks.exportResult("milestone");
  assert.deepEqual({ ...outcome }, { label: "milestone", available: false, reason: "Run mechanics to export." });
  const timed = logs.filter((line) => line.startsWith("milestone export timing: "));
  assert.equal(timed.length, 2);
  assert.match(timed[0], TIMED("milestone", "panel first seen as the empty line"));
  assert.match(timed[1], TIMED("milestone", "the wait for the link gave up, the line stating assembling"));
});

// Each wait counts its polls and its largest wall-clock gap between two. On 1 December a hidden
// app starved by a loaded host left the export's 30 s wait unpolled for over a minute; a gap far
// above the 100 ms sleep says the page was not run. The give-up prints them and its error is unchanged.
test("a wait that gives up prints its polls, its largest gap, the page's visibility and the state stated; its error is unchanged", async () => {
  // A clock that jumps 70 s between the first poll and the second, as a starved page's does.
  const readings = [0, 0, 0, 70000, 70000];
  const clock = { now: () => readings.shift() ?? 70000 };
  const { hooks, logs } = load({ clock });
  await assert.rejects(hooks.waitFor("result export packet", () => null, 30000, { stated: () => "assembling" }), { message: "timed out after 30000 ms waiting for result export packet" });
  assert.deepEqual(logs, ["wait gave up: result export packet: after 30000 ms; 2 polls, largest gap between two 70000 ms; visibility unknown; stated: assembling"]);
});

test("a wait that gives up with nothing stated prints its polls and visibility alone; a wait that succeeds prints nothing", async () => {
  const { hooks, logs } = load();
  await assert.rejects(hooks.waitFor("never", () => null, 150), { message: "timed out after 150 ms waiting for never" });
  assert.equal(logs.length, 1);
  assert.match(logs[0], /^wait gave up: never: after 150 ms; \d+ polls, largest gap between two \d+ ms; visibility unknown$/);
  assert.equal(await hooks.waitFor("x", () => "seen", 5000), "seen");
  assert.equal(logs.length, 1);
});

const POLLS = (label, linkWait) => new RegExp(`^${label} export polls: the panel's wait \\d+ polls, largest gap between two \\d+ ms; the link's wait ${linkWait}; visibility unknown$`);
test("the export step prints its waits' polls and largest gaps whatever their end: the link at once, the link after assembling, a stated end, a give-up", async () => {
  const atOnce = exportWindow();
  await atOnce.hooks.exportResult("demo");
  assert.deepEqual(atOnce.logs.filter((line) => line.startsWith("demo export polls: ")).map((line) => POLLS("demo", "not needed").test(line)), [true]);
  const later = exportWindow({ line: { state: "assembling" }, linkAt: 300 });
  await later.hooks.exportResult("demo");
  const laterPolls = later.logs.filter((line) => line.startsWith("demo export polls: "));
  assert.equal(laterPolls.length, 1);
  assert.match(laterPolls[0], POLLS("demo", "\\d+ polls, largest gap between two \\d+ ms"));
  assert.ok(Number(/the link's wait (\d+) polls/.exec(laterPolls[0])[1]) >= 2);
  const held = exportWindow({ line: { state: "held", held: "not_eligible" }, linkAt: -1 });
  await held.hooks.exportResult("milestone");
  assert.deepEqual(held.logs.filter((line) => line.startsWith("milestone export polls: ")).map((line) => POLLS("milestone", "1 polls, largest gap between two 0 ms").test(line)), [true]);
  let now = 0;
  const gaveUp = exportWindow({ line: { state: "assembling" }, linkAt: -1, clock: { now: () => (now += 5000) } });
  await gaveUp.hooks.exportResult("demo");
  assert.ok(gaveUp.logs.some((line) => /^wait gave up: result export packet: after 30000 ms; \d+ polls, largest gap between two \d+ ms; visibility unknown; stated: assembling$/.test(line)), gaveUp.logs.join("\n"));
  assert.deepEqual(gaveUp.logs.filter((line) => line.startsWith("demo export polls: ")).map((line) => POLLS("demo", "\\d+ polls, largest gap between two \\d+ ms").test(line)), [true]);
});

// At the end of a launch, one line names each wait whose largest gap exceeded 5 s, with the gap,
// however the wait ended; nothing when none did. A fact about the page, not a check.
test("every wait whose largest gap exceeded 5 s, however it ended, is named in one line at the end of the launch", async () => {
  // The clock's readings, in the order waitFor takes them: its start, then each poll's own reading
  // and, after an empty probe, the budget's. A gap is the time between two polls' own readings.
  const readings = [
    0, 0, 0, 45647, // "result export panel": seen at its second poll, 45,647 ms after its first
    50000, 50000, 50000, 101038, 101038, // "export saved": gives up at its second poll, 51,038 ms after its first
    110000, 110000, 110000, 115000 // "section exports": seen after exactly 5,000 ms, which is not above 5 s
  ];
  const clock = { now: () => readings.shift() ?? 200000 };
  const { hooks, logs } = load({ clock });
  const secondPoll = () => { let polls = 0; return () => (++polls >= 2 ? "seen" : null); };
  assert.equal(await hooks.waitFor("result export panel", secondPoll(), 30000), "seen");
  await assert.rejects(hooks.waitFor("export saved", () => null, 30000), { message: "timed out after 30000 ms waiting for export saved" });
  assert.equal(await hooks.waitFor("section exports", secondPoll(), 30000), "seen");
  await hooks.reportStarvedWaits();
  assert.deepEqual(logs.filter((line) => line.startsWith("waits with a gap above 5 s:")), ["waits with a gap above 5 s: result export panel 45647 ms, ended 00:00:45Z; export saved 51038 ms, ended 00:01:41Z"]);
});

test("a launch whose waits all polled within 5 s prints no line of starved waits", async () => {
  // A clock that moves 40 ms a reading, so that polls are 80 ms apart whatever the test host does.
  let now = 0;
  const { hooks, logs } = load({ clock: { now: () => (now += 40) } });
  assert.equal(await hooks.waitFor("x", () => "seen", 5000), "seen");
  await assert.rejects(hooks.waitFor("never", () => null, 150));
  await hooks.reportStarvedWaits();
  assert.deepEqual(logs.filter((line) => line.startsWith("waits with a gap above 5 s:")), []);
});

test("the export step prints its polls line also when the wait for the panel gives up, the link's wait not reached", async () => {
  let now = 0;
  const { hooks, logs } = exportWindow({ linkAt: -1, clock: { now: () => (now += 5000) } });
  await assert.rejects(hooks.exportResult("demo"), { message: "timed out after 30000 ms waiting for result export panel" });
  assert.deepEqual(logs.filter((line) => line.startsWith("demo export polls: ")).map((line) => /^demo export polls: the panel's wait \d+ polls, largest gap between two \d+ ms; the link's wait not reached; visibility unknown$/.test(line)), [true]);
});

// A watch: a wait whose give-up the step catches and goes on from, and can still succeed (the report
// package's "Saving…"). Its line begins "watch ended:"; what it throws, and when, is unchanged.
test("a wait marked as a watch prints \"watch ended:\" with the same facts and throws as before; an unmarked wait prints \"wait gave up:\"", async () => {
  const readings = [0, 0, 0, 7000, 12000, 20000, 20000, 20000, 27000, 32000];
  const { hooks, logs } = load({ clock: { now: () => readings.shift() ?? 40000 } });
  await assert.rejects(hooks.waitFor("demo/report-package: package save started", () => null, 10000, { watch: true }), { message: "timed out after 10000 ms waiting for demo/report-package: package save started" });
  await assert.rejects(hooks.waitFor("result export panel", () => null, 10000), { message: "timed out after 10000 ms waiting for result export panel" });
  assert.deepEqual(logs, [
    "watch ended: demo/report-package: package save started: after 10000 ms; 2 polls, largest gap between two 7000 ms; visibility unknown",
    "wait gave up: result export panel: after 10000 ms; 2 polls, largest gap between two 7000 ms; visibility unknown"
  ]);
  // A starved watch is named at the end of the launch like any other wait.
  await hooks.reportStarvedWaits();
  assert.equal(logs.at(-1), "waits with a gap above 5 s: demo/report-package: package save started 7000 ms, ended 00:00:07Z; result export panel 7000 ms, ended 00:00:27Z");
});

// The driver's production entry, run whole in a VM with the native side replaced by a recorder (after
// the second reader's driver-order.mjs, review-smoke-b, taken as the base). The recorder holds the
// diagnostic log requests (a give-up's line, the export's polls line) until after the FAILED line,
// as a slow native handler might; native_smoke_finish exits the app once the report is written, so
// every line must reach the recorder before finish is called.
async function runLaunch({ pollGap, probeError }) {
  const recorded = [];
  const base = Date.UTC(2026, 11, 1, 23, 57, 36);
  let time = base, status = "", choice, panelProbes = 0, failedSeen = false, release;
  const released = new Promise((resolve) => { release = resolve; });
  const plan = {
    phase: "open-solve-save", nonce: "fixture", bundled_project_id: "demo", refusals: [],
    model_document: { first: "/fixture/first", second: "/fixture/second" },
    documents: [{ case: "demo", project_id: "demo", path: "/fixture/input", modes: [] }]
  };
  const elements = {
    "desktop-preview-shell": {},
    "tree-row-project-demo": {},
    "model-document-save-dialog": {},
    "model-document-save-intent": { click() {}, closest() { return null; } },
    "model-document-save-confirm": { disabled: false, click() { status = `Saved model document ${choice}`; } },
    "workspace-section-exports": { offsetParent: {} }
  };
  let finished;
  const done = new Promise((resolve) => { finished = resolve; });
  const context = {
    CSS: { escape: (value) => value },
    Date: { now: () => time }, performance: { now: () => time - base },
    navigator: { userAgent: "driver test" }, location: "about:blank",
    setTimeout: (callback, ms) => { time += ms === 100 ? pollGap : ms; queueMicrotask(callback); },
    Promise,
    document: {
      visibilityState: "hidden",
      querySelector(selector) {
        const id = /^\[data-testid="(.*)"\]$/.exec(selector)?.[1];
        if (id === "local-project-message") return { textContent: status };
        if (id === "result-export-link" && ++panelProbes === 2 && probeError) throw new Error("probe fixture error");
        return elements[id] ?? null;
      },
      querySelectorAll: () => []
    },
    __TAURI_INTERNALS__: {
      async invoke(command, args) {
        if (command === "native_smoke_plan") return plan;
        if (command === "native_smoke_choose") { choice = args.path.split("/").at(-1); return null; }
        if (command === "native_smoke_menu") {
          if (args.commandId === "file.open-model") status = `Opened model document ${choice} fixture`;
          return null;
        }
        if (command === "native_smoke_log") {
          const line = args.line.split("\n")[0];
          if (/^(wait gave up|demo export polls): /.test(line) && !failedSeen) await released;
          if (line.startsWith("FAILED: ")) { failedSeen = true; setImmediate(release); }
          recorded.push(line);
          return null;
        }
        if (command === "native_smoke_finish") { recorded.push("finish called"); finished(args.report); return null; }
        throw new Error(`unexpected ${command}`);
      }
    }
  };
  context.window = context;
  vm.runInNewContext(source, context);
  const report = await done;
  // Anything still in flight when finish is called arrives after it, and is lost in the app.
  await new Promise((resolve) => setImmediate(resolve));
  return { recorded, report };
}

const beforeFinish = (recorded, line) => {
  const at = recorded.indexOf(line), finish = recorded.indexOf("finish called");
  return at >= 0 && finish >= 0 && at < finish;
};
test("the production entry, a phase ended by a give-up: the give-up line, the export's polls line and the starved-waits line reach the native side before finish, though held until after the FAILED line", async () => {
  const { recorded, report } = await runLaunch({ pollGap: 31000, probeError: false });
  assert.match(report.error, /^timed out after 30000 ms waiting for result export panel/);
  const giveUp = "wait gave up: result export panel: after 30000 ms; 2 polls, largest gap between two 31000 ms; visibility hidden";
  const polls = "demo export polls: the panel's wait 2 polls, largest gap between two 31000 ms; the link's wait not reached; visibility hidden";
  const starved = "waits with a gap above 5 s: result export panel 31000 ms, ended 23:58:07Z";
  const failed = recorded.findIndex((line) => line.startsWith("FAILED: timed out after 30000 ms waiting for result export panel"));
  assert.ok(failed >= 0 && recorded.indexOf(giveUp) > failed && recorded.indexOf(polls) > failed, `held until after FAILED: ${JSON.stringify(recorded)}`);
  for (const line of [giveUp, polls, starved]) assert.ok(beforeFinish(recorded, line), `${line} before finish: ${JSON.stringify(recorded)}`);
  assert.equal(recorded.at(-1), "finish called");
});

test("the production entry, a phase ended by a probe that throws: the export's polls line and the starved-waits line reach the native side before finish, though held until after the FAILED line", async () => {
  const { recorded, report } = await runLaunch({ pollGap: 6000, probeError: true });
  assert.match(report.error, /^probe fixture error/);
  const polls = "demo export polls: the panel's wait 2 polls, largest gap between two 6000 ms; the link's wait not reached; visibility hidden";
  const starved = "waits with a gap above 5 s: result export panel 6000 ms, ended 23:57:42Z";
  assert.ok(!recorded.some((line) => line.startsWith("wait gave up: ")), JSON.stringify(recorded));
  assert.ok(recorded.indexOf(polls) > recorded.findIndex((line) => line.startsWith("FAILED: probe fixture error")), JSON.stringify(recorded));
  for (const line of [polls, starved]) assert.ok(beforeFinish(recorded, line), `${line} before finish: ${JSON.stringify(recorded)}`);
  assert.equal(recorded.at(-1), "finish called");
});

// The time named is the end of the largest gap, not of the wait: a wait whose largest gap comes
// first and a smaller one follows, its largest gap ending just after midnight UTC.
test("a starved wait is named with the time its largest gap ended, not the time of its last poll, across midnight UTC", async () => {
  const at = Date.UTC(2026, 11, 1, 23, 59, 50);
  // Its start, then polls at 23:59:50Z, 00:00:30Z (a 40 s gap) and 00:00:31Z (1 s), each empty
  // poll followed by the budget's reading.
  const readings = [at, at, at, at + 40000, at + 40000, at + 41000];
  const { hooks, logs } = load({ clock: { now: () => readings.shift() ?? at + 50000 } });
  let polls = 0;
  assert.equal(await hooks.waitFor("result export packet", () => (++polls >= 3 ? "link" : null), 120000), "link");
  assert.equal(polls, 3);
  await hooks.reportStarvedWaits();
  assert.deepEqual(logs, ["waits with a gap above 5 s: result export packet 40000 ms, ended 00:00:30Z"]);
});

// DEL-07-07: a smoke that meets a window that can no longer write fails at once and says so. On that path a save's or a
// create's message is the native refusal's sentence (the wording piece's ninth commit), never "Create failed" or "Save
// failed", so the earlier catches waited out their timeout; and a fault met first by another command (an autosave)
// shows only the band's notice.
const RAW_SENTENCE = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_local_project`'s arguments as raw UTF-8 JSON bytes.";
const NOTICE = { "project-notice-band-code": "INGRESS-RAW-BODY-REQUIRED", "project-notice-band-message": "This window can no longer save. INGRESS-RAW-BODY-REQUIRED" };
// The save's own statement, its code in the statement's code field.
const STATEMENT = { "local-project-message": RAW_SENTENCE, "project-outcome-band-code": "INGRESS-RAW-BODY-REQUIRED" };

test("a save or a create that meets a window that can no longer write ends its wait at once, saying so", { timeout: 5000 }, async () => {
  for (const [what, shown] of [["the statement", STATEMENT], ["the band's notice", { "local-project-message": "Opened the demonstration model.", ...NOTICE }]]) {
    for (const wait of ["saveInPlace", "saveAsProject"]) {
      const { hooks } = load({ shown, onMenu: () => {} });
      const started = Date.now();
      await assert.rejects(hooks[wait]("invented"), (error) => /^the window can no longer write \(INGRESS-RAW-BODY-REQUIRED\): /.test(error.message) && error.hard === true, `${wait}, by ${what}`);
      assert.ok(Date.now() - started < 1000, `${wait}, by ${what}`);
    }
    const { hooks } = load({ shown, projectRows: ["project:invented"] });
    await assert.rejects(hooks.awaitBlankProject("project:invented", 3000), /the window can no longer write \(INGRESS-RAW-BODY-REQUIRED\)/);
  }
});

test("a window that can still write is not taken for one that cannot", () => {
  const { hooks } = load({ shown: { "local-project-message": "Saved current project model snapshot.", "project-notice-band-code": "OTHER-CODE" } });
  assert.equal(hooks.windowCannotWrite(), null);
});

// PR 689 round one's S4 (Astra): the code fields only, every notice's included; never the message's text, which can hold
// a name the person chose.
test("the fault is read from the code fields, any notice's, and never from a name in the message", () => {
  const named = load({ shown: { "local-project-message": "Saved project \"INGRESS-RAW-BODY-REQUIRED plan\".", "project-outcome-band-code": "OTHER-CODE" } });
  assert.equal(named.hooks.windowCannotWrite(), null);
  const second = load({ shown: { "local-project-message": "Saved.", "project-notice-band-code": ["DURABILITY-UNCERTAIN", "INGRESS-RAW-BODY-REQUIRED"] } });
  assert.match(second.hooks.windowCannotWrite(), /^the window can no longer write \(INGRESS-RAW-BODY-REQUIRED\): /);
  const solve = load({ shown: { "project-notice-band-code": "PREVIEW-SOLVE-RAW-BODY-REQUIRED" } });
  assert.match(solve.hooks.windowCannotWrite(), /^the window can no longer write \(PREVIEW-SOLVE-RAW-BODY-REQUIRED\): /);
});

// PR 689's final repair, item 5 (Astra's round-three probe): the model document's save, refused after the fault, shows the
// native sentence and no "Save model document" line, so its wait reads the fault from the code fields and ends at once.
test("driver.js's model document save ends its wait at once in a window that can no longer write", async () => {
  let now = 0;
  let failed = false;
  const field = (selector) => {
    const id = /^\[data-testid="(.*)"\]$/.exec(selector)?.[1];
    if (id === "local-project-message") return { textContent: failed ? "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_model_document_file`'s arguments as raw UTF-8 JSON bytes." : "Earlier line" };
    if (id === "project-outcome-band-code") return failed ? { textContent: "INGRESS-RAW-BODY-REQUIRED" } : null;
    if (id === "project-notice-band-code" || id === "project-notice-band-message") return null;
    return { textContent: "", disabled: false, checked: false, click: () => { if (id === "model-document-save-confirm") failed = true; }, closest: () => null };
  };
  const hooks = {};
  const context = {
    __SWBPIPE_NATIVE_SMOKE_DRIVER_TEST__: hooks, CSS: { escape: (value) => value }, Promise,
    __TAURI_INTERNALS__: { invoke: async () => null },
    document: { querySelector: field, querySelectorAll: (selector) => (field(selector) ? [field(selector)] : []), activeElement: null },
    Date: { now: () => now }, setTimeout: (callback, ms) => { now += ms; queueMicrotask(callback); }
  };
  context.window = context;
  vm.runInNewContext(source, context);
  await assert.rejects(hooks.saveModelDocument("invented", "Model Document"), (error) => /^the window can no longer write \(INGRESS-RAW-BODY-REQUIRED\): /.test(error.message) && error.hard === true);
  assert.ok(failed);
  assert.ok(now < 10000, `ended after ${now} ms of the page's clock`);
});

// PR 689's final reader (its nit, inside item 5): a save retried after MODEL-DOC-SAVE-HASH-PENDING, whose retry meets the
// fault while the status line still reads the pending refusal, ends at that retry; the hard error is not taken for
// another pending refusal and retried.
test("driver.js's retried model document save ends at the retry that meets the fault, with no further attempt", async () => {
  let now = 0;
  let confirms = 0;
  let line = "Earlier line";
  let code = null;
  const field = (selector) => {
    const id = /^\[data-testid="(.*)"\]$/.exec(selector)?.[1];
    if (id === "local-project-message") return { textContent: line };
    if (id === "project-notice-band-code") return code ? { textContent: code } : null;
    if (id === "project-notice-band-message") return code ? { textContent: "This window can no longer save or export the model." } : null;
    if (id === "project-outcome-band-code") return null;
    return {
      textContent: "", disabled: false, checked: false, closest: () => null,
      click: () => {
        if (id !== "model-document-save-confirm") return;
        confirms += 1;
        if (confirms === 1) line = "Save model document refused: MODEL-DOC-SAVE-HASH-PENDING: invented.";
        else code = "INGRESS-RAW-BODY-REQUIRED";
      }
    };
  };
  const hooks = {};
  const context = {
    __SWBPIPE_NATIVE_SMOKE_DRIVER_TEST__: hooks, CSS: { escape: (value) => value }, Promise,
    __TAURI_INTERNALS__: { invoke: async () => null },
    document: { querySelector: field, querySelectorAll: (selector) => (field(selector) ? [field(selector)] : []), activeElement: null },
    Date: { now: () => now }, setTimeout: (callback, ms) => { now += ms; queueMicrotask(callback); }
  };
  context.window = context;
  vm.runInNewContext(source, context);
  await assert.rejects(hooks.saveModelDocument("invented", "Model Document"), (error) => /INGRESS-RAW-BODY-REQUIRED/.test(error.message) && error.hard === true);
  assert.equal(confirms, 2);
});

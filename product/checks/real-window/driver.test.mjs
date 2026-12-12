import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const DRIVER = readFileSync(new URL("./driver.js", import.meta.url), "utf8");

function element({ id = null, text = "", labelledBy = null, tag = "div" }) {
  return {
    tag, id, textContent: text, children: [], disabled: false, attributes: labelledBy ? { "aria-labelledby": labelledBy } : {},
    getAttribute(name) { return this.attributes[name] ?? null; },
    click() { this.onclick?.(); },
  };
}

function page({ ready = true } = {}) {
  const count = element({ id: "count", labelledBy: "count-label", text: "0" });
  const label = element({ id: "count-label", text: "Count" });
  const process = element({ id: "process", labelledBy: "process-label", text: "321" });
  const processLabel = element({ id: "process-label", text: "Process" });
  const add = element({ tag: "button", id: "add", text: "Add one" });
  add.onclick = () => { count.textContent = String(Number(count.textContent) + 1); };
  const all = [label, count, processLabel, process, add];
  const document = {
    body: { dataset: { ready: ready ? "true" : "false" } },
    querySelectorAll(selector) {
      if (selector === "button") return all.filter((e) => e.tag === "button");
      if (selector === "[id]") return all.filter((e) => e.id);
      if (selector === "[aria-labelledby]") return all.filter((e) => e.getAttribute("aria-labelledby"));
      throw new Error(`unexpected selector ${selector}`);
    },
  };
  return { document, all, count, add };
}

function drive(plan, { document }) {
  return new Promise((resolve) => {
    const calls = [];
    const ipc = {
      invoke: async (command, args) => {
        calls.push([command, args]);
        if (command === "native_smoke_plan") return plan;
        if (command === "native_smoke_finish") resolve({ report: JSON.parse(JSON.stringify(args.report)), hold: args.hold, calls });
        return null;
      },
    };
    vm.runInNewContext(DRIVER, { window: { __TAURI_INTERNALS__: ipc }, document, setTimeout, Date, Promise, Error, String, JSON });
  });
}

const plan = (steps, ending = "quit") => ({ nonce: "n", head: "h", launch: 1, ending, steps });

test("the driver clicks by the button's name and reads each value by its label", async () => {
  const { report, hold } = await drive(plan([{ id: "before", read: "Count" }, { id: "add", click: "Add one", read: "Count" },
    { id: "pid", read: "Process" }]), page());
  assert.equal(report.completed, true);
  assert.deepEqual(report.steps.map((s) => s.observed), [[{ label: "Count", value: "0" }], [{ label: "Count", value: "1" }],
    [{ label: "Process", value: "321" }]]);
  assert.deepEqual([report.nonce, report.head, report.launch], ["n", "h", 1]);
  assert.equal(hold, false);
});

test("the driver holds the window open for a forced ending", async () => {
  const { hold } = await drive(plan([{ id: "read", read: "Count" }], "kill"), page());
  assert.equal(hold, true);
});

test("a missing or ambiguous label stops the plan with its error and leaves it incomplete", async () => {
  const missing = await drive(plan([{ id: "absent", read: "Total" }, { id: "later", read: "Count" }]), page());
  assert.equal(missing.report.completed, false);
  assert.equal(missing.report.steps.length, 1);
  assert.match(missing.report.steps[0].error, /expected one label "Total", found 0/);
  const twice = page();
  twice.all.push(element({ id: "copy", text: "Count" }));
  assert.match((await drive(plan([{ id: "x", read: "Count" }]), twice)).report.steps[0].error, /found 2/);
});

test("a disabled or absent button is not clicked", async () => {
  const disabled = page();
  disabled.add.disabled = true;
  const result = await drive(plan([{ id: "x", click: "Add one", read: "Count" }]), disabled);
  assert.match(result.report.steps[0].error, /is disabled/);
  assert.equal(disabled.count.textContent, "0");
  assert.match((await drive(plan([{ id: "y", click: "Remove one" }]), page())).report.steps[0].error, /button "Remove one", found 0/);
});

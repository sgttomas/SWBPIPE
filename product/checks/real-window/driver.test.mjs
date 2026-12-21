import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const DRIVER = readFileSync(new URL("./driver.js", import.meta.url), "utf8");

function element({ id = null, text = "", labelledBy = null, tag = "div" }) {
  return {
    tag, id, textContent: text, children: [], disabled: false, attributes: labelledBy ? { "aria-labelledby": labelledBy } : {},
    getAttribute(name) { return this.attributes[name] ?? null; },
    get childNodes() { return [{ nodeType: 3, textContent: this.textContent }]; },
    hasAttribute(name) { return Object.hasOwn(this.attributes, name); },
    get innerText() { return this.textContent; },
    getClientRects() { return [this.getBoundingClientRect()]; },
    getBoundingClientRect() { return { x: this.position, y: 0, width: 8, height: 8 }; },
    checkVisibility() { return !this.hidden; },
    matches(selector) { return selector === ":disabled" ? this.disabled : selector.split(",").includes(this.tag); },
    closest() { return null; },
    scrollIntoView() {},
    contains(target) { return target === this; },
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
  all.forEach((element, index) => { element.position = index * 10; });
  const document = {
    body: { dataset: { ready: ready ? "true" : "false" } },
    getElementById(id) { return all.find(element => element.id === id); },
    elementFromPoint(x) { return all[Math.floor(x / 10)]; },
    querySelector() { return null; },
    querySelectorAll(selector) {
      if (selector === "button,input,[role]" || selector === "input,textarea,select") return all.filter(e => e.matches(selector));
      if (selector === "[id]") return all.filter((e) => e.id);
      if (selector === "[aria-labelledby]") return all.filter((e) => e.getAttribute("aria-labelledby"));
      throw new Error(`unexpected selector ${selector}`);
    },
  };
  return { document, all, count, add };
}

function drive(plan, { document, timer = setTimeout, channel = MessageChannel, session = {}, productSession = async () => session }, reply = () => null) {
  return new Promise((resolve) => {
    const calls = [];
    const ipc = {
      invoke: async (command, args) => {
        calls.push([command, args]);
        if (command === "native_smoke_plan") return plan;
        if (command === "native_smoke_finish") resolve({ report: JSON.parse(JSON.stringify(args.report)), hold: args.hold, calls });
        return reply(command, args);
      },
    };
    const window = { __TAURI_INTERNALS__: ipc, getComputedStyle: (node, pseudo) => ({
      content: node[pseudo] ?? "none", getPropertyValue: name => node[name] ?? "",
    }) };
    vm.runInNewContext(DRIVER, { window, document, setTimeout: timer, Date, Promise,
      Error, String, JSON, TextEncoder, MessageChannel:channel, Event, productSession });
  });
}

const plan = (steps, ending = "quit") => ({ nonce: "n", head: "h", launch: 1, ending, steps });

test("the layout inventory reads the displayed endpoints and signed offsets in row order", async () => {
  const table = element({ tag: "table" });
  const rows = [
    ["p1", "Straight pipe", "start", "n1", "10", "2", "0", "0"],
    ["p2", "Bend", "n1", "n2", "20", "0", "-1.5", "0"],
  ];
  table.tBodies = [{ rows: rows.map(values => ({
    ...element({ tag: "tr" }), cells: [...values, "extra"].map(text => element({ text })),
  })) }];
  const trial = page();
  trial.document.querySelectorAll = selector => selector === 'table[aria-label="Layout rows"]' ? [table] : [];
  const script = plan([{ id: "shown", read: { list: "layout rows" } }]);
  const { report } = await drive(script, trial);
  assert.deepEqual(report.steps[0].observed, [{ label: "Window layout rows", value: JSON.stringify(rows) }]);
  table.tBodies[0].rows[1].cells[6].hidden = true;
  assert.equal((await drive(script, trial)).report.completed, false);
});

test("the drawing inventory reads the submitted model instances in global axes", async () => {
  const canvas = element({ tag: "canvas" });
  const trial = page();
  trial.document.querySelectorAll = selector => selector === ".figure-canvas canvas" ? [canvas] : [];
  const script = plan([{ id: "mesh", read: { list: "drawing nodes" } }]);
  const instance = (id, xyz, layer = "model", kind = "node") => ({
    key: JSON.stringify([kind, id]), layer, matrix: [...Array(12).fill(0), ...xyz, 1],
  });
  const meshes = [instance("n2", [2, -3, 4]), instance("n1", [-1, 0, 0]),
    instance("n2", [3, 8, 2], "result"), instance("p", [2, 0, 0], "model", "pipe")];
  canvas.drawingObservation = { meshes, revision: 7, calls: 1, origin: { x: 1, y: 1.5, z: -1 } };
  const { report } = await drive(script, trial);
  const values = [["revision", "7"], ["n1", "0", "1.5", "-1"], ["n2", "3", "-1.5", "3"]];
  assert.deepEqual(report.steps[0].observed, [{ label: "Window drawing nodes", value: JSON.stringify(values) }]);
  meshes.push(meshes[0]);
  assert.equal((await drive(script, trial)).report.completed, false);
  meshes.pop();
  meshes[0].matrix[13] = null;
  assert.equal((await drive(script, trial)).report.completed, false);
  delete canvas.drawingObservation;
  assert.equal((await drive(script, trial)).report.completed, false);
});

test("drawing readings follow the submitted symbols, signed vectors and scale colour", async () => {
  const canvas = element({ tag: "canvas" });
  const trial = page();
  trial.document.querySelectorAll = selector => selector === ".figure-canvas canvas" ? [canvas] : [];
  const matrix = (x, y, z) => [1,0,0,0, 0,1,0,0, 0,0,1,0, x,y,z,1];
  const instance = (layer, kind, id, role, name = "") => ({
    key: JSON.stringify([kind, id]), layer, role, name, matrix: matrix(2, 3, 4),
  });
  const meshes = [instance("model", "pipe", "p", "pipe"),
    instance("model", "support", "s", "support", "symbol-guide"),
    instance("model", "component", "e", "componentRigid", "symbol-bend"),
    instance("model", "node", "n", "node"), instance("result", "node", "n", "deformedShape"),
    instance("result", "support", "s", "reactionForce", "viewport-reaction-force-head"),
    instance("result", "support", "s", "reactionForce", "viewport-reaction-force-shaft")];
  canvas["--result-scale-7"] = "#876543";
  meshes[3].colour = 0x876543;
  meshes[4].matrix = matrix(2.5, 3, -1);
  for (const m of meshes.slice(5)) m.matrix.splice(4, 3, -1, 0, 2);
  const scene = { meshes, width: 400, height: 200, revision: 17, calls: 2 };
  canvas.drawingObservation = scene;
  async function check(name, rows) {
    const list = "drawing " + name;
    const { report } = await drive(plan([{ id: "read", read: { list } }]), trial);
    if (!rows) assert.equal(report.completed, false);
    else assert.deepEqual(report.steps[0].observed, [{ label: "Window " + list, value: JSON.stringify(rows) }]);
  }
  await check("symbols", [["e", "bend"], ["p", "pipe"], ["s", "guide"]]);
  await check("shape", [["n", "+", "0", "-"]]);
  await check("reactions", [["s", "force-head", "-", "0", "+"], ["s", "force-shaft", "-", "0", "+"]]);
  await check("peak", [["node", "n"]]);
  meshes[1].name = "symbol-line_stop";
  meshes[2].matrix.fill(0);
  meshes[6].matrix[4] = 1;
  meshes[3].colour = 0x123456;
  meshes[4].matrix = matrix(1, 3, 5);
  await check("symbols", [["p", "pipe"], ["s", "line_stop"]]);
  await check("reactions", [["s", "force-head", "-", "0", "+"], ["s", "force-shaft", "+", "0", "+"]]);
  await check("shape", [["n", "-", "0", "+"]]);
  await check("peak", []);
  delete canvas["--result-scale-7"];
  await check("peak", null);
  meshes.splice(3, 1);
  await check("shape", null);
  scene.width = 2;
  await check("symbols", null);
});

test("the supplied job must be visible and its grid must show exactly the filtered row", async () => {
  const script = {window:"product", supplied:"cantilever", ...plan([{id:"tip", read:"Shown value"}])};
  const observe = async change => {
    const trial = page();
    trial.all[0].textContent = "Shown value";
    trial.count.textContent = "0.493647 mm";
    const job = element({text:"job-A"});
    job.attributes.title = "job-A";
    job.position = trial.all.length * 10;
    trial.all.push(job);
    const header = element({tag:"button"});
    header.firstChild = {textContent:"Value"};
    const cell = element({text:"0.493647"});
    cell.attributes["data-column"] = "value";
    const row = element({tag:"tr"});
    row.cells = [cell];
    const grid = element({tag:"table"});
    grid.querySelectorAll = selector => selector === "th button" ? [header] : [row];
    const digits = element({text:"6 significant digits"});
    const query = trial.document.querySelectorAll;
    trial.document.querySelectorAll = selector => {
      if (selector === ".result-state span[title]") return [job];
      if (selector === ".result-count > span:not(.result-reading)") return [digits];
      if (selector === 'table[aria-label="Solved results"]') return [grid];
      return query.call(trial.document, selector);
    };
    trial.productSession = async (_call, _plan, report) => { report.supplied = {}; return {}; };
    change({job, row, cell, digits, header, grid});
    return (await drive(script, trial, () => ({}))).report;
  };
  const ok = await observe(() => {});
  assert.equal(ok.completed, true, ok.error);
  assert.deepEqual(ok.supplied, {visible:"job-A", drawn:[{id:"tip", job:"job-A",
    rounding:"6 significant digits", columns:[["value","Value"]], cells:["0.493647"]}]});
  for (const [change, failure] of [
    [({job}) => { job.hidden = true; }, /expected one job above the table/],
    [({job}) => { job.position = 0; }, /covered or off screen/],
    [({job}) => { job.attributes.title = "job-B"; }, /title differ/],
    [({digits}) => { digits.hidden = true; }, /rounding rule/],
    [({cell}) => { cell.hidden = true; }, /header or cell/],
    [({header}) => { header.hidden = true; }, /header or cell/],
    [({row}) => { row.hidden = true; }, /filtered result row/],
    [({grid}) => { grid.hidden = true; }, /results table/],
  ]) {
    const failed = await observe(change);
    assert.equal(failed.completed, false);
    assert.match(failed.error, failure);
  }
});

test("the solve step reads only the job whose outcome it received, even with another preview open", async () => {
  const trial = page();
  const lists = "ol,ul,[role=list]";
  const query = trial.document.querySelectorAll;
  trial.document.querySelectorAll = selector => selector === lists ? trial.all.filter(e => e.tag === "ol") : query(selector);
  const panel = element({ tag: "aside", text: "Job new\nRunning new\nOutcome for new\nCompleted" });
  const icon = element({ tag: "span" });
  icon.attributes = { "aria-label": "Details", title: "Memory use" };
  panel.querySelectorAll = () => [icon];
  const job = (id, revision, preview) => {
    const card = element({ tag: "article" });
    const rows = [];
    function add(row) {
      row.position = trial.all.length * 10;
      trial.all.push(row);
      rows.push(row);
      row.closest = selector => selector === "article" ? card : selector.includes("aside") ? panel : null;
      return row;
    }
    function reading(name, value) {
      const label = add(element({ id: id + "-" + rows.length, text: name }));
      return add(element({ labelledBy: label.id, text: value }));
    }
    const number = reading("Job", id);
    const model = reading("Model revision", revision);
    const state = reading("Preview", preview);
    const progress = add(element({ tag: "ol" }));
    progress.attributes["aria-label"] = "Progress";
    progress.children = [element({ tag: "li", text: "Running " + id })];
    const outcome = reading("Outcome for " + id, "Completed");
    card.querySelectorAll = selector => trial.document.querySelectorAll(selector).filter(e => rows.includes(e));
    return { number, model, progress, outcome, state };
  };
  job("old", "1", "Earlier revision");
  const current = job("new", "2", "Current revision");
  trial.session = { before: () => ({}), solution: () => ({ id: "new" }) };
  const solve = { job: "Job", revision: "Model revision", progress: "Progress", outcome: "Outcome for " };
  const script = { window: "product", ...plan([{id: "solve", click: "Add one", solve, read: "Preview"}]) };
  const exercise = async () => (await drive(script, trial, () => ({}))).report;
  const report = await exercise();
  assert.equal(report.completed, true, report.steps[0].error);
  assert.deepEqual(report.steps[0].solve, {
    native: { id: "new" }, job: "new", revision: "2", progress: ["Running new"], outcome: "Completed",
    panel: panel.textContent + "\nDetails\nMemory use",
  });
  assert.deepEqual(report.steps[0].observed, [{label: "Preview", value: "Current revision"}]);
  panel["::before"] = '"Numerical health"';
  icon["::after"] = '"1 sensitive"';
  assert.equal((await exercise()).steps[0].solve.panel,
    panel.textContent + '\n"Numerical health"\n"1 sensitive"\nDetails\nMemory use');
  delete panel["::before"];
  icon.hidden = true;
  assert.equal((await exercise()).steps[0].solve.panel, panel.textContent);
  panel.hidden = true;
  assert.equal((await exercise()).completed, false);
  panel.hidden = false;
  for (const field of Object.values(current)) {
    field.hidden = true;
    assert.equal((await exercise()).completed, false);
    field.hidden = false;
  }
  const parent = current.outcome.closest;
  current.outcome.closest = () => null;
  assert.equal((await exercise()).completed, false);
  current.outcome.closest = parent;
  job("new", "2", "Current revision");
  assert.equal((await exercise()).completed, false);
});

test("a covered product window can become ready and settle without WebKit timers", async () => {
  const script = { window: "product", ...plan([{ id: "change", click: "Add one", read: "Count" }]) };
  const trial = page({ ready: false });
  trial.timer = () => { throw Error("WebKit timer unavailable"); };
  const events = [];
  let busy = false;
  trial.document.querySelector = name => name === '[aria-busy="true"]' && busy;
  trial.add.onclick = () => { busy = true; events.push("click"); };
  const { report } = await drive(script, trial, async name => {
    if (name === "read_capabilities") return { read_model: {} };
    if (name !== "native_smoke_pause") return;
    await new Promise(resolve => setImmediate(resolve));
    if (events.length === 0) trial.document.body.dataset.ready = "true";
    if (events.length === 3) {
      busy = false;
      trial.count.textContent = "1";
    }
    events.push("pause");
    assert.ok(events.length <= 4);
  });
  assert.equal(report.completed, true);
  assert.deepEqual(events, ["pause", "click", "pause", "pause"]);
  assert.deepEqual(report.steps[0].observed, [{ label: "Count", value: "1" }]);
  const failed = await drive(script, page(), name => {
    if (name === "read_capabilities") return {};
    if (name === "native_smoke_pause") throw Error("Native wait failed");
  });
  assert.equal(failed.report.completed, false);
  assert.equal(failed.report.steps[0].error, "Native wait failed");
});

test("a local choice yields to the page, then waits for any busy work before reading", async () => {
  for (const mode of ["local", "busy", "dependent", "covered"]) {
    const trial = page();
    const field = element({tag:"select"});
    field.attributes["aria-label"] = "Axis";
    field.options = [element({text:"X"}), element({text:"Y"})];
    field.options.forEach((option,index) => { option.label = option.innerText; option.index = index; });
    field.position = trial.all.length * 10;
    trial.all.push(field);
    field.focus = () => {};
    field.blur = () => {};
    const events = [];
    let busy = false;
    trial.timer = () => { throw Error("WebKit timer unavailable"); };
    trial.document.querySelector = selector => selector === '[aria-busy="true"]' && busy;
    field.dispatchEvent = event => events.push(event.type);
    field.selectedOptions = [field.options[0]];
    trial.channel = class {
      port1 = {close() { events.push("close 1"); }};
      port2 = {
        close() { events.push("close 2"); },
        postMessage: () => setImmediate(() => {
          events.push("page");
          busy = mode === "busy";
          if (mode === "covered") trial.document.elementFromPoint = () => trial.add;
          field.selectedOptions = [field.options[field.selectedIndex]];
          this.port1.onmessage();
        }),
      };
    };
    const read = mode === "dependent" ? "Count" : "Axis";
    const script = {window:"product", ...plan([{id:"axis",select:{label:"Axis",text:"Y"},read}])};
    const {report} = await drive(script,trial,name => {
      if (name === "read_capabilities") return {};
      if (name !== "native_smoke_pause") return;
      events.push("native");
      if (mode === "busy") {
        busy = false;
        field.selectedOptions = [field.options[0]];
      }
      trial.count.textContent = "1";
    });
    if (mode === "dependent") {
      assert.deepEqual(events, ["input","change","native"]);
      assert.deepEqual(report.steps[0].observed, [{label:"Count",value:"1"}]);
      continue;
    }
    const expected = ["input","change","page","close 1","close 2"];
    if (mode === "busy") expected.push("native");
    assert.deepEqual(events, expected, mode);
    if (mode === "covered") {
      assert.equal(report.completed, false);
      assert.match(report.steps[0].error, /covered/);
    } else {
      assert.equal(report.completed, true, report.steps[0].error);
      assert.deepEqual(report.steps[0].observed, [{label:"Axis",value:mode === "busy" ? "X" : "Y"}]);
    }
  }
});

test("a product scroll must find the same drawn output on the next page turn", async () => {
  const trial = page();
  let turns = 0;
  trial.count.scrollIntoView = () => { setImmediate(() => { trial.all[1] = {...trial.count}; }); };
  trial.channel = class {
    port1 = {close() {}};
    port2 = {close() {}, postMessage: () => setImmediate(() => { turns++; this.port1.onmessage(); })};
  };
  const script = {window:"product", ...plan([{id:"move",scroll:"Count",read:"Count"}])};
  const {report} = await drive(script,trial,name => {
    if (name === "read_capabilities") return {};
    if (name === "native_smoke_pause") throw Error("Unexpected native wait");
  });
  assert.equal(turns,1);
  assert.equal(report.completed,false);
  assert.match(report.steps[0].error,/changed while scrolling/);
});

test("each product action waits for its own native progress message before touching the window", async () => {
  const script = {window:"product", ...plan([
    {id:"first",click:"Add one",read:"Count"},
    {id:"second\nline",click:"Add one",read:"Count"},
  ])};
  const trial = page();
  const events = [];
  trial.add.onclick=()=>events.push("click");
  const reply = async (name, args) => {
    if (name === "read_capabilities") return {read_model:{}};
    if (name === "native_smoke_log") {
      await new Promise(resolve=>setTimeout(resolve,5));
      events.push(args.line);
    }
  };
  const {report} = await drive(script,trial,reply);
  assert.equal(report.completed,true);
  assert.deepEqual(events,['Step "first"',"click",'Step "second\\nline"',"click"]);
  const refused = await drive(script,trial,(name,args)=>{
    if (name==="native_smoke_log") throw Error("No driver connection");
    return reply(name,args);
  });
  assert.equal(refused.report.completed,false);
  assert.equal(refused.report.error,"No driver connection");
  assert.deepEqual(refused.report.steps,[]);
  assert.equal(events.length,4);
  const ordinary = await drive(plan(script.steps),page());
  assert.ok(ordinary.calls.every(([name])=>name!=="native_smoke_log" && name!=="native_smoke_pause"));
});

test("CSV captures the selected solve and its cells even after an edit to the open model", async () => {
  const trial = page();
  trial.add.textContent = "Save CSV";
  trial.all[0].textContent = "Result rows";
  trial.count.textContent = "1–1 of 1";
  const status = element({ id: "message", text: "CSV save" });
  const saved = element({ id: "saved", labelledBy: "message" });
  status.position = 50;
  saved.position = 60;
  trial.all.push(status, saved);
  const table = element({ tag: "table" });
  const value = element({ text: "-2.00000" });
  const header = { ...element({ tag: "button" }), firstChild: { textContent: "Value" } };
  const row = { ...element({ tag: "tr" }), cells: [value] };
  table.querySelectorAll = key => key === "th button" ? [header] : key === "tbody tr" ? [row] : [];
  const query = trial.document.querySelectorAll;
  const heading = element({ text: "job-2" });
  heading.previousElementSibling = element({ text: "Revision 3" });
  const picker = element({ tag: "select" });
  picker.selectedOptions = [{ value: "job-2", label: "Revision 3 · Solve 1" }];
  trial.document.querySelectorAll = key => {
    if (key === 'table[aria-label="Solved results"]') return [table];
    if (key === 'select[aria-label="Result solve"]') return [picker];
    if (key === ".result-state > span[title]") return [heading];
    return query(key);
  };
  trial.add.onclick = () => {
    value.textContent = "other";
    saved.textContent = "Saved 1 row to Tip.csv";
  };
  const choice = { kind: "csv", name: "Tip.csv", path: "/home/Downloads/Tip.csv" };
  const exercise = () => drive(plan([{ id:"save", click:"Save CSV", choice, read:"CSV save" }]), trial, name =>
    name === "read_model" ? { revision:4, state:"d".repeat(64) } : 0);
  const { report } = await exercise();
  assert.equal(report.completed, true);
  assert.deepEqual(report.steps[0].table, {
    revision:3, solve:"job-2", columns:["Value"], rows:[["-2.00000"]], range:"1–1 of 1",
  });
  assert.equal(report.steps[0].observed[0].value, "Saved 1 row to Tip.csv");
  for (const [id, label] of [["job-1", "Revision 3"], ["job-2", "Revision 4"]]) {
    heading.textContent = id;
    heading.previousElementSibling.textContent = label;
    const bad = await exercise();
    assert.match(bad.report.steps[0].error, /disagree with the selection/);
    assert.ok(!bad.calls.some(([name]) => name === "native_smoke_choose"));
  }
});

test("check the queue before the click and after its asynchronous file work settles", async () => {
  const choice = { kind: "save", name: "Beam.json", path: "/home/Downloads/Beam.json" };
  for (const mode of ["consumed", "stale", "unused"]) {
    const trial = page();
    const events = [];
    let queued = mode === "stale", busy = false;
    trial.document.querySelector = selector => selector === '[aria-busy="true"]' && busy;
    trial.add.onclick = () => {
      events.push("click");
      busy = true;
      setTimeout(() => {
        events.push("settled");
        busy = false;
        if (mode === "consumed") queued = false;
      }, 70);
    };
    const {report} = await drive(plan([{id:"save", click:"Add one", choice, read:"Count"}]), trial, (command, args) => {
      if (command === "native_smoke_choose") {
        events.push(args.path);
        queued = true;
      }
      if (command === "native_smoke_clear_choices") {
        events.push("check");
        const remaining = Number(queued);
        queued = false;
        return remaining;
      }
    });
    assert.equal(report.completed, mode === "consumed");
    assert.deepEqual(events, mode === "stale" ? ["check"] : ["check", choice.path, "click", "settled", "check"]);
    if (mode === "consumed") assert.deepEqual(report.steps[0].choice, {kind:choice.kind, name:choice.name, remaining:0});
    else assert.match(report.steps[0].error, mode === "stale" ? /previous file choice/ : /did not use/);
  }
});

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

test("a labelled scroll must expose the same value before it can be read", async () => {
  const step = { id: "below", scroll: "Count", read: "Count" };
  for (const mode of ["moves", "in place", "covered", "hidden", "changed", "replaced"]) {
    const trial = page();
    let scrolls = 0;
    trial.count.hidden = mode === "hidden";
    trial.document.elementFromPoint = () => scrolls && mode !== "covered" ? trial.all[1] : trial.add;
    trial.count.scrollIntoView = () => {
      scrolls++;
      if (mode === "changed") trial.count.hidden = true;
      if (mode === "replaced") trial.all[1] = { ...trial.count };
    };
    const action = mode === "in place" ? { id: "plain", read: "Count" } : step;
    const { report } = await drive(plan([action]), trial);
    assert.equal(scrolls, Number(!["in place", "hidden"].includes(mode)), mode);
    assert.equal(report.completed, mode === "moves", mode);
    if (mode === "replaced") assert.match(report.steps[0].error, /changed while scrolling/);
    assert.deepEqual(report.steps[0].observed, mode === "moves" ? [{ label: "Count", value: "0" }] : []);
  }
});

test("a hidden, covered or ambiguous control cannot act, and a hidden value cannot pass", async () => {
  for (const change of [
    trial => { trial.add.hidden = true; },
    trial => { trial.document.elementFromPoint = () => trial.count; },
    trial => { trial.all.push(element({ tag: "button", text: "Add one" })); },
  ]) {
    const trial = page();
    change(trial);
    const { report } = await drive(plan([{ id: "x", click: "Add one", read: "Count" }]), trial);
    assert.equal(report.completed, false);
    assert.match(report.steps[0].error, /found [02]|covered/);
    assert.equal(trial.count.textContent, "0");
  }
  const missing = page();
  missing.count.hidden = true;
  const { report } = await drive(plan([{ id: "x", read: "Count" }]), missing);
  assert.match(report.steps[0].error, /expected one value labelled "Count", found 0/);
  const covered = page();
  covered.document.elementFromPoint = () => covered.add;
  const behind = await drive(plan([{ id: "x", read: "Count" }]), covered);
  assert.match(behind.report.steps[0].error, /covered or off screen/);
});

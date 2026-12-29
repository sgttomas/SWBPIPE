import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import vm from "node:vm";
import { productDriver } from "./session.mjs";
import { challenge, productFailures } from "./product.mjs";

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

function drive(plan, { document, driver = DRIVER, transformCallback, timer = setTimeout, channel = MessageChannel,
  clock = Date, session = {}, productSession = async () => session }, reply = () => null) {
  return new Promise((resolve) => {
    const calls = [];
    const ipc = {
      transformCallback,
      invoke: async (command, args) => {
        calls.push([command, args]);
        if (command === "native_smoke_plan") return plan;
        if (command === "native_smoke_finish") resolve({ report: JSON.parse(JSON.stringify(args.report)), hold: args.hold, calls });
        return reply(command, args);
      },
    };
    const window = { innerWidth: 1280, innerHeight: 800, __TAURI_INTERNALS__: ipc, getComputedStyle: (node, pseudo) => ({
      content: node[pseudo] ?? "none", pointerEvents: node.pointerEvents, getPropertyValue: name => node[name] ?? "",
      overflowX: node.overflowX ?? "visible", overflowY: node.overflowY ?? "visible",
    }) };
    vm.runInNewContext(driver, { window, document, setTimeout: timer, Date: clock, Promise,
      Error, String, JSON, TextEncoder, MessageChannel:channel, Event, productSession });
  });
}

const plan = (steps, ending = "quit") => ({ nonce: "n", head: "h", launch: 1, ending, steps });

test("a quit waits for the native question and fails if it never arrives", async () => {
  const step = {id:"quit", quit:"key"};
  const question = "Quitting will discard a solve that is still running.";
  for (const answer of [question, null]) {
    let elapsed = 0;
    const trial = {...page(), clock: {now: () => elapsed}};
    const {report, calls} = await drive({window:"product", ...plan([step])}, trial, name => {
      if (name === "read_capabilities") return {};
      if (name === "native_smoke_pause") elapsed += 1000;
      if (name === "native_smoke_question") return elapsed < 2000 ? null : answer;
    });
    const presses = calls.filter(([name]) => name === "native_smoke_press_quit");
    assert.deepEqual(JSON.parse(JSON.stringify(presses)), [["native_smoke_press_quit", {how:"key", keep:true}]]);
    assert.equal(report.completed, !!answer);
    if (answer) assert.deepEqual(report.steps[0].quit, {how:"key", question});
    else assert.match(report.steps[0].error, /No question after a quit by key/);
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

test("selection reads each drawn surface independently and rejects a covered target",async()=>{
  const trial=page();
  const selected=["p1","Select pipe p1","Select pipe p1 in drawing","Select pull in out"].map((text,index)=>{
    const item=element({text});
    item.position=index*10;
    return item;
  });
  const selectors=[".run-grid",".record-list",".figure-labels",".case-link"];
  trial.document.elementFromPoint=x=>selected[Math.floor(x/10)];
  trial.document.querySelectorAll=selector=>{
    const match=selectors.findIndex(key=>selector.startsWith(key));
    return match<0 ? [] : [selected[match]];
  };
  const script=plan([{id:"chosen",read:{list:"model selection"}}]);
  const get=async()=>(await drive(script,trial)).report;
  const good=await get();
  const entries=JSON.parse(good.steps[0].observed[0].value);
  assert.deepEqual(entries.map(e=>e[0]),["layout","browser","drawing","cases"]);
  for (const item of selected) {
    item.hidden=true;
    assert.notDeepEqual(JSON.parse((await get()).steps[0].observed[0].value),entries);
    item.hidden=false;
  }
  trial.document.elementFromPoint=()=>null;
  assert.equal((await get()).completed,false);
});

test("Results messages include any unexpected notice after opening an empty project", async () => {
  const panel = element({ text: "Run Solve" });
  const trial = page();
  trial.document.querySelectorAll = selector => selector === 'aside[aria-label="Results"] .panel-body' ? [panel] : [];
  const script = plan([{ id: "empty", read: { list: "results messages" } }]);
  const observed = async () => (await drive(script, trial)).report.steps[0].observed;
  assert.deepEqual(await observed(), [{ label: "Window results messages", value: '["Run Solve"]' }]);
  panel.textContent = "Recorded solves\n\nRun Solve";
  assert.deepEqual(await observed(), [{ label: "Window results messages", value: '["Recorded solves","Run Solve"]' }]);
  panel.hidden = true;
  assert.equal((await drive(script, trial)).report.completed, false);
});

function resultsPage() {
  const trial = page();
  const { document } = trial;
  const rect = (left, top, width, height) => ({ left, top, width, height, right: left + width, bottom: top + height });
  const panel = { overflowY: "auto", clientLeft: 0, clientTop: 0, clientWidth: 210, clientHeight: 120,
    getBoundingClientRect: () => rect(0, 0, 210, 120) };
  const grid = { ...element({}), parentElement: panel, overflowX: "auto", overflowY: "auto", scrollLeft: 90,
    offsetHeight: 100, clientWidth: 180, clientHeight: 97, clientLeft: 1, clientTop: 1,
    getBoundingClientRect: () => rect(9, 9, 200, 100),
    scrollBy({ left }) { this.scrollLeft = Math.max(0, Math.min(300, this.scrollLeft + left)); },
  };
  const headers = ["Component", "Sign convention"].map(text => ({
    ...element({ tag: "th", text: text + " ↕" }), get innerText() { return this.textContent; },
    getBoundingClientRect: () => rect(10, 10, 180, 30),
  }));
  const cells = ["component", "sign_convention"].map((column, cellIndex) => ({
    ...element({ tag: "td", text: cellIndex ? "First line, second line, last line" : "Fy" }),
    get innerText() { return this.textContent; }, cellIndex, isConnected: true, dataset: { column },
    getBoundingClientRect: () => rect((cellIndex ? 310 : 10) - grid.scrollLeft, 40, 180, 67),
  }));
  const row = { ...element({ tag: "tr" }), cells, getBoundingClientRect: () => rect(10 - grid.scrollLeft, 40, 480, 67) };
  const body = { ...element({ tag: "tbody" }), rows: [row] };
  const table = { ...element({ tag: "table" }), tBodies: [body], tHead: { rows: [{ cells: headers }] },
    closest: selector => selector === ".results-grid" ? grid : null };
  const heading = element({ text: "selected-job" });
  heading.previousElementSibling = element({ text: "Revision 3" });
  const picker = { ...element({ tag: "select" }), selectedOptions: [{ value: "selected-job", label: "Revision 3 · Solve" }] };
  const tables = [table], covers = [];
  document.querySelectorAll = selector => ({
    'table[aria-label="Solved results"]': tables, 'select[aria-label="Result solve"]': [picker],
    ".result-state > span[title]": [heading], "body *": covers,
  })[selector] ?? [];
  document.documentElement = { clientWidth: 300, clientHeight: 200 };
  document.createRange = () => ({
    selectNodeContents(cell) { this.cell = cell; },
    getClientRects() {
      const left = this.cell.getBoundingClientRect().left + 10;
      return this.cell === cells[0] ? [rect(left, 64, 18, 15)]
        : [rect(left, 46, 151, 15), rect(left, 65, 154, 15), rect(left, 84, 60, 15)];
    },
  });
  document.elementFromPoint = (x, y) => cells.find(cell => {
    const box = cell.getBoundingClientRect();
    return x >= box.left && x < box.right && y >= box.top && y < box.bottom;
  });
  const script = { window: "product", ...plan([{ id: "shown", read: { list: "result row" } }]) };
  const observe = async () => (await drive(script, trial, () => ({}))).report.steps[0];
  return { document, grid, panel, cells, headers, body, table, tables, heading, covers, observe };
}

test("a result row reads the two actual cells across horizontal scroll and restores the grid", async () => {
  const { grid, cells, observe } = resultsPage();
  for (const component of ["Fy", "Mz"]) {
    cells[0].textContent = component;
    const result = await observe();
    assert.deepEqual(result.observed, [{ label: "Window result row", value: JSON.stringify([component, cells[1].innerText]) }]);
    assert.equal(grid.scrollLeft, 90);
  }
});

test("a scrollbar can leave a 67px result row below a 30px header eight pixels short of readable text", async () => {
  const { grid, observe } = resultsPage();
  assert.equal(grid.offsetHeight, 100);
  grid.clientHeight = 81; // Last line ends at 89 relative to the client top.
  assert.match((await observe()).error, /Clipped result row/);
  grid.clientHeight = 96; // Text fits, but the complete row does not.
  assert.match((await observe()).error, /Clipped result row/);
  assert.equal(grid.scrollLeft, 90);
});

test("a result reading fails on clipping, covers, a stale solve or a malformed first row", async () => {
  for (const [change, reason] of [
    [({ headers }) => { headers[1].getBoundingClientRect = () => ({ width: 180, height: 31, bottom: 41 }); }, /Clipped result row/],
    [({ panel }) => { panel.clientHeight = 106; }, /Clipped result row/],
    [({ document }) => { document.documentElement.clientHeight = 106; }, /Clipped result row/],
    [({ document }) => { document.documentElement.clientWidth = 110; }, /Clipped result text/],
    [({ grid }) => { grid.overflowX = "hidden"; }, /Cannot scroll/],
    [({ grid }) => { grid.scrollBy = () => {}; }, /Clipped result text/],
    [({ document }) => {
      const hit = document.elementFromPoint;
      document.elementFromPoint = (x, y) => y >= 91 ? null : hit(x, y);
    }, /Covered work area/],
    [({ covers }) => covers.push({ ...element({}), pointerEvents: "none",
      getBoundingClientRect: () => ({ left: 35, right: 38, top: 85, bottom: 98, width: 3, height: 13 }) }), /Covered work area/],
    [({ document }) => {
      const create = document.createRange;
      document.createRange = () => {
        const range = create(), lines = range.getClientRects.bind(range);
        range.getClientRects = () => lines().map((line, i) => i === 2 ? { ...line, bottom: 108 } : line);
        return range;
      };
    }, /Clipped result text/],
    [({ document }) => { document.createRange = () => ({ selectNodeContents() {}, getClientRects: () => [] }); }, /Missing result lines/],
    [({ heading }) => { heading.textContent = "old-job"; }, /disagree/],
    [({ tables, table }) => tables.push(table), /expected one results table/],
    [({ table }) => { table.hidden = true; }, /expected one results table/],
    [({ table }) => { table.closest = () => null; }, /Incomplete result row/],
    [({ body }) => { body.rows = []; }, /Incomplete result row/],
    [({ body }) => { body.rows.unshift({ ...body.rows[0], hidden: true }); }, /Incomplete result row/],
    [({ cells }) => { cells[1].hidden = true; }, /Incomplete result row/],
    [({ cells }) => { cells[1].textContent = "  "; }, /Missing result text/],
    [({ headers }) => { headers[1].textContent = "ID"; }, /Mislabelled/],
    [({ cells }) => { cells[0].dataset.column = "other"; }, /expected one component/],
    [({ cells }) => { cells[1].dataset.column = "component"; }, /expected one component/],
    [({ grid, cells }) => {
      const scroll = grid.scrollBy.bind(grid);
      grid.scrollBy = delta => { scroll(delta); if (grid.scrollLeft > 90) cells[0].textContent = "changed"; };
    }, /changed while scrolling/],
  ]) {
    const trial = resultsPage();
    change(trial);
    const result = await trial.observe();
    assert.match(result.error, reason);
    assert.deepEqual(result.observed, []);
    assert.equal(trial.grid.scrollLeft, 90);
  }
});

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
    key: JSON.stringify([kind, id]), layer, matrix: [1,0,0,0, 0,1,0,0, 0,0,1,0, ...xyz,1],
  });
  const meshes = [instance("n2", [2, -3, 4]), instance("n1", [-1, 0, 0]),
    instance("n2", [3, 8, 2], "result"), instance("p", [2, 0, 0], "model", "pipe")];
  canvas.drawingObservation = { meshes, width: 800, height: 400, revision: 7, calls: 1, origin: { x: 1, y: 1.5, z: -1 } };
  const { report } = await drive(script, trial);
  const values = [["revision", "7"], ["n1", "0", "1.5", "-1"], ["n2", "3", "-1.5", "3"]];
  assert.deepEqual(report.steps[0].observed, [{ label: "Window drawing nodes", value: JSON.stringify(values) }]);
  canvas.drawingObservation.width = 1;
  assert.equal((await drive(script, trial)).report.completed, false);
  canvas.drawingObservation.width = 800;
  for (const w of [0,1]) {
    meshes.push({...instance("hidden", [0,0,0]), matrix:Array(16).fill(0).with(15,w)});
    assert.deepEqual((await drive(script, trial)).report.steps[0].observed, report.steps[0].observed);
    meshes.pop();
  }
  meshes.push(meshes[0]);
  assert.equal((await drive(script, trial)).report.completed, false);
  meshes.pop();
  meshes[0].matrix[13] = null;
  assert.equal((await drive(script, trial)).report.completed, false);
  delete canvas.drawingObservation;
  assert.equal((await drive(script, trial)).report.completed, false);
});

test("a new colour key at the same revision needs its own submitted frame", async () => {
  for (const next of ["n3", "wrong", null]) {
    const trial = page();
    const canvas = element({ tag: "canvas" });
    canvas["--result-scale-7"] = "#876543";
    const scene = id => ({ revision: 2, calls: 1, width: 400, height: 200, meshes: [{
      layer: "model", role: "node", key: JSON.stringify(["node",id]), colour: 0x876543,
      matrix: [1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1],
    }] });
    canvas.drawingObservation = scene("n0");
    canvas.drawingPending = true;
    trial.document.getElementById("count-label").textContent = "Colour maximum at";
    trial.count.textContent = "n3";
    trial.document.querySelector = selector => selector === ".figure-canvas canvas" ? canvas : null;
    const query = trial.document.querySelectorAll;
    trial.document.querySelectorAll = selector => selector === ".figure-canvas canvas" ? [canvas] : query(selector);
    let pauses = 0;
    let atFrame;
    trial.clock = { now: () => pauses * 6000 };
    const script = { window: "product", ...plan([
      { id: "first-Z-case-frame", read: "Colour maximum at" },
      { id: "peak", read: { list: "drawing peak" } },
    ]) };
    const {report} = await drive(script, trial, (name, args) => {
      if (name === "read_capabilities") return {};
      // Why: The observer takes the picture on the ordinary legend read, before the peak read starts.
      if (name === "native_smoke_log" && args.line === 'Step "peak"') atFrame = canvas.drawingObservation;
      if (name === "native_smoke_pause" && ++pauses === 2 && next) {
        canvas.drawingObservation = scene(next);
        canvas.drawingPending = false;
      }
    });
    if (next === null) {
      assert.equal(report.completed, false);
      assert.match(report.steps[0].error, /timed out/);
    } else {
      assert.equal(report.completed, true);
      assert.equal(pauses, 2);
      assert.equal(report.steps[0].observed[0].value, "n3");
      assert.deepEqual(atFrame, scene(next));
      assert.equal(report.steps[1].observed[0].value, JSON.stringify([["node",next]]));
    }
  }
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
  for (const m of meshes.slice(5)) m.matrix.splice(0, 11, 0,1,0,0, -1,0,2,0, 2,0,1);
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
  meshes[5].name += "-dimmed";
  meshes[6].name += "-dimmed";
  await check("reactions", [["s", "force-head", "-", "0", "+"], ["s", "force-shaft", "-", "0", "+"]]);
  await check("peak", [["node", "n"]]);
  const visible=meshes.map(m=>m.matrix);
  for (const m of meshes) m.matrix=Array(16).fill(0).with(15,1);
  for (const list of ["symbols","shape","reactions","peak"]) await check(list,[]);
  meshes.forEach((m,i)=>{ m.matrix=visible[i]; });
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
  for (const mode of ["local", "busy", "dependent", "covered", "focus scroll", "covered on focus"]) {
    const trial = page();
    const field = element({tag:"select"});
    field.attributes["aria-label"] = "Axis";
    field.options = [element({text:"X"}), element({text:"Y"})];
    field.options.forEach((option,index) => { option.label = option.innerText; option.index = index; });
    field.position = trial.all.length * 10;
    trial.all.push(field);
    let positioned = false;
    field.scrollIntoView = options => {
      positioned = options.behavior === "instant" && options.block === "center";
    };
    field.focus = options => {
      if (mode === "covered on focus" ||
          (["focus scroll","dependent"].includes(mode) && (!positioned || !options?.preventScroll))) {
        trial.document.elementFromPoint = () => trial.add;
      }
    };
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
    if (mode === "covered on focus") {
      assert.equal(report.completed, false);
      assert.match(report.steps[0].error, /covered/);
      assert.deepEqual(events, []);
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
    if (mode === "consumed") assert.deepEqual(report.steps[0].choice, {kind:choice.kind, name:choice.name, remaining:0, question:null});
    else assert.match(report.steps[0].error, mode === "stale" ? /previous file choice/ : /did not use/);
  }
});

test("a declined file choice sends no path, and the question asked is reported word for word", async () => {
  const lost = "Opening another project will discard a solve that is still running.";
  for (const [kind, sent] of [["cancel", {keep:false}], ["keep", {keep:true}]]) {
    const choice = {kind, name:null};
    const { report, calls } = await drive(plan([{id:"open", click:"Add one", choice, read:"Count"}]), page(), command =>
      command === "native_smoke_question" ? lost : 0);
    assert.equal(report.completed, true, report.steps[0].error);
    const chosen = calls.filter(([name]) => name === "native_smoke_choose").map(([, args]) => args);
    assert.equal(JSON.stringify(chosen), JSON.stringify([sent]));
    assert.deepEqual(report.steps[0].choice, {kind, name:null, remaining:0, question:lost});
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

test("the real work areas must show both ends of every entered span", async () => {
  const script = plan([{id:"spans",read:{list:"drawing spans"}}]);
  const identity = [1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1];
  const instance = (kind, id, y) => ({
    key:JSON.stringify([kind,id]), role:kind, layer:"model", matrix:identity.with(13,y),
  });
  const original = {
    revision:4, calls:1, width:400, height:200, origin:{x:4,y:8,z:2},
    view:identity.with(12,.25), projection:identity.with(0,2),
    meshes:[instance("node","a",-.5),instance("node","b",.5),instance("pipe","feed",0)],
  };
  const trial = page();
  const {document} = trial;
  const table = element({tag:"table"});
  const pipe = ["feed","Straight pipe","a","b","10","0","1","0"];
  const cells = pipe.map((text,i)=>({...element({tag:"td",text}),getBoundingClientRect:()=>({
    left:i*25,top:130,width:25,height:30,right:(i+1)*25,bottom:160,
  })}));
  table.tBodies = [{rows:[{...element({tag:"tr"}),cells}]}];
  const box = {left:0,top:0,width:200,height:100,right:200,bottom:100};
  const canvas = {...element({tag:"canvas"}),getBoundingClientRect:()=>box};
  const grid = {...element({tag:"div"}),clientLeft:0,clientTop:0,clientWidth:200,clientHeight:100,
    getBoundingClientRect:()=>({...box,top:100,bottom:200})};
  const figure = {...element({tag:"div"}),getBoundingClientRect:()=>box,contains:item=>item!==null};
  table.contains = item => item===table || cells.includes(item);
  const selectors = {".figure-canvas canvas":canvas,".figure":figure,".sheet-scroll":grid,
    'table[aria-label="Layout rows"]':table};
  document.documentElement = {clientWidth:200,clientHeight:200};
  document.querySelectorAll = name => selectors[name] ? [selectors[name]] : [];
  const hit = (x,y) => y < 100 ? canvas : y>=130 && y<160 ? cells[Math.floor(x/25)] : grid;
  document.elementFromPoint = hit;
  const observe = async (scene=original) => {
    canvas.drawingObservation=scene;
    canvas.width=scene.width;
    canvas.height=scene.height;
    return (await drive(script,trial)).report.steps[0];
  };
  const expected = [["revision","4"],["feed","a","b"]];
  assert.deepEqual((await observe()).observed,[{label:"Window drawing spans",value:JSON.stringify(expected)}]);
  const [a,b,run]=original.meshes;
  const anchored = {...original,meshes:[a,b,run,instance("support","anchor",-.5)]};
  assert.deepEqual((await observe(anchored)).observed,[{label:"Window drawing spans",value:JSON.stringify(expected)}]);
  const centered = {...original,meshes:[a,instance("node","b",0),{...run,matrix:identity.with(5,.5).with(13,-.25)}]};
  assert.deepEqual((await observe(centered)).observed,[{label:"Window drawing spans",value:JSON.stringify(expected)}]);
  centered.meshes[1].matrix=Array(16).fill(0).with(15,1);
  assert.match((await observe(centered)).error,/drawn node at pipe end/);
  for (const meshes of [[a,b],[a,b,run,run],[a,run],[a,b,{...run,role:"node"}],[a,b,{...run,matrix:Array(16).fill(0)}],
    [a,b,instance("pipe","other",0)],[a,b,instance("pipe","feed",.2)],
    [a,b,{...run,matrix:identity.with(0,0).with(10,0)}],
    [a,b,{...run,matrix:identity.with(0,0).with(2,1)}],
    [a,b,{...run,matrix:identity.with(5,-1)}],[a,b,instance("node","copy",.5),run]]) {
    assert.ok((await observe({...original,meshes})).error);
  }
  for (const change of [{projection:identity.with(15,-1)},{projection:identity.with(5,3)},
    {view:identity.with(12,1)},{view:identity.with(14,-2)},{view:identity.with(0,NaN)},
    {view:[]},{height:0},{width:0}]) {
    assert.ok((await observe({...original,...change})).error);
  }
  for (const [u,v] of [[150,25],[150,75],[100,50],[100,150]]) {
    document.elementFromPoint=(x,y)=>x===u && y===v ? null : hit(x,y);
    assert.match((await observe()).error,/Covered/);
  }
  document.elementFromPoint=hit;
  const cellBox=cells[2].getBoundingClientRect;
  for (const position of [{top:200,bottom:230},{top:85,bottom:115},{left:-2},{right:204}]) {
    cells[2].getBoundingClientRect=()=>({...cellBox(),...position});
    assert.match((await observe()).error,/Clipped layout row/);
  }
  cells[2].getBoundingClientRect=cellBox;
  grid.clientWidth=197;
  assert.match((await observe()).error,/Clipped layout row/);
  grid.clientWidth=200;
  grid.clientHeight=59;
  assert.match((await observe()).error,/Clipped layout row/);
  grid.clientHeight=100;
  const cover=element({tag:"div"});
  document.elementFromPoint=(x,y)=>y===131 ? cover : hit(x,y);
  assert.match((await observe()).error,/Covered layout row/);
  document.elementFromPoint=(x,y)=>y<100 ? cover : hit(x,y);
  assert.match((await observe()).error,/Covered work area/);
  document.elementFromPoint=(x,y)=>x===150 && y===25 ? cover : hit(x,y);
  assert.match((await observe()).error,/Covered pipe end/);
  const chip=element({tag:"button",text:"Select node b in drawing"});
  cover.closest=selector=>selector===".figure-labels button" ? chip : null;
  assert.deepEqual((await observe()).observed,[{label:"Window drawing spans",value:JSON.stringify(expected)}]);
  document.elementFromPoint=hit;
  selectors["body *"]={...element({tag:"div"}),pointerEvents:"none",getBoundingClientRect:()=>box};
  assert.match((await observe()).error,/Covered work area/);
  selectors["body *"]={...element({tag:"div"}),pointerEvents:"none",getBoundingClientRect:grid.getBoundingClientRect};
  assert.match((await observe()).error,/Covered work area/);
  for (const patch of [
    {left:20,top:10,right:84,bottom:42,width:64,height:32},
    {left:0,top:100,right:6,bottom:200,width:6,height:100},
  ]) {
    const blocker={...element({tag:"div"}),getBoundingClientRect:()=>patch};
    selectors["body *"]=blocker;
    document.elementFromPoint=(x,y)=> x>=patch.left && x<patch.right && y>=patch.top && y<patch.bottom ? blocker : hit(x,y);
    assert.match((await observe()).error,/Covered work area/);
  }
  delete selectors["body *"];
  for (const edge of [1,24]) {
    document.elementFromPoint=(x,y)=>x===edge && y===145 ? cover : hit(x,y);
    assert.match((await observe()).error,/Covered layout row/);
  }
  document.elementFromPoint=hit;
  const revision={...element({tag:"div"}),pointerEvents:"none",
    closest:selector=>selector.split(",").includes(".drawing-revision") ? revision : null};
  selectors["body *"]=revision;
  revision.getBoundingClientRect=()=>({left:0,top:80,right:36,bottom:100,width:36,height:20});
  assert.deepEqual((await observe()).observed,[{label:"Window drawing spans",value:JSON.stringify(expected)}]);
  revision.getBoundingClientRect=()=>({left:142,top:20,right:178,bottom:40,width:36,height:20});
  assert.match((await observe()).error,/Covered pipe end/);
  delete selectors["body *"];
  let resizing=true;
  canvas.getBoundingClientRect=()=>resizing ? {...box,height:40,bottom:40} : box;
  setTimeout(()=>{resizing=false;},10);
  assert.deepEqual((await observe()).observed,[{label:"Window drawing spans",value:JSON.stringify(expected)}]);
  assert.equal(resizing,false);
  document.documentElement.clientHeight=199;
  assert.match((await observe()).error,/outside window/);
  document.documentElement.clientHeight=200;
  box.width=0;
  assert.match((await observe()).error,/expected one drawing canvas, found 0/);
});

test("a running solve agrees with the model before the click and the displayed revision", async t => {
  const directory = mkdtempSync(join(tmpdir(), "running-solve-"));
  t.after(() => rmSync(directory, {recursive:true, force:true}));
  const driver = readFileSync(productDriver(directory), "utf8");
  const script = {window:"product", ...plan([{id:"start", click:"Solve", starts:true, read:"Revision"}])};
  async function start(revision) {
    const trial = page();
    trial.driver = driver;
    trial.document.title = "SWBPIPE";
    trial.all[0].textContent = "Revision";
    trial.count.textContent = "2";
    trial.add.textContent = "Solve";
    trial.transformCallback = notify => {
      trial.add.onclick = () => notify({payload:{event:"progress", solve:"J", revision, state:"queued"}});
      return 1;
    };
    const {report} = await drive(script, trial, name => {
      if (name === "read_capabilities") return {read_capabilities:{}};
      if (name === "read_model") return {revision:2, state:"a".repeat(64)};
    });
    return report;
  }
  const good = await start(2);
  assert.deepEqual(good.steps[0].started, {job:"J", revision:2});
  assert.deepEqual(productFailures(script, good, 7), []);
  challenge(script, good, 7);
  for (const revision of [1, 3, undefined]) assert.match((await start(revision)).steps[0].error ?? "", /revision/);
  const [label] = good.steps[0].observed;
  for (const observed of [[], [label, label], [{...label, value:"3"}]]) {
    const bad = {...good, steps:[{...good.steps[0], observed}]};
    assert.match(productFailures(script, bad, 7)[0], /PRODUCT-SOLVE/);
  }
});

test("a forward CSV walk captures only visible labelled pages of that choice", async () => {
  function walk(change = () => {}, reset = false) {
    const trial = page();
    trial.all[0].textContent = "Result rows";
    trial.count.textContent = "1–8 of 9";
    const next = trial.add;
    next.textContent = "Next";
    const save = element({tag:"button", text:"Save CSV"});
    save.position = trial.all.length * 10;
    trial.all.push(save);
    const title = element({text:"job"});
    title.previousElementSibling = element({text:"Revision 2"});
    const picker = element({tag:"select"});
    picker.selectedOptions = [{value:"job", label:"Revision 2 · Solve 1"}];
    const state = element({text:"a".repeat(64), tag:"dd"});
    const term = element({text:"State"});
    term.nextElementSibling = state;
    const summary = element({text:"Source and identity"});
    const details = element({tag:"details"});
    summary.onclick = () => { details.open = !details.open; };
    details.querySelectorAll = key => key === "summary" ? [summary] : details.open ? [term] : [];
    const grid = element({tag:"table"});
    const headers = Array.from({length:12}, (_, i) => {
      const th = element({tag:"th"});
      const button = element({tag:"button",text:"Label" + i + " ↕"});
      button.attributes["aria-label"] = "Sort by Label" + i;
      button.firstChild = {textContent:"Label" + i};
      th.cellIndex = i;
      th.querySelectorAll = () => [button];
      return th;
    });
    headers[6].attributes["aria-sort"] = "descending";
    const rows = Array.from({length:9}, (_, n) => ({...element({tag:"tr"}),
      cells:headers.map((_, i) => ({...element({text:n+"."+i}), dataset:{column:i === 6 ? "value" : "c"+i}}))}));
    const body = {rows:rows.slice(0,8)};
    grid.tBodies = [body];
    grid.querySelectorAll = key => key === "thead th" ? headers :
      key === "th button" ? headers.flatMap(h => h.querySelectorAll()) : body.rows;
    const controls = ["Search results", "Result family", "Display units"].map((label,i) => {
      const field = element({tag:i ? "select" : "input"});
      field.attributes["aria-label"] = label;
      field.value = ["  Fy  ", "reaction", "stored"][i];
      if (!i) field.matches = selector => selector.includes("input");
      return field;
    });
    const panel = {querySelectorAll:key => key === "input,textarea,select" ? controls :
      key === ".result-selection details" ? [details] : []};
    grid.closest = () => panel;
    const query = trial.document.querySelectorAll;
    trial.document.querySelectorAll = key => key === 'table[aria-label="Solved results"]' ? [grid] :
      key === 'select[aria-label="Result solve"]' ? [picker] : key === ".result-state > span[title]" ? [title] : query(key);
    next.onclick = () => { body.rows = rows.slice(8); trial.count.textContent = "9–9 of 9"; };
    const choice = {kind:"csv", name:"File.csv", path:"/home/Downloads/File.csv"};
    change({headers, state, term, controls});
    return drive(plan([{id:"first", click:"Next", capturePage:true},
      ...(reset ? [{id:"change", click:"Next"}] : []),
      {id:"last", click:"Save CSV", capturePage:true, choice}]), trial, () => 0);
  }
  const {report} = await walk();
  assert.equal(report.completed, true, JSON.stringify(report.steps));
  const {previous, rows, view} = report.steps[1].table;
  assert.equal(previous.length, 1);
  assert.equal(previous[0].rows.length, 8);
  assert.equal(previous[0].rows[7][0], "7.0");
  assert.equal(rows[0][0], "8.0");
  assert.deepEqual(view, {text:"  Fy  ", family:"reaction", filters:{}, units:"stored", sort:["value","descending"]});
  assert.deepEqual((await walk(undefined, true)).report.steps[2].table.previous, []);
  for (const corrupt of [
    ({state}) => { state.hidden = true; }, ({term}) => { term.textContent = "Other"; },
    ({headers}) => { headers[0].hidden = true; },
    ({headers}) => { headers[1].querySelectorAll()[0].textContent = "Wrong"; },
    ({controls}) => { controls[0].hidden = true; },
  ]) {
    const failed = await walk(corrupt);
    assert.equal(failed.report.completed, false);
    assert.ok(!failed.calls.some(([name]) => name === "native_smoke_choose"));
  }
});

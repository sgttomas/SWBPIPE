import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { actionOf, discover, falsify, firstFailure, judgeRead, launches, meets, run } from "./run.mjs";

const HEAD = "e".repeat(40);
const read = (id, label, expect, more = {}) => ({ id, requirements: [], items: [], read: label, expect, ...more });

function steps(t, files) {
  const root = mkdtempSync(path.join(tmpdir(), "real-window-steps-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  for (const [file, document] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), typeof document === "string" ? document : JSON.stringify(document));
  }
  return root;
}

test("only product steps can request a view or layout inventory", t => {
  for (const list of ["results messages", "layout rows", "drawing nodes", "drawing spans", "drawing symbols", "drawing shape", "drawing reactions", "drawing peak"]) {
    const record = read("observe", { list }, [["one", "1"]]);
    const files = window => steps(t, { "DEL-10-03/test.json": { window, steps: [record] } });
    const [product] = discover(files("product"));
    assert.deepEqual(product.steps[0], record);
    assert.throws(() => discover(files("purpose-built")), /window list/);
  }
});

test("only a product step can compare a result row, with both strings kept out of the window", t => {
  const record = read("row", { list: "result row" }, ["Fx", "Positive along X"]);
  const load = (step, window = "product") => discover(steps(t, {
    "DEL-07-02/row.json": { window, steps: [step] },
  }));
  const [file] = load(record);
  assert.deepEqual(JSON.parse(JSON.stringify(actionOf(file.steps[0]))), { id: "row", read: record.read });
  assert.throws(() => load(record, "purpose-built"), /window list/);
  assert.throws(() => load({ ...record, read: { ...record.read, column: "value" } }), /window list/);
  for (const expect of [null, "Fx", [], ["Fx"], [...record.expect, "more"], [" ", "sign"], ["Fx", 1], [["Fx"], "sign"]]) {
    assert.throws(() => load({ ...record, expect }), /expected/);
  }
  const entry = values => ({ label: "Window result row", value: JSON.stringify(values) });
  const judge = (...observed) => judgeRead(record, { observed }, 11, []);
  const exact = entry(record.expect);
  assert.equal(judge(exact).passed, true);
  assert.equal(judge(exact).falsified, "failed");
  for (const wrong of [[], [exact, exact], [entry(["Fy", record.expect[1]])], [entry(["Fx", "Positive"])],
    [entry(record.expect.toReversed())], [{ ...exact, label: "Window results messages" }]]) {
    assert.equal(judge(...wrong).passed, false);
  }
});

test("extra inspections have their own steps and cannot stand in for product coverage", t => {
  const ordinary = read("enter", "Elements", "1");
  const trial = read("before", "Revision", "1");
  const source = (inspections, window = "product") => steps(t, {
    "DEL-10-03/entry.json": { window, steps: [ordinary], inspections },
  });
  const [plan] = discover(source({ symbols: [trial] }));
  assert.deepEqual(plan.steps, [ordinary]);
  assert.deepEqual(plan.inspections.symbols, [trial]);
  assert.throws(() => discover(source({ symbols: [trial] }, "purpose-built")), /invalid inspections/);
  for (const invalid of [null, [], {}, { "../bad": [trial] }, { a: [] }, { a: [trial, trial] },
    { a: [{ ...trial, requirements: ["REQ-006"] }] }, { a: [{ ...trial, items: ["SOW-019"] }] },
    { a: [{ ...trial, click: "Open model", choose: { fixture: "a.json" } }] },
    { a: [trial, { restart: "quit" }, ordinary] }]) {
    assert.throws(() => discover(source(invalid)));
  }
});

test("every step file in a piece's folder is found without any list of them", (t) => {
  const root = steps(t, { "DEL-01-04/a.json": { steps: [read("one", "Count", "0")] },
    "DEL-99-99/second.json": { steps: [read("two", "Count", "0")] } });
  assert.deepEqual(discover(root).map((f) => [f.piece, f.file]), [["DEL-01-04", "steps/DEL-01-04/a.json"], ["DEL-99-99", "steps/DEL-99-99/second.json"]]);
});

test("only a CSV choice can name an earlier solve in its own launch", t => {
  const solve = read("first", "Preview", "Current revision", { click: "Solve",
    solve: {job: "Job", revision: "Model revision", progress: "Progress", outcome: "Outcome for "} });
  const save = read("save", "CSV save", "Saved 1 row to Tip.csv",
    { click: "Save CSV", choose: { csv: "Tip.csv" }, csvFrom: "first" });
  const files = (...plan) => discover(steps(t, { "DEL-07-01/a.json": {window: "product", steps: plan} }));
  assert.equal(files(solve, save)[0].steps[1].csvFrom, "first");
  for (const plan of [[save, solve], [solve, { restart: "quit" }, save],
    [solve, { ...save, csvFrom: "unknown" }], [solve, read("read", "Job", "1", { csvFrom: "first" })]]) {
    assert.throws(() => files(...plan), /CSV source/);
  }
});

test("a CSV walk has a reviewed view and unique original rows, neither sent to the app", t => {
  const solve = read("solve", "Preview", "Current revision", { click: "Solve",
    solve: {job: "Job", revision: "Model revision", progress: "Progress", outcome: "Outcome for "} });
  const turn = read("turn", "Result rows", "9–9 of 9", {click:"Next", csvPage:true});
  const csvView = {text:"  MoVe  ", family:"displacement", units:"si",
    filters:{"Case filter":"load_case:B"}, sort:["si_unit", "ascending"]};
  const row = i => ["Nodal displacement Y","b","load_case:B","node","global","Y","-0.00200000","m",
    "-2 mm","global_nodal_displacement_y","original-" + i,"Positive along model Y."];
  const csvRows = Array.from({length:9}, (_,i) => row(i));
  const save = read("save", "CSV save", "Saved 9 rows to Tip.csv", {click:"Save CSV",
    choose:{csv:"Tip.csv"}, csvFrom:"solve", csvView, csvRows});
  const files = (...plan) => discover(steps(t, {"DEL-07-02/walk.json": {window:"product", steps:plan}}));
  const [result] = files(solve, turn, save);
  assert.deepEqual(result.steps, [solve, turn, save]);
  assert.deepEqual(JSON.parse(JSON.stringify(actionOf(save))),
    {id:"save", click:"Save CSV", read:"CSV save", capturePage:true});
  assert.deepEqual(JSON.parse(JSON.stringify(actionOf(turn))),
    {id:"turn", click:"Next", read:"Result rows", capturePage:true});
  const order = csvRows.map((_, i) => i).reverse();
  const again = {...save, id:"again", expect:"Saved 9 rows to Other.csv", choose:{csv:"Other.csv"},
    csvView:{...csvView, sort:["si_unit","descending"]}, csvRows:{from:"save", order}};
  const repeat = patch => files(solve, turn, save, {...turn, id:"more"}, {...again,...patch});
  assert.deepEqual(repeat({})[0].steps.at(-1), again);
  for (const change of [{from:"absent"}, {order:order.slice(1)}, {order:order.with(1,true)},
    {order:order.with(1,0)}, {order:order.with(1,9)}, {order:order.with(1,-1)}, {extra:1}]) {
    assert.throws(() => repeat({csvRows:{...again.csvRows,...change}}));
  }
  assert.throws(() => repeat({csvView:{...csvView,text:"different"}}));
  assert.throws(() => files(solve, turn, save, {restart:"quit"}, {...solve,id:"other"},
    {...turn,id:"more"}, {...again,csvFrom:"other"}));
  const bad = patch => assert.throws(() => files(solve, turn, {...save, ...patch}));
  for (const view of [null, [], {}, {solve:"other"}, {family:"N"}, {units:"SI"}, {text:5},
    {filters:[]}, {filters:{"Case filter":"B"}}, {filters:{"Quantity filter":"bad kind"}},
    {filters:{unknown:"other"}}, {sort:["unit","ascending"]}, {sort:["value","up"]},
    {sort:["value","descending",1]}, {sort:["unknown","ascending"]}]) {
    bad({csvView:!view || Array.isArray(view) || !Object.keys(view).length ? view : {...csvView,...view}});
  }
  for (const rows of [null, [], csvRows.slice(1), [...csvRows, ...csvRows], csvRows.with(2,row(1)),
    csvRows.with(1,row(1).slice(1)), ...[[2,""], [9,"other kind"], [10," "], [6,22]].map(([i,v]) =>
      csvRows.with(1,row(1).with(i,v)))]) bad({csvRows:rows});
  for (const patch of [{csvFrom:"outside"}, {csvPage:true}, {choose:{save:"Test.json"}},
    {csvRows:undefined}, {csvView:undefined}, {identity:{}}]) bad(patch);
  for (const plan of [[turn,save], [solve,turn], [solve,save], [solve,{...turn,csvPage:1},save],
    [solve,{...turn,click:"Previous"},save], [solve,turn,{restart:"quit"},save],
    [solve,turn,read("reset","Result family","All results",{click:"Reset"}),save],
    [solve,...Array.from({length:32}, (_,i) => ({...turn,id:"turn-"+i})),save]]) {
    assert.throws(() => files(...plan));
  }
});

test("only a plain Solve click can start a solve to follow, and only its own launch can see it end", t => {
  const start = read("start", "Revision", "2", { click: "Solve", starts: true });
  const end = read("end", "Revision", "2", { ended: "start" });
  const files = (...plan) => discover(steps(t, { "DEL-06-01/a.json": {window: "product", steps: plan} }));
  assert.equal(files(start, end)[0].steps[1].ended, "start");
  assert.equal(files(start)[0].steps.length, 1);
  for (const plan of [[end], [end, start], [start, {restart:"quit"}, end], [start, end, {...end, id:"again"}],
    [{...start, click:"Run"}], [{...start, starts:"yes"}], [{...start, holdOutcome:true}]]) {
    assert.throws(() => files(...plan), /started that solve|plain Solve|to hold/);
  }
  assert.throws(() => files(read("x", "Revision", "2", { asks: null })), /only a file choice/);
});

test("a folder not named for a piece, a stray file or a malformed step file is refused", (t) => {
  assert.throws(() => discover(steps(t, { "misc/a.json": { steps: [read("x", "Count", "0")] } })), /not a folder named for a piece/);
  assert.throws(() => discover(steps(t, { "DEL-01-04/notes.txt": "x" })), /not a step file/);
  assert.throws(() => discover(steps(t, { "DEL-01-04/a.json": { steps: [] } })), /nonempty "steps"/);
  assert.throws(() => discover(steps(t, { "DEL-01-04/a.json": { steps: [read("x", "Count", "0"), read("x", "Count", "0")] } })), /unique id/);
  assert.throws(() => discover(steps(t, { "DEL-01-04/a.json": { steps: [{ id: "x", requirements: [], items: [], read: "Count" }] } })), /must state what it expects/);
  assert.throws(() => discover(steps(t, { "DEL-01-04/a.json": { steps: [read("x", "Count", "0"), { restart: "crash" }] } })), /"quit" \| "kill"/);
  assert.throws(() => discover(steps(t, { "DEL-01-04/a.json": { steps: [read("x", "Count", "0"), { restart: "quit" }] } })), /read the window before it ends/);
  assert.throws(() => discover(steps(t, { "DEL-01-04/a.json": { steps: [read("x", "Count", "0", { call: { tool: "echo" } })] } })), /either reads the window or calls/);
});

test("a step has at most one action with a named target, and each window list has an array to compare", t => {
  const field = { label: "Name", text: "A" };
  const invalid = [
    read("x", "Count", "0", { enter: field, click: "Add" }),
    { id: "x", requirements: [], items: [], call: { tool: "echo" }, enter: field, expect: {} },
    read("x", "Count", "0", { click: "  " }),
    read("x", "Count", "0", { scroll: "Other" }),
    read("x", "Count", "0", { scroll: true }),
    read("x", "Count", "0", { scroll: "Count", click: "Add" }),
    read("x", "Count", "0", { scroll: "Count", select: field }),
    read("x", "Count", "0", { scroll: "Count", enter: field }),
    read("x", { list: "regions" }, [], { scroll: { list: "regions" } }),
    read("x", "Count", "0", { entr: field }),
    read("x", "Count", "0", { enter: { label: "Member" } }),
    read("x", "Count", "0", { enter: { ...field, expect: "Count" } }),
    read("x", "Count", "0", { select: { text: "West" } }),
    read("x", { list: "controls" }, "[]"),
    read("x", { list: "unknown" }, []),
    read("x", { list: "regions", extra: "field" }, []),
    read("x", "", ""),
    { restart: "quit" },
  ];
  for (const step of invalid) {
    assert.throws(() => discover(steps(t, { "DEL-01-04/a.json": { steps: [step, read("last", "Count", "1")] } })), /a.json/);
  }
});

test("a scroll names a single reading and passes no expected text to the window", t => {
  for (const window of ["purpose-built", "product"]) {
    const action = read("go", "Last value", "End", { scroll: "Last value" });
    const [file] = discover(steps(t, { "DEL-10-02/a.json": { window, steps: [action] } }));
    assert.deepEqual(JSON.parse(JSON.stringify(actionOf(file.steps[0]))), { id: "go", scroll: "Last value", read: "Last value" });
  }
});

test("window actions contain no expectation and a missing, extra, reordered or ambiguous list fails", () => {
  const pairs = [["button", "Solve"], ["tab", "Details"]];
  const step = read("change", { list: "controls" }, pairs, { select: { label: "Axis", text: "West" } });
  assert.deepEqual(JSON.parse(JSON.stringify(actionOf(step))), { id: "change", select: step.select, read: step.read });
  const entry = pairs => ({ label: "Window controls", value: JSON.stringify(pairs) });
  const judge = observed => judgeRead(step, { observed }, 11, []);
  assert.equal(judge([entry(pairs)]).passed, true);
  assert.equal(judge([entry(pairs)]).falsified, "failed");
  for (const observed of [[], [entry(pairs.slice(1))], [entry([...pairs, pairs[0]])], [entry(pairs.toReversed())],
    [entry(pairs), entry(pairs)], [{ ...entry(pairs), label: "Window regions" }]]) {
    assert.equal(judge(observed).passed, false);
  }
});

test("window steps between restarts share a launch, ended as the following restart says", () => {
  const found = launches([read("a", "Count", "0"), { restart: "quit" }, read("b", "Count", "0"),
    { id: "c", requirements: [], items: [], call: { tool: "echo", arguments: {} }, expect: {} }, { restart: "kill" }, read("d", "Count", "0")]);
  assert.deepEqual(found.map((l) => [l.steps.map((s) => s.id), l.calls.map((s) => s.id), l.ending]), [[["a"], [], "quit"], [["b"], ["c"], "kill"], [["d"], [], "quit"]]);
});

test("an expectation meets only the value shown, and its falsified form never does", () => {
  assert.equal(meets("1", { value: "1" }), true);
  assert.equal(meets("1", { value: "2" }), false);
  assert.equal(meets("1", undefined), false);
  assert.equal(meets({ process: "launched" }, { value: "77" }, 77), true);
  assert.equal(meets({ process: "launched" }, { value: "77" }, 78), false);
  assert.equal(meets({ process: "launched" }, { value: "77" }, null), false);
  assert.equal(meets(falsify("1"), { value: "1" }), false);
  assert.equal(meets({ process: "launched" }, { value: falsify({ process: "launched" }, 77) }, 77), false);
});

function fakeLaunch(answers) {
  let index = 0;
  return async ({ plan }) => {
    const answer = answers[index++];
    const pid = answer.pid ?? 100 + index;
    const steps = plan.steps.map((step) => ({ id: step.id, observed: [{ label: step.read, value: answer.values?.[step.id] ?? (step.read === "Process" ? String(pid) : "0") }] }));
    return { pid, status: 0, signal: null, failures: answer.failures ?? [], report: { ...plan, completed: true, steps } };
  };
}

async function runWith(t, files, answers, options = {}) {
  const lines = [];
  const app = path.join(steps(t, { "app": "" }), "app");
  const results = await run({ app, stepsDir: steps(t, files), head: HEAD, invocation: "abc", homeRoot: tmpdir(), log: (line) => lines.push(line),
    launch: fakeLaunch(answers), ...options });
  return { results, lines };
}

test("a value other than the expected one fails its step, and each passing step is shown to fail when falsified", async (t) => {
  const { results } = await runWith(t, { "DEL-01-04/a.json": { steps: [read("zero", "Count", "0"), read("one", "Count", "1")] } }, [{}]);
  assert.deepEqual(results.steps.map((s) => [s.id, s.status, s.falsified]), [["zero", "passed", "failed"], ["one", "failed", "failed"]]);
  assert.equal(results.head, HEAD);
  assert.equal(results.window, "purpose-built");
});

test("the failure summary identifies the first mismatch even when the final reading passes", async t => {
  const { results } = await runWith(t, { "DEL-01-04/a.json": { steps: [
    read("wrong", "Count", "1"), read("last", "Count", "0"),
  ] } }, [{}]);
  assert.equal(results.steps.at(-1).status, "passed");
  assert.equal(firstFailure(results), 'step steps/DEL-01-04/a.json wrong: read "0"');
});

test("a failed launch fails every step it carried", async (t) => {
  const { results, lines } = await runWith(t, { "DEL-01-04/a.json": { steps: [read("zero", "Count", "0")] } }, [{ failures: ["LAUNCH-NO-REPORT: no report"] }]);
  assert.equal(results.steps[0].status, "failed");
  assert.match(results.steps[0].reason, /LAUNCH-NO-REPORT/);
  assert.match(firstFailure(results), /launch 1 of steps\/DEL-01-04\/a.json: LAUNCH-NO-REPORT/);
  assert.ok(lines.some((line) => line.includes("LAUNCH-NO-REPORT")));
});

test("a restart served by the same process fails, and the new process must be the one shown", async (t) => {
  const file = { "DEL-01-04/a.json": { steps: [read("p1", "Process", { process: "launched" }), { restart: "quit" }, read("p2", "Process", { process: "launched" })] } };
  const reused = await runWith(t, file, [{ pid: 5 }, { pid: 5 }]);
  assert.match(reused.results.launches[1].failures.join(), /LAUNCH-PROCESS-REUSED/);
  assert.equal(reused.results.steps[1].status, "failed");
  const stale = await runWith(t, file, [{ pid: 5 }, { pid: 6, values: { p2: "5" } }]);
  assert.equal(stale.results.steps[1].status, "failed");
  const fresh = await runWith(t, file, [{ pid: 5 }, { pid: 6 }]);
  assert.deepEqual(fresh.results.steps.map((s) => s.status), ["passed", "passed"]);
});

const call = { id: "echo", requirements: [], items: [], call: { tool: "echo", arguments: { text: "inert" } },
  expect: { content: [{ type: "text", text: "{\"text\":\"inert\"}" }] } };

test("with no harness and no provider the scripted call reaches the stub, which received what the client sent", async (t) => {
  const { results } = await runWith(t, { "DEL-01-04/a.json": { steps: [read("zero", "Count", "0"), call] } }, [{}]);
  const step = results.steps.find((s) => s.id === "echo");
  assert.equal(step.status, "passed");
  assert.equal(step.falsified, "failed");
});

test("the scripted call fails when no stub is served", async (t) => {
  const { results } = await runWith(t, { "DEL-01-04/a.json": { steps: [read("zero", "Count", "0"), call] } }, [{}], { withStub: false });
  const step = results.steps.find((s) => s.id === "echo");
  assert.equal(step.status, "failed");
  assert.match(step.reason, /fetch failed|ECONNREFUSED|HTTP/);
});

test("a call whose result differs from the expected one fails", async (t) => {
  const wrong = { ...call, expect: { content: [] } };
  const { results } = await runWith(t, { "DEL-01-04/a.json": { steps: [read("zero", "Count", "0"), wrong] } }, [{}]);
  assert.equal(results.steps.find((s) => s.id === "echo").status, "failed");
});

test("a call that reports the expected result without reaching the stub fails", async (t) => {
  const forged = async () => call.expect;
  const { results } = await runWith(t, { "DEL-01-04/a.json": { steps: [read("zero", "Count", "0"), call] } }, [{}], { call: forged });
  const step = results.steps.find((s) => s.id === "echo");
  assert.equal(step.status, "failed");
  assert.match(step.reason, /did not receive, once/);
});

test("each call needs its own record at the stub, not an earlier identical one", async (t) => {
  const { callTool } = await import("./client.mjs");
  let calls = 0;
  let remembered;
  const caching = async (request) => {
    calls += 1;
    if (calls === 1) remembered = await callTool(request);
    return remembered;
  };
  const again = { ...call, id: "echo-again" };
  const { results } = await runWith(t, { "DEL-01-04/a.json": { steps: [read("zero", "Count", "0"), call, again] } }, [{}], { call: caching });
  assert.deepEqual(results.steps.filter((s) => s.call !== undefined || s.id.startsWith("echo")).map((s) => [s.id, s.status]), [["echo", "passed"], ["echo-again", "failed"]]);
});

test("a call whose reported result differs from what the stub returned fails", async (t) => {
  const { callTool } = await import("./client.mjs");
  const altered = async (request) => ({ ...(await callTool(request)), extra: true });
  const { results } = await runWith(t, { "DEL-01-04/a.json": { steps: [read("zero", "Count", "0"), { ...call, expect: { ...call.expect, extra: true } }] } }, [{}], { call: altered });
  assert.match(results.steps.find((s) => s.id === "echo").reason, /did not return/);
});

test("a value is read by its own label, not by its place in the report", async (t) => {
  const lines = [];
  const app = path.join(steps(t, { "app": "" }), "app");
  const launch = async ({ plan }) => ({ pid: 9, status: 0, signal: null, failures: [],
    report: { ...plan, completed: true, steps: plan.steps.map((s) => ({ id: s.id, observed: [{ label: "Other", value: "1" }, { label: s.read, value: "0" }] })) } });
  const results = await run({ app, stepsDir: steps(t, { "DEL-01-04/a.json": { steps: [read("zero", "Count", "0")] } }), head: HEAD, invocation: "abc",
    homeRoot: tmpdir(), log: (line) => lines.push(line), launch });
  assert.deepEqual(results.steps[0].observed, [{ label: "Count", value: "0", expected: "0", falsified: "failed" }]);
  assert.equal(results.steps[0].status, "passed");
});

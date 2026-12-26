import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync} from "node:fs";
import {tmpdir} from "node:os";
import {join, resolve} from "node:path";
import {test} from "node:test";
import {challengeSubmissions, inspectOpening, openings, plantSubmission, rejectOpenings, substitutions} from "./case-adverse.mjs";
import {checkSharedLoad} from "./case-shared.mjs";
import {instrumentNavigation} from "./navigation-build.mjs";
import {observeNavigation} from "./navigation-observer.mjs";
import {checkNavigation} from "./navigation.mjs";

const root = resolve(import.meta.dirname, "../../../..");
const git = (...args) => execFileSync("git", args, {cwd: root, encoding:"utf8"});
// Why: The workspace unit tests run in an export containing only the window packages.
const observing = process.argv[2] === "--live";
const runner = observing && await import("../../../checks/real-window/run.mjs");
const schema = observing && JSON.parse(readFileSync(join(root, "product/crates/model-records/schemas/records.json")));
const stepsPath = "product/checks/real-window/steps/DEL-10-10/";
const shellPath = "product/window/shell/";
const cases = ["Case ID", "Category", "Initial loads", "Pressure regions"];
const points = ["Load ID", "Load case", "Target node", "Action", "Axes", "X", "Y", "Z", "X unit", "Y unit", "Z unit"];
const text = new Set(["Case ID", "Category", "Load ID", "X", "Y", "Z"]);
const items = new Map([["REQ-003","SOW-014"],["REQ-005","SOW-017"],["REQ-010","SOW-048"],["REQ-011","SOW-052"]]);
const files = ["cantilever", "cases", "corrections", "missing-axes", "missing-components", "missing-identity", "omissions"];
const firstNode = "Select node n1 in drawing";

const omission = label => "omit-" + label.toLowerCase().replaceAll(" ", "-") + "-refused";

function checkPressureChoice(steps) {
  const attempt = steps.findIndex(step => step.id === "tip-load-pressure-refused");
  assert.ok(attempt >= 0, "The cantilever needs a pressure omission trial");
  assert.equal(steps[attempt].click, "Define case");
  assert.equal(steps[attempt + 1].read, "Pressure regions");
  assert.equal(steps[attempt + 1].expect, "Choose…");
  assert.deepEqual(steps[attempt + 2].select, {label:"Pressure regions",text:"No pressure regions"});
  assert.equal(steps[attempt + 3].click, "Define case");
}

function checkPlans(plans) {
  const missing = new Map([...cases, ...points].map(label =>
    [omission(label), cases.includes(label) ? "Define case" : "Add point load"]));
  for (const {file, steps} of plans) {
    if (file.endsWith("/cantilever.json")) checkPressureChoice(steps);
    const claims = steps.flatMap(step => step.requirements);
    assert.ok(claims.length && claims.every(name => items.has(name)), file + ": missing or unrelated requirement");
    for (const step of steps) {
      assert.deepEqual(step.items, step.requirements.map(name => items.get(name)), file + ": wrong items on " + step.id);
      if (missing.has(step.id)) {
        assert.equal(step.click, missing.get(step.id), step.id + ": missing submission");
        missing.delete(step.id);
      }
    }
  }
  assert.equal(missing.size, 0, "Missing field omission trials: " + [...missing.keys()].join(", "));
}

function additions(status) {
  const parts = status.split("\0");
  assert.equal(parts.pop(), "");
  const paths = [];
  while (parts.length) {
    const [flag, path] = parts.splice(0, 2);
    assert.ok(flag === "A" && (path.startsWith(stepsPath) || path.startsWith(shellPath)),
      "Expected a new panel or step file, got " + flag + " " + path);
    paths.push(path);
  }
  return paths;
}

function checkDiff(base, head) {
  // Why: The entire panel addition must be identifiable in a pull request with several deliverables.
  const original = git("merge-base",base,head).trim();
  const feature = shellPath + "src/features/case-load/";
  const panel = feature + "panel.json";
  const created = git("log","--format=%H","--no-renames","--diff-filter=A",original+".."+head,
    "--",panel).trim();
  assert.match(created,/^[0-9a-f]{40}$/, "Expected one introduction of " + panel);
  const parent = git("show","-s","--format=%P",created).trim();
  assert.match(parent,/^[0-9a-f]{40}$/, "The panel addition must have a single parent");
  const paths = additions(git("diff","--name-status","--no-renames","-z",parent,created,"--","product/"));
  assert.ok(paths.includes(panel));
  const delivered = additions(git("diff","--name-status","--no-renames","-z",original,head,
    "--",feature,stepsPath,...paths));
  assert.deepEqual(delivered,paths);
  const unchanged = (from, ...files) => {
    const changed = git("diff","--name-only","--no-renames",from,head,"--",...files);
    assert.equal(changed,"","Changed outside the panel addition: " + changed);
  };
  unchanged(created,feature,stepsPath,...paths);
  unchanged(original,shellPath+"scripts/",shellPath+"src/generated/",shellPath+"src/start.tsx");
  const references = git("diff","--name-only","-G","case-load|CaseLoadPanel",original,head,
    "--",shellPath+"src/",":(exclude)"+feature,":(exclude)**/*.test.ts",":(exclude)**/*.test.tsx");
  assert.equal(references,"","The shell must discover the panel without naming it: " + references);
}

function definition(kind) {
  const record = schema.records[kind];
  return Object.assign({}, ...record.groups.map(group => schema.groups[group]), record.fields);
}

const source = {author:"person", origin:{kind:"entered"}, pending:false};
const entry = value => ({entered:{value, source}});

function add(document, controls, load) {
  const records = document.records;
  const kind = load ? "point_load" : "case";
  const id = controls[load ? "Load ID" : "Case ID"];
  const record = {id, kind, source, fields:{}};
  const put = (field, value) => {
    assert.ok(field in definition(kind), "Unmapped record field " + field);
    record.fields[field] = entry(value);
  };
  if (load) {
    const group = records.find(row => row.kind === "case" && row.id === controls["Load case"]);
    group.fields.loads.entered.value.push(id);
    put("node", controls["Target node"]);
    assert.equal(controls.Axes, "Model");
    put("axes", "model");
    assert.ok(["Force","Moment"].includes(controls.Action));
    for (const axis of ["X","Y","Z"]) {
      if (!(axis in controls)) continue;
      const unit = controls[axis + " unit"];
      assert.ok(unit);
      put((controls.Action+"_"+axis).toLowerCase(), {value:Number(controls[axis]), unit});
    }
  } else {
    assert.equal(controls["Initial loads"], "Start empty");
    assert.equal(controls["Pressure regions"], "No pressure regions");
    put("category", controls.Category);
    put("loads", []);
    put("pressure_regions", []);
  }
  records.push(record);
}

function compare(actual, expected, id) {
  for (const row of actual.records) {
    if (row.kind !== "case" && row.kind !== "point_load") continue;
    const prior = expected.records.find(item => item.id === row.id);
    for (const field of Object.keys(row.fields)) {
      assert.ok(prior && Object.hasOwn(prior.fields, field), id + ": unexpected " + row.id + "." + field);
    }
  }
  assert.deepEqual(actual, expected, id + ": native model differs");
}

function blank(step, result) {
  const label = step.read;
  assert.ok(cases.includes(label) || points.includes(label));
  const expected = text.has(label) ? "" : "Choose…";
  assert.equal(step.expect, expected, label);
  assert.equal(result.hint, "", label + ": a value is shown on the empty field");
  assert.deepEqual(result.observed, [{label,value:expected}], label);
}

function check(steps, report, pid) {
  assert.equal(report.steps.length, steps.length);
  const selection = steps[0].id === "select-first-node" ? [firstNode] : [];
  let document = structuredClone(report.initial.document);
  let revision = report.initial.revision;
  let controls = {}, prior, edited;
  let commits = 0, undos = 0, redos = 0;
  const opening = new Set();
  for (const [i, step] of steps.entries()) {
    const row = report.steps[i];
    assert.equal(row.id, step.id);
    const judged = runner.judgeRead(step,row,pid,[]);
    assert.ok(judged.passed && judged.falsified === "failed", step.id + ": " + judged.reason);
    if (step.id.includes("-blank-")) {
      blank(step,row);
      rejectOpenings(step,row,blank);
      opening.add(step.read);
    }
    if (step.id === "select-first-node" || step.id.includes("-blank-")) {
      assert.deepEqual(row.selectedNodes, selection, step.id + ": unexpected node selection");
    }
    if (step.enter || step.select) {
      const {label, text} = step.enter ?? step.select;
      assert.equal(step.read, label);
      assert.equal(step.expect, text);
      controls[label] = text;
      if (["X","Y","Z","New value"].includes(label)) {
        const unit = label === "New value" ? "New unit" : label + " unit";
        assert.equal(row.unit.label, unit);
        assert.equal(row.unit.value, controls[unit] ?? "Choose…", "Wrong unit beside " + label);
      }
    }
    if (step.id === "force-no-unit" || step.id === "moment-no-unit") {
      assert.equal(step.click, "Apply change");
      assert.ok(controls["New value"] && !controls["New unit"]);
    } else if (step.id === "force-change" || step.id === "moment-change") {
      assert.equal(step.click, "Apply change");
      const [load, key] = step.id === "force-change" ? ["pull","force_y"] : ["twist","moment_x"];
      prior = structuredClone(document);
      const point = document.records.find(item => item.id === load);
      point.fields[key] = entry({value:Number(controls["New value"]),unit:controls["New unit"]});
      edited = structuredClone(document);
      revision++;
      commits++;
      controls = {};
    } else if (step.id.endsWith("-commit")) {
      const load = step.click === "Add point load";
      assert.ok(load || step.click === "Define case");
      if (steps.some(item => item.id.includes("-blank-"))) {
        assert.deepEqual(opening,new Set(load ? points : cases),step.id + ": missing opening field");
      }
      opening.clear();
      prior = structuredClone(document);
      add(document,controls,load);
      edited = structuredClone(document);
      revision++;
      commits++;
      controls = {};
    } else if (step.click === "Undo") {
      document = prior;
      revision++;
      undos++;
    } else if (step.click === "Redo") {
      document = structuredClone(edited);
      revision++;
      redos++;
    } else if (step.id.endsWith("-refused")) {
      assert.ok(step.click === "Define case" || step.click === "Add point load", step.id);
      const labels = step.click === "Define case" ? cases : points;
      const missing = labels.filter(label => !(label in controls));
      if (step.id === "empty-load-refused") {
        assert.deepEqual(missing, ["X","Y","Z","X unit","Y unit","Z unit"]);
        controls = {};
      } else if (step.id === "tip-load-pressure-refused") {
        // Why: A project pressure model cannot supply a case's declaration. Complete the same form next.
        assert.equal(value(document.project, "pressure_treatment"), "exact_pressure_v3");
        assert.deepEqual(missing, ["Pressure regions"]);
      } else {
        assert.equal(missing.length, 1);
        assert.equal(step.id, omission(missing[0]));
        controls = {};
      }
    }
    assert.equal(row.native.revision,revision,step.id);
    compare(row.native.document,document,step.id);
  }
  assert.equal(undos,commits);
  assert.equal(redos,commits);
  return document;
}

function value(record, field) {
  return record.fields[field].entered.value;
}

function corrections(steps, report, pid, after) {
  for (const kind of ["force","moment"]) {
    assert.ok(steps.some(step => step.id === kind + "-no-unit"), kind + ": missing unit omission trial");
  }
  const get = (document, id, key) => value(document.records.find(row => row.id === id), key);
  assert.deepEqual(get(report.initial.document,"pull","force_y"),{value:1,unit:"kN"});
  assert.deepEqual(get(report.initial.document,"twist","moment_x"),{value:-50,unit:"N*m"});
  assert.deepEqual(get(after,"pull","force_y"),{value:-950,unit:"N"});
  assert.deepEqual(get(after,"twist","moment_x"),{value:1.25,unit:"kN*m"});
  assert.deepEqual(get(after,"reserve","loads"),["spare"]);
  assert.deepEqual(get(after,"spare","force_y"),{value:80,unit:"lbf"});
  assert.deepEqual(get(after,"live","loads"),["pull","twist"]);
  assert.equal(steps.filter(step => step.click === "Undo").length, 2);
  for (const [id,load,field,key,wrong] of [
    ["force-change","pull","force_y","value",950],
    ["force-change","pull","force_z","value",0],
    ["force-undo","pull","force_y","unit","N"],
    ["force-redo","twist","moment_x","value",1.25],
    ["moment-change","twist","moment_x","unit","N*m"],
    ["moment-redo","twist","moment_z","value",-100],
  ]) {
    const trial = structuredClone(report);
    const item = trial.steps.find(step => step.id === id);
    get(item.native.document,load,field)[key] = wrong;
    assert.throws(()=>check(steps,trial,pid),assert.AssertionError,id);
  }
}

function exerciseTip(before, after) {
  const anchor = before.find(row => row.id === "fixed");
  const pipe = before.find(row => row.id === "span");
  assert.equal(value(anchor,"family"),"anchor");
  assert.equal(value(anchor,"node"),value(pipe,"from_node"));
  assert.ok(before.some(row => row.kind === "node" && row.id === value(pipe,"to_node")));
  const [group, load] = after.records.slice(before.length);
  assert.deepEqual(value(group,"pressure_regions"),[]);
  assert.deepEqual(value(group,"loads"),[load.id]);
  assert.equal(value(load,"node"),value(pipe,"to_node"));
  assert.deepEqual(value(load,"force_y"),{value:1,unit:"kN"});
  assert.deepEqual(value(load,"force_z"),{value:-400,unit:"N"});
}

function exerciseCases(before, after, steps, report, pid) {
  const nodes = before.filter(row => row.kind === "node");
  assert.equal(nodes.length,4);
  const records = after.records.slice(before.length);
  assert.deepEqual(records.map(row => row.kind),["case","case","point_load","point_load","point_load","point_load"]);
  const [first,second,force,moment,pull,twist] = records;
  assert.deepEqual(value(first,"loads"),[pull.id,twist.id]);
  assert.deepEqual(value(second,"loads"),[force.id,moment.id]);
  assert.equal(value(force,"node"),nodes[3].id);
  assert.equal(value(moment,"node"),nodes[3].id);
  assert.equal(value(pull,"node"),nodes[1].id);
  assert.equal(value(twist,"node"),nodes[2].id);
  assert.deepEqual(value(force,"force_z"),{value:-26,unit:"N"});
  assert.deepEqual(value(moment,"moment_y"),{value:-90,unit:"N*m"});
  assert.deepEqual(value(pull,"force_x"),{value:4.5,unit:"lbf"});
  assert.deepEqual(value(pull,"force_y"),{value:-13.25,unit:"lbf"});
  assert.deepEqual(value(pull,"force_z"),{value:21,unit:"lbf"});
  assert.deepEqual(value(twist,"moment_x"),{value:-1.125,unit:"kN*m"});
  assert.deepEqual(value(twist,"moment_z"),{value:3.75,unit:"kN*m"});

  const reject = (id, alter) => {
    const trial = structuredClone(report);
    const row = trial.steps.find(item => item.id === id);
    alter(row,row.native.document.records.slice(before.length));
    assert.throws(()=>check(steps,trial,pid),assert.AssertionError,id);
  };
  for (const [id,shown] of [["thrust-blank-x","250"],["thrust-blank-target-node","n1"],
    ["turn-blank-target-node","n4"],["turn-blank-x","33.625"],["tidal-blank-pressure-regions","No pressure regions"]]) {
    reject(id,row => { row.observed[0].value = shown; });
  }
  reject("thrust-blank-target-node", row => { row.observed = [{label:"button",value:"n1"}]; });
  reject("thrust-blank-target-node", row => { row.selectedNodes = row.selectedNodes.length ? [] : [firstNode]; });
  reject("thrust-blank-x", row => { row.observed[0] = {label:"X",value:"250",default:true}; });
  reject("thrust-blank-target-node", row => {
    row.observed[0] = {label:"Target node",value:"n1",default:true};
  });
  reject("pull-x", row => { row.unit.value = ""; });
  reject("tidal-commit", (_,rows) => { delete rows[0].fields.pressure_regions; });
  reject("pull-commit", row => { row.native.document = structuredClone(report.initial.document); });
  reject("pull-undo", row => { row.native.document.records.push(pull); });
  reject("pull-redo", row => { row.native.document.records[0].id = "unexpected"; });
  for (const alter of [
    (row, [a,b]) => { value(a,"loads").push(...value(b,"loads")); value(b,"loads").push(...value(a,"loads")); },
    (row, [a,b]) => { value(b,"loads").push(...value(a,"loads").splice(0)); },
    (row, [a,b]) => { value(a,"loads").push(...value(b,"loads").splice(0)); },
    (row, rows) => { rows[4].fields.node = entry(nodes[0].id); },
    (row, rows) => { value(rows[4],"force_y").value *= -1; },
    (row, rows) => {
      const fields=rows[4].fields;
      fields.moment_y=entry({value:value(rows[4],"force_y").value,unit:"N*m"});
      delete fields.force_y;
    },
    (row, rows) => { const f=rows[4].fields; [f.force_x,f.force_y]=[f.force_y,f.force_x]; },
    row => { row.native.document.records.push({...pull,id:"unrequested"}); },
    (row, rows) => { rows[4].fields.occasional = entry(true); },
    (row, rows) => { value(rows[4],"force_x").unit = "N"; },
    (row, rows) => { value(rows[5],"moment_z").unit = "N*m"; },
    (row, rows) => { value(rows[4],"force_z").value *= 4.4; },
  ]) reject("twist-commit",alter);
}

function observe(driver) {
  const marker = "const outcome = await perform(step, session);";
  const source = readFileSync(driver, "utf8");
  assert.equal(source.split(marker).length,2);
  const observed = `
        const model = async () => {
          const request = {id:"observe",request:"window-trial",arguments:{}};
          const result = await call("read_model", new TextEncoder().encode(JSON.stringify(request)));
          return {revision:result.revision, document:result.document};
        };
        if (!report.initial) report.initial = await model();
        if (step.id === "select-first-node") {
          await until(() => controls().some(button => nameOf(button) === step.click), SETTLE_MS, "the first node");
        }
        const patch = ${JSON.stringify(substitutions)}[step.id];
        const plant = ${plantSubmission.toString()};
        const fault = patch && plant(step, patch, readingTarget);
        const outcome = await perform(step, session);
        if (patch) outcome.fault = fault;
        if (step.id === "probe-every-case") {
          await until(() => fields("Load ID").length === 1 && !document.querySelector('[aria-busy="true"]'),
            SETTLE_MS, "the second case");
          plant(step, {...fault.sent, "Load ID":"extra", "Load case":"cold"}, readingTarget);
          await click(step.click);
          await until(() => !document.querySelector('[aria-busy="true"]'), SETTLE_MS, "the extra load");
        }
        if (step.id.includes("-blank-")) {
          Object.assign(outcome, await (${inspectOpening.toString()})(step,
            ${JSON.stringify(openings)}[step.id] ?? [], {readingTarget, reachable, perform, session, pause}));
        }
        if (step.id === "select-first-node" || step.id.includes("-blank-")) {
          outcome.selectedNodes = controls().filter(button => nameOf(button).startsWith("Select node ") &&
            button.getAttribute("aria-pressed") === "true").map(nameOf);
        }
        if (["X","Y","Z"].includes(step.enter?.label)) outcome.unit = read(step.enter.label + " unit");
        if (step.enter?.label === "New value") outcome.unit = read("New unit");
        outcome.native = await model();
        if (["shared-initial","shared-edit","shared-apply","shared-undo","shared-redo","shared-second","shared-sibling"].includes(step.id)) {
          const request = {id:"inspect",request:"shared",arguments:{}};
          outcome.history = await call("read_history", new TextEncoder().encode(JSON.stringify(request)));
          const visible = element => { reachable(element,"shared load details"); return text(element); };
          outcome.sharing = elements(".load-details p").map(visible);
          outcome.impact = elements(".load-change p").map(visible);
          outcome.marked = elements(".load-reading small").map(mark =>
            [labelOf(mark.closest(".load-reading").querySelector("output")), visible(mark)]);
        }
  `;
  const replacement = `
        if (plan.inspection==="navigation") window.observeSelection=true;
        const outcome = await perform(step, session);
        if (!outcome.error && plan.inspection==="navigation") {
          await (${observeNavigation.toString()})(step,outcome,plan.targets[step.id],{call,until,pause,drawn,readingTarget});
        }`;
  writeFileSync(driver,source.replace(marker,()=>observed.replace(marker,()=>replacement)));
}

function build(work, head, installProduct) {
  const stage = `
from pathlib import Path
from product.checks import structure
from product.checks.assurance_run import export
import sys
root, work, head = Path.cwd(), Path(sys.argv[1]), sys.argv[2]
export(root, head, work, native_inputs=True)
(work / "drawing").write_text("planned" if structure.read(root)[0]["MOD-23"].planned else "built")
`;
  execFileSync("python3",["-B","-c",stage,work,head],{cwd:root,stdio:"inherit"});
  instrumentNavigation(work);
  const program = `
from importlib import import_module
from pathlib import Path
import sys
work = Path(sys.argv[1])
from product.checks.verdict import library_target
product = work / "product"
app = import_module("product.checks.real-window.product_window").build(product, library_target(product, work / "target"), engine=True)
(work / "executable").write_text(str(app))
`;
  execFileSync("python3",["-B","-c",program,work,head],{cwd:root,stdio:"inherit"});
  const app = readFileSync(join(work,"executable"),"utf8");
  const sha256 = createHash("sha256").update(readFileSync(app)).digest("hex");
  return installProduct({app,sha256},work).path;
}

async function live(work) {
  const {createThrowawayHome} = await import("../../../checks/real-window/launch-env.mjs");
  const {judgedLaunch} = await import("../../../checks/real-window/judged-launch.mjs");
  const {newNonce} = await import("../../../checks/real-window/launch-outcome.mjs");
  const {installProduct, productFailures} = await import("../../../checks/real-window/product.mjs");
  const {productDriver} = await import("../../../checks/real-window/session.mjs");
  const head = git("rev-parse","HEAD").trim();
  const base = process.env.BASE_SHA;
  if (["pull_request","merge_group"].includes(process.env.GITHUB_EVENT_NAME)) {
    assert.match(base,/^[0-9a-f]{40}$/);
    const original = git("merge-base",base,head).trim();
    if (!git("ls-tree",original,"--",shellPath+"src/features/case-load/panel.json")) checkDiff(base,head);
  }
  const app = build(work, head, installProduct);
  const driver = productDriver(work);
  observe(driver);
  const plans = runner.discover(join(work,"product/checks/real-window/steps")).filter(item => item.piece === "DEL-10-10");
  assert.deepEqual(plans.map(plan => plan.file), files.map(file => "steps/DEL-10-10/"+file+".json"));
  const {ledger, registers} = await import("../../../checks/real-window/report.mjs");
  const assignments = ledger(registers().ledger);
  for (const [requirement, item] of items) {
    assert.ok(assignments.some(row => row.item === item && row.requirements.includes(requirement)), requirement);
  }
  checkPlans(plans);
  assert.ok(plans.some(plan => plan.steps.some(step => step.id === "empty-load-refused")),
    "Missing submission with every component and unit blank");
  // Why: The entry panel precedes the drawing. Once the drawing lands, repeat the same entries with a real selection.
  if (readFileSync(join(work, "drawing"), "utf8") === "built") {
    const cases = plans.find(plan => plan.file.endsWith("/cases.json"));
    const select = {id:"select-first-node", click:firstNode, read:"Drawing revision", expect:"2",
      items:[], requirements:[]};
    plans.push({...cases, steps:[select, ...cases.steps]});
  } else {
    console.log("The selected-node repeat awaits the 3D view.");
  }
  let passed = 0;
  let launched = 0;
  async function run(file,setup,steps,prepare,options={}) {
    const {home,tmpdir} = createThrowawayHome(work);
    const picker = prepare?.(home);
    const plan = {window:"product", head, nonce:newNonce(), launch:++launched, ending:"quit", discard:true,
      setup, ...options, steps:steps.map(step=>({...runner.actionOf(step),choice:picker?.action(step.id)}))};
    const result = await judgedLaunch({app,home,tmpdir,driver,plan,reportPath:join(work,"report-"+launched+".json")});
    const completed = result.report?.steps?.length ?? 0;
    assert.deepEqual(result.failures,[],file + " returned " + completed + " of " + steps.length +
      " steps. " + result.failures.join("; ") + "\n" + result.stderr);
    const checked={...plan, steps:plan.steps.map((step,i)=>({...step,toolCheck:steps[i].toolCheck}))};
    assert.deepEqual(productFailures(checked,result.report,result.pid),[]);
    for (const row of result.report.steps) if (row.choice) picker.receipt(row.id,row.choice);
    return result;
  }
  for (const {file,setup,steps} of plans) {
    const {report, pid} = await run(file,setup,steps);
    const before = report.initial.document.records;
    const correcting = file.endsWith("/corrections.json");
    if (!correcting) assert.ok(!before.some(row => ["case","point_load"].includes(row.kind)));
    const after = check(steps,report,pid);
    if (correcting) corrections(steps,report,pid,after);
    for (const [index, step] of steps.entries()) {
      if (!step.id.endsWith("-refused")) continue;
      const trial = structuredClone(report);
      const records = trial.steps[index].native.document.records;
      records.push(step.click === "Define case"
        ? {id:"implicit",kind:"case",fields:{loads:entry([]),pressure_regions:entry([])}}
        : {id:"implicit",kind:"point_load",fields:{node:entry("n1"),force_x:entry({value:250,unit:"N"})}});
      assert.throws(()=>check(steps,trial,pid),assert.AssertionError,step.id);
    }
    if (file.endsWith("/cases.json")) exerciseCases(before,after,steps,report,pid);
    if (file.endsWith("/cantilever.json")) exerciseTip(before,after);
    const selected = steps[0].id === "select-first-node" ? " with n1 selected" : "";
    console.log("Checked each native revision in " + file + selected + " (" + steps.length + " steps)");
    passed+=steps.length;
  }
  await challengeSubmissions(plans,async (setup,enter,submit) => {
    const {report, pid} = await run(submit.id,setup,[...enter,submit]);
    for (const [i,step] of enter.entries()) {
      const judged = runner.judgeRead(step,report.steps[i],pid,[]);
      assert.ok(judged.passed && judged.falsified === "failed", submit.id + ": " + step.id);
      compare(report.steps[i].native.document, report.initial.document, step.id);
    }
    return report;
  },add,compare);
  await checkSharedLoad(work,run,runner);
  passed+=await checkNavigation(work,run,runner,schema);
  console.log(JSON.stringify({passed,failed:0,skipped:0}));
}

if (observing) {
  const work = realpathSync(mkdtempSync(join(tmpdir(),"case-entry-")));
  try { await live(work); } finally { rmSync(work,{recursive:true,force:true}); }
} else if (process.argv[2] === "--changes") {
  checkDiff(process.argv[3], "HEAD");
} else {
  test("the same case must refuse an omission and then accept explicit absence", () => {
    const steps = [
      {id:"tip-load-pressure-refused",click:"Define case"},
      {read:"Pressure regions",expect:"Choose…"},
      {select:{label:"Pressure regions",text:"No pressure regions"}},
      {click:"Define case"},
    ];
    checkPressureChoice(steps);
    for (const [i, step] of steps.entries()) {
      const damaged = steps.with(i,{...step,click:"Undo",expect:"No pressure regions",select:undefined});
      assert.throws(() => checkPressureChoice(damaged), assert.AssertionError);
    }
    assert.throws(() => checkPressureChoice(steps.slice(2)), /pressure omission/);
  });

  test("each scenario needs a requirement and every input must be left untouched in one trial", () => {
    const steps = [...cases, ...points].map(label => ({
      id:omission(label), requirements:["REQ-003"], items:["SOW-014"], click:cases.includes(label) ? "Define case" : "Add point load",
    }));
    const scenario = {file:"omissions.json", steps};
    checkPlans([scenario]);
    for (const [requirement, item] of items) {
      const other = {file:"other.json", steps:[{id:"open", requirements:[requirement], items:[item]}]};
      checkPlans([scenario, other]);
      for (const bad of [[], ["SOW-001"], [item,"SOW-052"]]) {
        other.steps[0].items = bad;
        assert.throws(() => checkPlans([scenario, other]), /wrong items/);
      }
    }
    for (const requirements of [[], ["REQ-001"], ["REQ-003","REQ-001"]]) {
      const other = {file:"other.json", steps:[{id:"open", requirements}]};
      assert.throws(() => checkPlans([scenario, other]), /other.json: missing or unrelated requirement/);
    }
    for (const step of steps) {
      const subset = steps.filter(candidate => candidate !== step);
      assert.throws(() => checkPlans([{...scenario, steps:subset}]), error => error.message.includes(step.id));
      assert.throws(() => checkPlans([{...scenario, steps:[...subset, {...step, click:"Undo"}]}]), /missing submission/);
    }
  });

  test("existing shell and generated files, renames, removals and outside additions fail the panel boundary",()=>{
    const source = shellPath+"src/panels.ts";
    const generated = shellPath+"src/generated/tokens.css";
    additions("A\0"+shellPath+"src/panel.tsx\0A\0"+stepsPath+"entry.json\0");
    for (const [flag,path] of [["M",source],["M",generated],["D",source],["R100",source],["A","product/app/call.ts"]]) {
      assert.throws(()=>additions(flag+"\0"+path+"\0"),error=>error.message.includes(path));
    }
  });
}

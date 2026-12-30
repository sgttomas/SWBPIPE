import assert from "node:assert/strict";
import { test } from "node:test";
import { createHash } from "node:crypto";
import { linkSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { choices, validateChoice, validateQuit } from "./choices.mjs";
import { createThrowawayHome } from "./launch-env.mjs";
import { productFailures, challenge } from "./product.mjs";
import { discover } from "./run.mjs";

const input = { id: "open", click: "Open", choose: {fixture: "Inputs.json"} };
const save = { id: "save", click: "Save", choose: {save: "Second file.json"} };
const read = { id: "read", click: "Open", choose: {reopen: "Second file.json"} };

function scenario(t) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "native-choices-")));
  t.after(() => rmSync(root, {recursive:true, force:true}));
  const {home} = createThrowawayHome(root);
  const samples = join(root,"samples");
  mkdirSync(samples);
  const supplied = join(samples, input.choose.fixture);
  writeFileSync(supplied, "invented");
  return {root, home, samples, supplied};
}

test("only Save CSV can select a new results file in this launch's private home", t => {
  const { home, samples } = scenario(t);
  const step = {id:"csv", click:"Save CSV", read:"CSV save", choose:{csv:"Tip force.csv"}};
  const files = choices(home, samples, [step]);
  const path = join(home, "Downloads", "Tip force.csv");
  assert.deepEqual(files.action(step.id), {kind:"csv", name:"Tip force.csv", path});
  const data = Buffer.from('\uFEFFSolve,job\r\nQuantity,Value\r\n"Force, Y",-1200\r\n');
  const observed = {kind:"csv", name:"Tip force.csv", remaining:0};
  assert.throws(() => files.receipt(step.id, observed), /ENOENT/);
  writeFileSync(path, data);
  assert.deepEqual(files.receipt(step.id, observed), {
    ...observed, sha256:createHash("sha256").update(data).digest("hex"), csv:data.toString("base64"),
  });
  assert.throws(() => choices(home, samples, [step]), /absent destination/);
  for (const invalid of [
    { click:"Save" }, { read:"File name" }, { call:{} }, { choose:{save:"Table.csv"} },
    { choose:{csv:"../../Table.csv"} }, { choose:{csv:"Data.json"} }, { choose:{csv:"other.CSV"} },
  ]) assert.throws(() => validateChoice({...step, ...invalid}, new Map()), /file choice/);
  const saved = new Map();
  validateChoice(step, saved);
  assert.throws(() => validateChoice(step, saved), /own name/);
  assert.throws(() => validateChoice({...read, choose:{reopen:"Tip force.csv"}}, saved), /file choice/);
});

test("model steps may only choose a named fixture or a scenario-local save", t => {
  const {root}=scenario(t);
  const dir=join(root,"steps");
  mkdirSync(join(dir,"DEL-99-01"), {recursive:true});
  const parse = (steps, window = "product") => {
    const data=steps.map(step => step.restart ? step : {requirements:[],items:[],read:"File",expect:"Name",...step});
    writeFileSync(join(dir,"DEL-99-01/file.json"), JSON.stringify({steps:data,window}));
    return discover(dir);
  };
  assert.equal(parse([input,save,{restart:"quit"},read])[0].steps.length,4);
  for (const choose of [null,{},[],{pick:"x.json"},{save:"x.json",fixture:"y.json"},
    {save:"../x.json"},{save:"/tmp/x.json"},{save:"x/x.json"},{fixture:"x\\y.json"},{fixture:"x.txt"},{save:2}]) {
    assert.throws(()=>parse([{...input,choose}]),/file choice/);
  }
  assert.throws(()=>parse([input],"purpose-built"),/unknown step/);
  assert.throws(()=>parse([{...input,click:undefined}]),/file choice/);
  assert.throws(()=>parse([input,read]),/preceding save/);
  assert.throws(()=>parse([input,{...save,choose:{save:"inputs.json"}}]),/own name/);
  assert.throws(()=>parse([save,{...save,id:"again"}]),/own name/);
});

test("the staged fixture and a saved file remain bound to exact bytes across launches",t=>{
  const {home,samples,supplied}=scenario(t);
  const files=choices(home,samples,[input,save,{restart:"quit"},read]);
  const initial=files.action("open");
  assert.equal(initial.path,join(home,"Downloads","Inputs.json"));
  assert.deepEqual(readFileSync(initial.path),readFileSync(supplied));
  const saved=files.action("save");
  assert.equal(saved.path,files.action("read").path);
  assert.throws(()=>files.receipt("save",{}),/ENOENT/);
  writeFileSync(saved.path,"revised");
  const expected=createHash("sha256").update("revised").digest("hex");
  assert.equal(files.receipt("save",{}).sha256,expected);
  assert.equal(files.receipt("read",{}).sha256,expected);
  for (const id of ["read","open"]) {
    writeFileSync(files.action(id).path,"changed");
    assert.throws(()=>files.receipt(id,{}),/changed/);
  }
  assert.equal(readFileSync(supplied,"utf8"),"invented");
  assert.throws(()=>choices(home,samples,[save]),/absent destination/);
});

test("links and non-regular or empty files cannot supply chooser evidence",t=>{
  const {home,samples,supplied}=scenario(t);
  const files=choices(home,samples,[save]);
  const path=files.action("save").path;
  for(const create of [()=>symlinkSync(supplied,path),()=>linkSync(supplied,path),
      ()=>mkdirSync(path),()=>writeFileSync(path,"")]) {
    create();
    assert.throws(()=>files.receipt("save",{}),/model file/);
    rmSync(path,{recursive:true});
  }
  symlinkSync(supplied,join(samples,"bad.json"));
  assert.throws(()=>choices(home,samples,[{...input,choose:{fixture:"bad.json"}}]),/ordinary/);
});

test("a fixture must have the exact name in the step, even on a case-insensitive volume", t => {
  const {home, samples} = scenario(t);
  assert.throws(() => choices(home, samples, [{...input, choose:{fixture:"inputs.json"}}]), /ordinary|ENOENT/);
});

test("the save receipt must use the name on disk", t => {
  const {home, samples} = scenario(t);
  const files = choices(home, samples, [save]);
  writeFileSync(join(home, "Downloads", "second file.json"), "changed case");
  assert.throws(() => files.receipt("save", {}), /ordinary|ENOENT/);
});

test("a file choice is the only action of a named click", () => {
  for (const override of [{click:true}, {click:" "}, {call:null}, {solve:{}}, {enter:{}}, {select:{}}, {scroll:"Result"}]) {
    assert.throws(() => validateChoice({...input, ...override}, new Map()), /file choice/);
  }
});

test("a restart cannot supply an existing destination or redirect the folder", t => {
  const {home, samples} = scenario(t);
  const files = choices(home, samples, [input, {restart:"quit"}, save]);
  const folder = join(home, "Downloads");
  writeFileSync(join(folder, save.choose.save), "from the previous launch");
  assert.throws(() => files.action("save"), /absent destination/);
  rmSync(folder, {recursive:true});
  symlinkSync(samples, folder);
  assert.throws(() => files.action("save"), /downloads folder/);
});

test("each later launch checks the fixture and the earlier save before opening either", t => {
  const {home, samples} = scenario(t);
  const files = choices(home, samples, [save, {restart:"quit"}, input, read]);
  const path = files.action("save").path;
  writeFileSync(path, "original");
  files.receipt("save", {});
  writeFileSync(path, "different");
  writeFileSync(join(home, "Downloads", input.choose.fixture), "different");
  for (const id of ["read", "open"]) assert.throws(() => files.action(id), /changed/);
});

test("each planned click must consume its own answer and no other action gets one",t=>{
  const {home,samples}=scenario(t);
  const files=choices(home,samples,[input]);
  const plan={steps:[{id:"open",choice:files.action("open")},{id:"read"}]};
  const choice={kind:"fixture",name:"Inputs.json",remaining:0,question:null};
  const report={identity:{title:"SWBPIPE",capabilities:["read_capabilities"]},steps:[{id:"open",choice},{id:"read"}]};
  assert.deepEqual(productFailures(plan,report,7),[]);
  challenge(plan,report,7);
  report.steps[1].choice=choice;
  assert.match(productFailures(plan,report,7)[0],/PRODUCT-CHOICE/);
});

test("declining a choice names no file, and Keep working must state the question it answers", t => {
  const {home, samples} = scenario(t);
  const lost = "Opening another project will discard unsaved model changes.";
  const cancel = {id:"cancel", click:"Save project", choose:{cancel:true}};
  const keep = {id:"keep", click:"Open project", choose:{keep:true}, asks:lost};
  const files = choices(home, samples, [cancel, keep]);
  assert.deepEqual(files.action("cancel"), {kind:"cancel", name:null});
  assert.deepEqual(files.receipt("keep", {kind:"keep"}), {kind:"keep"});
  for (const invalid of [{...cancel, choose:{cancel:"a.json"}}, {...cancel, choose:{cancel:false}}, {...cancel, click:""},
    {...cancel, enter:{}}, {...keep, asks:null}, {...keep, asks:undefined}, {...keep, choose:{keep:true, cancel:true}},
    {...cancel, asks:" "}, {...save, asks:lost}, {...input, asks:3}]) {
    assert.throws(() => validateChoice(invalid, new Map()), /choice|question/);
  }
  validateChoice({...input, asks:null}, new Map());
});

test("the exact question before a file choice, or its absence, is part of the evidence", () => {
  const lost = "Opening another project will discard unsaved model changes.";
  const judge = (asks, question, kind = "keep") => {
    const name = kind === "keep" ? null : "Inputs.json";
    const plan = {steps:[{id:"open", choice:{kind, name}, asks}]};
    const report = {identity:{title:"SWBPIPE",capabilities:["read_capabilities"]},
      steps:[{id:"open", choice:{kind, name, remaining:0, question}}]};
    const reasons = productFailures(plan, report, 7);
    if (!reasons.length) challenge(plan, report, 7);
    return reasons;
  };
  assert.deepEqual(judge(lost, lost), []);
  assert.deepEqual(judge(null, null, "fixture"), []);
  assert.deepEqual(judge(undefined, lost, "fixture"), []);
  for (const [asks, question] of [[lost, null], [null, lost], [lost, lost + " Now."], [undefined, undefined]]) {
    assert.match(judge(asks, question)[0], /PRODUCT-CHOICE/);
  }
});

test("a solve that keeps running is followed from its start to its own completed end", () => {
  const plan = {steps:[{id:"start", starts:true}, {id:"end", ended:"start"}]};
  const end = {job:"J", state:"completed", available:true, current:true};
  const report = (started, ended) => ({identity:{title:"SWBPIPE",capabilities:["read_capabilities"]},
    steps:[{id:"start", ...(started && {started})}, {id:"end", ...(ended && {ended})}]});
  const start = {job:"J", revision:2};
  const good = report(start, end);
  assert.deepEqual(productFailures(plan, good, 7), []);
  challenge(plan, good, 7);
  assert.match(productFailures(plan, report(null, end), 7)[0], /missing or wrong start for start/);
  for (const bad of [report(start, null), report({...start, job:"K"}, end),
    ...[{state:"cancelled"}, {available:false}, {current:false}].map(change => report(start, {...end, ...change}))]) {
    assert.deepEqual(productFailures(plan, bad, 7), ["PRODUCT-SOLVE: the running solve did not finish for end"]);
  }
  assert.match(productFailures({steps:[{id:"start"}, {id:"end"}]}, good, 7)[0], /PRODUCT-SOLVE/);
});

test("a kept quit names its way and its exact question", () => {
  const lost = "Quitting will discard a solve that is still running.";
  const step = {id:"quit", quit:"menu", asks:lost};
  validateQuit(step);
  for (const change of [{quit:"exit"}, {quit:true}, {asks:null}, {asks:""}, {click:"Solve"}, {ended:"first"}]) {
    assert.throws(() => validateQuit({...step, ...change}), /quit/);
  }
  const report = quit => ({identity:{title:"SWBPIPE",capabilities:["read_capabilities"]}, steps:[{id:"quit", ...(quit && {quit})}]});
  const good = report({how:"menu", question:lost});
  assert.deepEqual(productFailures({steps:[step]}, good, 7), []);
  challenge({steps:[step]}, good, 7);
  for (const bad of [report(), report({how:"key", question:lost}), report({how:"menu", question:null})]) {
    assert.match(productFailures({steps:[step]}, bad, 7)[0], /PRODUCT-QUIT/);
  }
  assert.match(productFailures({steps:[{id:"quit"}]}, good, 7)[0], /PRODUCT-QUIT/);
});

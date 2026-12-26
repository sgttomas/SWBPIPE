import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {mkdtempSync,readFileSync,readdirSync,realpathSync,rmSync} from "node:fs";
import {tmpdir} from "node:os";
import {join,resolve} from "node:path";
import {test} from "node:test";
import {ancestry} from "./layout-ancestry.mjs";
import {checkCoverage} from "./layout-coverage.mjs";
import {observe} from "./layout-driver.mjs";
import {checkRecords,checkRun} from "./layout-records.mjs";
import {field} from "./layout-fields.mjs";
import {challengeUnits} from "./layout-units.mjs";

const root=resolve(import.meta.dirname,"../../../..");
const json=path=>JSON.parse(readFileSync(path,"utf8"));
const traceLabels={
  material:["Material"], section:["Section"], temperature:["Installation temperature","Temperature · Hot","Temperature · Cold"],
  pressure:["Gauge pressure · Hot","Gauge pressure · Cold"],
  contents:["Contents · Hot","Contents density · Hot","Contents · Cold","Contents density · Cold"],
  insulation:["Insulation thickness","Insulation density"], lining:["Lining thickness","Lining density"],
  coating:["Coating thickness","Coating density"], wind:["Wind exposure"],
};
const scenarios=["assistant-source","cantilever","carries","connections","reopened",
  ...Object.keys(traceLabels).map(key=>"trace-"+key)].sort();

function operations(product) {
  const directory=join(product,"crates/operations/declarations");
  const lookup=new Map();
  for (const file of readdirSync(directory).filter(name=>name.endsWith(".json"))) {
    const {name,effect}=json(join(directory,file));
    if (!["create","assign"].includes(effect.action)) continue;
    for (const record of [effect.record].flat()) {
      if (typeof record!=="string") continue;
      assert.ok(!lookup.has(record),record);
      lookup.set(record,name);
    }
  }
  return lookup;
}

function build(work,head,mode="clean") {
  const program=`
from pathlib import Path
from importlib import import_module
from product.checks.assurance_run import export
from product.checks.verdict import library_target
import sys
work=Path(sys.argv[1])
if sys.argv[3]=="clean":
    export(Path.cwd(),sys.argv[2],work,native_inputs=True)
product=work/"product"
program=import_module("product.checks.real-window.product_window").build(product,library_target(product,work/"target"),engine=True)
(work/"executable").write_text(str(program))
`;
  execFileSync("python3",["-B","-c",program,work,head,mode],{cwd:root,stdio:"inherit"});
  const app=readFileSync(join(work,"executable"),"utf8");
  return {app,sha256:createHash("sha256").update(readFileSync(app)).digest("hex")};
}

function verifyTrace(name,steps,report,document) {
  const labels=traceLabels[name.slice(6)];
  const proofs=[];
  let current;
  for (const [i,step] of steps.entries()) {
    if (step.click?.startsWith("Inspect ")) current=step.click.slice(8);
    if (step.click?.startsWith("Trace ")) {
      assert.equal(step.read,"Carried into");
      const label=step.click.slice(6);
      assert.equal(steps[i+1]?.read,"Traced field",step.id);
      const result=[report.steps[i+1].observed[0].value,report.steps[i].observed[0].value];
      assert.equal(result[0],label,step.id);
      assert.deepEqual(report.steps[i].activeTrace,result,step.id);
      if (labels.indexOf(label)>0) {
        const previous=report.steps[i].ignoredTrace;
        assert.deepEqual(previous,proofs.at(-1).slice(1),step.id);
        assert.notDeepEqual(result,previous,step.id);
      }
      proofs.push([current,...result]);
    }
  }
  const wanted=[["r1","r2, r3, r4"],["r7","r8"],["r9","r10"]].flatMap(([id,value])=>
    labels.map(label=>{
      if (!label.endsWith(" · Cold")) return [id,label,value];
      const first=label==="Contents density · Cold" ? "r2, r3" : "r2";
      return [id,label,{r1:first,r7:"r8, r9, r10",r9:"r10"}[id]];
    }));
  assert.deepEqual(proofs,wanted,name);
  const rows=document.records.filter(row=>row.kind==="pipe");
  assert.deepEqual(rows.map(r=>r.id),Array.from({length:10},(_,i)=>"r"+(i+1)));
}

function controls(name,index,steps,report,commands,files) {
  const challenge=(id,change)=>{
    const trial=structuredClone(report);
    const observation=trial.steps.find(row=>row.id===id);
    assert.ok(observation,id);
    change(observation,trial);
    assert.throws(()=>checkRecords(steps,trial,commands,new Map(files)),assert.AssertionError,id);
  };
  if (name==="connections" && index===0) {
    for (const [id,factor] of [["r1",1000],["r12",5000/127],["r13",1250/381]]) {
      challenge(id+"-commit",row=>{
        const end=field(row.after.document.records.at(-2),id==="r13"?"y":"x");
        end.value*=factor;
      });
    }
    challenge("r3-commit",row=>{row.after.document.records[0].fields.name={entered:{value:"Unshown"}};});
    challenge("r4-commit",row=>{row.before.document.records.pop();});
    challenge("r5-commit",row=>{row.form["End number source"]="Offered";});
    challenge("r10-commit",row=>{field(row.after.document.records.at(-2),"x").value+=1;});
    challenge("r8-undo",row=>{row.after.history.steps.pop();});
    challenge("r9-commit",row=>{row.form["Material source"]="Carried from spool";});
    challenge("r9-commit",row=>{row.after.document.records.find(r=>r.id==="r9").fields.material.entered.source.origin.record="spool";});
    challenge("r9-commit",row=>{delete row.after.document.records.find(r=>r.id==="r9").fields.insulation_thickness;});
  }
  if (name==="connections" && index===1) {
    challenge("open-run",row=>{row.after.document.records.find(r=>r.id==="r9").fields.material.entered.source.origin.record="spool";});
    challenge("s10-commit",row=>{row.after.document.records.at(-1).fields.node.entered.value="n14";});
  }
  if (name==="assistant-source") {
    challenge("assistant-source",row=>{row.after.history.steps.at(-1).scope.session="other";});
    challenge("assistant-conditions",row=>{row.after.history.steps.at(-1).scope.sequence++;});
    challenge("r2-commit",row=>{row.after.document.records.find(r=>r.id==="r1").fields.material.entered.source.pending=false;});
    challenge("r2-commit",(_,trial)=>{trial.changes.find(e=>e.change?.target==="r2").change.author="assistant";});
  }
  if (name==="carries") {
    challenge("r3-commit",row=>{row.form["Temperature · Hot source"]="Entered";});
    challenge("r3-commit",row=>{row.after.document.records.find(r=>r.id==="r3.Hot").fields.temperature.entered.source.origin.record="r1.Hot";});
    challenge("r3-commit",(_,trial)=>{trial.changes.find(e=>e.change?.target==="r3").change.entries.material.source.origin.kind="entered";});
    challenge("r3-redo",row=>{row.after.document.records.pop();});
  }
}

function examine(name,index,steps,report,commands,files) {
  const {document,edits,undos}=checkRecords(steps,report,commands,files);
  if (name.startsWith("trace-")) {
    assert.equal(edits,index===0 ? 10 : 0);
    verifyTrace(name,steps,report,document);
  } else if (name==="reopened") {
    assert.equal(edits,index===0 ? 5 : 0);
    if (index===1) {
      assert.deepEqual(document.records.filter(r=>r.kind==="pipe").map(r=>r.id),["r1","r2","r3","r4"]);
      assert.deepEqual(steps.filter(s=>s.choose).map(s=>s.choose.reopen),["Spare line.json","Branch study.json"]);
    }
  } else {
    assert.equal(edits,{cantilever:2,connections:index===0?14:10,carries:4,"assistant-source":1}[name]);
    assert.equal(edits,undos,name);
    if (name==="connections") {
      const saved=files.get("Entered run.json");
      assert.ok(saved,"Missing the entered run");
      if (index===0) {
        assert.deepEqual(document,saved);
        assert.equal(document.records.filter(row=>row.kind==="support").length,0);
      } else {
        assert.deepEqual(report.steps.find(step=>step.id==="open-run").after.document,saved);
        checkRun(document.records);
      }
    }
    if (name==="cantilever") {
      const open=report.steps.find(s=>s.id==="properties").after.document.records;
      assert.deepEqual(open.map(row=>row.kind).sort(),["material","section"]);
      const anchor=document.records.find(r=>r.kind==="support");
      const span=document.records.find(r=>r.kind==="pipe");
      assert.equal(field(anchor,"family"),"anchor");
      assert.equal(field(anchor,"node"),field(span,"from_node"));
      assert.equal(field(span,"to_node"),"b");
    }
    controls(name,index,steps,report,commands,files);
  }
}

async function live(work) {
  const runner=await import("../../../checks/real-window/run.mjs");
  const {ledger,registers}=await import("../../../checks/real-window/report.mjs");
  const {createThrowawayHome}=await import("../../../checks/real-window/launch-env.mjs");
  const {judgedLaunch}=await import("../../../checks/real-window/judged-launch.mjs");
  const {newNonce}=await import("../../../checks/real-window/launch-outcome.mjs");
  const {installProduct,productFailures,challenge}=await import("../../../checks/real-window/product.mjs");
  const {productDriver}=await import("../../../checks/real-window/session.mjs");
  const {choices}=await import("../../../checks/real-window/choices.mjs");
  const head=execFileSync("git",["rev-parse","HEAD"],{cwd:root,encoding:"utf8"}).trim();
  const moved=ancestry(root,head);
  const original=installProduct(build(work,head),work);
  const app=original.path;
  const product=join(work,"product");
  const driver=productDriver(work);
  observe(driver);
  const commands=operations(product);
  const fixtures=join(product,"app/tests/fixtures");
  const plans=runner.discover(join(product,"checks/real-window/steps")).filter(plan=>plan.piece==="DEL-10-02");
  assert.deepEqual(plans.map(p=>p.file),scenarios.map(name=>"steps/DEL-10-02/"+name+".json"));
  const coverage=json(join(product,"checks/real-window/coverage.json")).items;
  checkCoverage(plans,coverage,ledger(registers().ledger),runner.launches);
  let passed=0, launch=0;
  const pids=new Set();
  async function run(executable,home,tmpdir,plan,steps,name,picker) {
    const {report,failures,pid,stderr}=await judgedLaunch({app:executable,home,tmpdir,driver,plan,
      reportPath:join(work,"report-"+plan.launch+".json")});
    assert.deepEqual(failures,[],name+" launch "+plan.launch+" near "+report?.steps?.at(-1)?.id+" "+failures.join(", ")+"\n"+stderr);
    assert.ok(Number.isSafeInteger(pid) && pid>0 && !pids.has(pid));
    pids.add(pid);
    // Why: The window receives only actions. Keep the expected Engine findings in the parent.
    const checked={...plan,steps:plan.steps.map((action,i)=>({...action,toolCheck:steps[i].toolCheck}))};
    assert.deepEqual(productFailures(checked,report,pid),[]);
    challenge(checked,report,pid);
    for (const [position,step] of steps.entries()) {
      const outcome=report.steps[position];
      const judged=runner.judgeRead(step,outcome,pid,[]);
      assert.ok(judged.passed && judged.falsified==="failed",name+" "+step.id+" "+judged.reason);
      if (step.choose) picker.receipt(step.id,outcome.choice);
    }
    return report;
  }
  for (const [i,script] of plans.entries()) {
    const name=scenarios[i];
    const {home,tmpdir}=createThrowawayHome(work);
    const picker=choices(home,fixtures,script.steps);
    const fixture="cantilever-properties.json";
    const files=new Map([[fixture,json(join(fixtures,fixture))]]);
    const runs=runner.launches(script.steps);
    assert.equal(runs.length,name==="connections" || name==="reopened" || name.startsWith("trace-") ? 2 : 1);
    for (const [index,{steps,ending}] of runs.entries()) {
      const plan={window:"product",nonce:newNonce(),head,launch:++launch,discard:true,ending,setup:index?undefined:script.setup,
        steps:steps.map(step=>({...runner.actionOf(step),choice:picker.action(step.id)}))};
      const report=await run(app,home,tmpdir,plan,steps,name,picker);
      examine(name,index,steps,report,commands,files);
      passed+=steps.length;
    }
    console.log("Checked native layout for "+name);
  }
  const builds=new Set([original.sha256]);
  const rebuild=()=>{
    const trial=build(work,head,"unit-control");
    assert.ok(!builds.has(trial.sha256),"Unchanged table after planting an offset fault");
    builds.add(trial.sha256);
    return installProduct(trial,mkdtempSync(join(work,"unit-control-"))).path;
  };
  const connections=plans.find(plan=>plan.file.endsWith("/connections.json"));
  await challengeUnits(product,connections,commands,rebuild,(executable,setup,steps)=>{
    const {home,tmpdir}=createThrowawayHome(work);
    const plan={window:"product",nonce:newNonce(),head,launch:++launch,discard:true,ending:"quit",setup,
      steps:steps.map(runner.actionOf)};
    return run(executable,home,tmpdir,plan,steps,"unit control");
  });
  console.log("Earlier layout files followed",moved,"distinct launches",pids.size);
  console.log(JSON.stringify({passed,failed:0,skipped:0}));
}

if (process.argv[2]==="--live") {
  const work=realpathSync(mkdtempSync(join(tmpdir(),"layout-entry-")));
  try {await live(work);} finally {rmSync(work,{recursive:true,force:true});}
} else if (import.meta.main) {
  test("an omitted carried column or omitted trace is a failed proof",()=>{
    assert.equal(Object.keys(traceLabels).length,9);
    for (const key of Object.keys(traceLabels)) {
      assert.throws(()=>verifyTrace("trace-"+key,[],{steps:[]},{records:[]}),assert.AssertionError);
    }
  });
}

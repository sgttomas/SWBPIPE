import assert from "node:assert/strict";
import {mkdtempSync,readdirSync,readFileSync,realpathSync,writeFileSync} from "node:fs";
import {join} from "node:path";
import {test} from "node:test";
import {checkDrawingPlans} from "./drawing-coverage.mjs";
import {sampleDriver} from "./overlay-probe.mjs";
import {revisions} from "./revision-probe.mjs";

function supportChanges(product) {
  const folder=join(product,"crates/operations/declarations");
  const operations=readdirSync(folder).filter(name=>name.endsWith(".json"))
    .map(name=>JSON.parse(readFileSync(join(folder,name),"utf8")));
  const command=matches=>{
    const found=operations.filter(op=>matches(op.effect));
    assert.equal(found.length,1);
    return found[0].name;
  };
  const move=command(effect=>effect.action==="modify" && effect.records?.support?.includes("node"));
  const remove=command(effect=>effect.action==="delete" && effect.record==="support");
  const values={node:"n15",restraints:["UX","UY","UZ","RX","RY","RZ"]};
  return [[move,{target:"s10",record:"support",values}],[remove,{target:"s10"}]];
}

function observe(source) {
  const statement="const outcome = await perform(step, session);";
  assert.equal(source.split(statement).length,2);
  return source.replace(statement,"const began = performance.now();\n"+statement+`
    const offset = /^offset-(open|pipe-[0-9]+-commit|apply|undo|redo)$/.test(step.id);
    if (offset || step.id==="existing-start" || /^(run|support)-[0-9]+-(commit|undo|redo)$/.test(step.id)) {
      const canvas=single(elements(".figure-canvas canvas"),"submitted canvas");
      outcome.scene=canvas.drawingObservation;
      if (offset) {
        const grid=single(elements('table[aria-label="Layout rows"]'),"layout");
        outcome.rows=[...grid.tBodies[0].rows].filter(drawn).map(row=>[...row.cells].slice(0,8).map(text));
      }
      outcome.elapsed=performance.now()-began;
      const payload = new TextEncoder().encode(JSON.stringify({id:"check",request:"drawing",arguments:{}}));
      outcome.snapshot={view:await call("read_model",payload),history:await call("read_history",payload)};
    }
    if (step.solve) {
      const payload = new TextEncoder().encode(JSON.stringify({id:"drawing-observer",request:"view",arguments:{}}));
      report.model = await call("read_model",payload);
    }
    if (step.id.includes("-peak-") && step.id.endsWith("-value")) {
      outcome.rowId=text(single(elements('table[aria-label="Solved results"] tbody [data-column="id"]'),"result identity"));
    }
    if (step.id.endsWith("-case-frame") || step.id.endsWith("-place-frame")) {
      const canvas=single(elements(".figure-canvas canvas"),"case drawing");
      outcome.scene=canvas.drawingObservation;
      outcome.image=canvas.drawingImage;
      outcome.sequence=canvas.imageSequence;
      outcome.deformation=canvas.drawingDeformation;
      outcome.colour=document.querySelector(".drawing-key strong")?.innerText;
      outcome.scale=elements(".drawing-key .scale-labels span").map(text);
      outcome.bodies=elements(".view-components strong").map(text);
    }
    if (step.id.endsWith("-view-Mz") || step.id.endsWith("-choose-z") || step.id.endsWith("-view-close") ||
        step.id.endsWith("-range-z-end") || step.id.endsWith("-range-y-end")) {
      const canvas=single(elements(".figure-canvas canvas"),"drawing canvas");
      if (!canvas.drawingObservation) throw Error("No completed drawing");
      outcome.scene = canvas.drawingObservation;
      if (canvas.imageSequence !== outcome.scene.sequence) throw Error("Image and scene belong to different frames");
      outcome.image = canvas.drawingImage;
      outcome.labels = elements(".figure-labels button").map(text);
      outcome.colour = document.querySelector(".drawing-key strong")?.innerText;
      if (step.id.endsWith("-view-Mz")) report.image = canvas.drawingImage;
    }
  `);
}

async function run(work) {
  const runner=await import("../../../checks/real-window/run.mjs");
  const {createThrowawayHome}=await import("../../../checks/real-window/launch-env.mjs");
  const {judgedLaunch}=await import("../../../checks/real-window/judged-launch.mjs");
  const {newNonce}=await import("../../../checks/real-window/launch-outcome.mjs");
  const {installProduct,productFailures,challenge}=await import("../../../checks/real-window/product.mjs");
  const {productDriver}=await import("../../../checks/real-window/session.mjs");
  const {choices}=await import("../../../checks/real-window/choices.mjs");
  const product=join(work,"product");
  const build=JSON.parse(readFileSync(join(work,"application.json"),"utf8"));
  const stage=mkdtempSync(join(work,"trial-"));
  const app=installProduct(build,stage).path;
  const driver=productDriver(stage);
  writeFileSync(driver,observe(readFileSync(driver,"utf8")));
  const {home,tmpdir}=createThrowawayHome(stage);
  const stepsDir=join(product,"checks/real-window/steps");
  const {ledger}=await import("../../../checks/real-window/report.mjs");
  const plans=runner.discover(stepsDir).filter(plan=>plan.piece==="DEL-10-03");
  const coverage=JSON.parse(readFileSync(join(product,"checks/real-window/coverage.json"),"utf8")).items;
  checkDrawingPlans(plans,coverage,ledger(JSON.parse(readFileSync(0,"utf8")).ledger));
  const trial=plans.find(plan=>plan.file==="steps/DEL-10-03/cantilever.json");
  assert.equal(trial.target,"product");
  assert.equal(trial.setup,undefined);
  const picker=choices(home,join(product,"app/tests/fixtures"),trial.steps);
  const groups=runner.launches(trial.steps);
  assert.equal(groups.length,2);
  const pids=new Set();
  for (const [i,{ending,steps}] of groups.entries()) {
    assert.equal(ending,"quit");
    const plan={nonce:newNonce(),head:build.head,launch:i+1,window:"product",discard:true,ending,
      steps:steps.map(step=>({...runner.actionOf(step),choice:picker.action(step.id)}))};
    const reportPath=join(work,"launch-"+plan.launch+".json");
    const {pid,failures,report}=await judgedLaunch({app,driver,plan,home,tmpdir,reportPath});
    assert.deepEqual(failures,[],"launch "+plan.launch+" near "+report?.steps?.at(-1)?.id+" "+failures.join(", "));
    assert.ok(Number.isSafeInteger(pid) && pid>0 && !pids.has(pid));
    pids.add(pid);
    assert.deepEqual(productFailures(plan,report,pid),[]);
    challenge(plan,report,pid);
    for (const [j,step] of steps.entries()) {
      const answer=report.steps[j];
      const result=runner.judgeRead(step,answer,pid,failures);
      assert.ok(result.passed && result.falsified==="failed",step.id+" "+result.reason);
      if (step.choose) picker.receipt(step.id,answer.choice);
    }
  }
  for (const name of ["drawing.json","offset.json","five-spans.json"]) {
    const drawing=plans.find(plan=>plan.file==="steps/DEL-10-03/"+name);
    assert.equal(drawing.target,"product");
    const fresh=createThrowawayHome(stage);
    const plan={nonce:newNonce(),head:build.head,launch:pids.size+1,window:"product",discard:true,ending:"quit",
      setup:drawing.setup,steps:drawing.steps.map(runner.actionOf)};
    const {report,pid,failures}=await judgedLaunch({app,...fresh,driver,plan,reportPath:join(work,name)});
    assert.deepEqual(failures,[],report?.steps?.at(-1)?.id+" "+failures.join(", "));
    assert.ok(Number.isSafeInteger(pid) && pid>0 && !pids.has(pid));
    pids.add(pid);
    assert.deepEqual(productFailures(plan,report,pid),[]);
    challenge(plan,report,pid);
    for (const [i,step] of drawing.steps.entries()) {
      const result=runner.judgeRead(step,report.steps[i],pid,failures);
      assert.ok(result.passed && result.falsified==="failed",step.id+" "+result.reason);
    }
  }
  // Why: Supplied readings must earn no credit in the solve or product coverage reports.
  writeFileSync(driver,sampleDriver(readFileSync(driver,"utf8"),supportChanges(product)));
  const step={id:"sample",read:"Revision",expect:"1"};
  const plan={nonce:newNonce(),head:build.head,launch:pids.size+1,window:"product",discard:true,ending:"quit",
    drawingSample:"supports",steps:[runner.actionOf(step)]};
  const {report,pid,failures,stderr}=await judgedLaunch({app,...createThrowawayHome(stage),driver,plan,
    reportPath:join(work,"overlay.json")});
  assert.deepEqual(failures,[],failures.join(", ")+" "+stderr);
  assert.ok(Number.isSafeInteger(pid) && pid>0 && !pids.has(pid));
  assert.deepEqual(productFailures(plan,report,pid),[]);
  const result=runner.judgeRead(step,report.steps[0],pid,failures);
  assert.ok(result.passed && result.falsified==="failed",result.reason);
  pids.add(pid);
  await revisions(work,mkdtempSync(join(work,"edits-")),app,build,pids);
}

if (process.argv[2]==="--observe") await run(realpathSync(process.argv[3]));
else if (import.meta.main) test("the scene observation requires exactly one driver action",()=>{
  const action="const outcome = await perform(step, session);";
  assert.ok(observe(action).includes("canvas.drawingObservation"));
  for(const text of ["",action+action]) assert.throws(()=>observe(text),assert.AssertionError);
});

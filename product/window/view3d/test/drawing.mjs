import assert from "node:assert/strict";
import {mkdtempSync,readdirSync,readFileSync,realpathSync,writeFileSync} from "node:fs";
import {join} from "node:path";
import {test} from "node:test";
import {checkDrawingPlans} from "./drawing-coverage.mjs";
import {sampleDriver} from "./overlay-probe.mjs";
import {revisions} from "./revision-probe.mjs";

export function supportCommands(product) {
  const folder=join(product,"crates/operations/declarations");
  const operations=readdirSync(folder).filter(name=>name.endsWith(".json"))
    .map(name=>JSON.parse(readFileSync(join(folder,name),"utf8")));
  const command=matches=>{
    const found=operations.filter(op=>matches(op.effect));
    assert.equal(found.length,1);
    return found[0].name;
  };
  const create=command(effect=>effect.action==="create" && effect.record==="support");
  const move=command(effect=>effect.action==="modify" && effect.records?.support?.includes("node"));
  const remove=command(effect=>effect.action==="delete" && effect.record==="support");
  const forget=command(effect=>effect.action==="delete" && effect.record==="support_choice");
  const batch=changes=>["apply_changes",{changes}];
  return {create, changes:[
    batch([
      {id:"move-anchor",operation:move,arguments:{target:"s10",record:"support",values:{node:"n15"}}},
      {id:"move-spring",operation:move,arguments:{target:"s11",record:"support",values:{node:"n14"}}},
      {id:"unlock",operation:forget,arguments:{target:"s11-east"}},
    ]),
    batch(["s10","s11"].map(target=>({id:"remove-"+target,operation:remove,arguments:{target}}))),
  ]};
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
      if (plan.inspection === "guide") {
        const args={solve:outcome.solve.job,revision:report.model.revision,query:{offset:0,limit:10}};
        report.page=await call("read_result_page",new TextEncoder().encode(JSON.stringify({
          id:"guide-observer",request:"refusal",arguments:args,
        })));
      }
    }
    if (step.id.includes("-peak-") && step.id.endsWith("-value")) {
      outcome.rowId=text(single(elements('table[aria-label="Solved results"] tbody [data-column="id"]'),"result identity"));
    }
    if (!outcome.error && step.id==="end-moment") {
      outcome.key=text(single(elements(".drawing-key"),"chosen station"));
      outcome.scales=[...single(fields("Colour scale"),"scale").options].map(option=>option.label);
    }
    if (!outcome.error && step.id==="show-all") {
      const box=single(elements('.view-legend input[type=checkbox]').filter(e=>labelOf(e)==="Show stations"),"station control");
      const canvas=single(elements(".figure-canvas canvas"),"bend drawing");
      reachable(box,"station control","center");
      if (box.checked) throw Error("Expected a member summary before showing stations");
      const before=canvas.drawingObservation.sequence;
      window.inspectStations=true;
      box.click();
      await until(()=>box.checked && windowSettled() && canvas.drawingContours?.sequence>before,
        SETTLE_MS,"completed bend contours");
      outcome.paint=canvas.drawingContours;
      outcome.image=canvas.drawingImage;
      outcome.sequence=canvas.imageSequence;
      outcome.key=text(single(elements(".drawing-key"),"station key"));
      window.inspectStations=false;
    }
    if (!outcome.error && step.id==="pick-gap") {
      const mark=single(elements('.support-marks button[aria-pressed="true"]'),"selected gap");
      exposed(mark,"gap state");
      outcome.mark={ordinal:mark.dataset.ordinal,label:nameOf(mark),symbol:text(mark)};
    }
    if (step.id.endsWith("-case-frame") || step.id.endsWith("-place-frame") || step.click==="Fit load arrows") {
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

function invalidGuide(source, setup, create) {
  const changes=structuredClone(setup);
  const guides=changes.filter(edit=>edit.operation===create && edit.arguments.values.family==="guide");
  assert.equal(guides.length,1);
  assert.equal(guides[0].arguments.target,"slide");
  assert.deepEqual(guides[0].arguments.values.restraints,["UY","UZ"]);
  guides[0].arguments.values.restraints.push("RX");
  const start="session = await productSession(call, plan, report, until, pause);";
  assert.equal(source.split(start).length,2);
  return source.replace(start,()=>"plan.setup="+JSON.stringify(changes)+";\n"+start);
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
    const {pid,failures,report,stderr}=await judgedLaunch({app,driver,plan,home,tmpdir,reportPath});
    assert.deepEqual(failures,[],"launch "+plan.launch+" near "+report?.steps?.at(-1)?.id+" "+failures.join(", ")+"\n"+stderr);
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
  for (const name of ["drawing.json","offset.json","five-spans.json","reactions.json","spatial.json"]) {
    const drawing=plans.find(plan=>plan.file==="steps/DEL-10-03/"+name);
    assert.equal(drawing.target,"product");
    const fresh=createThrowawayHome(stage);
    const plan={nonce:newNonce(),head:build.head,launch:pids.size+1,window:"product",discard:true,ending:"quit",
      setup:drawing.setup,steps:drawing.steps.map(runner.actionOf)};
    const {report,pid,failures,stderr}=await judgedLaunch({app,...fresh,driver,plan,reportPath:join(work,name)});
    assert.deepEqual(failures,[],name+" near "+report?.steps?.at(-1)?.id+" "+failures.join(", ")+"\n"+stderr);
    assert.ok(Number.isSafeInteger(pid) && pid>0 && !pids.has(pid));
    pids.add(pid);
    assert.deepEqual(productFailures(plan,report,pid),[]);
    challenge(plan,report,pid);
    for (const [i,step] of drawing.steps.entries()) {
      const result=runner.judgeRead(step,report.steps[i],pid,failures);
      assert.ok(result.passed && result.falsified==="failed",step.id+" "+result.reason);
    }
    if (name==="spatial.json") {
      const readings=readFileSync(join(work,"spatial.readings"),"utf8").trim().split("\n").map(line=>JSON.parse(line));
      const states=readings.filter(r=>r.kind==="nonlinear_support_active_set_state_code");
      assert.ok(states.length);
      const job=report.steps.find(s=>s.id==="solve").solve.job;
      for (const {array} of states) {
        assert.equal(array.identity.solve,job);
        const [gap]=array.entries;
        assert.equal(array.entries.length,1);
        assert.equal(gap.row.entity_ref,"clearance");
        assert.equal(gap.row.value,0);
        checkSpatial(report.steps,gap.ordinal);
      }
    }
  }
  const inspections=plans.find(plan=>plan.file.endsWith("/drawing.json")).inspections;
  const control=mkdtempSync(join(work,"guide-"));
  const refusal=productDriver(control);
  const {setup}=plans.find(plan=>plan.file.endsWith("/reactions.json"));
  const support=supportCommands(product);
  writeFileSync(refusal,invalidGuide(observe(readFileSync(refusal,"utf8")),setup,support.create));
  await runner.inspectProduct({app,stage:control,driver:refusal,pids,inspections,id:"guide",head:build.head,
    reportPath:join(work,"guide.json")});
  // Why: Supplied readings must earn no credit in the solve or product coverage reports.
  writeFileSync(driver,sampleDriver(readFileSync(driver,"utf8"),support.changes));
  await runner.inspectProduct({app,stage,driver,pids,inspections,id:"overlays",head:build.head,
    reportPath:join(work,"overlay.json")});
  await revisions(work,mkdtempSync(join(work,"edits-")),app,build,pids,inspections);
}

function checkSpatial(rows,ordinal) {
  const step=id=>rows.find(row=>row.id===id);
  const end=step("end-moment");
  assert.match(end.key,/original geometry · End j/);
  assert.doesNotMatch(end.key,/peak at each place/);
  assert.deepEqual(end.scales,["Absolute values","Signed values"]);
  const all=step("show-all");
  assert.match(all.key,/stations along each member/);
  assert.equal(all.paint.sequence,all.sequence);
  const [mesh]=all.paint.contours;
  assert.equal(all.paint.contours.length,1);
  assert.deepEqual(mesh.members,[JSON.stringify(["component","elbow"])]);
  assert.ok(mesh.shades>=5,"The five different station magnitudes need different colours.");
  const mark=step("pick-gap").mark;
  assert.deepEqual(mark,{ordinal:String(ordinal),label:"clearance · Open · 0.00000 state_code",symbol:"□"});
}

if (import.meta.main && process.argv[2]!=="--observe") test("the scene must contain the selected gap and the submitted component colours",()=>{
  const rows=[
    {id:"end-moment",key:"Absolute values on the original geometry · End j",scales:["Absolute values","Signed values"]},
    {id:"show-all",key:"stations along each member",sequence:34,paint:{sequence:34,
      contours:[{members:[JSON.stringify(["component","elbow"])],shades:5}]}},
    {id:"pick-gap",mark:{ordinal:"72",label:"clearance · Open · 0.00000 state_code",symbol:"□"}},
  ];
  checkSpatial(rows,72);
  for (const change of [
    ([end])=>{end.key="peak at each place";}, ([end])=>end.scales.push("Lowest per member"),
    ([,all])=>all.paint.sequence--, ([,all])=>all.paint.contours.pop(),
    ([,all])=>all.paint.contours[0].members.pop(), ([,all])=>{all.paint.contours[0].shades=1;},
    ([,,gap])=>{gap.mark.ordinal="73";}, ([,,gap])=>{gap.mark.symbol="■";},
  ]) {
    const invalid=structuredClone(rows);
    change(invalid);
    assert.throws(()=>checkSpatial(invalid,72),assert.AssertionError);
  }
});

if (process.argv[2]==="--observe") await run(realpathSync(process.argv[3]));
else if (import.meta.main) test("the scene observation requires exactly one driver action",()=>{
  const action="const outcome = await perform(step, session);";
  assert.ok(observe(action).includes("canvas.drawingObservation"));
  for(const text of ["",action+action]) assert.throws(()=>observe(text),assert.AssertionError);
});

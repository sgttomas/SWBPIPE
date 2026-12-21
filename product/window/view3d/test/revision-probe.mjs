import assert from "node:assert/strict";
import {readFileSync,writeFileSync} from "node:fs";
import {join} from "node:path";
import {test} from "node:test";

const finished = "report.completed = report.steps.length === plan.steps.length && report.steps.every((s) => !s.error);";

function driverForRevisions(source) {
  assert.equal(source.split(finished).length,2);
  return source.replace(finished,()=>finished+"\nif (report.completed) await ("+observeRevisions.toString()+")(report,plan);");
}

if (import.meta.main) test("the revision trial must run after exactly one complete plan",()=>{
  for (const value of ["",finished+finished]) assert.throws(()=>driverForRevisions(value),assert.AssertionError);
  assert.ok(driverForRevisions(finished).includes("if (report.completed) await"));
});

// Why: This function runs inside the installed window with the real driver's IPC and drawing helpers.
async function observeRevisions(report,plan) {
  const request=async name=>call(name,new TextEncoder().encode(JSON.stringify({
    id:"observed",request:"drawing-inspection",arguments:{},
  })));
  const canvas=()=>elements(".figure-canvas canvas")[0];
  async function submitted(revision) {
    await until(()=>{
      const element=canvas(), scene=element?.drawingObservation;
      // Why: A new revision can submit its first frame before the WebView has laid out the canvas.
      const box=element?.parentElement, ratio=Math.min(window.devicePixelRatio,2);
      return !document.querySelector('[aria-busy="true"]') && scene?.revision===revision &&
        element.revisionFrame?.sequence===scene.sequence && box.clientWidth>1 && box.clientHeight>1 &&
        scene.width===Math.floor(box.clientWidth*ratio) && scene.height===Math.floor(box.clientHeight*ratio);
    },SETTLE_MS,"the submitted frame for revision "+revision);
    const target=canvas();
    const scene=target.drawingObservation;
    const {sequence,image,shapes}=target.revisionFrame;
    const positions={};
    if (plan.drawingSample==="symbols") {
      for (const [name,coordinates] of shapes) {
        if (!scene.meshes.some(item=>item.name===name)) continue;
        const bytes=new Uint8Array(coordinates.buffer,coordinates.byteOffset,coordinates.byteLength);
        let data="";
        for (let i=0;i<bytes.length;i+=8192) data+=String.fromCharCode(...bytes.subarray(i,i+8192));
        positions[name]=btoa(data);
      }
    }
    const legend=elements(".view-legend").map(text);
    const colour=elements(".drawing-key strong").map(text);
    return {scene,sequence,image,positions,legend,colour,view:await request("read_model"),history:await request("read_history")};
  }
  window.observeRevision=true;
  await click("Front");
  if (plan.drawingSample==="spring") await click("Iso");
  report.before=await submitted(1);
  report.receipts=JSON.parse(await call("native_smoke_supplied"));
  report.after=await submitted(plan.drawingEdit==="extension" ? 3 : 2);
}

export async function revisions(work, stage, app, build, pids) {
  const {actionOf,judgeRead}=await import("../../../checks/real-window/run.mjs");
  const {createThrowawayHome}=await import("../../../checks/real-window/launch-env.mjs");
  const {judgedLaunch}=await import("../../../checks/real-window/judged-launch.mjs");
  const {newNonce}=await import("../../../checks/real-window/launch-outcome.mjs");
  const {productFailures,challenge}=await import("../../../checks/real-window/product.mjs");
  const {productDriver}=await import("../../../checks/real-window/session.mjs");
  const driver=productDriver(stage);
  writeFileSync(driver,driverForRevisions(readFileSync(driver,"utf8")));
  const solve={job:"Job",revision:"Model revision",progress:"Progress",outcome:"Outcome for "};
  for (const edit of ["symbols","length","load","stiffness","label","extension"]) {
    const steps=edit==="symbols" || edit==="extension" ? [{id:"start",read:"Revision",expect:"1"}] : [
      {id:"solve",click:"Solve",solve,read:"Preview",expect:"Current revision"},
      {id:"close",click:"Close panel",read:"Revision",expect:"1"},
      {id:"show",click:"Show results on model",read:"Drawing results",expect:"Current revision"},
    ];
    const plan={nonce:newNonce(),head:build.head,launch:pids.size+1,window:"product",discard:true,ending:"quit",
      drawingSample:edit==="symbols"?"symbols":"spring",drawingEdit:edit,steps:steps.map(actionOf)};
    const reportPath=join(work,"revision-"+edit+".json");
    const {report,pid,failures,stderr}=await judgedLaunch({app,...createThrowawayHome(stage),driver,plan,reportPath});
    assert.deepEqual(failures,[],edit+" "+failures.join(", ")+" "+stderr);
    assert.ok(Number.isSafeInteger(pid) && pid>0 && !pids.has(pid));
    pids.add(pid);
    assert.deepEqual(productFailures(plan,report,pid),[]);
    challenge(plan,report,pid);
    for (const [i,step] of steps.entries()) {
      const result=judgeRead(step,report.steps[i],pid,failures);
      assert.ok(result.passed && result.falsified==="failed",edit+" "+step.id+" "+result.reason);
    }
    console.log("Observed external edit",edit,report.before.view.revision,report.after.view.revision);
  }
}

import assert from "node:assert/strict";
import test from "node:test";
import {checkReport,checkTurn} from "./perf.mjs";
import {judgeFrames} from "./measure.mjs";
import {standIn} from "./stand-in.mjs";
import {rack} from "./rack.mjs";

const request = rack("HEAD");

async function measure(fault) {
  const {report,paints,repeats} = await standIn(request,fault);
  assert.equal(report.completed,true,report.error);
  assert.equal(report.displayEnd,"paint");
  assert.equal(paints,2);
  checkReport(report,request,10);
  return {report,repeats,drawn:checkTurn(report,null,false)};
}

test("the installed driver waits through a late job or late overlay, then two paints", async () => {
  const ordinary = (await measure()).report.time;
  const display = (await measure("display")).report.time;
  assert.equal(display.solved,ordinary.solved);
  assert.equal(display.elapsedMs-ordinary.elapsedMs,140);
  assert.equal((await measure("worker")).report.time.elapsedMs-ordinary.elapsedMs,140);
  for (const fault of ["grid","labels","resize only","replaced","stale table","missing","old drawing"]) {
    const {report} = await standIn(request,fault);
    assert.equal(report.completed,false,fault);
    assert.match(report.error,/drawing|Grid and Labels|both result displays|submission callback/);
  }
  assert.deepEqual((await measure()).report.time,ordinary);
});

test("all three case observations survive a failed first case or unavailable job", async () => {
  for (const [fault,states] of [
    ["case",["not converged","converged","converged"]],
    ["failed",Array(3).fill("not observed")],
  ]) {
    const {report} = await standIn(request,fault);
    assert.equal(report.completed,false);
    assert.deepEqual(report.cases.map(c=>c.id),request.cases.map(c=>c.id));
    assert.deepEqual(report.cases.map(c=>c.outcome),states);
    if (fault === "failed") assert.equal(report.jobFailure,"failed");
  }
});

test("the driver's turn counts actual submissions, including each slow unchanged redraw", async () => {
  for (const fault of ["late turn","stall","unchanged"]) {
    const {report,drawn,repeats} = await measure(fault);
    assert.equal(drawn.verdict,"not met");
    assert.equal(drawn.count,120);
    assert.equal(drawn.elapsed,drawn.intervals.reduce((sum,ms)=>sum+ms,0));
    if (fault === "unchanged") {
      const frames = report.turn.frames.slice(0,112);
      const trial = judgeFrames(frames);
      assert.equal(trial.within,101);
      assert.equal(trial.count,111);
      assert.equal(trial.verdict,"not met");
      for (let i=101;i<=110;i++) {
        assert.equal(trial.intervals[i-1],70);
        assert.deepEqual(frames[i].view,frames[i-1].view);
      }
      assert.notDeepEqual(frames[111].view,frames[110].view);
    } else {
      assert.equal(repeats,fault === "stall" ? 36 : 0);
      assert.equal(drawn.within,108);
      assert.equal(drawn.intervals.filter(ms=>ms === (fault === "stall" ? 64 : 66)).length,12);
    }
    const restored = await measure();
    assert.equal(restored.drawn.within,120);
  }
});

test("a fresh job needs a selected rack case matching the exact colour heading through paint", async () => {
  for (const fault of ["no selected case","wrong case","partial case","foreign case","case collision","lost case"]) {
    const {report} = await standIn(request, fault);
    assert.equal(report.outcome.report.job_id,"job");
    assert.equal(report.completed,false,fault);
    assert.match(report.error,/both result displays|during paint/,fault);
  }
  for (const [fault, error] of [
    ["old progress", /publish all results/], ["old job", /Stale solve/],
    ["changed while turning", /Lost drawing during turn/],
  ]) {
    const {report} = await standIn(request, fault);
    assert.equal(report.completed,false,fault);
    assert.match(report.error,error);
  }
  const {report} = await measure();
  const {basis, key} = report.display;
  const check = damage => checkReport({...report,display:{...report.display,...damage}}, request, 10);
  for (const {id} of request.cases) {
    const value = "load_case:" + id;
    check({basis:value, key:key.replace(basis,value)});
  }
  for (const damage of [
    {basis:""}, {basis:basis.slice(0,-1)}, {basis:"load_case:" + request.cases[1].id},
    {basis:"load_case:other", key:key.replace(basis,"load_case:other")},
    {key:key+"-extra"}, {key:"other " + key}, {key:"Another quantity · " + basis},
    {key:key.replace(basis,"Model input") + "\n" + basis}, {colour:"global_nodal_displacement_x"},
  ]) assert.throws(() => check(damage), /Missing measured displays/);
  for (const corrupt of [r=>{r.cases.pop();},r=>{r.display.job="older";},r=>{r.outcome.current=false;},
    r=>{r.history.states=[];}]) {
    const bad = structuredClone(report);
    corrupt(bad);
    assert.throws(()=>checkReport(bad,request,10));
  }
});

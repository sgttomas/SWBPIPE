import {pullRequest} from "./regression.mjs";
import test from "node:test";
import assert from "node:assert/strict";
import {distribution} from "./measure.mjs";
import {calibration,compact,failedReport,report,submission,verify} from "./evidence.mjs";

const base="a".repeat(40), head="b".repeat(40), rack="c".repeat(64);
const machine={model:"MacBook Pro",identifier:"Example",chip:"Test",bytes:1024,os:"27",osBuild:"Example"};
const samples=[1,5,3,4,2].map((n,i)=>({elapsedMs:200+n,peakBytes:300+n,peakWithServicesBytes:400+n,pid:i}));
const reading=(mode,data=samples)=>({mode,instrument:"product/checks/performance/perf.mjs",
  machine,head:mode==="calibrate" ? base : head,sha256:"d".repeat(64),rack:{sha256:rack},
  samples:data,distribution:distribution(data)});
const saved=compact(reading("calibrate"));
const run=reading("regress");
const text=report(run,saved);

test("the pull request record retains each sample and both limits without process identifiers",()=>{
  const posted=verify("Description\n"+text.replaceAll("\n","\r\n")+"\nNotes",head,rack,saved);
  assert.deepEqual(posted.time,{median:203,spread:4,limit:207});
  assert.deepEqual(posted.memory,{median:303,spread:4,limit:307});
  assert.deepEqual(posted.samples.map(x=>x.elapsedMs),[201,205,203,204,202]);
  assert.ok(!text.includes("pid"));
  assert.equal(calibration(saved).distribution.memory.limit,307);
  assert.equal(verify(text.replaceAll(head,base)+"\n"+text,head,rack,saved).head,head);
});

test("an old, failed, changed, ambiguous or incomplete measurement cannot stand in for the head",()=>{
  for (const body of ["",text+"\n"+text,text.replaceAll(head,base),text.replace("Example","Another"),
    text.replace('"osBuild":"Example"','"osBuild":"Other"'),text.replaceAll(rack,"e".repeat(64)),
    text.replace('"calibration":"'+base,'"calibration":"'+head),text.replace('"median":203','"median":200'),
    text.replace('"elapsedMs":201','"elapsedMs":1000,"elapsedMs":201'),
    text.replace('"peakWithServicesBytes":401','"peakWithServicesBytes":1'),
    text.replace('"elapsedMs":201','"elapsedMs":0'),text.replace('"mode":"regress"','"mode":"calibrate"')]) {
    assert.throws(()=>verify(body,head,rack,saved));
  }
  assert.throws(()=>submission({...run,failure:"no outcome"},saved));
  assert.throws(()=>submission(reading("regress",[...samples,...samples.slice(0,2)]),saved));
  assert.throws(()=>calibration({...saved,memory:{...saved.memory,limit:500}}));
  assert.throws(()=>compact({...run,distribution:{}}));
});

test("a measured regression fails even if the printed medians say it passed",()=>{
  for (const field of ["elapsedMs","peakBytes"]) {
    const slower=delta=>reading("regress",samples.map(s=>({...s,[field]:s[field]+delta})));
    assert.doesNotThrow(()=>verify(report(slower(4),saved),head,rack,saved));
    const bad={...compact(slower(5)),calibration:base};
    const forged=text.replace(JSON.stringify(submission(run,saved)),JSON.stringify(bad));
    assert.throws(()=>verify(forged,head,rack,saved),/Rack regression/);
    assert.doesNotThrow(()=>verify(text,head,rack,saved));
  }
});

test("busy launches are reported and can never excuse a regression",()=>{
  const busy=samples.map(s=>({...s,elapsedMs:s.elapsedMs+6,hostBusyPercent:99}));
  const delayed=reading("regress",busy);
  assert.throws(()=>report(delayed,saved),/Regression|regression/);
  const failure=failedReport({...delayed,failure:"time"},saved);
  assert.equal(failure.split("99%").length,6);
  assert.ok(failure.includes("209 ms"));
  assert.throws(()=>verify(failure,head,rack,saved),/failed/);
  for (const both of [failure+"\n"+text, text+"\n"+failure]) {
    assert.throws(()=>verify(both,head,rack,saved),/failed/);
  }
  assert.equal(verify(failure.replaceAll(head,base)+"\n"+text,head,rack,saved).head,head);
  assert.throws(()=>compact(reading("regress",samples.map(s=>({...s,hostBusyPercent:-1})))),/usage/);
});

test("hosted verification reads the live pull request only for the event head",async()=>{
  const event={repository:{full_name:"sgttomas/SWBPIPE"},number:57,pull_request:{head:{sha:head},body:"old record"}};
  const response={number:57,head:{sha:head},body:text};
  const read=async url=>{
    assert.equal(url,"https://api.github.com/repos/sgttomas/SWBPIPE/pulls/57");
    return {ok:true,json:async()=>response};
  };
  assert.equal(await pullRequest(event,head,read),text);
  await assert.rejects(pullRequest(event,base,read),/checkout/);
  await assert.rejects(pullRequest({...event,number:"57"},head,read),/checkout/);
  await assert.rejects(pullRequest(event,head,async()=>({ok:false,status:500})),/HTTP 500/);
  response.head.sha=base;
  await assert.rejects(pullRequest(event,head,read),/moved/);
});

test("the queue uses the source PR for storage but requires the merge group's own measurements",async()=>{
  const queued={repository:{full_name:"sgttomas/SWBPIPE"},
    merge_group:{head_sha:head,head_ref:"refs/heads/gh-readonly-queue/main/pr-57-"+base}};
  const read=async url=>{
    assert.equal(url,"https://api.github.com/repos/sgttomas/SWBPIPE/pulls/57");
    return {ok:true,json:async()=>({number:57,head:{sha:base},body:text})};
  };
  const body=await pullRequest(queued,head,read);
  assert.equal(verify(body,head,rack,saved).head,head);
  assert.throws(()=>verify(body.replaceAll(head,base),head,rack,saved));
  await assert.rejects(pullRequest(queued,base,read),/checkout/);
  queued.merge_group.head_ref="refs/heads/not-the-queue/pr-57-"+base;
  await assert.rejects(pullRequest(queued,head,read),/checkout/);
});

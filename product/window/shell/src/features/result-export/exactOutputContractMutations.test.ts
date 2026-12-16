import assert from "node:assert/strict";
import { test } from "node:test";
import { page,row,client,job,firstView,identity } from "../results/test/page.js";
import { prepareTable } from "./resultExportAdapter.js";

test("a wrong binding, truncation, a stale viewport or a false total refuses the response", async () => {
  for (const change of [
    {identity:{...identity,solve:"another"}},{identity:{...identity,revision:3}},
    {identity:{...identity,state:"  "}},{current:1},{selection:0},{selection:0.25},{selection:-1},
  ]) {
    const {session}=await client(()=>({...page(),...change}));
    await assert.rejects(prepareTable(session,job,firstView()), /belongs to another solve or selection/);
  }
  for (const change of [
    {offset:1},{total:-1,rows:[]},{total:0.5},{total:2},{total:1,rows:[]},{total:0,rows:[row()]},
    {total:20,rows:Array.from({length:9},(_,i)=>row(i))},
  ]) {
    const {session}=await client(()=>({...page(),...change}));
    await assert.rejects(prepareTable(session,job,firstView()), /result page is incomplete/);
  }
  const {session}=await client(()=>page({total:0,rows:[],current:false}));
  assert.equal((await prepareTable(session,job,firstView())).total,0);
});

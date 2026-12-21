import { test } from "node:test";
import assert from "node:assert/strict";
import { changeOffset, planOffset } from "./offset.js";
import type { Sheet } from "./runSheetModel.js";
import { model, trial } from "./test/trial.js";

const points = [
  {id:"a", metres:[10, 20, 30]},
  {id:"b", metres:[14, 23, 32]},
  {id:"c", metres:[14, 22, 40]},
];
const leg = {id:"leg",kind:"pipe",nodes:{from_node:"a",to_node:"b"}};
const next = {id:"next",kind:"pipe",nodes:{from_node:"b",to_node:"c"}};

function make(geometry: Partial<Sheet["geometry"]> = {}) {
  const sheet = {...model(),geometry:{revision:1, points, connections:[leg,next], ...geometry}};
  const app = trial(sheet);
  app.offered.set("edit",{operation:{action:"modify", records:{node:["x","z","y"]}}});
  return {sheet, ...app};
}

test("offset editing follows the ports of a fitting but ignores unrelated references and disconnected rows", () => {
  const connections: Sheet["geometry"]["connections"] = [
    {id:"other",kind:"pipe",nodes:{from_node:"different",to_node:"neighbour"}},
    {id:"unrelated",kind:"note",nodes:{first:"b",last:"a"}},
    {id:"junction",kind:"tee",nodes:{from_node:"c",to_node:"d",branch_node:"f"}},
    next, leg,
  ];
  const {sheet} = make({connections});
  const plan = planOffset(sheet,"leg");
  assert.equal(plan.id,"leg");
  assert.equal(plan.start,"a");
  assert.equal(plan.end,"b");
  assert.deepEqual(plan.current,{x:4,y:3,z:2});
  assert.deepEqual(plan.moving,new Set(["b","c","d","f"]));
});

test("unknown endpoints, incomplete coordinates and loops cannot select the wrong side", () => {
  const plan = (geometry: Partial<Sheet["geometry"]>) => planOffset(make(geometry).sheet,"leg");
  assert.throws(()=>plan({connections:[]}),{message:"Missing connections for leg."});
  const incomplete: Record<string,string>[] = [{from_node:"a"},{to_node:"b"}];
  for (const nodes of incomplete) {
    assert.throws(()=>plan({connections:[{...leg,nodes}]}),{message:"Complete both ends of leg before changing its offset."});
  }
  assert.throws(()=>plan({points:points.slice(1)}),{message:"Unknown node a."});
  assert.throws(()=>plan({points:[points[0],{id:"b",metres:[null,1,0]}]}),{message:"Complete all coordinates of b."});
  const back={id:"return",kind:"pipe",nodes:{from_node:"c",to_node:"a"}};
  assert.throws(()=>plan({connections:[next,back,leg]}),
    {message:"This pipe is in a loop. Its end cannot move independently of its start."});
});

test("a new offset is absolute from the start, with one displacement for the entire moving side", async()=>{
  const {host,calls,sheet,offered}=make();
  offered.set("other",{operation:{action:"modify",records:{pipe:["x","y","z"]}}});
  offered.set("incomplete",{operation:{action:"modify"}});
  offered.set("labels",{operation:{action:"enter",records:{node:["x","y","z"]}}});
  const plan=planOffset(sheet,"leg");
  await changeOffset(host,sheet,plan,{dx:" -2 ",dy:"3",dz:"0",dunit:"m"});
  assert.deepEqual(JSON.parse(calls[0].source),{items:["x","y","z"].map((id,i)=>({
    id,value:[-2,3,0][i],dimension_id:"length",from_unit:"m",to_unit:"m",
  }))});
  assert.deepEqual(JSON.parse(calls[1].source).changes,["b","c"].map(id=>({
    id,operation:"edit",arguments:{target:id,record:"node",values:{x:{value:8,unit:"m"},z:{value:id==="b"?30:38,unit:"m"}}},
  })));
  assert.deepEqual(plan.current,{x:4,y:3,z:2});
});

test("a missing or unrepresentable downstream coordinate stops the whole operation before dispatch",async()=>{
  for (const moved of [[],[{id:"c",metres:[1,null,3]}],[{id:"c",metres:[1e30,0,0]}]]) {
    const {sheet,host,calls}=make({points:[points[0],points[1],...moved]});
    const pending=changeOffset(host,sheet,planOffset(sheet,"leg"),{dx:"7",dunit:"m"});
    await assert.rejects(pending, /Unknown node c\.|Complete all coordinates of c\.|The new coordinate of c is outside the numeric range\./);
    assert.deepEqual(calls.map(item=>item.name),["convert_quantities"]);
  }
  const {sheet,host,calls}=make({points:[{id:"a",metres:[1e308,0,0]},points[1],points[2]]});
  await assert.rejects(changeOffset(host,sheet,planOffset(sheet,"leg"),{dx:"1e308",dunit:"m"}),
    {message:"The new coordinate of b is outside the numeric range."});
  assert.equal(calls.length,1);
});

test("a rounded translation cannot erase a downstream span or an entered component",async()=>{
  const cases = [
    {x:[0,1,2], offset:"1e20", message:"This offset would lose coordinate precision at c."},
    {x:[10,14,15], offset:"1e-30", message:"The new offset is below coordinate precision at a."},
  ];
  for (const {x,offset,message} of cases) {
    const locations=points.map(({id,metres},i)=>({id,metres:[x[i],metres[1],metres[2]]}));
    const {sheet,host,calls}=make({points:locations});
    await assert.rejects(changeOffset(host,sheet,planOffset(sheet,"leg"),{dx:offset,dunit:"m"}),{message});
    assert.equal(calls.length,1);
  }
});

test("only the supplied axes enter native conversion and only their answers are accepted",async()=>{
  const {sheet,host,calls,services}=make();
  const plan=planOffset(sheet,"leg");
  const change=()=>changeOffset(host,sheet,plan,{dz:"-30",dy:"  ",dunit:"mm"});
  services.set("convert_quantities",()=>({items:[]}));
  await assert.rejects(change,{message:"Expected one converted length per requested axis."});
  assert.deepEqual(JSON.parse(calls[0].source),{items:[
    {id:"z",value:-30,from_unit:"mm",to_unit:"m",dimension_id:"length"},
  ]});
  services.set("convert_quantities",()=>({items:[{id:"x",value:4,status:"converted",unit:"m"}]}));
  await assert.rejects(change,{message:"Cannot express z in metres."});
  assert.equal(calls.some(call=>call.name==="apply_changes"),false);
});

test("coincident coordinates stay aligned when moving back from a distant origin",async()=>{
  const locations=points.map(({id,metres},i)=>({id,metres:[i===0?0:1e20,metres[1],metres[2]]}));
  const {sheet,host,calls}=make({points:locations});
  await changeOffset(host,sheet,planOffset(sheet,"leg"),{dx:"1",dunit:"m"});
  assert.deepEqual(JSON.parse(calls[1].source).changes.map((c: {arguments:{values:{x:{value:number}}}}) =>
    c.arguments.values.x.value),[1,1]);
});

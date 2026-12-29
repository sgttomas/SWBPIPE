import "../../test/dom.js";
import assert from "node:assert/strict";
import {afterEach,test} from "node:test";
import {act,cleanup,fireEvent,render,screen} from "@testing-library/react";
import {catalogue} from "../entry/catalogue.js";
import {CommitContext} from "../entry/controls.js";
import {ExpansionDetails} from "../entry/ExpansionDetails.js";
import {encode} from "../entry/encoding.js";
import {pipe,props,row} from "../geometry-tools/trial.js";
import {trial,view} from "../../test/session.js";
import {Repeat} from "./RepeatPatternPanel.js";
import {blank,patternEdit,repeat} from "./pattern.js";

afterEach(cleanup);
const records=[row("node","a"),row("node","b"),row("node","c"),
  row("reducer","ab",{from_node:"a",to_node:"b"}),pipe("bc","b","c")];
const pick=(label:string,value:string)=>fireEvent.change(screen.getByLabelText(label),{target:{value}});
const click=(name:string)=>act(async()=>{fireEvent.click(screen.getByRole("button",{name}));});
const vector=(prefix:string,values:string[])=>values.forEach((v,i)=>pick(prefix+" "+"XYZ"[i],v));
const operation=patternEdit(["ab"],{mode:"apart"},[]).operation;

test("a selected reducer and pipe use only the two free ends and exact transforms from the original",async()=>{
  const {session,calls}=await trial(Object.fromEntries(catalogue),()=>{throw Error("end at native request");});
  render(<CommitContext.Provider value={{session,revision:1}}>
    <Repeat {...props(records)} offered={session.offered}/>
  </CommitContext.Provider>);
  pick("Add pattern member","bc");
  pick("Add pattern member","ab");
  pick("Placement","joined");
  const options=(screen.getByLabelText("Pattern start") as HTMLSelectElement).options;
  assert.deepEqual([...options].map(o=>o.value),["","a","c"]);
  pick("Pattern start","c");
  pick("Pattern end","a");
  assert.equal(screen.queryByLabelText("Copy 1 new ID for c"),null);
  const digits="3.50000000000000000000001";
  pick("Copy 1 transform","rotate");
  vector("Copy 1 Origin",[digits,"0","0"]);
  vector("Copy 1 Axis",["0","0","1"]);
  pick("Copy 1 length unit","m");
  pick("Copy 1 angle","180");
  pick("Copy 1 angle unit","deg");
  await click("Add copy");
  pick("Copy 2 transform","mirror");
  vector("Copy 2 Origin",["0","2","0"]);
  vector("Copy 2 Normal",["0","1","0"]);
  pick("Copy 2 length unit","ft");
  for (const n of [1,2]) for (const id of ["a","b","ab","bc"])pick("Copy "+n+" new ID for "+id,id+n);
  await click("Repeat pattern");
  const call=calls.at(-1)!;
  assert.equal(call.name,"check_changes");
  assert.ok(call.source.includes(digits));
  const run=JSON.parse(call.source).arguments.changes[0].arguments.run;
  assert.deepEqual(run,{range:["bc","ab"],placement:{mode:"joined",start:"c",end:"a"},copies:[
    {identities:{a:"a1",b:"b1",ab:"ab1",bc:"bc1"},
      transform:{kind:"rotate",origin:{x:3.5,y:0,z:0,unit:"m"},axis:{x:0,y:0,z:1},angle:{value:180,unit:"deg"}}},
    {identities:{a:"a2",b:"b2",ab:"ab2",bc:"bc2"},
      transform:{kind:"mirror",origin:{x:0,y:2,z:0,unit:"ft"},normal:{x:0,y:1,z:0}}},
  ]});
  pick("Placement","apart");
  assert.ok(screen.getByLabelText("Copy 1 new ID for c"));
  await click("Repeat pattern");
  assert.equal(calls.at(-1),call);
  assert.match(screen.getByRole("alert").textContent!,/Copied node c ID/);
  await click("Remove Copy 1");
  assert.equal((screen.getByLabelText("Copy 1 transform") as HTMLSelectElement).value,"mirror");
  session.close();
});

test("reject missing transforms, empty lists and a join to an interior node",()=>{
  const range=["ab","bc"];
  assert.throws(()=>repeat(records,range,"joined","b","c",[blank()]),/ends/);
  assert.throws(()=>repeat(records,range,"joined","a","a",[blank()]),/ends/);
  assert.throws(()=>repeat(records,range,"apart","","",[]),/copy/);
  assert.throws(()=>repeat(records,range,"apart","","",[blank()]),/transform/);
  const copy={...blank(),inputs:{action:"mirror","Origin X":"0","Origin Y":"0","Origin Z":"0",unit:"m",
    "Normal X":"0","Normal Y":"0","Normal Z":"0"}};
  assert.throws(()=>encode(repeat(records,range,"apart","","",[copy])),/nonzero/);
});

test("no submission when the operation or preview is unavailable",()=>{
  for (const key of [operation,"check_changes","apply_changes"]) {
    const offered=new Map(catalogue);
    offered.delete(key);
    render(<Repeat {...props(records)} offered={offered}/>);
    assert.ok(screen.getByText(/unavailable/));
    assert.equal(screen.queryByRole("button",{name:"Repeat pattern"}),null);
    cleanup();
  }
});

test("only repeated omission pairs need the load case in their accessible names",()=>{
  const omitted=(retained:string,loadCase:string)=>({
    kind:"omitted" as const,record:"pull-a",retained,
    omitted_values:{case:loadCase,force_y:{value:-150,unit:"N"}},
    retained_values:{case:loadCase,force_y:{value:-300,unit:"N"}},
  });
  render(<ExpansionDetails edit={{operations:[],selection:[
    omitted("pull-b","Cold"),omitted("bc:pull-b","Cold"),omitted("pull-b","Hot"),
  ]}}/>);
  const captions=["At the join · pull-a → pull-b · Case Cold","At the join · pull-a → bc:pull-b",
    "At the join · pull-a → pull-b · Case Hot"];
  assert.deepEqual(screen.getAllByRole("table").map(t=>t.querySelector("caption")?.textContent),captions);
  for(const [i,name] of captions.entries()){
    const table=screen.getByRole("table",{name});
    const body=screen.getByLabelText(name);
    assert.equal(body,table.querySelector("tbody"));
    const loadCase=i===2?"Hot":"Cold";
    assert.deepEqual([...body.querySelectorAll("td")].map(td=>td.textContent),
      ["Case"+loadCase+"Force Y-150 N","Case"+loadCase+"Force Y-300 N"]);
  }
});

test("each join names both sides of its comparison and a stale preview cannot apply",async()=>{
  const omitted=(retained:string,force:number)=>({kind:"omitted",record:"incoming",retained,
    omitted_values:{force_y:{value:-150,unit:"N"}},retained_values:{force_y:{value:force,unit:"N"}}});
  const {session,calls,emit}=await trial(Object.fromEntries(catalogue),()=>({model:1,changes:[{
    id:"entry-0",operation,target:"ab",records:[{after:{record:row("node","d")}}],
    expansion:{operations:[0,1].map(n=>({id:"copy-"+n,operation:"place",target:"ab"})),
      selection:[{kind:"record",record:"ab"},omitted("first",-300),omitted("second",-400)]},
  }]}));
  render(<CommitContext.Provider value={{session,revision:1}}>
    <Repeat {...props(records)} offered={session.offered}/>
  </CommitContext.Provider>);
  pick("Add pattern member","ab");
  pick("Placement","joined");
  pick("Pattern start","a");
  pick("Pattern end","b");
  for(const n of [1,2]){
    if(n===2)await click("Add copy");
    const prefix="Copy "+n+" ";
    pick(prefix+"transform","translate");
    vector(prefix+"Shift",[String(n*2),"0","0"]);
    pick(prefix+"length unit","m");
    pick(prefix+"new ID for b","node"+n);
    pick(prefix+"new ID for ab","part"+n);
  }
  await click("Repeat pattern");
  for (const [id,f] of [["first",-300],["second",-400]]) {
    const cells=screen.getByLabelText("At the join · incoming → "+id).querySelectorAll("td");
    assert.deepEqual([...cells].map(c=>c.textContent),["Force Y-150 N","Force Y"+f+" N"]);
  }
  pick("Copy 2 Shift X","6");
  assert.equal(screen.queryByText("Commit Repeat pattern"),null);
  await click("Repeat pattern");
  emit({event:"view",view:view(2)});
  await click("Commit Repeat pattern");
  assert.equal(calls.filter(c=>c.name==="check_changes").length,2);
  assert.ok(!calls.some(c=>c.name==="apply_changes"));
  session.close();
});

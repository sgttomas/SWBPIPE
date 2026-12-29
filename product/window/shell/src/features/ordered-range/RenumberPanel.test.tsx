import "../../test/dom.js";
import {afterEach,test} from "node:test";
import assert from "node:assert/strict";
import {act,cleanup,fireEvent,render,screen} from "@testing-library/react";
import {catalogue} from "../entry/catalogue.js";
import {CommitContext} from "../entry/controls.js";
import {pipe,props,row} from "../geometry-tools/trial.js";
import {trial,view} from "../../test/session.js";
import {Renumber} from "./RenumberPanel.js";
import {keptRanges,nodeRanges} from "./orderedRange.js";

afterEach(cleanup);
const offered=Object.fromEntries(catalogue);
const records=[
  row("node","C",{number:"40"}),row("node","A",{number:"20"}),
  row("node","D",{number:"30"}),row("node","B",{number:"10"}),
  pipe("BC","B","C"),pipe("AB","A","B"),pipe("BD","B","D"),
  row("line","supply",{elements:["AB","BC"]}),
];
const pick=(name:string,value:string)=>fireEvent.change(screen.getByLabelText(name),{target:{value}});
const click=async(name:string)=>act(async()=>{fireEvent.click(screen.getByRole("button",{name}));});
const order=()=>screen.getByLabelText("Numbering order").textContent;
const edit={id:"entry-0",operation:"renumber_nodes",arguments:{target:"A",run:{range:["A","B","C"],first:"10",step:"10"}}};
function renamed(target:string,index:number) {
  return {id:"entry-0-"+index,operation:"rename_node",arguments:{target,values:{number:String(10+10*index)}}};
}
const answer={model:1,changes:[{id:edit.id,operation:edit.operation,target:"A",records:[{after:{record:records[1]}}],
  expansion:{operations:["A","B","C"].map((target,i)=>({...renamed(target,i),target})),
    selection:[{kind:"shared_number",number:"30",nodes:["C","D"]}]}}]};

async function start(perform:()=>unknown=()=>answer) {
  const state=await trial(offered,perform);
  const {session}=state;
  const tree=(id:string)=>{
    const selected={kind:"node",id};
    return <CommitContext.Provider value={{session,revision:1,selected}}>
      <Renumber {...props(records)} selected={selected} offered={session.offered}/>
    </CommitContext.Provider>;
  };
  const mounted=render(tree("A"));
  return {...state,select:(id:string)=>mounted.rerender(tree(id))};
}

test("choose a branch explicitly and submit the installed operation once in traversal order", async()=>{
  const {session,calls}=await start();
  await click("Add nodes from selection");
  pick("Continue run from A","B");
  assert.equal(order(),"A → B");
  assert.ok(screen.getByRole("option",{name:"D via BD"}));
  pick("Continue run from B","C");
  pick("First number","10");
  pick("Number step","10");
  const n=calls.length;
  await click("Renumber nodes");
  assert.deepEqual(calls.slice(n).map(c=>c.name),["check_changes"]);
  assert.deepEqual(JSON.parse(calls[n].source).arguments.changes,[edit]);
  assert.deepEqual([...screen.getByLabelText("Resolved operations").children].map(x=>x.textContent),
    ["Rename node · A","Rename node · B","Rename node · C"]);
  assert.equal(screen.getByLabelText("Shared node numbers").textContent,"Shared number · 30 · C, D");
  assert.equal(screen.getByLabelText("Node A").textContent,"20");
  await click("Commit Renumber nodes");
  assert.deepEqual(calls.slice(n).map(c=>c.name),["check_changes","apply_changes"]);
  assert.deepEqual(JSON.parse(calls[n+1].source).arguments.changes,[edit]);
  session.close();
});

test("line order, explicit moves and selection changes invalidate preview without rounding text",async()=>{
  let range=["C","A","D"];
  const {session,calls,select}=await start(()=>({model:1,changes:[{
    ...answer.changes[0],target:range[0],
    expansion:{selection:range.map(record=>({kind:"record",record})),
      operations:range.map((target,i)=>({...renamed(target,i),target}))},
  }]}));
  pick("Add line","supply");
  assert.equal(order(),"A → B → C");
  await click("Reverse order");
  await click("Move A earlier");
  await click("Remove B");
  pick("Add node","D");
  assert.equal(order(),"C → A → D");
  pick("First number","+009007199254740993");
  pick("Number step","-1");
  await click("Renumber nodes");
  const argument=JSON.parse(calls.at(-1)!.source).arguments.changes[0].arguments;
  assert.deepEqual(argument,{target:"C",run:{range:["C","A","D"],first:"+009007199254740993",step:"-1"}});
  screen.getByText("Commit Renumber nodes");
  select("D");
  assert.equal(screen.queryByText("Commit Renumber nodes"),null);
  await click("Renumber nodes");
  screen.getByText("Commit Renumber nodes");
  await click("Move C later");
  range=["A","C","D"];
  assert.equal(screen.queryByText("Commit Renumber nodes"),null);
  await click("Renumber nodes");
  screen.getByText("Commit Renumber nodes");
  pick("Number step","0");
  assert.equal(screen.queryByText("Commit Renumber nodes"),null);
  await click("Clear range");
  await click("Renumber nodes");
  assert.match(screen.getByRole("alert").textContent!,/at least one node/);
  assert.equal(calls.filter(c=>c.name==="apply_changes").length,0);
  assert.equal(calls.filter(c=>c.name==="check_changes").length,3);
  session.close();
});

test("a stale model or selection switch cannot commit a late answer",async()=>{
  for(const change of ["selection","revision"]){
    let release!:(value:unknown)=>void;
    const pending=new Promise(resolve=>{release=resolve;});
    const {session,emit,select,calls}=await start(()=>pending);
    pick("Add node","A");
    pick("First number","10");
    pick("Number step","0");
    await click("Renumber nodes");
    assert.equal(calls.at(-1)?.name,"check_changes");
    if(change==="selection") select("B");
    else emit({event:"view",view:view(2)});
    await act(async()=>{release(answer);await pending;});
    assert.equal(screen.queryByText("Commit Renumber nodes"),null);
    assert.ok(!calls.some(c=>c.name==="apply_changes"));
    session.close();
    cleanup();
  }
});

test("only entered endpoints and exact kept text enter the editable list",()=>{
  const marked=(id:string,value:string)=>({...row("support",id,{node:id[0]}),kept:[{
    key:"service",id:"attribute",file:"sample",kind:"free_text",source_record:id,bytes:[...new TextEncoder().encode(value)],
  }]});
  const rows=[...records,marked("A1","07 A"),marked("A2","07 A"),marked("B1","07 A "),marked("C1","07 a"),marked("D1","7 A"),
    row("expansion_joint","joint",{replaces_span:"BC"}),row("tee","tee",{from_node:"A",run_node:"B",branch_node:"D"})];
  const groups=keptRanges(rows),model=nodeRanges(rows);
  assert.equal(groups.size,4);
  assert.deepEqual([...groups.get('"service" = "07 A"')!],["A1","A2"]);
  assert.deepEqual(model.attached("A1"),["A"]);
  assert.deepEqual(model.attached("tee"),["A","B","D"]);
  assert.deepEqual(model.attached("joint"),["B","C"]);
  assert.deepEqual(model.attached("supply"),["A","B","C"]);
});

test("the panel cannot fall back to an unguarded call if the expansion is absent",()=>{
  render(<Renumber {...props(records)} offered={new Map()}/>);
  assert.equal(screen.queryByRole("button",{name:"Renumber nodes"}),null);
  assert.ok(screen.getByText(/unavailable/));
});

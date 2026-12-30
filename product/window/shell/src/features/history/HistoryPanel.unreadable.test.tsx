import { assert, example, screen, press, read } from "../model-file/test/window.js";
import { cleanup } from "@testing-library/react";
import { mount, original, states, result } from "./fixture.js";
import { historyRows } from "./useModelStateHistory.js";

example("an unreadable history is never an empty history and can be retried",async()=>{
  let failed=true;
  await mount(()=>{if(failed)throw Error("It has 1 of its 2 solve records.");return {revision:1,states:[]};});
  assert.match((await screen.findByRole("alert")).textContent!,/1 of its 2/);
  assert.equal(screen.queryByText(/No states recorded/),null);
  failed=false;
  press("Try again");
  assert.equal(await read("Project history"),"0 model states");
  screen.getByText(/No states recorded/);
});

example("reject stale, partial, repeated and misplaced records instead of guessing their provenance",async()=>{
  const state=states[0];
  for(const reply of [null,{}, {revision:2,states}, ...[
    [state,state],[{...state,label:null}],[{...state,saves:null}],[{...state,solves:null}],
    ...[null,{...original,state:"other"},{...original,cases:[{}]},{...original,rows:-1},
      {...original,revision:0},{...original,solver:"unknown"},original].map(run=>[{...state,solves:[original,run]}]),
  ].map(states=>({revision:1,states}))]) assert.throws(()=>historyRows(reply,1));
});

example("a substituted solve, current flag, wrong page or missing position gives no reading",async()=>{
  for (const bad of [{identity:{...original,solve:"other"}},{identity:{...original,revision:2}},
    {identity:{...original,state:"model-1"}},{project_revision:2},{current:true},{rows:[]},{total:11},
    {columns:[]},{offset:8},{places:{}}, {places:{fixed:{id:"a",metres:[1,2]}}}]) {
    await mount(undefined,args=>({...result(args),...bad}));
    await read("Project history");
    press("Inspect solve 1.1");
    await screen.findByRole("alert");
    assert.equal(screen.queryByLabelText("Recorded value"),null);
    cleanup();
  }
});

example("malformed solved evidence never turns into an anonymous reading",async()=>{
  const unnamed = {kind:"support",name:null};
  for(const bad of [
    {names:{fixed:null},places:{}}, {names:{fixed:false},places:{}}, {names:[],places:[]},
    {names:{fixed:{kind:"",name:null}},places:{}}, {names:{fixed:{kind:"  ",name:null}},places:{}},
    {names:true}, {names:"labels"}, {names:[]}, {places:true}, {places:"points"}, {places:[]},
    {names:{fixed:{...unnamed,number:4}}}, {places:{fixed:{id:" ",metres:[1,2,3]}}},
    {names:{fixed:unnamed},places:{}}, {names:{fixed:{kind:"node",name:null}},places:{}},
  ]) {
    await mount(undefined,args=>({...result(args),...bad}));
    await read("Project history");
    press("Inspect solve 1.1");
    await screen.findByRole("alert");
    assert.equal(screen.queryByLabelText("Recorded value"),null);
    cleanup();
  }
  for(const valid of [{names:{fixed:unnamed}}, {names:{},places:{}}]) {
    await mount(undefined,args=>({...result(args),...valid}));
    await read("Project history");
    press("Inspect solve 1.1");
    assert.equal(await read("Recorded value"),"-0.493647 mm");
    assert.equal(await read("Solved entity"),"fixed");
    cleanup();
  }
});

example("whitespace cannot hide the absence of a state or solve name", async()=>{
  const blank={name:"  ",notes:"",tags:[]};
  const state={...states[0],label:blank,solves:[{...original,label:blank}]};
  await mount(()=>({revision:1,states:[state]}));
  assert.equal(await read("State 1"),"Unnamed state");
  press("Inspect solve 1.1");
  assert.equal(await read("Recorded result"),"State 1 · Revision 1");
  assert.equal(await read("Solved state name"),"Unnamed state");
  assert.equal(await read("Recorded solve"),"Unnamed solve");
});

example("invalid saves, unknown case bases and warnings without messages are refused",async()=>{
  const state=states[0];
  for (const bad of [{...state,saves:[""]}, ...[
    {basis:"other",id:"weight",result:{end:"solved"}},
    {basis:"load_case",id:"weight",result:{end:"solved_with_warning",warnings:[]}},
    {basis:"load_case",id:"weight",result:{end:"solved_with_warning",warnings:["  "]}},
  ].map(item=>({...state,solves:[{...original,cases:[item]}]}))]) {
    assert.throws(()=>historyRows({revision:1,states:[bad]},1));
  }
});

example("a malformed column, amount, unit or sign invalidates the whole page",async()=>{
  for (const field of ["column","amount","unit","sign","node"]) {
    await mount(undefined,args=>{
      const page=result(args);
      const row=page.rows.at(-1)!;
      if (field==="column") page.columns[1]=["entity",""];
      if (field==="amount") row.cells[6]="unknown";
      if (field==="unit") row.cells[7]=" ";
      if (field==="sign") row.sign="";
      if (field==="node") page.names.fixed.kind="node";
      return page;
    });
    await read("Project history");
    press("Inspect solve 1.1");
    await screen.findByRole("alert");
    assert.equal(screen.queryByLabelText("Recorded value"),null);
    cleanup();
  }
});

example("only the native position is shown and a missing component stays unknown",async()=>{
  for (const shown of [undefined, [], ["1","2",null], ["1","2",3], ["1","2",""], ["1","2","NaN"]]) {
    await mount(undefined,args=>({...result(args),places:{fixed:{id:"a",metres:[1,2,3],shown_metres:shown}}}));
    await read("Project history");
    press("Inspect solve 1.1");
    await screen.findByRole("alert");
    assert.equal(screen.queryByLabelText("Solved position"),null);
    cleanup();
  }
  const point={id:"a",metres:[null,2.1336,0.2794],shown_metres:[null,"2.13360","0.279400"]};
  await mount(undefined,args=>({...result(args),places:{fixed:point}}));
  await read("Project history");
  press("Inspect solve 1.1");
  assert.equal(await read("Solved position"),"Node a · (unknown, 2.13360, 0.279400) m");
});

example("retry requests the same solve and keeps a revision-like name separate",async()=>{
  const label={...states[0].label,name:"North · Revision 9"};
  let first=true;
  const {sent}=await mount(()=>({revision:1,states:[{...states[0],label}]}),args=>{
    if(first){first=false;throw Error("Page unavailable");}
    return result(args);
  });
  await read("Project history");
  press("Inspect solve 1.1");
  await screen.findByRole("alert");
  assert.equal(await read("Recorded result"),"State 1 · Revision 1");
  assert.equal(await read("Solved state name"),label.name);
  press("Retry page");
  assert.equal(await read("Result ID"),"reading-0");
  assert.equal(screen.queryByRole("alert"),null);
  const pages=sent.filter(call=>call.name==="read_project_page");
  assert.equal(pages.length,2);
  assert.deepEqual(pages[0],pages[1]);
});

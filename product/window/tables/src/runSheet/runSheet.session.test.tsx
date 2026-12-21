import {example,model,node,pipe,trial,assert,press,ready,render,screen,cell,read,act,straight,row,fill,button,fireEvent} from "./test/actions.js";
import {renderHook} from "@testing-library/react";
import {RunSheet} from "./RunSheet.js";
import {useRunSheetStore} from "./runSheetStore.js";

example("an earlier response cannot replace the newly opened records, even when it arrives last",async()=>{
  const old=model([pipe("before","x","y")]);
  const current=model([node("u"),node("v"),pipe("after","u","v"),row("support","fixed",{node:"u",family:"anchor"})],2);
  const t=trial();
  let finish!:(value:unknown)=>void;
  t.services.set("read_model",()=>new Promise(ok=>{finish=ok;}));
  const root=render(<RunSheet {...t.props}/>);
  screen.getByText("Reading layout…");
  t.services.set("read_model",()=>current);
  root.rerender(<RunSheet {...t.props} revision={2}/>);
  await ready();
  await act(async()=>finish(old));
  assert.equal(read("Last element"),"after");
  assert.equal(read("Supports"),"1");
  screen.getByText("fixed · Anchor");
  assert.ok(screen.queryByText("before")===null);
});

example("a revision change during typing cannot retarget the draft",async()=>{
  const t=trial();
  const view=render(<RunSheet {...t.props}/>);
  await ready();
  press("Add row");straight();
  t.services.set("read_model",()=>model([],2));
  view.rerender(<RunSheet {...t.props} revision={2}/>);
  await screen.findByLabelText("Offset X");
  assert.equal(cell("End node ID").value,"b");
  press("Enter row");
  assert.match((await screen.findByRole("alert")).textContent!,/model changed/);
  assert.equal(t.calls.length,2);
  press("Cancel");
  await ready();
});

example("an unfinished row never mixes carried properties from two revisions",async()=>{
  const sheet=(revision:number,material:string)=>model([
    row("material",material),node("a"),node("b"),
    row("pipe","span",{from_node:"a",to_node:"b",material}),
  ],revision);
  const t=trial(sheet(1,"original"));
  const view=render(<RunSheet {...t.props}/>);
  await ready();
  press("Add row");
  fill("Offset X","-1e");
  t.services.set("read_model",()=>sheet(2,"replacement"));
  view.rerender(<RunSheet {...t.props} revision={2}/>);
  await screen.findByLabelText("Offset X");
  assert.equal(cell("Material").value,"original");
  assert.equal(cell("Offset X").value,"-1e");
  assert.match(screen.getByRole("alert").textContent!,/model changed/);
  assert.ok(cell("Offset X").matches(":disabled"));
  assert.ok(button("Enter row").disabled);
  press("Cancel");
  press("Add row");
  assert.equal(cell("Material").value,"replacement");
  assert.equal(cell("Offset X").value,"");
  assert.deepEqual(t.calls.map(c=>c.name),["read_model","read_model"]);
});

example("a pending read cannot offer or apply an edit and a stale error cannot replace the current state",async()=>{
  const t=trial();
  let fail!:(error:Error)=>void;
  t.services.set("read_model",()=>new Promise((_,reject)=>{fail=reject;}));
  const {result,rerender}=renderHook(({revision})=>useRunSheetStore(t.host,revision,t.props.onSelect),
    {initialProps:{revision:1}});
  await act(async()=>{
    result.current.begin(false);
    result.current.beginOffset("leg");
    await result.current.commit();
  });
  const unloaded=result.current;
  assert.equal(unloaded.draft,undefined);
  const late=fail;
  t.services.set("read_model",()=>model([],2));
  await act(async()=>rerender({revision:2}));
  assert.equal(result.current.sheet?.revision,2);
  await act(async()=>late(Error("Stale error")));
  assert.equal(result.current.loadingFailure,undefined);
  act(()=>result.current.begin(true));
  assert.deepEqual(result.current.draft?.proposed,{node:"",id:""});
  let release!:(value:unknown)=>void;
  t.services.set("read_model",()=>new Promise(resolve=>{release=resolve;}));
  act(()=>rerender({revision:3}));
  assert.equal(result.current.sheet,undefined);
  await act(async()=>result.current.commit());
  assert.equal(result.current.problem,undefined);
  assert.deepEqual(t.calls.map(c=>[c.name,c.revision]),[["read_model",1],["read_model",2],["read_model",3]]);
  await act(async()=>release(model([],3)));
  await act(async()=>result.current.commit());
  assert.equal(result.current.problem,"The model changed. Cancel this row and begin again.");
  assert.equal(t.calls.length,3);
});

example("Escape respects an open editor and a pending write, and a second edit works after the first",async()=>{
  const t=trial();
  render(<RunSheet {...t.props}/>);
  await ready();
  assert.equal(fireEvent.keyDown(button("Numbering"),{key:"Escape"}),true);
  press("Numbering");
  assert.equal(fireEvent.keyDown(cell("Numbering start"),{key:"Escape"}),false);
  assert.ok(screen.queryByLabelText("Numbering start")===null);
  press("Add support");
  assert.equal(cell("Support node").value,"");
  press("Cancel");
  press("Add row");straight();
  let finish!:(value:unknown)=>void;
  t.services.set("apply_changes",()=>new Promise(ok=>{finish=ok;}));
  await act(async()=>{press("Enter row");});
  assert.equal(fireEvent.keyDown(document.querySelector("form")!,{key:"Escape"}),true);
  assert.equal(cell("Element ID").value,"span");
  await act(async()=>finish({model:2}));
  t.services.set("apply_changes",()=>({model:3}));
  press("Add row");straight();fill("Element ID","other");
  await act(async()=>{press("Enter row");});
  assert.deepEqual(t.selected.map(k=>k.id),["span","other"]);
});

example("invalid numbering identifies its field and exhaustion leaves the table intact",async()=>{
  const t=trial();
  render(<RunSheet {...t.props}/>);
  await ready();
  press("Numbering");
  for (const [field,word] of [["Numbering start","the start"],["Numbering step","the step"],["Digits","the padding"]]) {
    const initial=cell(field).value;
    fill(field,"not a number");
    press("Set numbering");
    assert.equal(screen.getByRole("alert").textContent,"Error: Enter a finite number for "+word+".");
    fill(field,initial);
  }
  fill("Numbering start",String(Number.MAX_SAFE_INTEGER));
  fill("Digits","4");
  press("Set numbering");
  press("Numbering");
  assert.equal(cell("Digits").value,"4");
  assert.equal(cell("Digits").getAttribute("placeholder"),"Optional");
  press("Cancel");
  press("Add row");
  assert.equal(cell("End number").value,String(Number.MAX_SAFE_INTEGER));
  press("Cancel");
  press("Add row");
  assert.match(screen.getByRole("alert").textContent!,/past the exact-integer range/);
  assert.equal(t.calls.length,1);
});

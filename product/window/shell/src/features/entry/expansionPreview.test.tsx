import "../../test/dom.js";
import {afterEach, test} from "node:test";
import assert from "node:assert/strict";
import {act,cleanup,fireEvent,render,screen} from "@testing-library/react";
import {Commands} from "../../Commands.js";
import {trial,service,view} from "../../test/session.js";
import {checkPreview,commit} from "../geometry-tools/previewGuard.js";
import {Commit,CommitContext,numeric} from "./controls.js";

afterEach(cleanup);
const offered = {
  check_changes:service("Preview",{changes:"array"}),
  apply_changes:service("Apply",{changes:"array"}),
  survey:{...service("Survey"),operation:{action:"expand",fields:["distance"]}}
};
const digits = "7000.00000000000000000001";
const args = '{"target":"A","run":{"distance":'+digits+'}}';
const batch = '{"changes":[{"id":"command","operation":"survey","arguments":'+args+'}]}';
function reply(id="command") {
  const at = (value:number) => ({case:"Hot",force_y:{value,unit:"N"}});
  return {model:1,changes:[{id,operation:"survey",target:"A",records:[{after:{record:{kind:"node",id:"B",fields:{}}}}],
    expansion:{values:{distance:7000},operations:[
      {id:"make",operation:"place",target:"B"},{id:"tag",operation:"label",target:"A"}
    ],selection:[
      {kind:"record",record:"A"},
      {kind:"match",record:"B",field:"distance",value:{value:2,unit:"mm"}},
      {kind:"shared_number",number:"07",nodes:["A","B"]},
      {kind:"omitted",record:"pull",retained:"kept",omitted_values:at(20),retained_values:at(90)}
    ]}}]};
}
const press = async(name:string)=>act(async()=>{fireEvent.click(screen.getByRole("button",{name}));});
async function start(name:string, text:string) {
  await press("Commands");
  fireEvent.click(screen.getByRole("menuitem",{name}));
  fireEvent.change(screen.getByLabelText("Arguments (JSON)"),{target:{value:text}});
  await press("Run");
}

test("native expansion metadata gates a new direct command and a batch, preserving original digits",async()=>{
  const {session,calls}=await trial(offered,()=>reply());
  render(<Commands session={session} directCommands={new Map()}/>);
  for(const [name,text] of [["Survey",args],["Apply changes",batch]]) {
    const n=calls.length;
    await start(name,text);
    assert.deepEqual(calls.slice(n).map(c=>c.name),["check_changes"]);
    const detail=screen.getByRole("region",{name:"Geometry preview"});
    assert.deepEqual(Array.from(detail.querySelectorAll("li"),li=>li.textContent),["Place · B","Label · A"]);
    for(const expected of ["Selected · A","Match · B · Distance · 2 mm","Shared number · 07 · A, B",
      "Omitted · pull","Retained · kept","20 N","90 N","Hot"]) assert.ok(detail.textContent!.includes(expected));
    await press("Commit change");
    assert.deepEqual(calls.slice(n).map(c=>c.name),["check_changes","apply_changes"]);
    for(const c of calls.slice(n)) assert.ok(c.source.includes(batch));
  }
  session.close();
});

test("an older session, edited arguments, reordered or missing observations cannot authorize commit",async()=>{
  const {session,calls,emit}=await trial(offered,()=>reply());
  const proof=await checkPreview(session,1,batch);
  const n=calls.length;
  await assert.rejects(commit(session,1,batch));
  await assert.rejects(commit(session,1,batch+" ",proof));
  await assert.rejects(commit({...session,windowKey:session.windowKey+1},1,batch,proof));
  emit({event:"view",view:view(2)});
  await assert.rejects(commit(session,1,batch,proof));
  assert.equal(calls.length,n);
  session.close();
  const missing=reply();
  missing.changes[0].expansion.operations=[];
  const reversed={model:1,changes:[...reply("second").changes,...reply().changes]};
  const double=JSON.parse(batch);
  double.changes.push({...double.changes[0],id:"second"});
  for(const [response,wire] of [[missing,batch],[reversed,JSON.stringify(double)],[{...reply(),step:1},batch]] as const){
    const next=await trial(offered,()=>response);
    await assert.rejects(checkPreview(next.session,1,wire));
    next.session.close();
  }
});

test("selection invalidates the checked form and a cancelled menu ignores a late answer",async()=>{
  let release!:(v:unknown)=>void;
  const held=new Promise(resolve=>{release=resolve;});
  const {session,calls}=await trial(offered,()=>reply("entry-0"));
  const item=(id:string)=><CommitContext.Provider value={{session,revision:1,selected:{kind:"node",id}}}>
    <Commit label="Survey" build={()=>({operation:"survey",arguments:{target:"A",run:{distance:numeric(digits)}}})}/>
  </CommitContext.Provider>;
  const tree=render(item("A"));
  await press("Survey");
  assert.equal(calls.at(-1)?.name,"check_changes");
  assert.ok(calls.at(-1)?.source.includes(digits));
  screen.getByText("Commit Survey");
  tree.rerender(item("B"));
  assert.equal(screen.queryByText("Commit Survey"),null);
  await press("Survey");
  assert.equal(calls.at(-1)?.name,"check_changes");
  await press("Commit Survey");
  assert.equal(calls.at(-1)?.name,"apply_changes");
  tree.unmount();
  session.close();
  const waiting=await trial(offered,()=>held);
  render(<Commands session={waiting.session} directCommands={new Map()}/>);
  await start("Survey",args);
  fireEvent.keyDown(screen.getByLabelText("Arguments (JSON)"),{key:"Escape"});
  await act(async()=>{release(reply());await held;});
  assert.equal(screen.queryByText("Commit change"),null);
  assert.equal(waiting.calls.at(-1)?.name,"check_changes");
  waiting.session.close();
});

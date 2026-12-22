import {assert,enter,field,loadDraft,loadModel,test,trial,row,cell,submit} from "./trial.js";
import {useSyncExternalStore} from "react";
import {act,render,screen} from "@testing-library/react";
import {openSession} from "../../session.js";
import {view} from "../../test/session.js";
import {catalogue} from "../entry/catalogue.js";
import {EntryHost} from "../entry/EntryHost.js";
import type {Entry} from "../entry/types.js";
import cases from "./LoadCaseManagerPanel.js";
import conditions from "../condition-sets/ConditionSetsSection.js";

test("reopening the same identities without a draft clears magnitude, target, unit and test choice",()=>{
  const {publish}=trial(loadModel());
  loadDraft();
  enter("Target node","n");
  enter("Magnitude","700");
  publish(loadModel());
  for (const key of ["Target node","Magnitude","Load kind","Magnitude unit","Load case"]) assert.equal(field(key).value,"");
  enter("Load task","Edit case");
  enter("Existing case","A");
  enter("Hydrostatic test","Yes");
  publish();
  enter("Load task","Edit case");
  enter("Existing case","A");
  assert.equal(field("Hydrostatic test").value,"");
});

async function mounted(entry:Entry) {
  const changes:string[]=[];
  function reading(revision:number,hydrostatic=false,withKey=true) {
    const project=row("project","study",{pressure_treatment:cell("exact_pressure_v3")});
    const records=[row("case","A",{hydrostatic:cell(hydrostatic)}),row("case","B",{name:cell("Other "+revision)})];
    if (withKey) records.push(row("condition","hot",{name:cell("Hot")}));
    return {...view(revision),document:{project,records}};
  }
  let current=reading(1);
  let emit!:(event:{payload:unknown})=>void;
  const session=await openSession(async (name,data)=>{
    if (name==="read_capabilities") return Object.fromEntries(catalogue);
    if (name==="read_model") return current;
    if (name==="read_pack") return {revision:1};
    if (name==="preview_conditions") return {revision:current.revision,resolution:{cases:[],diagnostics:[]}};
    assert.equal(name,"apply_changes");
    changes.push(new TextDecoder().decode(data));
    return {};
  },async(_,receive)=>{emit=receive;return ()=>{};});
  function Host() {
    const snapshot=useSyncExternalStore(session.subscribe,session.snapshot);
    return <EntryHost session={session} snapshot={snapshot} entry={entry}/>;
  }
  render(<Host/>);
  await screen.findByLabelText(entry===cases ? "Load task" : "Condition case");
  return {changes,async publish(revision:number,hydrostatic=false,withKey=true,opened_at?:number) {
    current=reading(revision,hydrostatic,withKey);
    await act(async()=>emit({payload:{event:"view",view:current,opened_at}}));
  }};
}

test("a case choice survives an unrelated edit but cannot cross a document boundary",async()=>{
  const {changes,publish}=await mounted(cases);
  enter("Load task","Edit case");
  enter("Existing case","A");
  enter("Hydrostatic test","Yes");
  await publish(2);
  await publish(3);
  assert.equal(field("Hydrostatic test").value,"Yes");
  assert.equal(changes.length,0);
  await submit("Set test condition");
  assert.deepEqual(JSON.parse(changes[0]).expected,{model:3});
  await publish(4,false,true,4);
  assert.equal(field("Load task").value,"New load");
  enter("Load task","Edit case");
  enter("Existing case","A");
  assert.equal(field("Hydrostatic test").value,"");
});

test("changes of test mode or loss of a selected condition retire a contents choice",async()=>{
  const {changes,publish}=await mounted(conditions);
  const type=()=>{
    enter("Condition case","A");
    enter("Contents condition key","hot");
  };
  type();
  await publish(2);
  assert.equal(field("Contents condition key").value,"hot");
  await publish(3,true);
  await publish(4);
  enter("Condition case","A");
  assert.equal(field("Contents condition key").value,"");
  type();
  await publish(5,false,false);
  await publish(6);
  enter("Condition case","A");
  assert.equal(field("Contents condition key").value,"");
  type();
  await publish(8);
  assert.equal(field("Condition case").value,"");
  assert.equal(changes.length,0);
});

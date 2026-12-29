import "../../test/dom.js";
import assert from "node:assert/strict";
import {afterEach,test} from "node:test";
import {act,cleanup,fireEvent,render,screen} from "@testing-library/react";
import {catalogue} from "../entry/catalogue.js";
import {CommitContext} from "../entry/controls.js";
import {props,row} from "../geometry-tools/trial.js";
import {trial} from "../../test/session.js";
import {Find} from "../find-and-change/FindPanel.js";
import {Renumber} from "./RenumberPanel.js";

afterEach(cleanup);
const invisible=["\u034f","\u115f","\u1160","\u3164","\uffa0","\ufe0f","\u{e0100}"];
const values=[" ","  "," a","a "," a ","  a","a  ","a  b","a b","\\u0020","\\u0020\\u0020","\t","\\t","\n","\\n",
  "\u00a0","\\u00a0","\ufeff","\\ufeff","\u200b","\\u200b"," 07 A ","\r","\\r"," = ","\u{e0001}",
  "A","A\\u034f","A\\ufe0f","A\\udb40\\udd00",...invisible.map(c=>"A"+c)];
const keys=[
  " TAG","TAG ","TAG A","TAG  A","TAG\tA","TAG\\tA","TAG = \"v\"","TAG =","TAG\u00a0A","TAG\ufeffA",'"TAG"',
  "TAG\\u034f","TAG\\ufe0f","TAG\\udb40\\udd00",...invisible.map(c=>"TAG"+c),
];
const cases=[...values.map(text=>({name:"TAG",text})),...keys.map(name=>({name,text:'v = "x"'}))];
const hidden=/ {2}|[\p{Cc}\p{Cf}\p{Default_Ignorable_Code_Point}\u00a0]/u;
const records=cases.flatMap(({name,text},i)=>[
  row("node","n"+i),
  {...row("support","s"+i,{node:"n"+i,name:"Old"}),kept:[{
    key:name,kind:"free_text",id:"tag"+i,file:"Demo.pcf",source_record:"Part "+i,bytes:[...new TextEncoder().encode(text)],
  }]},
]);
function choices(label:string) {
  const select=screen.getByLabelText(label) as HTMLSelectElement;
  const options=[...select.options].slice(1);
  assert.equal(options.length,cases.length);
  assert.equal(new Set(options.map(o=>o.label)).size,cases.length);
  for (const [i,o] of options.entries()) {
    assert.equal(o.label,o.textContent);
    assert.doesNotMatch(o.label,hidden);
    const parts=/^(TAG|"(?:[^"\\]|\\.)*") = (".*")$/u.exec(o.label)!;
    assert.equal(parts[1]==="TAG" ? "TAG" : JSON.parse(parts[1]),cases[i].name);
    assert.equal(JSON.parse(parts[2]),cases[i].text);
  }
  return options;
}

test("find distinguishes the rendered options and sends the literal selector from each",async()=>{
  const {session,calls}=await trial(Object.fromEntries(catalogue),()=>{throw Error("stop after preview request");});
  render(<CommitContext.Provider value={{session,revision:1}}>
    <Find {...props(records)} offered={session.offered}/>
  </CommitContext.Provider>);
  const label="Choose by kept attribute";
  const options=choices(label);
  assert.ok(options.some(o=>o.label==='TAG = " 07 A "'));
  assert.equal(options[0].label,'TAG = "\\u0020"');
  assert.equal(options[1].label,'TAG = "\\u0020\\u0020"');
  const pick=(key:string,value:string)=>fireEvent.change(screen.getByLabelText(key),{target:{value}});
  for(const [i,option] of options.entries()) {
    pick(label,option.value);
    assert.equal(screen.getByLabelText("Records in range").textContent,"s"+i);
    pick("Field to change","name · text");
    pick("Find value","Old");
    pick("Replace value","New");
    await act(async()=>{fireEvent.click(screen.getByRole("button",{name:"Find and change"}));});
    const call=calls.at(-1)!;
    assert.equal(call.name,"check_changes");
    const args=JSON.parse(call.source).arguments.changes[0].arguments;
    assert.equal(args.target,"s"+i);
    assert.deepEqual(args.run.range,{kept:cases[i]});
    assert.deepEqual([...new TextEncoder().encode(args.run.range.kept.text)],records[i*2+1].kept![0].bytes);
  }
  session.close();
});

test("Find shows distinct kept fields and sends each literal key for refusal",async()=>{
  const reason="Cannot change a kept attribute";
  const {session,calls}=await trial(Object.fromEntries(catalogue),()=>{throw reason;});
  const names=["TAG",...keys];
  const kept=names.map((key,i)=>({...records[1].kept![0],key,id:"tag"+i}));
  render(<CommitContext.Provider value={{session,revision:1}}>
    <Find {...props([records[0],{...records[1],kept}])} offered={session.offered}/>
  </CommitContext.Provider>);
  const pick=(key:string,value:string)=>fireEvent.change(screen.getByLabelText(key),{target:{value}});
  pick("Add record","s0");
  const select=screen.getByLabelText("Field to change") as HTMLSelectElement;
  const options=[...select.options].filter(o=>o.label.startsWith("kept."));
  assert.equal(options.length,names.length);
  assert.equal(new Set(options.map(o=>o.label)).size,names.length);
  assert.equal(options[0].label,"kept.TAG · text");
  for(const [i,option] of options.entries()){
    assert.equal(option.label,option.textContent);
    assert.doesNotMatch(option.label,hidden);
    assert.ok(option.label.endsWith(" · text"));
    if(i)assert.equal(JSON.parse(option.label.slice("kept.".length,-" · text".length)),names[i]);
    pick("Field to change",option.value);
    pick("Find value","Old");
    pick("Replace value","New");
    const n=calls.length;
    await act(async()=>{fireEvent.click(screen.getByRole("button",{name:"Find and change"}));});
    assert.deepEqual(calls.slice(n).map(c=>c.name),["check_changes"]);
    const args=JSON.parse(calls[n].source).arguments.changes[0].arguments;
    assert.deepEqual(args,{target:"s0",run:{range:["s0"],field:"kept."+names[i],find:"Old",replace:"New"}});
    assert.equal(screen.getByRole("alert",{name:"Change refused"}).textContent,reason);
    assert.equal(screen.queryByText("Commit Find and change"),null);
  }
  session.close();
});

test("renumber retains distinct keys and text and selects the corresponding attached node",()=>{
  render(<Renumber {...props(records)}/>);
  const label="Add nodes by kept attribute";
  const options=choices(label);
  assert.ok(options.some(o=>o.label==='"TAG" = " 07 A "'));
  const selected:string[]=[];
  for(const [i,option] of options.entries()) {
    fireEvent.change(screen.getByLabelText(label),{target:{value:option.value}});
    selected.push("n"+i);
    assert.equal(screen.getByLabelText("Numbering order").textContent,selected.join(" → "));
  }
});

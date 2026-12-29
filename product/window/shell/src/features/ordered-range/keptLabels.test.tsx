import "../../test/dom.js";
import assert from "node:assert/strict";
import {afterEach,test} from "node:test";
import {act,cleanup,fireEvent,render,screen} from "@testing-library/react";
import {catalogue} from "../entry/catalogue.js";
import {CommitContext} from "../entry/controls.js";
import {props,row} from "../geometry-tools/trial.js";
import {trial} from "../../test/session.js";
import {Find} from "../find-and-change/FindPanel.js";
import {fieldsFor} from "../find-and-change/selection.js";
import {Renumber} from "./RenumberPanel.js";

afterEach(cleanup);
const values=[" ","  "," a","a "," a ","  a","a  ","a  b","a b","\\u0020","\\u0020\\u0020","\t","\\t","\n","\\n",
  "\u00a0","\\u00a0","\ufeff","\\ufeff","\u200b","\\u200b"," 07 A ","\r","\\r"," = ","\u{e0001}"];
const cases=[...values.map(text=>({name:"TAG",text})),...[
  " TAG","TAG ","TAG A","TAG  A","TAG\tA","TAG\\tA","TAG = \"v\"","TAG =","TAG\u00a0A","TAG\ufeffA",'"TAG"',
].map(name=>({name,text:'v = "x"'}))];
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
    assert.doesNotMatch(o.label,/ {2}|[\p{Cc}\p{Cf}\u00a0]/u);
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

test("a kept field named for refusal retains its raw key behind its label",()=>{
  const fields=fieldsFor(records);
  for (const {name} of cases.slice(values.length)) {
    const option=[...fields].find(([,field])=>field.key==="kept."+name);
    assert.ok(option);
    const [label]=option;
    assert.doesNotMatch(label,/ {2}|[\p{Cc}\p{Cf}\u00a0]/u);
    assert.equal(JSON.parse(label.slice("kept.".length,-" · text".length)),name);
  }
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

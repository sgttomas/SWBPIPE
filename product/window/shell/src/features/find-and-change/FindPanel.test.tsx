import "../../test/dom.js";
import {afterEach,test} from "node:test";
import assert from "node:assert/strict";
import {act,cleanup,fireEvent,render,screen} from "@testing-library/react";
import {catalogue} from "../entry/catalogue.js";
import {CommitContext} from "../entry/controls.js";
import {pipe,props,row} from "../geometry-tools/trial.js";
import {trial,view} from "../../test/session.js";
import {Find} from "./FindPanel.js";
import {byAttribute,fieldsFor,replacement} from "./selection.js";

afterEach(cleanup);
const mark=(text:string)=>({key:"TAG",kind:"free_text",id:"note",file:"Demo.pcf",source_record:"L",bytes:[...new TextEncoder().encode(text)]});
const exact=mark(" 07 A ");
const records=[
  row("node","a"),row("node","b"),row("node","c"),
  {...row("line","supply",{name:"Old",elements:["ab","bc"]}),kept:[exact]},
  {...pipe("ab","a","b"),kept:[exact,exact]},
  {...pipe("bc","b","c"),kept:[mark("07 A")]},
  {...row("support","stop",{node:"b",name:"Old"}),kept:[exact]},
  {...row("support","other",{node:"c",name:"Old"}),kept:[mark(" 07 a ")]},
  row("point_load","load",{force_y:{value:1000,unit:"N"}}),
];
const pick=(name:string,value:string)=>fireEvent.change(screen.getByLabelText(name),{target:{value}});
const click=async(name:string)=>act(async()=>{fireEvent.click(screen.getByRole("button",{name}));});
const kept={name:"TAG",text:" 07 A "};
const choose=()=>pick("Choose by kept attribute",JSON.stringify(kept));
const request={id:"entry-0",operation:"find_and_change",arguments:{target:"supply",run:{
  range:{kept},field:"name",find:"Old",replace:"New",
}}};
const changes=[
  {id:"entry-0-0",operation:"rename_line",arguments:{target:"supply",values:{name:"New"}}},
  {id:"entry-0-2",operation:"rename_support",arguments:{target:"stop",values:{name:"New"}}},
];
const answer={model:1,changes:[{id:request.id,operation:request.operation,target:"supply",
  records:[{after:{record:records[3]}}],expansion:{
    operations:changes.map(change=>({...change,target:change.arguments.target})),
    selection:["supply","stop"].map(record=>({kind:"match",record,field:"name",value:"Old"})),
  }}]};
async function start(perform:()=>unknown=()=>answer) {
  const state=await trial(Object.fromEntries(catalogue),perform);
  const {session}=state;
  const tree=(id:string)=>{
    const selected={kind:"pipe",id};
    return <CommitContext.Provider value={{session,revision:1,selected}}>
      <Find {...props(records)} selected={selected} offered={session.offered}/>
    </CommitContext.Provider>;
  };
  const mounted=render(tree("ab"));
  return {...state,select:(id:string)=>mounted.rerender(tree(id))};
}
function names() {
  pick("Field to change","name · text");
  pick("Find value","Old");
  pick("Replace value","New");
}

test("keep the exact selector until editing its list and show every native match",async()=>{
  const {session,calls}=await start();
  choose();
  assert.equal(screen.getByLabelText("Records in range").textContent,"supply → ab → stop");
  names();
  await click("Find and change");
  assert.deepEqual(JSON.parse(calls.at(-1)!.source).arguments.changes,[request]);
  assert.deepEqual([...screen.getByLabelText("Matching values").children].map(child=>child.textContent),
    ["Match · supply · Name · Old","Match · stop · Name · Old"]);
  await click("Commit Find and change");
  assert.deepEqual(JSON.parse(calls.at(-1)!.source).arguments.changes,[request]);
  assert.deepEqual(calls.slice(-2).map(call=>call.name),["check_changes","apply_changes"]);
  await click("Remove ab");
  pick("Add record","bc");
  await click("Move bc earlier");
  names();
  await click("Find and change");
  assert.deepEqual(JSON.parse(calls.at(-1)!.source).arguments.changes[0].arguments.run.range,["supply","bc","stop"]);
  session.close();
});

test("line, selected member and run choices use unique identities and keep quantity digits",async()=>{
  const load={id:"entry-0-0",operation:"update_load",arguments:{target:"load",values:{force_y:{value:1500,unit:"N"}}}};
  const {session,calls}=await start(()=>({model:1,changes:[{id:request.id,operation:request.operation,
    target:"load",records:[{before:{record:records.at(-1)}}],expansion:{
      operations:[{...load,target:"load"}],selection:[{kind:"match",record:"load",field:"force_y",value:{value:1000,unit:"N"}}],
    }}]}));
  await click("Add selected record");
  pick("Continue from ab","bc");
  pick("Add line and members","supply");
  assert.equal(screen.getByLabelText("Records in range").textContent,"ab → bc → supply");
  await click("Clear range");
  pick("Add record","load");
  pick("Field to change","force_y · quantity");
  pick("Find value","1.00000000000000000001");
  pick("Find unit","kN");
  pick("Replace value","1500");
  pick("Replace unit","N");
  await click("Find and change");
  assert.equal(calls.at(-1)!.name,"check_changes");
  assert.ok(calls.at(-1)!.source.includes('"find":{"value":1.00000000000000000001,"unit":"kN"}'));
  assert.deepEqual(JSON.parse(calls.at(-1)!.source).arguments.changes[0].arguments.run.replace,{value:1500,unit:"N"});
  assert.equal(screen.getByLabelText("Matching values").textContent,"Match · load · Force Y · 1000 N");
  await click("Commit Find and change");
  assert.equal(calls.at(-1)!.name,"apply_changes");
  assert.ok(calls.at(-1)!.source.includes("1.00000000000000000001"));
  session.close();
});

test("the selector preserves UTF-8 bytes and excludes undecodable text and offers",()=>{
  const attrs=[mark(" 07 A "),mark(" 7 A "),mark(" 07 a "),mark("07 A"),mark("\ufeff07 A"),{...exact,bytes:[255]}];
  const rows=attrs.map((a,i)=>({...records[3],id:String(i),kept:[a],fields:{number:{offered:"1"}}}));
  assert.equal(byAttribute(rows).size,5);
  assert.deepEqual(byAttribute(rows).get(JSON.stringify(kept))!.ids,["0"]);
  assert.equal(fieldsFor(rows).has("number · text"),false);
});

test("lists, flags and text are distinct and keep exact strings",()=>{
  const data=new window.FormData();
  for(const [kind,raw,value] of [
    ["flag","No",false],["list",'["x"," y "]',["x"," y "]],["text"," 07 A "," 07 A "]
  ] as const) {
    data.set("find",raw);
    data.set("replace",raw);
    const edit=replacement(["ab"],undefined,{key:"name",kind},data);
    assert.deepEqual(edit.arguments.run.find,value);
  }
  data.set("find","[2]");
  assert.throws(()=>replacement(["ab"],undefined,{key:"tags",kind:"list"},data),/quoted text/);
});

test("the exact native refusal is announced once and offers no commit",async()=>{
  const {session,calls}=await start(()=>{throw "Cannot change a kept attribute";});
  pick("Add record","ab");
  pick("Field to change","kept.TAG · text");
  pick("Find value"," 07 A ");
  pick("Replace value","other");
  await click("Find and change");
  assert.equal(screen.getByRole("alert",{name:"Change refused"}).textContent,"Cannot change a kept attribute");
  assert.equal(calls.at(-1)?.name,"check_changes");
  assert.equal(screen.queryByText("Commit Find and change"),null);
  session.close();
});

test("a change to the selection, arguments or revision cancels a preview",async()=>{
  const {session,calls,emit,select}=await start();
  choose();names();
  await click("Find and change");
  screen.getByText("Commit Find and change");
  select("bc");
  assert.equal(screen.queryByText("Commit Find and change"),null);
  await click("Find and change");
  screen.getByText("Commit Find and change");
  pick("Replace value","other");
  assert.equal(screen.queryByText("Commit Find and change"),null);
  await click("Find and change");
  emit({event:"view",view:view(2)});
  await click("Commit Find and change");
  assert.ok(!calls.some(call=>call.name==="apply_changes"));
  session.close();
});

import {act, assert, click, enter, entered, offers, row, screen, test, trial} from "../condition-sets/trial.js";
import {fireEvent} from "@testing-library/react";
import weight, {selfWeightPlanBatch} from "./SelfWeightPlanPanel.js";

const kinds=["pipe","bend","tee","branch","reducer","valve","flange","expansion_joint",
  "rigid","olet","instrument","cap","unclassified"];
const ids=["a","b","a, b","a  b","a b","a\tb","a\nb","c"];
const records=[...ids.map(id=>row("pipe",id)),...kinds.slice(1).map(kind=>row(kind,kind+"-1")),
  row("node","joint"),row("weight_load","single",{elements:entered(["a, b"],true)}),
  row("weight_load","pair",{elements:entered(["a","b"])})];
const mode="Self-weight action";
const first="Weight member 1";
const update="Update self-weight";
const field=(name:string)=>screen.getByLabelText<HTMLSelectElement>(name);
const options=(name:string)=>Array.from(field(name).options,o=>o.value);
const read=(name:string)=>screen.getByLabelText(name).textContent;
const start=()=>trial(weight,records,{offered:offers("create_load_case","create_primitive_load","update_load"),
  selected:{kind:"pipe",id:"a, b"}});
function edit(id:string) {
  enter(mode,"refresh");
  enter("Existing weight load",id);
}

test("Use selected pipe creates one target even when both sides of a comma also name pipes",async()=>{
  const {calls}=start();
  enter(mode,"create");
  enter("Self-weight case ID","case");
  enter("Self-weight case label","Weight");
  enter("Case category","Test");
  enter("Initial loads","Start empty");
  enter("Pressure regions","No pressure regions");
  enter("Weight load id","dead");
  enter("Gravity value","9.81");
  enter("Gravity value unit","m/s^2");
  enter("Weight parts","pipe, lining");
  assert.equal(field(first).value,"");
  await click("Create self-weight case");
  assert.equal(calls.length,0);
  await click("Use selected pipe a, b");
  assert.equal(read("Selected members"),"1");
  assert.equal(field(first).value,"a, b");
  await click("Create self-weight case");
  assert.equal(calls.length,1);
  assert.deepEqual(calls[0].changes[1].arguments.values,{
    elements:["a, b"],parts:["pipe","lining"],gravity:{value:9.81,unit:"m/s^2"}
  });
});

test("refresh distinguishes a marked singleton from a pair and cannot leak a draft between them",async()=>{
  const {calls}=start();
  edit("single");
  assert.equal(read("single · Member count"),"1");
  assert.equal(read("single · Elements"),"a, b");
  assert.match(read("single · Elements source")!,/Pending.*assistant/);
  enter(first,"a");
  enter("Existing weight load","pair");
  assert.equal(read("pair · Member count"),"2");
  assert.equal(read("pair · Member 1"),"a");
  assert.equal(read("pair · Member 2"),"b");
  assert.equal(read("Selected members"),"0");
  assert.equal(field(first).value,"");
  await click("Use selected pipe a, b");
  await click(update);
  assert.deepEqual(calls[0].changes,[{id:"entry-0",operation:"update_load",arguments:{
    target:"pair",record:"weight_load",values:{elements:["a, b"]}}}]);
});

test("all member kinds retain exact IDs, significant spaces and order across additions and removals",async()=>{
  const {calls}=start();
  edit("single");
  assert.deepEqual(options(first),["",...ids,...kinds.slice(1).map(kind=>kind+"-1")]);
  const labels=Array.from(field(first).options,o=>o.label);
  assert.equal(new Set(labels).size,labels.length);
  enter(first,"b");
  await click("Add member");
  assert.ok(!options("Weight member 2").includes("b"));
  await click(update);
  assert.equal(calls.length,0);
  enter("Weight member 2","a  b");
  await click("Use selected pipe a, b");
  assert.equal(read("Selected members"),"3");
  await click("Remove member 1");
  assert.equal(field(first).value,"a  b");
  assert.equal(field("Weight member 2").value,"a, b");
  for (const [i,id] of ["a\tb","a\nb","valve-1","a"].entries()) {
    await click("Add member");
    enter("Weight member "+(i+3),id);
  }
  await click(update);
  assert.deepEqual(calls[0].changes[0].arguments.values,{elements:["a  b","a, b","a\tb","a\nb","valve-1","a"]});
});

test("no target selection leaves the list alone and stale submissions never reach the session",async()=>{
  const {calls,publish}=start();
  edit("pair");
  enter(first,"b");
  await click("Remove member 1");
  await click(update);
  assert.equal(calls.length,0);
  enter("Weight parts","contents, pipe");
  await click(update);
  assert.deepEqual(calls[0].changes[0].arguments.values,{parts:["contents","pipe"]});
  enter(first,"b");
  await act(async()=>{
    fireEvent.click(screen.getByRole("button",{name:update}));
    publish(records);
  });
  assert.equal(calls.length,1);
  assert.equal(field(mode).value,"");
});

test("a missing row or duplicate cannot silently shorten a replacement list",()=>{
  const data=new window.FormData();
  data.set("load","single");
  data.append("elements","a");
  data.append("elements","");
  assert.throws(()=>selfWeightPlanBatch(data,0,false),/Choose each weight member/);
  data.set("elements","b");
  data.append("elements","b");
  assert.throws(()=>selfWeightPlanBatch(data,0,false),/only once/);
});

test("the evidence planner sends exact pipe references only and discards a proposal on target changes",async()=>{
  const requests:unknown[]=[];
  const {calls}=trial(weight,records,{offered:offers("generate_self_weight_operation_plan"),
    read:async(name,args)=>{
      assert.equal(name,"generate_self_weight_operation_plan");
      requests.push(args.pipe_refs);
      const source_evidence=(args.pipe_refs as string[]).map(pipe_id=>({pipe_id,generated_payload:{target:{pipe:pipe_id}}}));
      return {status:"ready",plan:{source_model_hash:"original",changes:[{}],source_evidence}};
    }});
  await click("Inspect native pipe weight evidence");
  enter("Plan case ID","study");
  enter("Plan case label","Proposed");
  enter("Plan gravity","9.81");
  enter("Plan gravity unit","m/s^2");
  enter("Self-weight provenance","Invented");
  assert.deepEqual(options("Plan pipe 1"),["",...ids]);
  await click("Generate self-weight plan");
  assert.equal(requests.length,0);
  enter("Plan pipe 1","a, b");
  await click("Generate self-weight plan");
  assert.equal(read("Proposed pipe count"),"1");
  assert.equal(read("Proposed pipe 1"),"a, b");
  await click("Add plan pipe");
  assert.equal(screen.queryByLabelText("Proposed pipe count"),null);
  enter("Plan pipe 1","b");
  enter("Plan pipe 2","a");
  await click("Generate self-weight plan");
  assert.deepEqual(requests,[["a, b"],["b","a"]]);
  assert.equal(read("Proposed pipe count"),"2");
  assert.equal(read("Evidence pipe 1"),"b");
  assert.equal(read("Proposed pipe 2"),"a");
  await click("Remove plan pipe 1");
  assert.equal(screen.queryByLabelText("Proposed pipe 1"),null);
  assert.equal(field("Plan pipe 1").value,"a");
  assert.equal(calls.length,0);
});

test("Refresh keeps exact load IDs including whitespace twins, placeholders, U+FEFF and quoted labels",async()=>{
  const loads=["w 1","w  1","w\t1","w\n1","w\r1","w\u00a01","w\u20001","w\u20281","w\u00071",
    "Choose a load…",'"Choose a load…"',"None","w, 1","\ufeff",'"\\ufeff"'];
  const {calls}=trial(weight,[row("pipe","p"),...loads.map(id=>row("weight_load",id,{elements:entered(["p"])}))],
    {offered:offers("update_load")});
  enter(mode,"refresh");
  const selector="Existing weight load";
  const labels=Array.from(field(selector).options,o=>o.label);
  assert.deepEqual(options(selector),["",...loads]);
  assert.equal(new Set(labels).size,labels.length);
  assert.equal(read("Weight load count"),String(loads.length));
  assert.equal(labels[6],'"w\\u00a01"');
  assert.equal(labels[9],'"w\\u00071"');
  assert.equal(labels[14],'"\\ufeff"');
  for (const [i,load] of loads.entries()) {
    assert.equal(read("Weight load "+(i+1)),labels[i+1]);
    enter(selector,load);
    assert.equal(read(labels[i+1]+" · Elements"),"p");
    enter("Weight parts","lining");
    await click(update);
    assert.deepEqual(calls[i].changes[0].arguments,{target:load,record:"weight_load",values:{parts:["lining"]}});
  }
});

test("selected U+FEFF pipe stays distinct from empty controls and fallback text",async()=>{
  const selected=row("pipe","\ufeff");
  const {calls}=trial(weight,[selected,row("pipe","Not supplied"),row("pipe","Choose…"),
    row("weight_load","None",{elements:entered(["Not supplied"])})],{offered:offers("update_load"),selected});
  assert.equal(read("Weight loads"),'"None"');
  edit("None");
  assert.equal(read('"None" · Elements'),'"Not\\u0020supplied"');
  assert.deepEqual(Array.from(field(first).options,o=>o.label),
    ["Choose…",'"\\ufeff"','"Not\\u0020supplied"','"Choose…"']);
  await click('Use selected pipe "\\ufeff"');
  await click(update);
  assert.deepEqual(calls[0].changes[0].arguments,{target:"None",record:"weight_load",values:{elements:["\ufeff"]}});
});

test("only Unicode White_Space at the edges makes an otherwise nonempty identity invalid",()=>{
  const data=new window.FormData();
  data.set("load","\ufeff");
  for (const id of [" a","a\u0085","\u00a0","b\n"]) {
    data.set("elements",id);
    assert.throws(()=>selfWeightPlanBatch(data,0,false),/Choose each weight member/);
  }
  data.set("elements","\ufeffp\ufeff");
  assert.deepEqual(selfWeightPlanBatch(data,0,false)[0].arguments,
    {record:"weight_load",target:"\ufeff",values:{elements:["\ufeffp\ufeff"]}});
});

test("format controls distinguish the weight load, stored member and selected pipe action",async()=>{
  const pipe = "a\u{13430}b", pipeLabel = '"a\\ud80d\\udc30b"';
  const load = "x\ufff9y", loadLabel = '"x\\ufff9y"';
  const {calls} = trial(weight,[
    ...["ab",pipe,pipeLabel,"a\\ud80d\\udc30b","Choose a wind load…","Not supplied"].map(id=>row("pipe",id)),
    ...["xy",load,loadLabel,"x\\ufff9y","Choose a load…"].map(id=>row("weight_load",id,{elements:entered([pipe],true)}))
  ],{offered:offers("update_load"),selected:{kind:"pipe",id:pipe}});
  function choose(name:string,label:string) {
    const control=field(name);
    const matches=[...control.options].filter(option=>option.label===label);
    assert.equal(matches.length,1,label);
    control.selectedIndex=matches[0].index;
    fireEvent.change(control);
  }
  choose(mode,"Refresh an existing case");
  const selector="Existing weight load";
  choose(selector,'"Choose\\u0020a\\u0020load…"');
  choose(selector,JSON.stringify(loadLabel));
  choose(selector,'"x\\\\ufff9y"');
  choose(selector,loadLabel);
  assert.equal(read(loadLabel+" · Elements"),pipeLabel);
  assert.match(read(loadLabel+" · Elements source")!,/Pending.*assistant/);
  choose(first,"Choose a wind load…");
  choose(first,'"Not\\u0020supplied"');
  choose(first,JSON.stringify(pipeLabel));
  choose(first,'"a\\\\ud80d\\\\udc30b"');
  choose(first,"ab");
  await click("Use selected pipe "+pipeLabel);
  await click(update);
  assert.equal(calls.length,1);
  assert.deepEqual(calls[0].changes[0].arguments,{target:load,record:"weight_load",values:{elements:["ab",pipe]}});
});

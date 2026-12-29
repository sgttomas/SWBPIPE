import { act, assert, example, press, read, render, screen } from "../model-file/test/window.js";
import { cleanup, within } from "@testing-library/react";
import { outcome, service, trial, view } from "../../test/session.js";
import { offered, pendingReply, result, states, warnings } from "./fixture.js";
import { fileActions } from "../model-file/modelDocumentSave.js";
import panel, { HistoryPanel } from "./HistoryPanel.js";
import { registerPanels } from "../../panels.js";
import type { Page, RuleRun, Source } from "./sourcePage.js";

const sha=(digit:string)=>digit.repeat(64);
const saved:Source={source:"saved",name:"Blue",version:"3",file:"limits.json",content_sha256:sha("a")};
const draft:Source={source:"draft",name:"Blue",version:"3",content_sha256:sha("b"),opened_from:[saved.file,sha("a")]};
const packs:Source[]=[saved,draft,{...saved,content_sha256:sha("b")},{...draft,opened_from:null}];
const runs:RuleRun[]=packs.map((source,i)=>({run:sha(String(i+1)),source,count:1,recorded:"2026-12-29"}));
const library={file:"stock.json",version:"3",content_sha256:sha("c")};
const choice={...library,records:[{name:"Finch",kind:"section",family:null,
  values:[{field:"wall_thickness",unit:"mm",value:10,source:"Trial",dof:null}]}],unreadable:[]};
const uses:Extract<Page,{kind:"library"}>["rows"]=Array.from({length:4},(_,i)=>({
  record:"section-"+i,record_kind:"section",field:"wall_thickness",
  origin:{kind:"library",...library,record:"Finch"}}));
const route={...service("Choose"),handler:"choose_open"};
const both={open_library:route,inspect_rule_source:route};
const large="The recorded sources exceed the page size. Request fewer rows.";
const showList="Show library sources for state 1";
const check="Check library source 1";
type Query={kind:string;offset:number;limit:number;run?:string;solve?:string};

async function open(choose:(name:string)=>unknown, routes:Record<string,ReturnType<typeof service>>=both) {
  const start=await trial({...offered,read_project_sources:service("Sources"),...routes});
  const {session}=start;
  const pages:Query[]=[];
  const source={uses,runs,evals:[] as Extract<Page,{kind:"evaluations"}>["rows"],
    max:4,later:undefined as number|undefined,delay:undefined as ReturnType<typeof pendingReply>|undefined};
  session.send=async(name,args,expected)=>{
    const {state,query}=JSON.parse(args) as {state:string;query:Query};
    const revision=session.snapshot().view!.revision;
    assert.equal(expected?.model,revision);
    if(name==="read_project_history") return {revision,states};
    if(name==="read_project_page") return result(JSON.parse(args),revision);
    if(name==="read_project_warnings") return warnings(JSON.parse(args),[],revision);
    if(name!=="read_project_sources"){
      assert.equal(args,"{}");
      assert.ok(name==="open_library" || name==="inspect_rule_source");
      return choose(name);
    }
    pages.push(query);
    if(query.kind==="library" && query.limit>(query.offset ? source.later ?? source.max : source.max)) throw large;
    const selected=source.runs.find(row=>row.run===query.run);
    const list=query.kind==="runs" ? source.runs : selected ? source.evals : source.uses;
    const rows=list.slice(query.offset,query.offset+query.limit);
    const page={state,query,source:selected?.source,current:false,project_revision:revision,rows,more:query.offset+rows.length<list.length};
    if(source.delay) await source.delay.promise;
    return page;
  };
  const changed=()=>assert.fail("History changed the working selection");
  const panel=()=><HistoryPanel session={session} snapshot={session.snapshot()} close={changed} onSelect={changed}
    onLocateResult={changed} selected={{kind:"node",id:"b"}}/>;
  const tree=render(panel());
  await read("Project history");
  return {...start,pages,source,again:()=>tree.rerender(panel()),unmount:tree.unmount};
}

async function list(){
  press(showList);
  await screen.findByText("section · section-0 · wall_thickness");
}
async function ruleList(){
  press("Inspect solve 1.1");
  await read("Recorded rows");
  press("Show rule runs");
  await screen.findByText("Never-saved draft");
}

example("no absent, writable or non-personal route can choose a file",async()=>{
  for(const offered of [undefined,service("Read"),{...route,layers:["window","assistant"]},
      {...route,arguments:{path:"text"}},{...route,handler:"open_file"}]){
    await open(()=>assert.fail("unexpected picker"),offered ? {open_library:offered,inspect_rule_source:offered} : {});
    await list();
    assert.equal(screen.queryByText(check)===null,true);
    await ruleList();
    assert.equal(screen.queryByText("Check pack for run 1")===null,true);
    screen.getByText("Inspect run 1");
    cleanup();
  }
});

example("post-backoff choice rechecks the same absolute row, even after a second reduction",async()=>{
  const {source,pages,session}=await open(name=>{assert.equal(name,"open_library");return choice;});
  const before=session.snapshot();
  source.max=2;
  await list();
  source.later=1;
  press("Next library sources");
  await screen.findByText("3–3");
  press("Check library source 3");
  await screen.findByText(/file and record matched/);
  assert.deepEqual(pages.map(q=>[q.offset,q.limit]),[[0,4],[0,2],[2,2],[2,1],[2,1]]);
  source.uses=[uses[0],uses[1],uses[3],uses[2]];
  press("Check library source 3");
  await screen.findByText(/recorded source changed/);
  assert.equal(screen.queryByText(/matched/)===null,true);
  press("Previous library sources");
  await screen.findByText("1–2");
  assert.equal(screen.queryByText(/matched|source changed/)===null,true);
  assert.equal(session.snapshot(),before);
});

example("a late choice or recheck cannot follow the person to another page, refresh, window or equal-ID project",async()=>{
  for(const event of ["page","back","refresh","save","replace","close","pagehide","late-read","session"]){
    const pending=pendingReply();
    const {source,pages,again,emit,unmount,session}=await open(()=>event==="late-read" ? choice : pending.promise);
    source.max=2;
    await list();
    if(event==="late-read") source.delay=pending;
    press(check);
    await screen.findByText("Checking file…");
    source.delay=undefined;
    if(event==="page" || event==="late-read"){
      press("Next library sources");
      await screen.findByText("3–4");
      press("Previous library sources");
      await screen.findByText("1–2");
    } else if(event==="back"){
      await ruleList();
      press("Back to history");
      await list();
    } else if(event==="refresh" || event==="replace"){
      emit(event==="refresh" ? {event:"outcome",current:true,revision:1,report:outcome()}
        : {event:"view",view:{...view(2),state:"model-1"},opened_at:2});
      again();
      await read("Project history");
      await list();
    } else if(event==="save"){
      await act(async()=>{
        const action=fileActions(session.snapshot).begin(session.snapshot().view!,false,"project");
        if(typeof action==="string") throw Error(action);
        action.finish({summary:"Saved",revision:1,project:{solves:2,missing:[]},
          file:{name:"trial.swbpipe",state:sha("e"),bytes:3000,schema_version:"1"}});
      });
      await read("Project history");
      await list();
    } else if(event==="pagehide"){
      act(()=>{window.dispatchEvent(new window.Event("pagehide"));});
    } else {
      unmount();
      session.close();
      if(event==="session"){await open(()=>null); await list();}
    }
    const n=pages.length;
    await act(async()=>pending.resolve(choice));
    assert.equal(pages.length,n,event);
    assert.equal(screen.queryByText(/matched|Cancelled|Checking file|Cannot verify/)===null,true,event);
    cleanup();
  }
});

example("stop retires only this attempt, including a delayed reread, and cancellation needs no further page",async()=>{
  for(const stage of ["picker","reread"]){
    let answer:unknown=choice;
    const {source,pages}=await open(()=>answer);
    await list();
    const pending=pendingReply();
    if(stage==="picker") answer=pending.promise;
    else source.delay=pending;
    press(check);
    await screen.findByText("Checking file…");
    press("Stop checking");
    source.delay=undefined;
    answer=null;
    const n=pages.length;
    press(check);
    await screen.findByText(/Cancelled/);
    assert.equal(pages.length,n);
    await act(async()=>pending.resolve(choice));
    screen.getByText(/Cancelled/);
    assert.equal(pages.length,n);
    answer=choice;
    press(check);
    await screen.findByText(/file and record matched/);
    cleanup();
  }
});

example("wrong bytes, wrong record, late errors and concurrent choices never change their neighbours",async()=>{
  let answer:unknown={...choice,content_sha256:sha("d")};
  const {session}=await open(()=>answer);
  const before=session.snapshot();
  await list();
  const row=(n:number)=>within(screen.getByText("Check library source "+n).closest("li")!);
  press(check);
  await row(1).findByText(/did not match/);
  const entry=choice.records[0], q=entry.values[0];
  for(const records of [
    [{...entry,name:"Sparrow"}], [entry,entry], [{...entry,kind:"material"}],
    [{...entry,values:[{...q,field:"outside_diameter"}]}], [{...entry,values:[q,q]}],
    [{...entry,values:[{...q,source:""}]}],
  ]){
    answer={...choice,records};
    press(check);
    await row(1).findByText(/entry could not be verified/);
  }
  const pending=pendingReply();
  answer=pending.promise;
  press(check);
  answer=choice;
  press("Check library source 2");
  await row(2).findByText(/file and record matched/);
  await act(async()=>pending.reject(Error("private/folder/canary")));
  row(1).getByText(/Cannot verify/);
  row(2).getByText(/file and record matched/);
  assert.equal(screen.queryByText(/canary/)===null,true);
  row(2).getByText(/Applied values and units were not compared/);
  assert.equal(session.snapshot(),before);
});

example("library sources distinguish the three direct kinds from hanger hardware",async()=>{
  const amount={value:170,unit:"mm",source:"Invented",dof:null};
  const records=[
    {name:"Alder",kind:"material",family:null,values:[{...amount,field:"elastic_modulus",unit:"GPa"}]},
    choice.records[0],
    {name:"Oriole",kind:"component",family:"bend",values:[{...amount,field:"radius"}]},
    {name:"Plover",kind:"hanger",family:"variable_spring_hanger",values:[
      {...amount,field:"spring_stiffness",unit:"N/m",value:7100,dof:"UY"}]},
  ];
  const {source}=await open(()=>({...choice,records}));
  source.uses=records.map((entry,i)=>({
    record:"part-"+i,record_kind:["material","section","bend","support"][i],
    field:entry.values[0].field,origin:{...uses[0].origin,record:entry.name},
  }));
  press(showList);
  await screen.findByText("support · part-3 · spring_stiffness");
  for(let i=0;i<records.length;i++){
    const button="Check library source "+(i+1);
    press(button);
    const status=within(screen.getByText(button).closest("li")!);
    await status.findByText(/file and record matched/);
    if(i===3) status.getByText(/Hanger placement and applied fields were not checked/);
    else status.getByText(/Applied values and units were not compared/);
  }
});

for(const family of ["variable_spring_hanger","constant_effort_support"]){
  example(family+" checks the named hardware for both a support and its sizing criteria",async()=>{
    const rate={field:"spring_stiffness",value:7100,unit:"N/m",source:"Invented",dof:"UY"};
    const load={field:"constant_load",value:345,unit:"N",source:"Invented",dof:null};
    const variation={field:"variation_limit",value:0.1875,unit:"1",source:"Invented",dof:null};
    const spring=family==="variable_spring_hanger";
    const entry={name:"Plover",kind:"hanger",family,values:[spring ? rate : load,variation]};
    const origin={...uses[0].origin,record:entry.name};
    let answer:unknown={...choice,records:[entry]};
    const {source,session}=await open(()=>answer);
    const before=session.snapshot();
    source.uses=[
      {record:"fixed",record_kind:"support",field:null,origin},
      {record:"fixed",record_kind:"support",field:spring ? "stiffness_axis" : "constant_load",origin},
      {record:"criteria",record_kind:"hanger_sizing",field:"variation_limit",origin},
      {record:"section",record_kind:"section",field:null,origin},
    ];
    press(showList);
    await screen.findByText("support · fixed · Whole record");
    const row=(n:number)=>within(screen.getByText("Check library source "+n).closest("li")!);
    for(const n of [1,2,3]){
      press("Check library source "+n);
      await row(n).findByText(/file and record matched/);
      row(n).getByText(/Hanger placement and applied fields were not checked/);
    }
    press("Check library source 4");
    await row(4).findByText(/entry could not be verified/);
    for(const records of [[],[entry,entry],[{...entry,name:"Different"}],[{...entry,kind:"material"}],
      [{...entry,family:null}],[{...entry,values:[]}],[{...entry,values:[rate,rate]}],
      [{...entry,values:[{...rate,dof:null}]}],[{...entry,values:[{...rate,dof:"RX"}]}],
      [{...entry,values:[{...variation,source:""}]}],[{...entry,values:[{...variation,dof:"UY"}]}]]){
      answer={...choice,records};
      press(check);
      await row(1).findByText(/entry could not be verified/);
      assert.equal(row(1).queryByText(/matched/),null);
    }
    answer={...choice,records:[entry],content_sha256:sha("d")};
    press(check);
    await row(1).findByText(/did not match/);
    assert.equal(session.snapshot(),before);
  });
}

example("only a checked saved identity matches, while an original never replaces a working draft",async()=>{
  let answer:unknown=saved;
  const {session}=await open(name=>{assert.equal(name,"inspect_rule_source");return answer;});
  const before=session.snapshot();
  await ruleList();
  assert.equal(screen.queryByText(/file for run 4|pack for run 4/)===null,true);
  press("Check pack for run 1");
  await screen.findByText(/saved pack matched/);
  answer=packs[2];
  press("Check pack for run 1");
  await screen.findByText(/did not match/);
  answer={source:"saved",file:saved.file,content_sha256:saved.content_sha256};
  press("Check original file for run 2");
  await screen.findByText(/Cannot verify/);
  answer={...saved,name:"Before editing",version:"1"};
  press("Check original file for run 2");
  await screen.findByText(/original file matched/);
  screen.getByText("Unsaved draft");
  screen.getByText("Original file SHA-256 "+sha("a"));
  assert.equal(session.snapshot(),before);
});

example("no recorded library use offers no file request",async()=>{
  const {source,pages}=await open(()=>assert.fail("No record to check"));
  source.uses=[];
  press(showList);
  await screen.findByText("No library sources recorded.");
  assert.equal(screen.queryByText(check)===null,true);
  assert.equal(pages.length,1);
});

example("a reordered or substituted run at the same ordinal cannot inherit a saved-file match",async()=>{
  const pending=pendingReply();
  const {source,pages}=await open(()=>pending.promise);
  await ruleList();
  press("Check pack for run 1");
  await screen.findByText("Checking file…");
  source.runs=[{...runs[0],run:sha("9")},...runs.slice(1)];
  await act(async()=>pending.resolve(saved));
  await screen.findByText(/recorded source changed/);
  assert.equal(screen.queryByText(/matched/)===null,true);
  assert.deepEqual(pages[0],pages[1]);
  screen.getByText("Run "+runs[0].run);
});

example("a personal file check uses native source blankness and never claims the applied details match",async()=>{
  const entry=choice.records[0], value=entry.values[0];
  let answer=choice;
  const {source}=await open(()=>answer);
  const label="\ufeff";
  source.uses=[{...uses[0],origin:{...uses[0].origin,record:label,version:label}}];
  await list();
  screen.getByText('stock.json · Record (escaped) "\\uFEFF"');
  screen.getByText('Version (escaped) "\\uFEFF"');
  for(const [note,valid] of [["\ufeff",true],["\u0085",false],[" \u0085\ufeff ",true],["",false],["\0",true]] as const){
    answer={...choice,version:label,records:[{...entry,name:label,
      values:[{...value,value:0.25,unit:"in",source:note}]}]};
    press(check);
    if(valid) {
      await screen.findByText(/file and record matched/);
      screen.getByText(/Applied values and units were not compared, nor were source notes\./);
    } else {
      await screen.findByText(/entry could not be verified/);
      assert.equal(screen.queryByText(/matched/),null);
    }
  }
});

example("only a unique readable record key matches, even with an identical diagnostic label",async()=>{
  const row={...choice.records[0],name:"Record 1"};
  let records=[row];
  const {source}=await open(()=>({...choice,records,unreadable:[{name:"Record 1",reason:"Missing name"}]}));
  source.uses=[{...uses[0],origin:{...uses[0].origin,record:"Record 1"}}];
  await list();
  press(check);
  await screen.findByText(/file and record matched/);
  records=[];
  press(check);
  await screen.findByText(/entry could not be verified/);
  assert.equal(screen.queryByText(/file and record matched/),null);
});

example("same digest alone cannot override a different version or file on a recorded row",async()=>{
  let answer:unknown;
  const {session}=await open(()=>answer);
  const before=session.snapshot();
  await list();
  for(const change of [{version:" 3"},{file:"other.json"}]){
    answer={...choice,...change};
    press(check);
    await screen.findByText(/did not match/);
    answer=choice;
    press(check);
    await screen.findByText(/file and record matched/);
  }
  press("Hide library sources for state 1");
  await ruleList();
  for(const change of [{version:"4"},{version:""},{file:"other.json"},{name:"Blue "}]){
    answer={...saved,...change};
    press("Check pack for run 1");
    await screen.findByText(/did not match/);
    answer=saved;
    press("Check pack for run 1");
    await screen.findByText(/saved pack matched/);
  }
  answer=null;
  press("Check pack for run 1");
  await screen.findByText(/Cancelled/);
  assert.equal(screen.queryByText(/matched/),null);
  assert.equal(session.snapshot(),before);
});

example("the menu can identify a file but cannot report a match or retain its label across opens",async()=>{
  const {session}=await trial(both);
  const {directCommands}=registerPanels([panel]);
  const start=directCommands.get("inspect_rule_source")!;
  const before=session.snapshot();
  const receipt=start(session.snapshot).complete({...saved,name:"\uFEFF",version:"\u0085v"});
  const detail=receipt.update!(before).note!;
  assert.ok(detail.includes('limits.json · (escaped) "\\uFEFF" · Version (escaped) "\\u0085v"'));
  assert.ok(detail.endsWith(saved.content_sha256));
  assert.doesNotMatch(receipt.message+detail,/match/i);
  assert.equal(receipt.update!({...before,openedAt:(before.openedAt ?? 0)+1}).note,undefined);
  assert.equal(receipt.update!({...before,view:view(2)}).note,undefined);
  assert.match(start(session.snapshot).complete(null).message,/cancelled/);
  for(const reply of [draft,{...saved,file:"path/file.json"},{...saved,version:"\0"},{}]){
    assert.throws(()=>start(session.snapshot).complete(reply),/Cannot verify/);
  }
  assert.equal(session.snapshot(),before);
});

const checkRate="Check source for input 1 in evaluation 1";
const stock={...saved,...library,name:"Plover"} as const;
const rate={field:"spring_stiffness",unit:"N/m",value:7100.000000000001,dof:"UY",source:"  Trial\0  Sample \n"};
const spring={kind:"hanger",name:"Plover",family:"variable_spring_hanger",values:[rate]};
const chosen={...library,records:[spring],unreadable:[]};
const input={input_id:"rate",source:stock,value:{value:rate.value,unit:rate.unit},
  origin:{record:"Plover",field:rate.field,dof:"UY" as const,note:rate.source}};
const row={rule:"trial",case:"A",basis:"load_case" as const,outcome:"within" as const,value:{value:-0,unit:"1"},
  limit:{value:1,unit:"1"},ordinal:0,inputs:[input]};

async function evaluations(answer:()=>unknown, first:Extract<Page,{kind:"evaluations"}>["rows"][number]=row){
  const api=await open(name=>{assert.equal(name,"open_library");return answer();});
  api.source.runs=runs.map(run=>({...run,count:5}));
  api.source.evals=Array.from({length:5},(_,ordinal)=>({...first,ordinal}));
  await ruleList();
  press("Inspect run 1");
  await screen.findByText("Evaluation 1 · Rule trial");
  return api;
}

example("one personal choice checks the exact field, note, unit, value and supplied axis",async()=>{
  let reply:unknown=chosen;
  const {pages,session}=await evaluations(()=>reply);
  const before=session.snapshot();
  press(checkRate);
  await screen.findByText(/recorded input matched/);
  assert.deepEqual(pages.at(-1),pages.at(-2));
  for(const patch of [{value:7100},{unit:"kN/m"},{source:rate.source.trim()},
    {source:rate.source.replace("  Sample"," Sample")},{source:rate.source.replace("\0","\\u0000")},{dof:"UX"}]){
    reply={...chosen,records:[{...spring,values:[{...rate,...patch}]}]};
    press(checkRate);
    await screen.findByText(/recorded input differs/);
    assert.equal(screen.queryByText(/recorded input matched/),null);
  }
  for(const records of [[],[spring,spring],[{...spring,name:"Different"}],[{...spring,values:[rate,rate]}],
    [{...spring,kind:"material"}],[{...spring,values:[{...rate,dof:null}]}],[{...spring,values:[{...rate,field:"other"}]}]]){
    reply={...chosen,records,unreadable:[{name:"Plover"}]};
    press(checkRate);
    await screen.findByText(/could not be verified/);
  }
  for(const part of [{file:"other.json"},{version:"3 "},{content_sha256:sha("d")}]){
    reply={...chosen,...part};
    press(checkRate);
    await screen.findByText(/did not match/);
  }
  reply=null;
  const n=pages.length;
  press(checkRate);
  await screen.findByText(/Cancelled/);
  assert.equal(pages.length,n);
  assert.equal(session.snapshot(),before);
});

example("a new evaluation or reading at the same index cannot inherit a match",async()=>{
  const {source}=await evaluations(()=>chosen);
  const other={...input,input_id:"other"};
  for(const patch of [{rule:"other"},{case:"B"},{basis:"combination" as const},{outcome:"exceeding" as const},
    {value:{...row.value,value:0}},{limit:null},{inputs:[other]},{inputs:[input,other]},
    {inputs:[{...input,source:{...stock,file:"another.json"}}]},
    {inputs:[{...input,value:{...input.value,value:7100}}]},
    {inputs:[{...input,origin:{...input.origin,dof:"UX" as const}}]},
    {inputs:[{...input,origin:{...input.origin,note:"different"}}]}]){
    source.evals=source.evals.map(item=>({...item,...patch}));
    press(checkRate);
    await screen.findByText(/recorded source changed/);
    assert.equal(screen.queryByText(/recorded input matched/),null);
    source.evals=Array.from({length:5},(_,ordinal)=>({...row,ordinal}));
  }
});

example("late choices and rereads retire when the selected evaluation or project goes away",async()=>{
  for(const phase of ["choice","reread"]) for(const event of ["run","page","project","reopen","stop","release","hide"]){
    const pending=pendingReply();
    const {source,session,emit,again,pages,unmount}=await evaluations(()=>phase==="choice" ? pending.promise : chosen);
    if(phase==="reread") source.delay=pending;
    const n=pages.length;
    press(checkRate);
    await screen.findByText("Checking file…");
    assert.equal(pages.length,n+Number(phase==="reread"));
    source.delay=undefined;
    if(event==="run"){
      press("Back to rule runs");
      await screen.findByText("Inspect run 2");
      press("Inspect run 2");
      await screen.findByText(checkRate);
    }else if(event==="page"){
      press("Next evaluations");
      await screen.findByText("Evaluation 5 · Rule trial");
    }else if(event==="project"){
      emit({event:"view",view:{...view(2),state:"model-1"},opened_at:2});
      again();
      await read("Project history");
    }else if(event==="reopen"){
      const before=session.snapshot();
      session.snapshot=()=>({...before,openedAt:1});
      again();
      await read("Project history");
      await ruleList();
      press("Inspect run 1");
      await screen.findByText(checkRate);
    }else if(event==="stop") press("Stop checking");
    else if(event==="release") unmount();
    else act(()=>{window.dispatchEvent(new window.Event("pagehide"));});
    const count=pages.length;
    await act(async()=>pending.resolve(chosen));
    assert.equal(pages.length,count);
    assert.equal(screen.queryByText(/matched|Checking file|Cannot verify/),null);
    cleanup();
  }
});

example("the recorded field selects one of two equal readings without inferring a substitute",async()=>{
  const value={value:875,unit:"N"};
  const origin={record:"Plover",field:"hot_load",note:"Trial"};
  const cold={...value,field:"cold_load",source:"Trial",dof:null};
  const hot={...cold,field:"hot_load"};
  let values=[cold];
  await evaluations(()=>({...chosen,records:[{...spring,values}]}),
    {...row,inputs:[{...input,value,origin}]});
  press(checkRate);
  await screen.findByText(/could not be verified/);
  values=[cold,{...hot,source:"Other"}];
  press(checkRate);
  await screen.findByText(/recorded input differs/);
  values=[cold,hot];
  press(checkRate);
  await screen.findByText(/recorded input matched/);
});

example("a recorded section input keeps the exact field and unit when the library is chosen",async()=>{
  const value={value:10,unit:"mm"};
  const origin={record:"Finch",field:"wall_thickness",note:"Trial"};
  await evaluations(()=>choice,{...row,inputs:[{input_id:"wall",source:{...stock,name:"Finch"},value,origin}]});
  press(checkRate);
  await screen.findByText(/recorded input matched/);
});

example("negative zero is distinct and another field with the recorded value cannot substitute",async()=>{
  const field="variation_limit";
  const value={value:-0,unit:"1"};
  const zero={...value,field,source:"Trial",dof:null};
  let reply={...chosen,records:[{...spring,values:[{...zero,value:0},{...zero,field:"other"}]}]};
  await evaluations(()=>reply,{...row,inputs:[{...input,value,origin:{record:"Plover",field,note:"Trial"}}]});
  press(checkRate);
  await screen.findByText(/recorded input differs/);
  reply={...chosen,records:[{...spring,values:[zero]}]};
  press(checkRate);
  await screen.findByText(/recorded input matched/);
});

example("earlier runs can check only a saved or original file, never infer the input",async()=>{
  const first={input_id:"old",source:stock,value:input.value};
  const edited={...draft,opened_from:[stock.file,stock.content_sha256] as [string,string]};
  await evaluations(()=>chosen,{...row,inputs:[first,{...first,input_id:"edited",source:edited},
    {...first,input_id:"new",source:{...edited,opened_from:null}}]});
  press(checkRate);
  await screen.findByText(/Only the file matched/);
  press("Check source for input 2 in evaluation 1");
  await screen.findByText(/Only the original file matched/);
  assert.equal(screen.queryByText("Check source for input 3 in evaluation 1"),null);
  assert.equal(screen.queryByText(/recorded input matched/),null);
});

import { act, assert, example, press, read, render, screen } from "../model-file/test/window.js";
import { cleanup } from "@testing-library/react";
import { service, trial, view } from "../../test/session.js";
import { offered, original, pendingReply, result, states, warnings } from "./fixture.js";
import panel, { HistoryPanel } from "./HistoryPanel.js";
import { registerPanels } from "../../panels.js";
import { readSources, sourceLabel, type RuleRun, type Source } from "./sourcePage.js";

const sha = (digit:string) => digit.repeat(64);
const old:Source = {source:"saved", name:"Trial", file:"same.rules", version:"3", content_sha256:sha("a")};
const edited:Source = {source:"draft", name:"Trial", version:"3", content_sha256:sha("b"), opened_from:[old.file,sha("a")]};
const sources:Source[] = [old, edited, {...old,content_sha256:sha("b")}, {...edited,version:"",opened_from:null}];
const runs:RuleRun[] = sources.map((source,i) => ({
  source,run:sha(String(i+1)),count:i===1?5:1,recorded:"2026-12-29T01:02:03Z",
}));
const library = {record:"section-2", record_kind:"section", field:"wall_thickness",
  origin:{kind:"library", file:"stock.json", version:"7", content_sha256:sha("c"), record:"Finch"}};
const amount = (value:number) => ({value,unit:"MPa"});
const evaluation = {ordinal:0, rule:"upper", case:"A", basis:"load_case", outcome:"within", value:amount(90), limit:amount(100), inputs:[]};
type Args = {state:string; query:{kind:string; offset:number; limit:number; run?:string}};
const answer = (args:Args, rows:unknown[]) => ({...args,project_revision:1, current:false, more:false, rows});

async function open(source:(args:Args) => unknown) {
  const started = await trial({...offered,read_project_sources:service("Sources")});
  const {session}=started;
  const sent:Args[]=[];
  session.send=async(name,args,expected)=>{
    const request=JSON.parse(args);
    if (name==="read_project_history") return {revision:expected!.model,states};
    if (name==="read_project_page") return result(request);
    if (name==="read_project_warnings") return warnings(request);
    assert.equal(name,"read_project_sources");
    assert.equal(expected?.model,1);
    sent.push(request);
    return source(request);
  };
  const changed = () => assert.fail("Source inspection changed the current selection");
  const panel = () => <HistoryPanel session={session} snapshot={session.snapshot()} close={changed}
    onSelect={changed} onLocateResult={changed} selected={{kind:"node",id:"b"}}/>;
  const tree=render(panel());
  await read("Project history");
  return {...started,sent,again:()=>tree.rerender(panel())};
}

example("each unsolved state can show its own library sources without opening a file",async()=>{
  let fail=true;
  const {sent}=await open(args=>{
    if (fail) throw Error("Memory refused");
    return answer(args,[library,{...library,field:null,origin:{...library.origin,content_sha256:sha("d")}}]);
  });
  assert.equal(sent.length,0);
  press("Show library sources for state 2");
  await screen.findByRole("alert");
  assert.ok(screen.queryByText("No library sources recorded.")===null);
  fail=false;
  press("Retry sources");
  await screen.findByText("section · section-2 · wall_thickness");
  screen.getByText("section · section-2 · Whole record");
  assert.equal(screen.getAllByText("stock.json · Record Finch").length,2);
  assert.equal(screen.getAllByText("Version 7").length,2);
  for (const digit of ["c","d"]) screen.getByText("SHA-256 " + sha(digit));
  assert.deepEqual(sent[0],{state:states[1].state,query:{kind:"library",offset:0,limit:4}});
  assert.deepEqual(sent[1],sent[0]);
  press("Hide library sources for state 2");
  assert.ok(screen.queryByText(/stock.json/)===null);
});

example("same-labelled runs retain their original file or draft on every page",async()=>{
  const {sent}=await open(args=>{
    if (args.query.kind==="runs") return answer(args,runs);
    const item=runs.find(row=>row.run===args.query.run)!;
    const {offset}=args.query;
    const rows=Array.from({length:Math.min(4,item.count-offset)},(_,i)=>({
      ...evaluation, ordinal:offset+i, rule:"upper-"+(offset+i),
      ...(item.source===edited && {outcome:"exceeding",limit:amount(80)}),
      inputs:i===0?[{input_id:"stock",value:amount(90),source:{...old,file:"stock.json",name:"Finch"}}]:[],
    }));
    return {...answer(args,rows),source:item.source,more:offset+rows.length<item.count};
  });
  press("Inspect solve 1.1");
  await read("Recorded rows");
  assert.equal(sent.length,0);
  press("Show rule runs");
  await screen.findByText("Never-saved draft");
  screen.getByText("Unsaved draft");
  screen.getByText("Opened from same.rules");
  screen.getByText("Original file SHA-256 " + sha("a"));
  screen.getByText(/Unlabelled/);
  assert.equal(screen.getAllByText("Saved file · same.rules").length,2);
  press("Inspect run 1");
  await screen.findByText("Within · Value 90 MPa · Limit 100 MPa");
  screen.getByText("Library input · stock");
  screen.getByText("Recorded value · 90 MPa");
  screen.getByText(/Exact field unknown/);
  screen.getByText("Saved file · stock.json");
  press("Back to rule runs");
  await screen.findByText("Never-saved draft");
  press("Inspect run 2");
  await screen.findByText("Evaluation 1 · Rule upper-0");
  press("Next evaluations");
  await screen.findByText("Evaluation 5 · Rule upper-4");
  screen.getByText("Exceeding · Value 90 MPa · Limit 80 MPa");
  screen.getByText("Unsaved draft");
  screen.getByText("Run " + runs[1].run);
  screen.getByText("SHA-256 " + sha("b"));
  assert.deepEqual(sent.at(-1),{state:original.state,query:{kind:"evaluations",solve:original.solve,
    revision:original.revision,run:runs[1].run,offset:4,limit:4}});
  press("Previous evaluations");
  await screen.findByText("Evaluation 1 · Rule upper-0");
  assert.equal(await read("Recorded solve"),"First solve");
});

example("an unavailable source page does not hide earlier runs or fabricate an outcome",async()=>{
  let failed=true;
  await open(args=>{
    if(args.query.kind==="runs") {
      return args.query.offset ? answer(args,[{...runs[0],run:sha("5")}]) : {...answer(args,runs),more:true};
    }
    if(failed) return {...answer(args, [evaluation]),source:sources[2]};
    return {...answer(args,[{...evaluation,outcome:"no_outcome",value:null,limit:null,case:null,basis:null}]),source:old};
  });
  press("Inspect solve 1.1");
  await read("Recorded rows");
  press("Show rule runs");
  await screen.findByText("Next runs");
  press("Next runs");
  await screen.findByText("Inspect run 5");
  press("Inspect run 5");
  await screen.findByRole("alert");
  assert.ok(screen.queryByText(/Within · Value/)===null);
  failed=false;
  press("Retry sources");
  await screen.findByText("No outcome");
  screen.getByText("No case recorded");
  press("Back to rule runs");
  await screen.findByText("Inspect run 5");
  press("Previous runs");
  await screen.findByText("Inspect run 1");
});

example("a stale or substituted answer cannot supply an evaluation, even with the same label",async()=>{
  const {session}=await trial({read_project_sources:service("Sources")});
  const request={session,revision:2,state:original.state,solve:original,selected:runs[0],offset:0};
  const query={kind:"evaluations",solve:original.solve,revision:original.revision,run:runs[0].run,offset:0,limit:4};
  const correct={project_revision:2,state:original.state,current:false,query,source:old,more:false,rows:[evaluation]};
  session.send=async()=>correct;
  assert.equal((await readSources(request)).kind,"evaluations");
  for (const wrong of [
    {state:"other"}, {current:true}, {project_revision:1}, {more:true}, {source:edited}, {source:sources[2]},
    ...[{solve:"wrong"},{revision:2},{run:runs[2].run},{offset:1},{limit:2}].map(change=>({query:{...query,...change}})),
    {rows:[]}, {rows:[{...evaluation,ordinal:1}]}, {rows:[{...evaluation,outcome:"unknown"}]},
    {rows:[{...evaluation,outcome:"no_outcome",value:null}]},
    {rows:[{...evaluation,outcome:"no_outcome",limit:null}]},
    {rows:[{...evaluation,rule:"\u0085"}]}, {rows:[{...evaluation,case:"A\0B"}]},
    {rows:[{...evaluation,inputs:[{input_id:"\u0085",value:amount(1),source:old}]}]},
    {rows:[{...evaluation,inputs:[{input_id:"stock",value:amount(1),source:{...old,file:"folder/stock.json"}}]}]},
  ]){
    session.send=async()=>({...correct,...wrong});
    await assert.rejects(readSources(request));
  }
});

example("source identities use the native blank and file-name rules and reserve empty for unlabelled packs",async()=>{
  const {session}=await trial({read_project_sources:service("Sources")});
  const request={session,revision:1,state:original.state,offset:0};
  for (const change of [
    {version:" "},{version:"\t\u0085"},{version:"v\0x"},{name:"\u0085"},{name:"a\0b"},
    {file:"\ufeff"},{file:"\u0085..\ufeff"},{file:"limits\0.json"},
  ]) {
    session.send=async(_,args)=>answer(JSON.parse(args),[{...runs[0],source:{...old,...change}}]);
    await assert.rejects(readSources({...request,solve:original}));
  }
  for (const change of [{file:"\u0085.\ufeff"},{file:"stock\0.json"},{version:"\u0085"},{record:"A\0B"}]) {
    session.send=async(_,args)=>answer(JSON.parse(args),[{...library,origin:{...library.origin,...change}}]);
    await assert.rejects(readSources(request));
  }
  await open(args=>answer(args,[{...runs[0],source:{...old,version:"\ufeff"}},runs[3]]));
  press("Inspect solve 1.1");
  await read("Recorded rows");
  press("Show rule runs");
  await screen.findByText("Never-saved draft");
  assert.equal(screen.getAllByText(/Unlabelled/).length,1);
  screen.getByText('Version (escaped) "\\uFEFF"');
});

const tooLarge="The recorded sources exceed the page size. Request fewer rows.";

example("a size refusal narrows only the selected page and navigation preserves every ordinal",async()=>{
  const {sent}=await open(args=>{
    const {kind,offset,limit}=args.query;
    if (kind==="runs") return answer(args,runs);
    if (limit>2) throw tooLarge;
    if (offset===2 && limit>1) throw Error(tooLarge);
    const rows=Array.from({length:Math.min(limit,5-offset)},(_,i)=>({...evaluation,ordinal:offset+i}));
    return {...answer(args,rows),source:edited,more:offset+rows.length<5};
  });
  press("Inspect solve 1.1");
  await read("Recorded rows");
  press("Show rule runs");
  await screen.findByText("Inspect run 2");
  press("Inspect run 2");
  await screen.findByText("1–2 of 5");
  press("Next evaluations");
  await screen.findByText("3–3 of 5");
  assert.deepEqual(sent.slice(1).map(({query})=>[query.run,query.offset,query.limit]),
    [[runs[1].run,0,4],[runs[1].run,0,2],[runs[1].run,2,2],[runs[1].run,2,1]]);
  press("Next evaluations");
  await screen.findByText("4–4 of 5");
  press("Previous evaluations");
  await screen.findByText("3–3 of 5");
  press("Previous evaluations");
  await screen.findByText("1–2 of 5");
  screen.getByText("Evaluation 1 · Rule upper");
  screen.getByText("Evaluation 2 · Rule upper");
  press("Back to rule runs");
  await screen.findByText("Inspect run 4");
  assert.equal(sent.at(-1)?.query.limit,4);
});

example("an oversized single row stays distinct from unverifiable history and allows going back",async()=>{
  const {sent}=await open(args=>{
    if (args.query.offset) throw tooLarge;
    return {...answer(args,runs),more:true};
  });
  press("Inspect solve 1.1");
  await read("Recorded rows");
  press("Show rule runs");
  await screen.findByText("Next runs");
  press("Next runs");
  assert.match((await screen.findByRole("alert")).textContent!,/too large/i);
  assert.deepEqual(sent.map(({query})=>[query.offset,query.limit]),[[0,4],[4,4],[4,2],[4,1]]);
  press("Previous runs");
  await screen.findByText("Inspect run 4");
});

example("only a current, exact size refusal can trigger another read",async()=>{
  const wait=pendingReply();
  let first=true;
  const {sent}=await open(()=>{
    if (!first) return wait.promise;
    first=false;
    throw tooLarge+" private text";
  });
  press("Show library sources for state 1");
  assert.match((await screen.findByRole("alert")).textContent!,/Cannot verify/);
  assert.equal(sent.length,1);
  press("Retry sources");
  await screen.findByText("Reading library sources…");
  press("Hide library sources for state 1");
  await act(async()=>wait.reject(tooLarge));
  assert.equal(sent.length,2);
  assert.ok(screen.queryByRole("alert")===null);
});

example("a late source read is retired on solve change or project replacement",async()=>{
  for(const replace of [true,false]){
    const wait=pendingReply();
    const {sent,emit,again}=await open(()=>wait.promise);
    press("Inspect solve 1.1");
    await read("Recorded rows");
    press("Show rule runs");
    await screen.findByText("Reading runs…");
    if (replace) {
      emit({event:"view",view:view(2),opened_at:2});
      again();
      await read("Project history");
    } else {
      press("Back to history");
      press("Inspect solve 1.2");
      await read("Recorded rows");
    }
    await act(async()=>wait.resolve(answer(sent[0],runs)));
    assert.ok(screen.queryByText(/same.rules/)===null);
    assert.ok(screen.queryByRole("alert")===null);
    cleanup();
  }
});

const inputSource = {...old,name:"Finch\u200b🪶",file:"birds.lib",version:" v3\t",content_sha256:sha("c")};
const load = {input_id:"load",source:inputSource,value:{value:875,unit:"N"},
  origin:{record:inputSource.name,field:"cold_load",note:"  Δ\0note\n\\u0000🪶  "}};
const spring = {...load,input_id:"rate",value:{value:7100.000000000001,unit:"N/m"},
  origin:{...load.origin,field:"spring_stiffness",dof:"UY",note:"Catalogue"}};

example("equal library quantities identify their exact fields under the selected evaluation",async()=>{
  const pair=[runs[0],{...runs[2],source:old}];
  await open(args=>{
    if (args.query.kind==="runs") return answer(args,pair);
    const field=args.query.run===pair[0].run ? "cold_load" : "hot_load";
    return {...answer(args,[{...evaluation,inputs:[{...load,origin:{...load.origin,field}},spring]}]),source:old};
  });
  press("Inspect solve 1.1");
  await read("Recorded rows");
  press("Show rule runs");
  for (const [i,field] of ["cold_load","hot_load"].entries()) {
    await screen.findByText("Inspect run "+(i+1));
    press("Inspect run "+(i+1));
    await screen.findByText("Evaluation 1 · Rule upper");
    const input=screen.getByText("Library input · load").parentElement!;
    const rate=screen.getByText("Library input · rate").parentElement!;
    assert.ok(input.textContent!.includes("Field · "+field));
    assert.ok(!input.textContent!.includes("axis"));
    for (const text of [
      "Recorded value · 875 N",'Record · (escaped) "Finch\\u200B🪶"',"Saved file · birds.lib",
      'Version (escaped) "\\u0020v3\\t"',"SHA-256 "+sha("c"),
      'Source note · (escaped) "\\u0020\\u0020Δ\\u0000note\\n\\\\u0000🪶\\u0020\\u0020"',
    ]) assert.ok(input.textContent!.includes(text),text);
    assert.ok(rate.textContent!.includes("Recorded value · 7100.000000000001 N/m"));
    assert.ok(rate.textContent!.includes("Field · spring_stiffness"));
    assert.ok(rate.textContent!.includes("Supplied spring axis · UY"));
    assert.ok(rate.textContent!.includes("Source note · Catalogue"));
    press("Back to rule runs");
  }
});

example("an older draft retains its signed zero and source without suggesting a selection",async()=>{
  const legacy={input_id:"cold_load",source:edited,value:{value:-0,unit:"N"}};
  await open(args=>args.query.kind==="runs" ? answer(args,[runs[0]]) :
    {...answer(args,[{...evaluation,inputs:[legacy]}]),source:old});
  press("Inspect solve 1.1");
  await read("Recorded rows");
  press("Show rule runs");
  await screen.findByText("Inspect run 1");
  press("Inspect run 1");
  await screen.findByText("Library input · cold_load");
  screen.getByText("Recorded value · −0 N");
  screen.getByText("Unsaved draft");
  screen.getByText(/Exact field unknown/);
  assert.ok(!screen.queryByText(/Record ·|Field ·|Source note ·|Supplied spring axis/));
});

example("a literal escape, a control and an invisible character remain distinguishable",async()=>{
  const labels=["A","A\u200B","A\\u200B",'(escaped) "A\\u200B"',"A\0","A\\u0000","A\n","A\\n",
    "A\u202E","A\u{E0100}","A\u00A0","A "];
  assert.equal(new Set(labels.map(sourceLabel)).size,labels.length);
  assert.equal(sourceLabel("A\u{E0100}"),'(escaped) "A\\uDB40\\uDD00"');
  assert.equal(sourceLabel("A\u200B"),'(escaped) "A\\u200B"');
  assert.equal(sourceLabel("A\u202E"),'(escaped) "A\\u202E"');
});

example("edge and consecutive spaces survive collapsing text and round-trip literal escapes",async()=>{
  const prefix="(escaped) ";
  const labels=[" a","  a","a ","a  ","a  b","a   b","a\\u0020b",'(escaped) "a\\u0020b"',
    " x\\u0020  y ","🪶  one two\n", "a"+" ".repeat(8000)+"b"];
  for (const value of labels) {
    const label=sourceLabel(value);
    assert.equal(label.replace(/ +/g," "),label);
    assert.equal(label.startsWith(prefix) ? JSON.parse(label.slice(prefix.length)) : label,value);
  }
  assert.equal(sourceLabel("two words"),"two words");
  assert.equal(sourceLabel(" two words "),'(escaped) "\\u0020two words\\u0020"');
  assert.equal(sourceLabel("a\\u0020b"),"a\\u0020b");
});

example("evaluation headers and the command notice distinguish two spaces from three",async()=>{
  const {session}=await trial();
  const inspect=registerPanels([panel]).directCommands.get("inspect_rule_source")!;
  const selected={...runs[0],count:2};
  const rows=[2,3].map((n,ordinal)=>{
    const gap=" ".repeat(n);
    return {...evaluation,ordinal,rule:"r"+gap+"1",case:"c"+gap+"1",value:{value:90,unit:"M"+gap+"Pa"}};
  });
  await open(args=>args.query.kind==="runs"?answer(args,[selected]):{...answer(args,rows),source:old});
  press("Inspect solve 1.1");
  await read("Recorded rows");
  press("Show rule runs");
  await screen.findByText("Inspect run 1");
  press("Inspect run 1");
  await screen.findByRole("list",{name:"Recorded evaluations"});
  for (const [i,row] of rows.entries()) {
    const escaped="\\u0020".repeat(i+2);
    screen.getByText('Evaluation '+(i+1)+' · Rule (escaped) "r'+escaped+'1"');
    screen.getByText('Case · (escaped) "c'+escaped+'1"');
    screen.getByText('Within · Value 90 (escaped) "M'+escaped+'Pa" · Limit 100 MPa');
    const receipt=inspect(session.snapshot).complete({...old,file:row.rule+".json",name:row.case,version:row.value.unit});
    const note=receipt.update!(session.snapshot()).note!;
    assert.ok(note.startsWith('(escaped) "r'+escaped+'1.json" · (escaped) "c'+escaped+'1" · Version (escaped) "M'+escaped+'Pa"'));
  }
});

example("incomplete or contradictory recorded inputs invalidate the entire evaluation page",async()=>{
  const {session}=await trial({read_project_sources:service("Sources")});
  const request={session,revision:1,state:original.state,solve:original,selected:runs[0],offset:0};
  const page=(inputs:unknown[])=>{
    session.send=async(_,args)=>({...answer(JSON.parse(args),[{...evaluation,inputs}]),source:old});
    return readSources(request);
  };
  await page([load,spring]);
  await page([{...load,origin:{...load.origin,note:"\0"}}]);
  const {origin,...legacy}=load;
  const wrong=[
    null, {...load,input_id:" padded"}, {...load,origin:null}, {...load,field:"hot_load"},
    {...load,source:edited}, {...load,source:{...inputSource,version:""}},
    {...load,source:{...inputSource,file:"../birds.lib"}}, {...load,source:{...inputSource,content_sha256:"a"}},
    ...[null,{},amount(NaN),amount(Infinity),{value:1,unit:" "},{value:1,unit:"a\0b"}].map(value=>({...load,value})),
    ...[{record:"Finch🪶"},{field:""},{field:"Cold_load"},{field:"cold\nload"},{note:"\u0085"},{note:"\uD800"},
      {note:null},{dof:"UX"},{dof:null},{field:"spring_stiffness"},{field:"spring_stiffness",dof:"RX"}]
      .map(change=>({...load,origin:{...origin,...change}})),
  ];
  for (const input of wrong) await assert.rejects(page([input]));
  await assert.rejects(page([load,load]));
  await assert.rejects(page([spring,legacy]));
  await assert.rejects(page(Array.from({length:129},(_,i)=>({...load,input_id:String(i)}))));
});

example("a repeated input cannot change identity, note or sign between rows of one page",async()=>{
  const {session}=await trial({read_project_sources:service("Sources")});
  const request={session,revision:1,state:original.state,solve:original,selected:{...runs[0],count:2},offset:0};
  const first={...load,value:{value:-0,unit:"N"}};
  const page=(second:unknown)=>{
    const rows=[first,second].map((input,ordinal)=>({...evaluation,ordinal,inputs:[input]}));
    session.send=async(_,args)=>({...answer(JSON.parse(args),rows),source:old});
    return readSources(request);
  };
  await page(structuredClone(first));
  await page({...first,input_id:"another",origin:{...first.origin,field:"hot_load"}});
  for (const change of [
    {value:{value:0,unit:"N"}}, {source:{...first.source,content_sha256:sha("f")}},
    {origin:{...first.origin,field:"hot_load"}}, {origin:{...first.origin,note:"other"}},
  ]) await assert.rejects(page({...first,...change}));
});

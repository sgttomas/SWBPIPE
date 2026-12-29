import { act, assert, example, press, read, render, screen, waitFor } from "../model-file/test/window.js";
import { useRef, useState } from "react";
import { fireEvent, renderHook, within } from "@testing-library/react";
import { outcome, service, trial, view as modelView } from "../../test/session.js";
import { ResultsPanel } from "../results/ResultsPanel.js";
import { columns, page as currentPage, row } from "../results/test/page.js";
import { firstView } from "../result-export/csvTable.js";
import { useModelSelection, type LocateResult, type Location } from "../workspace/modelSelection.js";
import { offered, original, pendingReply, result, second, states, warnings } from "./fixture.js";
import { HistoryPanel } from "./HistoryPanel.js";
import { RecordedResults, type Page } from "./RecordedResults.js";
import { recordedLocation, type DrawingLink } from "./useRecordedLocation.js";

async function setup() {
  const {session,emit}=await trial({...offered,read_project_drawing:service("Drawing"),
    read_view_array:service("Preview"),prepare_result_table:service("Results")});
  const view=firstView();
  const base=result({...original,query:view});
  const page:Page={...base,columns,located:null,
    names:{...base.names,weight:{kind:"case",name:"Weight"}}};
  const {identity}=page;
  const basis={ref_type:"load_case",ref_id:"weight"};
  const fields=(values:Record<string,string>)=>Object.fromEntries(Object.entries(values).map(([key,value])=>[key,{entered:{value}}]));
  const model={
    geometry:{revision:1,points:[{id:"a",metres:[...page.places.fixed.metres]}],
      connections:[{kind:"support",id:"fixed",nodes:{node:"a"}}],ends:[]},
    document:{project:{kind:"project",id:"project",fields:{}},records:[
      {kind:"support",id:"fixed",fields:fields({node:"a",name:"Rack A",number:"A2"})},
      {kind:"case",id:"weight",fields:fields({name:"Weight"})},
    ]},
  };
  const entries=Array.from({length:10},(_,ordinal)=>({ordinal,shown:"-0.493647 mm",si_shown:"-0.000493647 m",
    si_unit:"m",si_value:-0.0004936472,row:{id:"reading-"+ordinal,entity_ref:"fixed",kind:"movement",value:-0.4936472,
      source_result_refs:["input"],unit:"mm",basis_ref:basis,metadata:{component:"Y",coordinate_system:"global",location:"node"}}}));
  const group={quantity:"Movement",sign:"Signed in Y",place:"support",combine:"signed_component"};
  const names=structuredClone(page.names);
  session.send=async(name,text,expected)=>{
    if (name==="read_project_page") return page;
    assert.equal(name,"read_project_drawing");
    assert.equal(expected?.model,1);
    const {query,ordinal,id,...source}=JSON.parse(text);
    assert.deepEqual(source,identity);
    const common={identity,project_revision:1,current:false,ordinal,id};
    if (query.view==="geometry") return {...common,...model,...identity,
      quantities:[{...group,kind:"movement",basis,count:10}]};
    return {...common,page:{...query.page,kind:"movement",basis,total:10,next:null,names,array:{...group,identity,entries}}};
  };
  const locate=()=>recordedLocation(session,1,original,page,page.rows[1],new AbortController().signal);
  return {session,emit,view,page,model,names,entries,locate,group};
}

example("a recorded row at the live revision keeps the live selection and its own result request",async()=>{
  const {session,emit,locate}=await setup();
  emit({event:"outcome",revision:1,current:true,report:outcome("live",1)});
  const ui=renderHook(()=>useModelSelection(session,session.snapshot()));
  const state=()=>ui.result.current;
  const before=session.snapshot();
  const live={key:{kind:"node",id:"N"},source:{solve:"live",revision:1,state:"model-1"}};
  act(()=>state().locate(live));
  const location=await locate();
  assert.ok(location?.recorded);
  assert.equal(location.reading?.sign,"Signed in Y");
  assert.equal(location.recorded.id,"reading-1");
  for (const mismatch of [{windowKey:0},{openedAt:1},{projectRevision:2},{id:"reading-0"},{ordinal:0}]) {
    const recorded={...location.recorded,...mismatch};
    act(()=>state().locate({...location,recorded}));
    assert.equal(state().request,live);
    assert.equal(state().drawingNavigation,1);
  }
  act(()=>state().locate(location));
  assert.equal(state().request,location);
  assert.equal(state().selected,live.key);
  act(()=>state().locate(undefined,live));
  assert.equal(state().request,location);
  act(()=>state().locate(undefined,undefined,"earlier-only"));
  assert.equal(state().request,live);
  act(()=>state().locate(location));
  act(()=>state().returnToModel());
  assert.equal(state().request,live);
  act(()=>state().locate(undefined,undefined,"earlier-only"));
  assert.equal(state().request,live);
  act(()=>state().locate(undefined,location));
  assert.equal(state().request,live);
  assert.equal(session.snapshot(),before);
  session.close();
});

async function historyTrial(mode="") {
  const {session,emit,page,locate,entries}=await setup();
  if (mode) Object.assign(entries[2],{shown:"160 mm",si_shown:"0.16 m",si_value:0.16,row:{...entries[2].row,value:160}});
  const replacement=await locate();
  assert.ok(replacement?.recorded);
  const send=session.send;
  session.send=async(name,text,expected)=>{
    const revision=expected?.model ?? 1;
    if (name==="read_project_history") return {revision,states};
    if (name==="read_project_warnings") return warnings(JSON.parse(text),[],revision);
    if (name==="read_project_page") {
      const reply=result(JSON.parse(text),revision);
      if (mode && reply.rows[2]) {
        const row=reply.rows[2];
        row.value=160;
        row.cells[6]="160";
        row.cells[8]="160 mm";
      }
      return {...reply,names:page.names};
    }
    const reply=await send(name,text,{model:1});
    return {...reply as object,project_revision:revision};
  };
  emit({event:"outcome",revision:1,current:true,report:outcome("unrelated",1)});
  const revision=mode==="older" ? 2 : 1;
  if (revision===2) emit({event:"view",view:modelView(revision)});
  emit({event:"outcome",revision,current:true,report:outcome("live",revision)});
  const live:Location={key:{kind:"node",id:"b"},source:{solve:"live",revision,state:"model-"+revision},
    reading:{ordinal:5,kind:"movement",quantity:"Movement",station:"node",component:"Y",frame:"global",value:"2 mm"}};
  function Trial() {
    const snapshot=session.snapshot();
    const nav=useModelSelection(session,snapshot);
    return <>
      <button onClick={()=>nav.locate(live)}>Follow live</button>
      <button onClick={()=>nav.locate({...live,source:{solve:"unrelated",revision:1,state:"model-1"}})}>Inspect older</button>
      <button onClick={()=>nav.locate({...live,refresh:true,reading:{...live.reading!,value:"0.002 m"}},live)}>Refresh units</button>
      <button onClick={()=>nav.locate(replacement)}>Follow same row again</button>
      <button onClick={nav.returnToModel}>Dismiss drawing</button>
      <button onClick={()=>nav.locate(undefined)}>Clear selection</button>
      <output aria-label="Live selection">{nav.selected?.id}</output>
      <output aria-label="Linked reading">{nav.request?.source?.solve} {nav.request?.reading?.ordinal} {nav.request?.reading?.value}</output>
      <HistoryPanel session={session} snapshot={snapshot} selected={nav.selected}
        drawingNavigation={mode==="wrapper" ? undefined : nav.drawingNavigation}
        onLocateResult={mode==="wrapper" ? (...args)=>nav.locate(...args) : nav.locate}
        close={()=>assert.fail()}/>
    </>;
  }
  const ui=render(<Trial/>);
  const linked=()=>screen.getByLabelText("Linked reading").textContent?.trim();
  const choose=(ordinal:number)=>fireEvent.click(screen.getByRole("button",{name:new RegExp("^Show recorded row "+ordinal+" ")}));
  async function reload(completed=false) {
    if (completed) emit({event:"outcome",revision:1,current:true,report:outcome("new",1)});
    else emit({event:"preview_discarded",solve:"unrelated"});
    ui.rerender(<Trial/>);
    assert.equal(await read("Recorded rows"),"1–8 of 10");
  }
  await read("Project history");
  press("Follow live");
  press("Inspect solve 1.1");
  await read("Recorded rows");
  assert.equal(linked(),"live 5 2 mm");
  return {session,emit,ui,Trial,linked,choose,reload};
}

for (const action of ["filter","units","page","another solve","new request","dismissed"]) {
  example("History navigation after a preview change respects the linked drawing on "+action,async()=>{
    const {session,linked,choose,reload}=await historyTrial();
    choose(1);
    await waitFor(()=>assert.equal(linked(),"job-1 1 -0.493647 mm"));
    if (action==="new request") press("Follow same row again");
    if (action==="another solve") {
      press("Back to history");
      press("Inspect solve 1.2");
      await read("Recorded rows");
    }
    await reload(action==="units");
    if (action==="dismissed") press("Dismiss drawing");
    if (action==="units") fireEvent.change(screen.getByLabelText("Recorded units"),{target:{value:"si"}});
    else if (action==="page") press("Next");
    else fireEvent.change(screen.getByLabelText("Find a result"),{target:{value:"fixed"}});
    assert.equal(await read("Recorded rows"),action==="units" ? "1–8 of 10" : action==="page" ? "9–10 of 10" : "1–1 of 1");
    assert.equal(linked(),action==="another solve" || action==="new request" ? "job-1 1 -0.493647 mm" : "live 5 2 mm");
    assert.equal(await read("Live selection"),"b");
    session.close();
  });
}

for (const action of ["retry","first row","dismiss","clear","page","switch solve","open project"]) {
  example("a History reload interrupts a pending drawing without replacing the previous reading on "+action,async()=>{
    const {session,linked,choose,reload,emit,ui,Trial}=await historyTrial();
    if (action!=="first row") {
      choose(1);
      await waitFor(()=>assert.equal(linked(),"job-1 1 -0.493647 mm"));
    }
    const before=linked();
    const held=pendingReply(),send=session.send;
    session.send=async(name,text,expected)=>{
      const reply=await send(name,text,expected);
      if (name==="read_project_drawing" && JSON.parse(text).query.view==="group") {
        session.send=send;
        await held.promise;
      }
      return reply;
    };
    choose(2);
    await waitFor(()=>assert.ok(session.send===send));
    assert.ok(screen.getByRole("button",{name:"Cancel location"}));
    await reload(action==="first row");
    const notice=()=>screen.queryByText(/Drawing update interrupted/);
    assert.ok(notice());
    assert.equal(await read("Result ID"),"reading-2");
    assert.equal(linked(),before);
    assert.equal(await read("Live selection"),"b");
    if (action==="retry") {
      await act(async()=>held.resolve(null));
      assert.ok(notice());
      assert.equal(linked(),before);
    }
    if (action==="retry" || action==="first row") {
      press("Retry drawing");
      await waitFor(()=>assert.equal(linked(),"job-1 2 -0.493647 mm"));
    } else if (action==="dismiss") {
      press("Dismiss drawing");
      assert.equal(linked(),"live 5 2 mm");
    } else if (action==="clear") {
      press("Clear selection");
      assert.equal(linked(),"");
    } else if (action==="page") {
      press("Next");
      assert.equal(await read("Recorded rows"),"9–10 of 10");
      assert.equal(linked(),"live 5 2 mm");
    } else if (action==="switch solve") {
      press("Back to history");
      press("Inspect solve 1.2");
      await read("Recorded rows");
    } else {
      emit({event:"view",view:modelView(2),opened_at:2});
      ui.rerender(<Trial/>);
      await read("Project history");
      press("Inspect solve 1.1");
      await read("Recorded rows");
    }
    assert.ok(!notice());
    const after=linked();
    if (action!=="retry") await act(async()=>held.resolve(null));
    assert.equal(linked(),after);
    assert.ok(!notice());
    session.close();
  });
}

for (const mode of ["live","older","first","after notice","page retry","wrapper","units only","cancel retry"]) {
  example("History keeps the selected row and previous drawing separate through "+mode,async()=>{
    const {session,linked,choose,reload,emit,ui,Trial}=await historyTrial(mode);
    if (mode==="older") press("Inspect older");
    else if (mode!=="first" && mode!=="units only") {
      choose(1);
      await waitFor(()=>assert.equal(linked(),"job-1 1 -0.493647 mm"));
    }
    const held=pendingReply(),send=session.send;
    let failed=false;
    session.send=async(name,text,expected)=>{
      if (name==="read_project_page" && mode==="page retry" && !failed) {
        failed=true;
        throw Error("Page unavailable");
      }
      const reply=await send(name,text,expected);
      if (name==="read_project_drawing" && JSON.parse(text).query.view==="group") await held.promise;
      return reply;
    };
    choose(2);
    assert.ok(screen.getByRole("button",{name:"Cancel location"}));
    if (mode==="units only") press("Refresh units");
    if (mode==="after notice" || mode==="cancel retry") await reload(true);
    if (mode==="live" || mode==="first" || mode==="after notice") {
      emit({event:"preview_discarded",solve:"live"});
      ui.rerender(<Trial/>);
    } else if (mode==="page retry") {
      emit({event:"preview_discarded",solve:"unrelated"});
      ui.rerender(<Trial/>);
      fireEvent.click(await screen.findByRole("button",{name:"Retry page"}));
    } else if (mode!=="cancel retry") await reload();
    await read("Recorded rows");
    assert.equal(await read("Recorded value"),"160 mm");
    const prior=mode==="older" ? "live 5 2 mm" : mode==="units only" ? "live 5 0.002 m" :
      mode==="first" ? "" : "job-1 1 -0.493647 mm";
    assert.equal(linked(),prior);
    assert.ok(screen.queryByText(/Drawing update interrupted/));
    if (mode==="cancel retry") {
      press("Retry drawing");
      press("Cancel location");
      assert.ok(screen.getByText("Cancelled"));
      assert.ok(!screen.queryByRole("button",{name:"Retry drawing"}));
    }
    await act(async()=>held.resolve(null));
    assert.equal(linked(),prior);
    if (mode!=="cancel retry") {
      press("Retry drawing");
      await waitFor(()=>assert.equal(linked(),"job-1 2 160 mm"));
    }
    session.close();
  });
}

for (const change of ["run","row","units"]) {
  example("a pending ordinal cannot offer a retry after changing "+change,async()=>{
    const {session,page,view}=await setup();
    const held=pendingReply(),send=session.send;
    let changed=false;
    session.send=async(name,text,expected)=>{
      if (name==="read_project_page") {
        const reply=result(JSON.parse(text));
        if (changed && change==="row") reply.rows[2].cells[10]="different";
        return {...reply,names:page.names};
      }
      const reply=await send(name,text,expected);
      await held.promise;
      return reply;
    };
    function Trial({next}:{next:boolean}) {
      const linked=useRef<WeakRef<Location>>(undefined);
      const [pendingRow,setPendingRow]=useState<DrawingLink["pendingRow"]>();
      return <RecordedResults session={session} revision={1} run={next && change==="run" ? second : original}
        view={next && change==="units" ? {...view,units:"si"} : view} change={()=>{}} ordinal={2} mark={()=>{}}
        drawingLink={{linked,pendingRow,setPendingRow}} onLocate={()=>assert.fail("stale result")} key={String(next)}/>;
    }
    const ui=render(<Trial next={false}/>);
    await read("Recorded rows");
    press("Show recorded in model");
    changed=true;
    ui.rerender(<Trial next/>);
    await read("Recorded rows");
    assert.ok(!screen.queryByText(/Drawing update interrupted/));
    assert.ok(!screen.queryByRole("button",{name:"Retry drawing"}));
    await act(async()=>held.resolve(null));
    session.close();
  });
}

example("a different value, sign, unit, frame, label, source or solved position cannot select a record",async()=>{
  for (const change of ["value","sign","unit","frame","label","sources","coordinate","node","row","missing","inherited"]) {
    const {page,model,entries,locate,session}=await setup();
    const item=entries[1];
    switch (change) {
      case "value": item.row.value=-0.4936471; break;
      case "sign": Object.assign(page.rows[1],{sign:"Unsigned"}); break;
      case "unit": item.row.unit="m"; break;
      case "frame": item.row.metadata.coordinate_system="local"; break;
      case "label": page.names.fixed.name="Live"; break;
      case "sources": item.row.source_result_refs=["other"]; break;
      case "coordinate": model.geometry.points[0].metres[0]=0; break;
      case "node": model.geometry.connections[0].nodes.node="b"; break;
      case "row": item.row.id="different"; break;
      case "missing": model.geometry.points=[]; break;
      case "inherited": page.places=Object.create(page.places); break;
    }
    await assert.rejects(locate(),Error,change);
    session.close();
  }
});

example("one click follows its exact row. Cancel, a newer row and leaving the panel retire pending reads",async()=>{
  const {session,view}=await setup();
  const send=session.send;
  const locations:(Location|undefined)[]=[];
  const ui=render(<RecordedResults session={session} run={original} revision={1} view={view}
    onLocate={next=>locations.push(next)} change={()=>assert.fail()} mark={()=>{}}/>);
  assert.equal(await read("Recorded rows"),"1–8 of 10");
  assert.equal(locations.length,0);
  function choose(ordinal:number) {
    fireEvent.click(screen.getByRole("button",{name:new RegExp("^Show recorded row "+ordinal+" ")}));
  }
  for (const action of ["cancel","replace","leave"]) {
    const held=pendingReply();
    session.send=async(...args)=>{
      session.send=send;
      const reply=await send(...args);
      await held.promise;
      return reply;
    };
    choose(1);
    if (action==="cancel") press("Cancel location");
    else if (action==="replace") {
      choose(2);
      await waitFor(()=>assert.equal(locations[0]?.reading?.ordinal,2));
    } else ui.unmount();
    await act(async()=>held.resolve(null));
    if (action==="cancel") assert.equal(screen.getByRole("status",{name:""}).textContent,"Cancelled");
    assert.equal(locations.length,action==="cancel" ? 0 : 1);
  }
  session.close();
});

example("the first current case click closes a recorded drawing, clears B and keeps the chosen row and notice",async()=>{
  const {session,emit,locate}=await setup();
  emit({event:"outcome",revision:1,current:true,report:outcome("live",1)});
  const recorded=await locate();
  assert.ok(recorded?.recorded);
  const identity={solve:"live",revision:1,state:"model-1"};
  const total={...row(8),cells:[...row(8).cells]};
  total.cells[0]="Case total";
  total.cells[9]="total";
  session.send=async name=>{
    if (name==="prepare_result_table") return currentPage({identity,rows:[row(7),total],total:2});
    assert.equal(name,"read_view_array");
    return {identity,current:true,place:"case",entries:[]};
  };
  const snapshot=session.snapshot();
  function Window() {
    const nav=useModelSelection(session,snapshot);
    return <>
      <button onClick={()=>nav.pick({kind:"node",id:"N-7"})}>Pick B</button>
      <button onClick={()=>nav.locate(recorded)}>Inspect A</button>
      <output aria-label="Live selection">{nav.selected?.id}</output>
      <output aria-label="Inspected solve">{nav.request?.source?.solve}</output>
      <ResultsPanel session={session} snapshot={snapshot} close={()=>assert.fail()}
        selected={nav.selected} onLocateResult={nav.locate}/>
    </>;
  }
  render(<Window/>);
  const table=await screen.findByRole("table",{name:"Solved results"});
  const [,first,second]=within(table).getAllByRole("row");
  press("Pick B");
  press("Inspect A");
  assert.equal(await read("Inspected solve"),original.solve);
  assert.equal(await read("Live selection"),"N-7");
  assert.equal(first.getAttribute("aria-selected"),"true");
  fireEvent.click(second);
  assert.equal(await read("Result location"),"This reading has no location on the drawing.");
  assert.equal(await read("Inspected solve"),"");
  assert.equal(await read("Live selection"),"");
  assert.equal(await read("Quantity"),"Case total");
  assert.ok(within(table).getByRole("row",{selected:true})===second);
  assert.equal(snapshot,session.snapshot());
  session.close();
});

for (const absent of [true,false]) {
  example("a recorded "+(absent?"case total":"bad connection")+" dismisses only the earlier drawing",async()=>{
    const {session,view,model,group}=await setup();
    if (absent) group.place="case";
    else Object.assign(model.geometry.connections[0],{nodes:{}});
    const send=session.send;
    const calls:string[]=[];
    session.send=async(name,text,expected)=>{
      if (name==="read_project_drawing") calls.push(JSON.parse(text).query.view);
      return send(name,text,expected);
    };
    const dismissals:unknown[]=[];
    render(<RecordedResults session={session} run={original} revision={1} view={view}
      onLocate={(...args)=>dismissals.push(args)} change={()=>assert.fail()} mark={()=>{}}/>);
    await read("Recorded rows");
    press("Show recorded in model");
    await screen.findByText(absent ? "No drawing location" : /recorded drawing connections disagree/);
    assert.deepEqual(dismissals,[[undefined,undefined,"earlier-only"]]);
    assert.deepEqual(calls,absent ? ["geometry"] : ["geometry","group"]);
    assert.equal(await read("Recorded value"),"-0.493647 mm");
    session.close();
  });
}

example("filter, units and page changes dismiss only the History request they replace",async()=>{
  const {session,view}=await setup();
  const calls:Parameters<LocateResult>[]=[];
  render(<RecordedResults session={session} run={original} revision={1} view={view}
    onLocate={(...args)=>calls.push(args)} change={()=>{}} mark={()=>{}}/>);
  await read("Recorded rows");
  for (const change of [
    ()=>fireEvent.change(screen.getByLabelText("Find a result"),{target:{value:"support"}}),
    ()=>fireEvent.change(screen.getByLabelText("Recorded units"),{target:{value:"si"}}),
    ()=>press("Next"),
  ]) {
    press("Show recorded in model");
    await waitFor(()=>assert.equal(calls.length,1));
    const prior=calls.shift()![0];
    assert.ok(prior?.recorded);
    change();
    assert.deepEqual(calls.shift(),[undefined,prior,"earlier-only"]);
  }
  session.close();
});

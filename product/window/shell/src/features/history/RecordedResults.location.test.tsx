import { act, assert, example, press, read, render, screen, waitFor } from "../model-file/test/window.js";
import { fireEvent, renderHook } from "@testing-library/react";
import { outcome, service, trial } from "../../test/session.js";
import { columns } from "../results/test/page.js";
import { firstView } from "../result-export/csvTable.js";
import { useModelSelection, type Location } from "../workspace/modelSelection.js";
import { original, pendingReply, result } from "./fixture.js";
import { RecordedResults, type Page } from "./RecordedResults.js";
import { recordedLocation } from "./useRecordedLocation.js";

async function setup() {
  const {session,emit}=await trial({read_project_drawing:service("Drawing")});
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
  return {session,emit,view,page,model,names,entries,locate};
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
  }
  act(()=>state().locate(location));
  assert.equal(state().request,location);
  assert.equal(state().selected,live.key);
  act(()=>state().returnToModel());
  assert.equal(state().request,live);
  act(()=>state().locate(undefined,undefined,"earlier-only"));
  assert.equal(state().request,live);
  assert.equal(session.snapshot(),before);
  session.close();
});

example("a different value, sign, unit, frame, label, source or solved position cannot select a record",async()=>{
  for (const change of ["value","sign","unit","frame","label","sources","coordinate","node","row","missing"]) {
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

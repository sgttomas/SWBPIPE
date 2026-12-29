import "./dom.test.js";
import assert from "node:assert/strict";
import {fireEvent,render,screen,waitFor,within} from "@testing-library/react";
import {test} from "./drawingUI.test.js";
import {basis,cantilever,identity,readings} from "./fixture.test.js";
import {displacementKinds,type ViewHost} from "./arraySource.js";
import {openRecordedDrawing} from "./recordedDrawing.js";
import {Viewport} from "./View.js";

test("a recorded SI label and stored components stay in A with B live at the same revision",async()=>{
  const {view,arrays}=readings();
  const quantities=displacementKinds.map(kind=>{
    const {place,combine,quantity,sign,entries}=arrays.get(kind)!;
    return {basis,kind,place,combine,quantity,sign,count:entries.length,axes:"global",
      units:{mm:{dimension:"length"}},section:"published_basis"};
  });
  const kind=displacementKinds[1];
  const anchor={windowKey:2,openedAt:4,projectRevision:4,ordinal:3,id:"b-y"};
  const calls:string[]=[];
  const host:ViewHost={offered:new Map(),async send(name,text){
    if (name==="read_model") return {...cantilever(),state:"B"};
    assert.equal(name,"read_project_drawing");
    const {query,...selection}=JSON.parse(text);
    assert.deepEqual(selection,{...identity,ordinal:3,id:"b-y"});
    const reply={identity,project_revision:4,current:false,ordinal:3,id:"b-y"};
    if (query.view==="geometry") return {...view,...reply,quantities};
    calls.push(query.kind);
    const {entries,place,quantity,combine,sign}=arrays.get(query.kind)!;
    const start=2*quantities.findIndex(item=>item.kind===query.kind);
    return {...reply,page:{...query,...query.page,names:{a:{kind:"node",name:null},b:{kind:"node",name:null}},
      total:2,next:null,array:{identity,place,quantity,combine,sign,
        entries:entries.map((entry,i)=>({...entry,ordinal:start+i}))}}};
  }};
  const recorded=await openRecordedDrawing(host,anchor,identity,6,kind,basis,()=>true,new AbortController().signal);
  assert.ok(recorded);
  const {row}=recorded.initial.entries[1];
  const reading={kind,row,ordinal:3,quantity:recorded.initial.quantity,value:"0.0004 m",
    sign:"Positive along the model axis",component:"nodal_displacement_y",station:"node",frame:"global"};
  const locate={key:{kind:"node",id:"b"},recorded,reading,basis,source:identity};
  render(<Viewport host={host} revision={4} previews={[]} selected={{kind:"node",id:"a"}} locate={locate}
    onSelect={()=>assert.fail("Recorded navigation changed the model")}/>);
  await waitFor(()=>assert.equal(screen.getByLabelText("Drawing results").textContent,"Recorded solve · read only"));
  assert.equal(screen.queryByLabelText("Drawing solve"),null);
  assert.equal(screen.getByLabelText("Table reading").textContent,"0.0004 m");
  assert.equal(screen.getByLabelText("3D UY").textContent,"0.4 mm");
  assert.deepEqual(calls,[kind,displacementKinds[0],displacementKinds[2]]);
  const summary=screen.getByText("Recorded revision 4");
  fireEvent.click(summary);
  const details=within(summary.closest("details")!);
  for (const text of [identity.solve,identity.state,"b-y",reading.sign,"Row 3 · global · nodal_displacement_y"]) {
    details.getByText(text);
  }
});

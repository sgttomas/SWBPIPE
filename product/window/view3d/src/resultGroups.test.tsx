import "./dom.test.js";
import assert from "node:assert/strict";
import {screen,waitFor} from "@testing-library/react";
import type {ViewArray} from "@swbpipe/app";
import {enter,open,show,test} from "./drawingUI.test.js";
import {array,basis,cantilever,fixture,reading,readings,record,testHost} from "./fixture.test.js";
import {geometry} from "./geometry.js";
import {reactionKind,readArrays,type ViewHost} from "./arraySource.js";
import {availableFor,refine,type Publication} from "./resultGroups.js";
import {buildResultColourOverlay} from "./resultColourOverlay.js";

const stress="declared_section_stress";
function sample(id:string,value:number,location:string,component:string,section:string) {
  return reading(id,stress,"ab",value,"MPa",{component,location,coordinate_system:"pipe_section",
    basis:"calculated; section_basis="+section,sign_convention:"Tension positive"});
}
const data=array("member",[
  sample("outer",-40,"end_i","outer","reduced_section"),
  sample("inner",9,"end_i","inner","nominal_section"),
  sample("reduced",26,"end_i","inner","reduced_section"),
  sample("other end",-6,"end_j","inner","reduced_section"),
],"Section stress");

function published(kind:string,{quantity,place,combine,sign,entries}:ViewArray):Publication {
  return {kind,quantity,place,combine,sign,count:entries.length,basis,axes:"model",section:"published_basis",
    units:{"N":{dimension:"force"},"N*m":{dimension:"moment"},"mm":{dimension:"length"},
      MPa:{dimension:"stress"},count:{dimension:"dimensionless"},unitless:{dimension:"dimensionless"}}};
}

const current=()=>waitFor(()=>assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision"));
const field=(label:string)=>screen.getByLabelText(label).textContent;
const options=(label:string)=>Array.from((screen.getByLabelText(label) as HTMLSelectElement).options,o=>o.value);

test("only a published case and kind are offered and refinement reads one array once",async()=>{
  const diagnostic=array("case",[reading("attempts","iterations","solver",0,"count")],"Iteration count");
  const source=readings(cantilever([record("case","not solved")]));
  const arrays=new Map([...source.arrays,[stress,data],["iterations",diagnostic]] as [string,ViewArray][]);
  const quantities=[...arrays].map(([kind,a])=>published(kind,a));
  const view={...source.view,quantities:[...quantities,{...published("wrong",data),basis:{...basis,ref_type:"envelope"}}]};
  const {host,calls}=testHost({...source,view,arrays});
  await open(host);
  await show();
  assert.deepEqual(options("Drawing case"),["load_case:tip-load"]);
  assert.deepEqual(options("Colour by").sort(),["",...arrays.keys()].sort());
  assert.equal(calls.filter(c=>c.name==="read_view_array").length,4);
  enter("Colour by",stress);
  await current();
  assert.equal(field("Drawing value"),"-40 MPa");
  assert.ok(!screen.queryByLabelText("Colour section"));
  enter("Colour component","inner");
  assert.deepEqual(options("Colour section"),["nominal_section","reduced_section"]);
  enter("Colour section","reduced_section");
  assert.equal(field("Drawing value"),"26 MPa");
  assert.deepEqual(options("Colour station"),["","end_i","end_j"]);
  enter("Colour station","end_j");
  assert.equal(field("Drawing value"),"-6 MPa");
  assert.equal(field("Drawing location"),"end_j");
  assert.equal(document.querySelector(".drawing-key")?.getAttribute("data-id"),"other end");
  assert.equal(calls.filter(c=>c.args.kind===stress).length,1);
  enter("Colour by",reactionKind);
  assert.deepEqual(options("Colour dimension"),["force","moment"]);
  enter("Colour dimension","moment");
  assert.deepEqual(options("Colour component"),["Mx","My","Mz"]);
  enter("Colour component","Mz");
  assert.equal(field("Drawing value"),"-2000 N*m");
  assert.equal(field("Drawing value"),field("3D Mz"));
  assert.equal(calls.filter(c=>c.args.kind===reactionKind).length,1);
  enter("Colour by","iterations");
  await current();
  assert.equal(field("Drawing value"),"0 count");
  assert.ok(screen.getByText("Case sources"));
  assert.ok(!document.querySelector(".drawing-key .colour-scale"));
  assert.ok(!screen.queryByLabelText("Colour peak at"));
});

test("a linked ordinal fixes face, section and end, and impossible publications cannot lend a colour",()=>{
  const item=published(stress,data);
  const {array:one,target}=refine(data,item,{},3);
  assert.deepEqual(one.entries,[data.entries[3]]);
  assert.equal(target?.row.id,"other end");
  assert.throws(()=>refine(data,item,{},30),/missing/);
  assert.throws(()=>refine(data,{...item,count:item.count+1}),/disagree/);
  assert.throws(()=>refine(data,{...item,units:{}}),/Undeclared unit/);
  assert.equal(availableFor({...cantilever(),quantities:[item]},{...basis,ref_type:"combination"})?.length,0);
});

test("identical table values at one station keep their own nominal or reduced source",()=>{
  const equal=array("member",[
    sample("first",11,"end_i","inner","nominal_section"),
    sample("second",11,"end_i","inner","reduced_section"),
  ]);
  const item=published(stress,equal);
  for (const entry of equal.entries) {
    const group=refine(equal,item,{},entry.ordinal);
    assert.equal(group.target,entry);
    assert.equal(group.selected.section,entry.ordinal ? "reduced_section" : "nominal_section");
    assert.deepEqual(group.array.entries,[entry]);
  }
});

test("choosing a support keeps its picker in place when the displacement key grows",async()=>{
  const source=readings();
  const quantities=[...source.arrays].map(([kind,a])=>published(kind,a));
  const {host}=testHost({...source,view:{...source.view,quantities}});
  await open(host);
  await show();
  const picker=screen.getByLabelText("Drawing support");
  const panel=screen.getByLabelText("Results on model");
  const notice=()=>panel.textContent?.includes("No reading at fixed for this choice");
  panel.scrollTop=280;
  picker.getBoundingClientRect=()=>({top:773+(notice() ? 22 : 0)-panel.scrollTop} as DOMRect);
  assert.equal(picker.getBoundingClientRect().top,493);
  enter("Drawing support","fixed");
  await waitFor(()=>assert.ok(notice()));
  assert.equal(picker.getBoundingClientRect().top,493);
});

test("a support scalar follows the reported physical degree, not the iteration frame",()=>{
  const kind="nonlinear_support_final_reaction";
  const data=array("support",["ux","uy","rz"].map((location,i)=>reading(location,kind,"fixed",i,i===2?"N*m":"N",
    {component:"reaction",location,basis:"active",sign_convention:"Model axes",coordinate_system:"solver_iteration"})));
  const item=published(kind,data);
  assert.throws(()=>buildResultColourOverlay(geometry(cantilever()),data,"member"),/Ambiguous/);
  const one=refine(data,item,{axis:"uy"});
  assert.deepEqual(one.array.entries,[data.entries[1]]);
  assert.deepEqual(refine(data,item,{dimension:"moment"}).array.entries,[data.entries[2]]);
});

test("model input markers keep both the component source and the original member at a sparse ordinal",async()=>{
  const kind="curved_bend_macro_element_review";
  const raw=reading("bend",kind,"component:2:ab",5,"unitless",{component:"flexibility",coordinate_system:"local",
    location:"ab",basis:"entered",sign_convention:"Entered factor"});
  const {basis_ref,...row}=raw.row;
  const item={...published(kind,array("member",[raw],"Bend review")),basis:null};
  const source=readings();
  const view={...source.view,quantities:[item]};
  const entry={...raw,ordinal:678,row,shown:"5.00000 unitless",si_shown:"5.00000 unitless"};
  const response={...item,identity:view,current:true,entries:[entry]};
  const host:ViewHost={offered:new Map(),async send(name,request){
    assert.equal(name,"read_view_array");
    assert.deepEqual(JSON.parse(request),{solve:view.solve,revision:view.revision,basis:{model:true},kind});
    return response;
  }};
  const actual=await readArrays(host,view,basis,4,[kind]);
  const group=refine(actual.arrays.get(kind)!,item);
  assert.deepEqual(group.options,[]);
  const marker=buildResultColourOverlay(geometry(view),group.array,"member").readings.get("ab")!;
  assert.equal(marker.row.entity_ref,"component:2:ab");
  assert.equal(marker.ordinal,678);
  assert.equal(marker.shown,"5.00000 unitless");
  for (const replacement of [{current:false},{entries:[]},{identity:{...view,state:"wrong"}},
    {entries:[{...entry,row:{...row,basis_ref}}]}, {entries:[{...entry,shown:null}]}]) {
    await assert.rejects(readArrays({...host,send:async()=>({...response,...replacement})},view,basis,4,[kind]));
  }
});

test("connector actions are read from the joint, while a removed span has no colour",()=>{
  const view=fixture(new Map([["a",{x:0,y:0,z:0}],["b",{x:1,y:0,z:0}]]),[
    {kind:"pipe",id:"replaced",nodes:{from_node:"a",to_node:"b"}},
    {kind:"expansion_joint",id:"joint",nodes:{from_node:"a",to_node:"b"}},
  ],[record("expansion_joint","joint",{replaces_span:"replaced"})]);
  const make=(id:string)=>array("connector",[reading("force","connector_endpoint_force_v1",id,-20,"N")]);
  const model=geometry(view);
  assert.equal(buildResultColourOverlay(model,make("joint"),"member").readings.get("joint")?.shown,"-20 N");
  assert.throws(()=>buildResultColourOverlay(model,make("replaced"),"member"),/Unknown/);
});

test("several rods at one joint remain separate readings even with identical location and component",()=>{
  const kind="connector_tie_rod_force_v1";
  const data=array("connector",["first","second"].map((rod,i)=>reading(rod,kind,"joint",10-i,"N",{
    component:"T",location:"rod",coordinate_system:"element_local",basis:"recovered",sign_convention:"Tension positive"})));
  const item=published(kind,data);
  const rods=refine(data,item);
  assert.deepEqual(rods.options,[{field:"reading",value:"first",values:["first","second"]}]);
  assert.deepEqual(refine(data,item,{reading:"second"}).array.entries,[data.entries[1]]);
  assert.deepEqual(refine(data,item,{},1).array.entries,[data.entries[1]]);
});

test("case changes withdraw missing kinds and keep raw section choices tied to the selected ordinal",async()=>{
  const view=cantilever([record("case","second")]);
  const source=readings(view);
  const second={...basis,ref_id:"second"};
  const item=published(stress,data);
  const fresh={...view,quantities:[item,{...item,kind:"other",basis:second}]};
  const {host}=testHost({...source,view:fresh,arrays:new Map([[stress,data]])});
  const {Viewport}=await import("./View.js");
  const {render}=await import("@testing-library/react");
  const key={id:"ab",kind:"pipe"};
  const reading={ordinal:3,kind:stress,quantity:"Section stress",value:"-6.00000 MPa",component:"inner",
    frame:"pipe_section",station:"end_j"};
  render(<Viewport revision={4} previews={[view]} host={host} onSelect={()=>{}} selected={key}
    locate={{key,basis,source:view,reading}}/>);
  await screen.findByText("-6.00000 MPa");
  await current();
  assert.equal(field("Drawing value"),"-6 MPa");
  assert.equal(field("Drawing location"),"end_j");
  assert.equal(document.querySelector(".drawing-key")?.getAttribute("data-ordinal"),"3");
  enter("Colour section","nominal_section");
  assert.equal(field("Drawing value"),"9 MPa");
  assert.ok(!screen.queryByLabelText("Table reading"));
  enter("Drawing case","load_case:second");
  await current();
  assert.deepEqual(options("Colour by"),["","other"]);
  assert.ok(!screen.queryByLabelText("Drawing value"));
});

test("the two signed faces of extreme stress offer separate colour ranges",()=>{
  const rows=[sample("zero",0,"end_i","sigma_plus","nominal_section"),
    sample("tension",28,"end_j","sigma_plus","nominal_section"),
    sample("compression",-37,"end_i","sigma_minus","nominal_section")];
  const data=array("member",rows);
  const item=published(stress,data);
  const initial=refine(data,item);
  assert.equal(initial.selected.component,"sigma_minus");
  assert.equal(initial.array.entries.length,1);
  const tension=refine(data,item,{component:"sigma_plus"});
  const colour=buildResultColourOverlay(geometry(cantilever()),tension.array,"member");
  assert.equal(colour.highest?.row.id,"tension");
  assert.equal(colour.maximum,28);
});

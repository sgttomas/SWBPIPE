import "./dom.test.js";
import assert from "node:assert/strict";
import {screen,waitFor} from "@testing-library/react";
import type {ViewArray} from "@swbpipe/app";
import {enter,open,show,test} from "./drawingUI.test.js";
import {array,basis,cantilever,fixture,reading,readings,record,testHost} from "./fixture.test.js";
import {geometry} from "./geometry.js";
import {reactionKind,readArrays,verifyArray,type ViewHost} from "./arraySource.js";
import {availableFor,publicationKey,refine,type Publication} from "./resultGroups.js";
import {buildResultColourOverlay} from "./resultColourOverlay.js";
import {render} from "@testing-library/react";
import {Viewport} from "./View.js";
import type {Locate} from "./resultView.js";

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
  assert.ok(screen.getByText("Absolute values on the original geometry · End j"));
  assert.ok(!screen.queryByText(/peak at each place|per member/));
  assert.ok(!screen.queryByLabelText("Show stations"));
  assert.deepEqual(options("Colour scale"),["absolute","maximum"]);
  enter("Colour scale","maximum");
  assert.ok(screen.getByText("Values at End j"));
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

test("sparse publication ordinals must remain ordered, distinct and safe",()=>{
  const verify=(ordinals:number[])=>verifyArray({...data, entries:ordinals.map((ordinal,i)=>
    ({...data.entries[i],ordinal}))},stress,cantilever(),basis);
  verify([0,3,42,678]);
  for (const invalid of [3,2,-1,4.5,NaN,Number.MAX_SAFE_INTEGER+1]) {
    assert.throws(()=>verify([0,3,invalid]),/Unexpected array member/);
  }
});

test("a component stress follows its solved member without confusing the end station for a member id",()=>{
  const entity="component:2:ab";
  const type="component_equal_factor_intensified_bending_stress_v1";
  const entry=sample("joint",21,"end_i","bending","nominal_section");
  const value={...entry,row:{...entry.row,kind:type,entity_ref:entity}};
  const model=geometry(fixture(new Map([["a",{x:0,y:0,z:0}],["b",{x:2,y:0,z:0}]]),[
    {kind:"bend",id:"ab",nodes:{from_node:"a",to_node:"b"}},
  ]));
  const names={[entity]:{kind:"bend",member:"ab"}};
  const colours=buildResultColourOverlay(model,{...array("member",[value]),names},"member");
  assert.equal(colours.readings.get("ab")?.row.entity_ref,entity);
  assert.equal(colours.readings.get("ab")?.row.metadata?.location,"end_i");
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

test("an older link with a tied or missing value must identify the row before it can be coloured",async()=>{
  const equal=array("member",[
    sample("first",11,"end_i","inner","nominal_section"),
    sample("second",11,"end_i","inner","reduced_section"),
  ]);
  const source=readings();
  const view={...source.view,quantities:[published(stress,equal)]};
  const {host}=testHost({...source,view,arrays:new Map([[stress,equal]])});
  const key={kind:"pipe",id:"ab"};
  const link=(value:string,ordinal?:number)=><Viewport host={host} revision={4} previews={[view]} selected={key}
    onSelect={()=>{}} locate={{key,basis,source:view,reading:{kind:stress,quantity:"Section stress",value,
      station:"end_i",frame:"pipe_section",component:"inner",ordinal}}}/>;
  const ui=render(link("11 MPa"));
  for (const value of ["11 MPa","19 MPa"]) {
    ui.rerender(link(value));
    await waitFor(()=>assert.match(screen.getByRole("alert").textContent!,/missing or ambiguous/));
    assert.equal(field("Drawing results"),"Unavailable");
    assert.ok(!screen.queryByLabelText("Drawing value"));
  }
  ui.rerender(link("11 MPa",1));
  await current();
  assert.equal(document.querySelector(".drawing-key")?.getAttribute("data-id"),"second");
});

test("a new place in an earlier solve releases the linked row without replacing the live selection",async()=>{
  const source=readings();
  const quantities=[...source.arrays].map(([kind,a])=>published(kind,a));
  const view={...source.view,current:false,quantities};
  const live={...view,revision:5,current:true,geometry:{...view.geometry,revision:5}};
  const host:ViewHost={offered:testHost().host.offered,async send(name,request){
    if (name==="read_model") return live;
    if (name==="read_solved_view") return view;
    return {...source.arrays.get(JSON.parse(request).kind),current:false};
  }};
  const key={kind:"node",id:"a"};
  const reading={ordinal:0,kind:"global_nodal_displacement_y",quantity:"Displacement Y",value:"0 mm",
    frame:"global",component:"nodal_displacement_y",station:"node"};
  render(<Viewport host={host} revision={5} previews={[view]} selected={{kind:"node",id:"b"}}
    onSelect={()=>assert.fail("changed the live model selection")} locate={{key,basis,source:view,reading}}/>);
  await screen.findByLabelText("Table reading");
  await waitFor(()=>assert.equal(field("Drawing results"),"Earlier revision"));
  assert.equal(field("Drawing entity"),"a");
  assert.equal(field("Colour peak at"),"b");
  enter("Drawing support","fixed");
  assert.ok(screen.getByText(/No reading at fixed/));
  assert.ok(!screen.queryByLabelText("Table reading"));
  assert.equal(field("Drawing entity"),"b");
  assert.equal(field("Drawing value"),"0.4 mm");
  enter("Drawing node","a");
  assert.equal(field("Drawing entity"),"a");
  assert.equal(field("Drawing value"),"0 mm");
  assert.equal(field("Drawing results"),"Earlier revision");
});

test("a followed row keeps its sign and station when the member or case is chosen again at any moment",async()=>{
  const other={...basis,ref_id:"back"};
  const rows=(sign:number,ref:typeof basis)=>[sample("start",-958,"end_i","axial","nominal_section"),
    sample("later",958,"quarter_3","axial","nominal_section"),sample("end",958,"end_j","axial","nominal_section")]
    .map(e=>({...e,shown:sign*e.row.value!+" MPa",row:{...e.row,id:ref.ref_id+e.row.id,basis_ref:ref,value:sign*e.row.value!}}));
  const model=cantilever([record("case","back")]);
  const source=readings(model);
  const data=array("member",rows(1,basis));
  const kinds=[...source.arrays,[stress,data]] as [string,ViewArray][];
  const view={...model,quantities:[basis,other].flatMap(ref=>kinds.map(([kind,a])=>({...published(kind,a),basis:ref})))};
  const answer=(kind:string,ref:typeof basis)=>{
    if (kind===stress) return array("member",rows(ref.ref_id==="back" ? -1 : 1,ref));
    const a=source.arrays.get(kind)!;
    return {...a,entries:a.entries.map(e=>({...e,row:{...e.row,basis_ref:ref}}))};
  };
  for (const held of [undefined,stress,reactionKind]) for (const act of ["outside","drawing","case"]) {
    // Why: Nothing in the legend can be chosen before the first arrays have arrived.
    if (held===reactionKind && act==="case") continue;
    let release=()=>{};
    const ready=new Promise<void>(done=>{release=done;});
    const host:ViewHost={...testHost().host,async send(name,request){
      if (name!=="read_view_array") return view;
      const {kind,basis:ref}=JSON.parse(request);
      if (kind===held && ref.ref_id===basis.ref_id) await ready;
      return answer(kind,ref);
    }};
    const key={kind:"pipe",id:"ab"};
    const link={key,basis,source:view,reading:{ordinal:1,kind:stress,quantity:"Section stress",value:"958 MPa",
      station:"quarter_3",frame:"pipe_section",component:"axial",row:data.entries[1].row}};
    const display=(locate?:object)=><Viewport host={host} revision={4} previews={[view]} selected={key}
      onSelect={()=>{}} locate={locate as typeof link}/>;
    const ui=render(display(link));
    const step=held+" "+act;
    if (held===reactionKind) await waitFor(()=>assert.equal(field("Drawing results"),"Loading"));
    else await screen.findByLabelText("Drawing case");
    if (!held) await current();
    if (act==="case") enter("Drawing case","load_case:back");
    else ui.rerender(display(act==="outside" ? {key} : undefined));
    release();
    await current();
    assert.equal((await screen.findByLabelText("Drawing value")).textContent,act==="case" ? "-958 MPa" : "958 MPa",step);
    assert.equal(field("Drawing location"),"quarter_3",step);
    ui.unmount();
  }
});

test("following a model input leaves the chosen load case in place",async()=>{
  const view=cantilever([record("case","second")]);
  const source=readings(view);
  const other={...basis,ref_id:"second"};
  const kind="curved_bend_macro_element_review";
  const raw=reading("input",kind,"ab",5,"unitless",{component:"flexibility",coordinate_system:"local",location:"ab",
    basis:"entered",sign_convention:"Entered factor"});
  const {basis_ref,...row}=raw.row;
  const input=array("member",[{...raw,row}],"Flexibility");
  const cases=[basis,other].flatMap(b=>[...source.arrays].map(([k,a])=>({...published(k,a),basis:b})));
  const fresh={...view,quantities:[{...published(kind,input),basis:null},...cases]};
  const host:ViewHost={...testHost().host,async send(name,request){
    if (name==="read_model" || name==="read_solved_view") return fresh;
    const {basis:b,kind:k}=JSON.parse(request);
    if (b.model) return input;
    const a=source.arrays.get(k)!;
    return {...a,entries:a.entries.map(e=>({...e,row:{...e.row,basis_ref:b}}))};
  }};
  const key={kind:"pipe",id:"ab"};
  const link=()=>({key,source:fresh,reading:{ordinal:0,kind,quantity:"Flexibility",value:"5 unitless",station:"ab",
    frame:"local",component:"flexibility"}});
  const display=(locate:ReturnType<typeof link>)=><Viewport host={host} revision={4} previews={[fresh]} selected={key}
    onSelect={()=>{}} locate={locate}/>;
  const ui=render(display(link()));
  await current();
  assert.equal((screen.getByLabelText("Drawing case") as HTMLSelectElement).value,"load_case:second");
  enter("Drawing case","load_case:tip-load");
  await current();
  ui.rerender(display(link()));
  await current();
  assert.equal((screen.getByLabelText("Drawing case") as HTMLSelectElement).value,"load_case:tip-load");
  assert.equal(field("Table reading"),"5 unitless");
});

test("a record chosen in the open model does not hide an earlier solve that lacks it",async()=>{
  const source=readings();
  const quantities=[...source.arrays].map(([kind,a])=>published(kind,a));
  const view={...source.view,current:false,quantities};
  const {points,connections}=view.geometry;
  const live={...view,revision:5,current:true,geometry:{...view.geometry,revision:5,
    points:[...points,{id:"c",metres:[4,0,0]}],
    connections:[...connections,{kind:"pipe",id:"bc",nodes:{from_node:"b",to_node:"c"}}]}};
  const host:ViewHost={offered:testHost().host.offered,async send(name,request){
    if (name==="read_model") return live;
    if (name==="read_solved_view") return view;
    return {...source.arrays.get(JSON.parse(request).kind),current:false};
  }};
  const key={kind:"pipe",id:"bc"};
  render(<Viewport host={host} revision={5} previews={[view]} selected={key} onSelect={()=>{}} locate={{key}}/>);
  await screen.findByRole("button",{name:"Draw"});
  await show("Earlier revision");
  assert.ok(!screen.queryByRole("alert"));
  assert.equal(field("Drawing value"),"0.4 mm");
  assert.equal(field("Drawing entity"),"b");
  assert.equal(field("3D Fy"),"-1000 N");
});

test("the scale named in the key is the one drawn after leaving a member range",async()=>{
  const source=readings();
  const inputs=array("member",[sample("input",2,"governing","value","nominal_section")]);
  const spans=array("member",[sample("i",-3,"end_i","value","nominal_section"),
    sample("j",7,"end_j","value","nominal_section")]);
  const arrays=new Map([...source.arrays,["spans",spans],["inputs",{...inputs,combine:"separate"}]] as [string,ViewArray][]);
  for (const [kind,a] of arrays) arrays.set(kind,{...a,entries:a.entries.map(e=>({...e,row:{...e.row,kind}}))});
  const view={...source.view,quantities:[...arrays].map(([kind,a])=>published(kind,a))};
  const {host}=testHost({...source,view,arrays});
  await open(host);
  await show();
  const scale=()=>screen.getByLabelText("Colour scale") as HTMLSelectElement;
  enter("Colour by","spans");
  await current();
  enter("Colour scale","minimum");
  assert.equal(field("Colour minimum"),"-3 MPa");
  assert.equal(scale().value,"minimum");
  enter("Colour by","inputs");
  await current();
  assert.equal(scale().value,"maximum");
  assert.equal(field("Colour maximum"),"2 MPa");
  enter("Colour by","spans");
  await current();
  assert.equal(scale().value,"minimum");
});

test("tension at one station and compression at the next are never blended through a high stress",()=>{
  const model=geometry(cantilever());
  const extreme=(...values:number[])=>({...array("member",values.map((value,i)=>
    sample("s"+i,value,["end_i","midspan","end_j"][i],"sigma_plus","nominal_section"))),combine:"recover_at_station" as const});
  const draw=(data:ViewArray,scale?:"maximum")=>buildResultColourOverlay(model,data,scale ? "member" : "station",scale);
  const reversed=draw(extreme(20,-20,-5));
  assert.equal(reversed.signGapIntervalCount,1);
  assert.deepEqual(reversed.members.get("ab")!.stations.map(s=>s.sign),[1,-1,-1]);
  assert.equal(draw(extreme(20,0,5)).signGapIntervalCount,0);
  const signed=draw(extreme(20,-30,-5),"maximum");
  assert.equal(signed.scale,"maximum");
  assert.equal(signed.highest?.row.value,20);
  assert.equal(draw(extreme(20,30,5),"maximum").scale,"absolute");
});

test("a followed row keeps its identity beside another with the same description, also when chosen again",async()=>{
  const twin=array("member",[sample("first",11,"end_i","inner","nominal_section"),
    sample("second",11,"end_i","inner","nominal_section")]);
  const source=readings();
  const view={...source.view,quantities:[published(stress,twin)]};
  const {host}=testHost({...source,view,arrays:new Map([[stress,twin]])});
  const key={kind:"pipe",id:"ab"};
  const display=(locate:Locate)=><Viewport host={host} revision={4} previews={[view]} selected={key}
    onSelect={()=>{}} locate={locate}/>;
  const ui=render(display({key,basis,source:view,reading:{ordinal:1,kind:stress,quantity:"Section stress",value:"11 MPa",
      station:"end_i",frame:"pipe_section",component:"inner",
      row:twin.entries[1].row}}));
  await screen.findByLabelText("Table reading");
  // Why: The table's text appears before the array that colours it has arrived.
  await current();
  const shown=()=>document.querySelector(".drawing-key")?.getAttribute("data-id");
  assert.equal(shown(),"second");
  ui.rerender(display({key}));
  await current();
  assert.equal(shown(),"second");
});

test("model inputs cannot shadow case data of the same kind or supply displacement vectors",async()=>{
  const source=readings();
  const kind="global_nodal_displacement_y";
  const cases=source.arrays.get(kind)!;
  const raw=reading("initial",kind,"b",17,"mm");
  const {basis_ref,...row}=raw.row;
  const model=array("node",[{...raw,row}],"Entered Y");
  const quantities=[{...published(kind,model),basis:null},...[...source.arrays].map(([k,a])=>published(k,a))];
  const view={...source.view,quantities};
  const {host:base}=testHost({...source,view});
  const calls:unknown[]=[];
  const host:ViewHost={...base,async send(name,wire,revision){
    const args=JSON.parse(wire);
    if (name==="read_view_array" && args.kind===kind) {
      calls.push(args.basis);
      return args.basis.model ? model : cases;
    }
    return base.send(name,wire,revision);
  }};
  await open(host);
  await show();
  const ids=options("Colour by");
  assert.equal(ids.length,new Set(ids).size);
  assert.equal(field("Drawing value"),"0.4 mm");
  assert.deepEqual(calls,[basis]);
  enter("Colour by","model:"+kind);
  await current();
  assert.equal(field("Drawing value"),"17 mm");
  assert.equal(field("3D UY"),"0.4 mm");
  assert.ok(screen.getByText("Entered Y · Model input"));
  enter("Colour by",kind);
  await current();
  assert.equal(field("Drawing value"),"0.4 mm");
  assert.deepEqual(calls,[basis,{model:true}]);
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
  const key=publicationKey(item);
  const actual=await readArrays(host,view,basis,4,[key]);
  const group=refine(actual.arrays.get(key)!,item);
  assert.deepEqual(group.options,[]);
  const marker=buildResultColourOverlay(geometry(view),group.array,"member").readings.get("ab")!;
  assert.equal(marker.row.entity_ref,"component:2:ab");
  assert.equal(marker.ordinal,678);
  assert.equal(marker.shown,"5.00000 unitless");
  for (const replacement of [{current:false},{entries:[]},{identity:{...view,state:"wrong"}},
    {entries:[{...entry,row:{...row,basis_ref}}]}, {entries:[{...entry,shown:null}]}]) {
    await assert.rejects(readArrays({...host,send:async()=>({...response,...replacement})},view,basis,4,[key]));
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
  const both=array("member",[...rows,sample("other section",49,"end_i","sigma_plus","reduced_section")]);
  const combined=published(stress,both);
  assert.equal(refine(both,combined).selected.component,"sigma_minus");
  assert.equal(refine(both,combined,{section:"reduced_section"}).selected.component,"sigma_plus");
  const tension=refine(data,item,{component:"sigma_plus"});
  const colour=buildResultColourOverlay(geometry(cantilever()),tension.array,"member");
  assert.equal(colour.highest?.row.id,"tension");
  assert.equal(colour.maximum,28);
});

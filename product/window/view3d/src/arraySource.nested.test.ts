import assert from "node:assert/strict";
import {test} from "node:test";
import type {NativeRecord, ResultBasis, ViewArray, ViewReading} from "@swbpipe/app";
import {array,basis,cantilever,components,reading,readings,record} from "./fixture.test.js";
import {addQuantities,displacementKinds,readArrays,reactionKind,rotationKinds,signedComponent,type ViewHost} from "./arraySource.js";
import {geometry} from "./geometry.js";
import {buildDeformationOverlay,buildRotationOverlay} from "./deformationOverlay.js";
import {buildReactionOverlay} from "./reactionOverlay.js";

const linear="positive value follows explicit user linear combination of matching source result sign conventions";
const root={ref_type:"combination",ref_id:"outer"};
const vectors=[...displacementKinds,reactionKind];
const values=new Map([["tip-load",.5],["west",-.25],["inner",.25],["left",.5],["right",.75],["outer",1.25]]);
const operands=new Map([["inner",["tip-load","west"]],["left",["inner"]],["right",["inner"]],["outer",["left","right"]]]);
const sum=(id:string,method="algebraic")=>record("combination",id,{method});
const term=(combination:string,operand:string,value=1)=>record("term",combination+"-"+operand,
  {combination,operand,factor:{unit:"1",value}});
const definitions=[record("case","west"),sum("outer"),term("outer","left"),term("outer","right"),
  sum("right"),term("right","inner",3),sum("left"),term("left","inner",2),
  sum("inner"),term("inner","tip-load"),term("inner","west")];

function sample(alter?:(id:string,kind:string,a:ViewArray)=>ViewArray,records=definitions) {
  const calls:string[]=[];
  const view=cantilever(records);
  const host:ViewHost={offered:new Map(),async send(name,raw) {
    assert.equal(name,"read_view_array");
    const {kind,basis}:{kind:string;basis:ResultBasis}=JSON.parse(raw);
    const id=basis.ref_id;
    calls.push(id+"/"+kind);
    const y=values.get(id) ?? 1;
    const data=readings(view,{a:[0,0,0],b:[0,y,0]},components("fixed",[0,-200*y,0,0,0,-400*y]));
    const direction=kind.at(-1)!;
    const base=data.arrays.get(kind) ?? array("node",[
      reading("turn-"+direction,kind,"b",direction==="z"?y:0,"rad",{
        component:"nodal_rotation_"+direction,coordinate_system:"global",location:"node",
        basis:"solved_from_global_linear_system",sign_convention:"positive value follows the right-hand-rule rotation about the global cartesian "+direction.toUpperCase()+" axis"}),
    ]);
    const entries=base.entries.map(entry=>{
      const row=entry.row;
      return {...entry,row:{...row,basis_ref:basis,id:id+"/"+row.id,
        ...(basis.ref_type==="combination" && {
          source_result_refs:operands.get(id)?.map(input=>input+"/"+row.id),
          metadata:{...row.metadata!,basis:"explicit_user_linear_combination",sign_convention:linear},
        })}};
    });
    const result={...base,entries};
    return alter ? alter(id,kind,result) : result;
  }};
  const load=(kinds=vectors)=>readArrays(host,view,root,4,kinds);
  return {load,calls,view};
}

test("shared signed sums follow immediate rows once per kind, including lazily added rotations",async()=>{
  const {view,load,calls}=sample();
  const main=await load([...vectors,...vectors]);
  const more=await load(rotationKinds);
  const source=addQuantities(main,more);
  const index=geometry(view);
  const shape=buildDeformationOverlay(index,source,1);
  assert.equal(shape.state,"available");
  assert.equal(shape.offsets.get("b")?.y,.00125);
  const loads=buildReactionOverlay(index,source);
  assert.equal(loads.forces.get("fixed")?.components.y,-250);
  assert.equal(loads.moments.get("fixed")?.components.z,-500);
  assert.equal(buildRotationOverlay(index,source).glyphs.get("b")?.axis.z,1);
  assert.equal(calls.length,values.size*(vectors.length+rotationKinds.length));
  assert.equal(new Set(calls).size,calls.length);
  assert.equal(source.sums!.get("left")![0].rows,source.sums!.get("right")![0].rows);
  assert.equal(main.arrays.size,vectors.length);
  const sums=new Map(more.sums);
  sums.set("inner",[...sums.get("inner")!].reverse());
  assert.throws(()=>addQuantities(main,{...more,sums}),/terms changed/);
  sums.delete("inner");
  assert.throws(()=>addQuantities(main,{...more,sums}),/terms changed/);
});

test("a malformed, cyclic or unsigned inner definition leaves the outer readings without directions",async()=>{
  for(const records of [
    [...definitions,term("inner","outer")], [...definitions,term("inner","west")],
    [...definitions,term("inner","absent")], [...definitions,sum("inner")],
    [...definitions,term("inner","right",Infinity)], definitions.slice(0,-2),
    ...["absolute","srss","unknown"].map(method=>definitions.map(r=>r.id==="inner"?sum("inner",method):r)),
    definitions.map(r=>r.id==="inner"?record("envelope","inner"):r),
  ]) {
    const {view,load,calls}=sample(undefined,records);
    const src=await load();
    assert.equal(calls.length,vectors.length);
    assert.equal(buildDeformationOverlay(geometry(view),src).state,"unavailable");
    const reactions=buildReactionOverlay(geometry(view),src);
    assert.equal(reactions.moments.size,0);
    assert.equal(reactions.readings.get("fixed")?.components.get("Mz")?.reading.shown,"-500 N*m");
  }
});

test("a nested signed moment requires the exact place, component, operation, axes, units and ordered sources",async()=>{
  const faults:((e:ViewReading)=>ViewReading)[]=[
    e=>({...e,si_unit:"kN*m"}), e=>({...e,si_value:null,si_shown:null,shown:null,row:{...e.row,value:null}}),
    ...[{entity_ref:"other"},{source_result_refs:[]},{source_result_refs:["tip-load/fixed-Mz","tip-load/fixed-Mz"]},
      {source_result_refs:["west/fixed-Mz","tip-load/fixed-Mz"]}].map(p=>(e:ViewReading)=>({...e,row:{...e.row,...p}})),
    ...[{component:"invalid"},{location:"end"},{basis:"explicit_user_absolute_sum"},{coordinate_system:"local"},
      {sign_convention:"unsigned"}].map(p=>(e:ViewReading)=>({...e,row:{...e.row,metadata:{...e.row.metadata!,...p}}})),
  ];
  for(const fault of faults) {
    const {view,load}=sample((id,kind,a)=>id==="inner" && kind===reactionKind ?
      {...a,entries:a.entries.map((entry,i)=>i===5?fault(entry):entry)}:a);
    const reaction=buildReactionOverlay(geometry(view),await load());
    assert.equal(reaction.moments.size,0);
    assert.equal(reaction.forces.size,1);
  }
  for(const change of ["state","duplicate","other body","wrong place","magnitude"]) {
    const {view,load}=sample((id,kind,a)=>{
      if(id!=="west" || kind!==reactionKind)return a;
      if(change==="state")return {...a,identity:{...a.identity,state:"other"}};
      if(change==="wrong place")return {...a,place:"node"};
      if(change==="magnitude")return {...a,combine:"magnitude"};
      const last=a.entries[5];
      if(change==="duplicate")return {...a,entries:[...a.entries,{...last,ordinal:6,row:{...last.row,id:"alias"}}]};
      return {...a,entries:a.entries.map(e=>({...e,row:{...e.row,metadata:{...e.row.metadata!,sign_convention:"pipe on support"}}}))};
    });
    if(change==="state" || change==="duplicate")await assert.rejects(load(),/another solve|Ambiguous operand/);
    else assert.equal(buildReactionOverlay(geometry(view),await load()).moments.size,0);
  }
});

test("a deep shared graph uses one publication per basis and never expands operand paths",async()=>{
  const graph=new Map<string,string[]>();
  const kind=displacementKinds[1];
  const records:NativeRecord[]=[];
  let previous=basis.ref_id;
  for(let i=0;i<2048;i++) {
    const id="sum-"+i;
    graph.set(id,[previous]);
    previous=id;
  }
  let other="sum-0";
  for(let i=0;i<18;i++) {
    const id=i===17?root.ref_id:"fork-"+i;
    graph.set(id,[other,previous]);
    other=previous;
    previous=id;
  }
  for(const [id,inputs] of graph) {
    records.push(sum(id),...inputs.map(input=>term(id,input,1/inputs.length)));
  }
  const base=readings().arrays.get(kind)!;
  const source=base.entries[1];
  const leaf=source.row.metadata!;
  const catalogue=[...graph.keys(),basis.ref_id].map(id=>({
    kind,quantity:base.quantity,units:{},place:"node",axes:"global",section:"none",
    basis:graph.has(id)?{...root,ref_id:id}:basis,combine:base.combine,sign:base.sign,count:1,
  }));
  const view={...cantilever(records),quantities:catalogue};
  const calls=new Set<string>();
  const host:ViewHost={offered:new Map(),async send(_,text){
    const {basis:ref}=JSON.parse(text);
    const id=ref.ref_id;
    assert.ok(!calls.has(id));
    calls.add(id);
    const inputs=graph.get(id);
    const row={...source.row,id:"row/"+id,basis_ref:ref,source_result_refs:inputs?.map(x=>"row/"+x),
      metadata:inputs?{...leaf,basis:"explicit_user_linear_combination",sign_convention:linear}:leaf};
    return {...base,entries:[{...source,row}]};
  }};
  const loaded=await readArrays(host,view,root,4,[kind]);
  const result=loaded.arrays.get(kind)!;
  assert.equal(calls.size,graph.size+1);
  assert.ok(signedComponent(loaded,result,result.entries[0],leaf.basis,s=>s===leaf.sign_convention));
});

import assert from "node:assert/strict";
import {test} from "node:test";
import type {NativeRecord, ViewArray, ViewReading} from "@swbpipe/app";
import {array,basis,cantilever,identity,reading,readings,record,testHost} from "./fixture.test.js";
import {addQuantities,caseName,cases,directions,displacementKinds,reactionKind,readArrays,rotationKinds,shown,signedComponent,solvedView,verifyArray,
  type Sources,type ViewHost} from "./arraySource.js";

const combination={ref_type:"combination",ref_id:"mix"};
const linear="positive value follows explicit user linear combination of matching source result sign conventions";
const kind=displacementKinds[1];

test("the model, solve and geometry all have to describe the requested revision",async()=>{
  const view=cantilever([record("combination","mix"),record("envelope","peak")]);
  const {host}=testHost();
  const preview={solve:identity.solve,revision:identity.revision};
  const load=(patch:object,current=4)=>solvedView({...host,send:async(name,query,expected)=>{
    assert.equal(name,"read_solved_view");
    assert.deepEqual(JSON.parse(query),preview);
    assert.deepEqual(expected,{model:current});
    return {...view,...patch};
  }},{...preview,name:"Solve 5"},current);
  assert.deepEqual(cases(view).map(caseName),["combination:mix","envelope:peak","load_case:tip-load"]);
  assert.deepEqual(await load({}),view);
  assert.deepEqual(await load({current:false},6),{...view,current:false});
  for (const patch of [{solve:"other"},{revision:3},{geometry:{...view.geometry,revision:5}},
    {current:false},{state:""}]) {
    await assert.rejects(load(patch),/solve and geometry/);
  }
  await assert.rejects(load({},6),/solve and geometry/);
});

test("absent, infinite and misidentified measurements cannot be assigned to a solved node",()=>{
  const source=readings();
  const value=source.arrays.get(kind)!.entries[1];
  const absent=reading("empty",kind,"b",null,"mm");
  const check=(entry:ViewReading)=>verifyArray({...array("node",[]),entries:[entry]},kind,source.view,basis);
  check(value);
  check(absent);
  for(const replacement of [{si_value:0},{shown:"0 mm"},{si_shown:"0 m"}]) {
    assert.throws(()=>check({...absent,...replacement}),/absent reading/);
  }
  for (const patch of [{row:{...value.row,value:Infinity}},{si_value:-Infinity},{shown:""},{si_shown:null}]) {
    assert.throws(()=>check({...value,...patch}),/Incomplete native/);
  }
  for (const ordinal of [-1,0.5,Number.MAX_SAFE_INTEGER+1]) {
    assert.throws(()=>check({...value,ordinal}),/Unexpected array/);
  }
  assert.throws(()=>check({...value,row:{...value.row,basis_ref:{...basis,ref_id:"other"}}}),/Unexpected array/);
  const component={key:"UY",signed:true,reading:value};
  assert.equal(shown(component,false),"0.4 mm");
  assert.equal(shown(component,true),"0.0004 m");
  assert.equal(shown({...component,reading:absent},true),"Unavailable");
});

test("untraceable combination terms cannot be combined into signed vectors",async()=>{
  const group=record("combination","mix",{method:"algebraic"});
  const term={combination:"mix",operand:basis.ref_id,factor:{unit:"1",value:1}};
  const requests:string[]=[];
  const host:ViewHost={offered:new Map(),async send(_,source) {
    const {basis,kind}=JSON.parse(source);
    requests.push(caseName(basis));
    const item=reading("same-row",kind,"b",1,"mm");
    return array("node",[{...item,row:{...item.row,basis_ref:basis}}]);
  }};
  const load=(records:NativeRecord[],kinds=[String(kind)])=>
    readArrays(host,cantilever(records),combination,4,kinds);
  for(const delta of [{operand:""},{operand:"missing"},{factor:null},{factor:{unit:"mm",value:1}},
    {factor:{unit:"1",value:"2"}},{factor:{unit:"1",value:NaN}}]) {
    const result=await load([group,record("term","applied",{...term,...delta})]);
    assert.equal(result.operands,undefined);
    assert.equal(result.arrays.get(kind)!.entries[0].row.value,1);
  }
  const missing:NativeRecord["fields"][]=[{}, {factor:{}}];
  for(const fields of missing) {
    const incomplete={kind:"term",id:"first",fields:{...record("term","first",
      {combination:"mix",operand:basis.ref_id}).fields,...fields}};
    assert.equal((await load([group,incomplete])).operands,undefined);
  }
  assert.equal((await load([record("other","mix")])).operands,undefined);
  assert.ok(requests.every(r=>r==="combination:mix"));
  const records=[group,record("term","unrelated",{...term,combination:"other"}),record("term","applied",term)];
  await assert.rejects(load(records,[kind,reactionKind]),{message:"Ambiguous operand source same-row"});
  const resolved=await load(records,[kind,kind]);
  assert.equal(resolved.operands?.length,1);
  assert.equal(resolved.operands?.[0].id,basis.ref_id);
  assert.deepEqual(requests.slice(-2),["combination:mix","load_case:tip-load"]);
});

test("a combined component must point back to the same signed quantity, node, axes and body",()=>{
  const data=readings();
  const input=data.arrays.get(kind)!;
  const parent=input.entries[1];
  const row=parent.row;
  const meta=row.metadata!;
  const combined:ViewReading={...parent,row:{...row,basis_ref:combination,id:"mixed-y",source_result_refs:[row.id],
    metadata:{...meta,basis:"explicit_user_linear_combination",sign_convention:linear}}};
  const sign=(entry:ViewReading,operand:ViewReading,array:ViewArray=input)=>{
    const source:Sources={...data,basis:combination,operands:[{
      id:basis.ref_id,factor:1,rows:new Map([[row.id,operand]])}]};
    return signedComponent(source,array,entry,meta.basis,value=>value===meta.sign_convention);
  };
  assert.equal(sign(combined,parent),true);
  for (const wrong of [{...parent,si_value:null},{...parent,si_unit:"ft"},
    ...[{kind:displacementKinds[0]},{entity_ref:"a"},{metadata:undefined}].map(p=>({...parent,row:{...row,...p}})),
    ...[{component:"Ux"},{basis:"peak absolute"},{location:"midspan"},{coordinate_system:"local"},
      {sign_convention:"other body"}].map(p=>({...parent,row:{...row,metadata:{...meta,...p}}}))]) {
    assert.equal(sign(combined,wrong),false);
  }
  for (const patch of [{source_result_refs:undefined},{source_result_refs:[]},
    {source_result_refs:["other"]},{metadata:undefined},
    {metadata:{...combined.row.metadata!,sign_convention:"unsigned"}}]){
    assert.equal(sign({...combined,row:{...combined.row,...patch}},parent),false);
  }
  assert.equal(sign(combined,parent,{...input,combine:"state"}),false);
  const withoutTerms={...data,basis:combination};
  assert.equal(signedComponent(withoutTerms,input,combined,meta.basis,()=>true),false);
});

test("extra quantities require the identical solve, basis, term order and factors and preserve both inputs",()=>{
  const source=readings();
  const term={id:"case",factor:-1,rows:new Map([["first",source.arrays.get(kind)!.entries[0]]])};
  const original={...source,basis:combination,operands:[term]};
  const row=reading("next","new","ab",32,"N");
  const next={...term,rows:new Map([["next",row]])};
  const extra={...original,arrays:new Map([["new",array("member",[row])]]),operands:[next]};
  const before=structuredClone([original,extra]);
  for (const patch of [{view:cantilever()},{basis},{operands:undefined},{operands:[]}]) {
    assert.throws(()=>addQuantities(original,{...extra,...patch}),/different solve or basis/);
  }
  for(const patch of [{id:"other"},{factor:1}]) {
    assert.throws(()=>addQuantities(original,{...extra,operands:[{...next,...patch}]}),/terms changed/);
  }
  assert.throws(()=>addQuantities(original,original),/Duplicate quantity/);
  assert.throws(()=>addQuantities(original,{...extra,operands:[term]}),{message:"Ambiguous operand source first"});
  const both=addQuantities(original,extra);
  assert.equal(both.arrays.size,original.arrays.size+1);
  assert.deepEqual([...both.operands![0].rows.keys()],["first","next"]);
  assert.equal(both.operands![0].rows.get("next"),row);
  assert.deepEqual([original,extra],before);
});

test("the four default arrays and their diagnostics identify the requested quantity and basis exactly",async()=>{
  const model=readings();
  assert.deepEqual(displacementKinds,["global_nodal_displacement_x","global_nodal_displacement_y","global_nodal_displacement_z"]);
  assert.deepEqual(directions,["x","y","z"]);
  assert.deepEqual(rotationKinds,["global_nodal_rotation_x","global_nodal_rotation_y","global_nodal_rotation_z"]);
  assert.equal(reactionKind,"support_reaction_component_v2");
  const data=model.arrays.get(kind)!;
  const fault=(item:ViewReading)=>verifyArray({...data,entries:[item]},kind,model.view,basis);
  const tip=data.entries[1];
  assert.throws(()=>fault({...tip,ordinal:-1}),{message:"Unexpected array member for load_case:tip-load, global_nodal_displacement_y"});
  assert.throws(()=>fault({...tip,si_shown:null}),{message:"Incomplete native reading for b-y"});
  assert.throws(()=>addQuantities(model,model),{message:"Duplicate quantity global_nodal_displacement_x"});
  const label={...tip,shown:""};
  assert.equal(shown({key:"UY",reading:label,signed:true},false),"");
  const unsigned=cantilever([record("combination","mix",{method:"absolute"})]);
  const input=await readArrays(testHost().host,unsigned,combination,4,[]);
  assert.equal(input.operands,undefined);
  const unbound=cantilever([record("combination","mix",{method:"algebraic"})]);
  const empty=await readArrays(testHost().host,unbound,combination,4,[]);
  assert.deepEqual(empty.operands,[]);
  const mixed={...tip,row:{...tip.row,source_result_refs:[],metadata:{...tip.row.metadata!,
    basis:"explicit_user_linear_combination",sign_convention:linear}}};
  assert.equal(signedComponent(empty,data,mixed,tip.row.metadata!.basis,()=>true),false);
});

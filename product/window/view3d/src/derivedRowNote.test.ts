import { test } from "node:test";
import assert from "node:assert/strict";
import type { ViewArray, ViewReading } from "@swbpipe/app";
import { array, cantilever, components, readings, record } from "./fixture.test.js";
import { displacementKinds, reactionKind, readArrays, type ViewHost, verifyArray } from "./arraySource.js";
import { geometry } from "./geometry.js";
import { buildDeformationOverlay } from "./deformationOverlay.js";
import { buildReactionOverlay } from "./reactionOverlay.js";

const kinds=[...displacementKinds,reactionKind];
const linear="positive value follows explicit user linear combination of matching source result sign conventions";
const combined={ref_type:"combination",ref_id:"C"};

function supplied(method:string,swap=false) {
  const view=cantilever([
    record("case","cold"),
    record("combination","C",{method}),
    record("term","first",{combination:"C",operand:"tip-load",factor:{unit:"1",value:1}}),
    record("term","second",{combination:"C",operand:"cold",factor:{unit:"1",value:-1}}),
  ]);
  const base=readings(view);
  const host:ViewHost={offered:new Map(),async send(_,raw) {
    const {basis,kind}=JSON.parse(raw);
    const source=base.arrays.get(kind)!;
    const entries=source.entries.map(({row,...entry},i)=>{
      const combinedRow=basis.ref_type==="combination";
      const refs=["tip-load","cold"].map((prefix,n)=>prefix+"/"+(swap && i===0 && n===1 ? "wrong" : row.id));
      const metadata=combinedRow ? {...row.metadata!,
        basis:method==="algebraic"?"explicit_user_linear_combination":"explicit_user_"+method,
        sign_convention:method==="algebraic"?linear:"magnitude only"} : row.metadata;
      if (basis.ref_id==="cold") return {...entry,si_value:0,shown:"0 "+row.unit,si_shown:"0 "+entry.si_unit,
        row:{...row,value:0,id:"cold/"+row.id,basis_ref:basis}};
      return {...entry,row:{...row,id:basis.ref_id+"/"+row.id,basis_ref:basis,metadata,
        source_result_refs:combinedRow?refs:[]}};
    });
    return {...source,entries};
  }};
  return {host,view,index:geometry(view)};
}

test("a signed combination keeps both factors and the source of each component", async()=>{
  const {host,view,index}=supplied("algebraic");
  const source=await readArrays(host,view,combined,view.revision,kinds);
  assert.deepEqual(source.operands?.map(o=>[o.id,o.factor]),[["tip-load",1],["cold",-1]]);
  assert.equal(buildDeformationOverlay(index,source).state,"available");
  assert.deepEqual(buildReactionOverlay(index,source).forces.get("fixed")?.components,{x:0,y:-1000,z:400});
  assert.equal(source.operands?.[1].rows.get("cold/fixed-Fx")?.row.basis_ref?.ref_id,"cold");
});

test("unsigned and mixed sources keep their readings and cannot supply a shape or an invented load", async()=>{
  for (const method of ["algebraic","srss","absolute"]) {
    const {host,view,index}=supplied(method,true);
    const source=await readArrays(host,view,combined,view.revision,kinds);
    const shape=buildDeformationOverlay(index,source);
    assert.equal(shape.state,"unavailable");
    assert.equal(shape.readings.get("b")?.length,3);
    const loads=buildReactionOverlay(index,source);
    assert.equal(loads.readings.get("fixed")?.components.size,6);
    assert.equal(loads.forces.size,0);
    if (method!=="algebraic") assert.equal(loads.moments.size,0);
  }
});

test("array identity, ordinal, case, missing status, unit and row provenance stay bound to one solve",()=>{
  const source=readings();
  const data=source.arrays.get(reactionKind)!;
  const check=(value:ViewArray)=>verifyArray(value,reactionKind,source.view,source.basis);
  check(data);
  for(const delta of [{solve:"other"},{revision:999},{state:"other"}]) {
    assert.throws(()=>check({...data,identity:{...data.identity,...delta}}),/another solve/);
  }
  assert.throws(()=>check({...data,current:false}),/another solve/);
  const row=data.entries[0];
  for (const wrong of [{...row.row,kind:"other"},{...row.row,basis_ref:combined},{...row.row,id:""}]) {
    assert.throws(()=>check({...data,entries:[{...row,row:wrong}]}),/Unexpected/);
  }
  const repeat=(e:ViewReading)=>check({...data,entries:[row,e]});
  assert.throws(()=>repeat({...row,ordinal:1}),/Unexpected/);
  assert.throws(()=>repeat({...data.entries[1],ordinal:0}),/Unexpected/);
  assert.throws(()=>check({...data,entries:[{...row,si_value:NaN}]}),/Incomplete/);
  const [missing]=components("fixed",[null]);
  check(array("support",[missing]));
  assert.throws(()=>check(array("support",[{...missing,shown:"0 N"}])),/absent/);
});

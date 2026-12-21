import assert from "node:assert/strict";
import { test } from "node:test";
import type { NativeConnection, NativeRecord, SolvedView, ViewArray, ViewReading } from "@swbpipe/app";
import { geometry, type Vec3 } from "./geometry.js";

export const basis = {ref_type:"load_case",ref_id:"tip-load"};
export const identity = {revision:4,solve:"preview-1",state:"invented"};
export function record(kind:string,id:string,fields:Record<string,unknown> = {}):NativeRecord {
  return {kind,id,fields:Object.fromEntries(Object.entries(fields).map(([key,value])=>[key,{entered:{value}}]))};
}

export function fixture(points:ReadonlyMap<string,Vec3>, connections:readonly NativeConnection[],
  records:readonly NativeRecord[]=[], revision=4):SolvedView {
  const sites = [...points].map(([id, {x,y,z}])=>({id, metres:[x,y,z]}));
  const ids = new Set(records.map(row=>row.id));
  return {
    ...identity, revision, current:true,
    geometry:{revision, points:sites, ends:[], connections},
    document:{project:record("project","project"), records:[
      ...sites.map(({id})=>record("node",id)),
      ...connections.filter(item=>!ids.has(item.id)).map(({kind,id,nodes})=>record(kind,id,nodes)),
      ...records, record("case",basis.ref_id),
    ]},
  };
}

export function cantilever(extra: readonly NativeRecord[] = []) {
  return fixture(new Map([["a",{x:0,y:0,z:0}],["b",{x:2,y:0,z:0}]]), [
    {kind:"pipe",id:"ab",nodes:{from_node:"a",to_node:"b"}},
    {kind:"support",id:"fixed",nodes:{node:"a"}},
  ], [record("support","fixed",{family:"anchor",node:"a"}), ...extra]);
}

export function reading(id:string,kind:string,entity_ref:string,value:number|null,unit:string,
  metadata?: ViewReading["row"]["metadata"]):ViewReading {
  const si_unit = unit==="mm" ? "m" : unit;
  const si_value = value===null ? null : unit==="mm" ? value / 1000 : value;
  return {ordinal:0,shown:value===null ? null : value+" "+unit,si_unit,si_value,
    si_shown:si_value===null ? null : si_value+" "+si_unit,
    row:{id,kind,entity_ref,value,unit,basis_ref:basis,metadata}};
}

export function array(place:string,rows:readonly ViewReading[],quantity="Axial force"):ViewArray {
  return {identity,current:true,quantity,place,combine:"signed_component",sign:"Positive along the model axis",
    entries:rows.map((row,ordinal)=>({...row,ordinal}))};
}

type Named = {id:string; label:string; provenance:string};
export type PickingFixture = {
  nodes: (Named & {position:Vec3})[];
  pipe_segments: (Named & {from:string;to:string;section:object;material:string})[];
  supports: (Named & {node:string;restraints:string[]})[];
  components: (Named & {node:string;kind:string})[];
  project: {id:string;[key:string]:unknown};
  [key:string]:unknown;
};
export function pickingIndex(data:PickingFixture,revision:number) {
  const points = new Map(data.nodes.map(({id,position})=>[id,position]));
  const connections: NativeConnection[] = [
    ...data.pipe_segments.map(({id,from,to})=>({kind:"pipe",id,nodes:{from_node:from,to_node:to}})),
    ...data.supports.map(({id,node})=>({kind:"support",id,nodes:{node}})),
    ...data.components.map(({id,node,kind})=>({id,kind,nodes:{from_node:node,to_node:node}})),
  ];
  return geometry(fixture(points,connections,[],revision));
}

import { displacementKinds, reactionKind, type Sources, type ViewHost } from "./arraySource.js";

export const actionSign = "support-on-pipe; positive global force and right-hand couple about attached node; force and moment norms remain separate";
export function reaction(at:string,key:string,value:number|null) {
  return reading(at+"-"+key,reactionKind,at,value,key.startsWith("F") ? "N" : "N*m",
    {component:key,location:"node",basis:"recovered_from_assembled_support_law",coordinate_system:"global",
      sign_convention:actionSign});
}
export function components(at:string,values:(number|null)[]) {
  return values.map((v,i)=>reaction(at,["Fx","Fy","Fz","Mx","My","Mz"][i],v));
}

export function translations(input:Record<string, (number|null)[]>) {
  return displacementKinds.map((kind,i)=>{
    const axis=["x","y","z"][i];
    return array("node",Object.entries(input).map(([id,values])=>reading(id+"-"+axis,kind,id,values[i],"mm",{
      component:"nodal_displacement_"+axis,coordinate_system:"global",location:"node",
      basis:"solved_from_global_linear_system",sign_convention:"positive value follows the global cartesian "+
        axis.toUpperCase()+" axis displacement of the node",
    })),"Nodal displacement "+axis.toUpperCase());
  });
}

export function readings(view=cantilever(),input:Record<string, (number|null)[]>={a:[0,0,0],b:[0,.4,-.1]},
  actions=components("fixed",[0,-1000,400,0,-800,-2000])):Sources {
  const arrays=new Map<string,ViewArray>();
  translations(input).forEach((entry,i)=>arrays.set(displacementKinds[i],entry));
  arrays.set(reactionKind,array("support",actions,"Support reaction component"));
  return {view,basis,arrays};
}

export const commands = new Map<string,{operation?:object}>([
  ["apply_changes",{}], ["read_model",{}],["read_solved_view",{}],["read_view_array",{}],
  ["vertex",{operation:{action:"create",record:"node"}}],
  ["tube",{operation:{action:"create",record:"pipe"}}],
  ["restraint",{operation:{action:"create",record:"support"}}],
  ["fit",{operation:{action:"create",record:["bend","tee","branch","valve","reducer","rigid","flange","expansion_joint"]}}],
  ["remove",{operation:{action:"delete",record:"node"}}],
]);

export function testHost(source=readings()) {
  const calls:{name:string;args:Record<string,unknown>;revision:number}[]=[];
  const host:ViewHost = {offered:commands, async send(name,raw,expected) {
    const args = JSON.parse(raw);
    calls.push({name,args,revision:expected.model});
    if (expected.model!==source.view.revision) throw Error("Revision changed");
    if (name==="read_model" || name==="read_solved_view") return source.view;
    if (name==="read_view_array") return source.arrays.get(args.kind) ?? array("member",[]);
    if (name==="apply_changes") return {model:expected.model+1};
    throw Error("Unexpected call "+name);
  }};
  return {host,calls};
}

if (import.meta.main) test("the fixture exposes a pipe and anchor on one revision and refuses stale reads",async()=>{
  const {host}=testHost();
  const view=await host.send("read_model","{}",{model:4}) as SolvedView;
  const drawing=geometry(view);
  assert.deepEqual(drawing.members,[{id:"ab",from:"a",to:"b"}]);
  assert.deepEqual(drawing.supports,[{id:"fixed",node:"a",family:"anchor"}]);
  await assert.rejects(host.send("read_model","{}",{model:3}),/Revision changed/);
  await assert.rejects(host.send("unavailable","{}",{model:4}),/Unexpected call/);
});

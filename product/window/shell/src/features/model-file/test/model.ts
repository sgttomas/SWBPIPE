import { openSession } from "../../../session.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { service } from "../../../test/session.js";

export const hash = "8".repeat(64);
export const file = {name:"Line 14.json",state:hash,sha256:hash,bytes:3451,schema_version:"1.0.0"};
export const saved = {revision:1,file,replaced:false,durability:"synced"};
export const opened = {revision:2,file};
export const entry = (value:unknown) => ({entered:{value}});
export const material = {id:"M9",kind:"material",fields:{
  elastic_modulus:entry({value:200,unit:"GPa"}),
  poisson_ratio:entry({value:0.3,unit:"1"}),
  constitutive_basis:entry("homogeneous_isotropic_E_nu_v1"),
}};
export const section = {id:"S1",kind:"section",fields:{
  outside_diameter:entry({value:200,unit:"mm"}),wall_thickness:entry({value:10,unit:"mm"}),
  corrosion_allowance:entry({value:0,unit:"mm"}),
}};
export function model(revision=1,state=hash,records:unknown[]=[material,section]){
  return {revision,state,geometry:{revision,points:[],connections:[]},document:{
    project:{fields:{up:entry("+Z"),pressure_treatment:entry("exact_pressure_v3"),shear_model:entry("euler_bernoulli")}},
    records,
  }};
}

export async function client(reply:(name:string)=>unknown,first=model(),offered=true){
  const calls:{name:string;args:Record<string,unknown>}[]=[];
  let dispatch!:(x:{payload:unknown})=>void;
  const session=await openSession(async(name,bytes)=>{
    if(name==="read_capabilities")return {read_model:service("Current model"),
      ...(offered ? {open_model:service("Open"),save_model:service("Save"),
        open_project:service("Open"),save_project:service("Save")} : {})};
    const data=JSON.parse(new TextDecoder().decode(bytes));
    calls.push({name,args:data});
    if (calls.length===1) return first;
    return reply(name);
  },async (_,fn)=>{dispatch=fn;return ()=>{};});
  const send=(view:unknown)=>dispatch({payload:{event:"view",view}});
  const props=()=>({session,snapshot:session.snapshot(),close(){}});
  return {session, calls, send, props, view:session.snapshot().view!};
}

if (import.meta.main) test("a read-only file trial cannot invoke either chooser",async()=>{
  const {session,calls}=await client(()=>model(),model(),false);
  for (const name of ["open_model","save_model","open_project","save_project"]) {
    await assert.rejects(session.send(name,"{}"),/Unavailable command/);
  }
  assert.deepEqual(calls.map(c=>c.name),["read_model"]);
});

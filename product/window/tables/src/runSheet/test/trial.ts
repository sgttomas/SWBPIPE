import {test} from "node:test";
import assert from "node:assert/strict";
import type {Entry, Key, Row, RunSheetHost, Sheet, Value} from "../runSheetModel.js";

export const fields = (value:Value, source?:string, field?:string, pending=false):Entry=>({
  value, source:{author:pending?"assistant":"person",pending,origin:source ? {kind:"carried",record:source,field} : {kind:"entered"}},
});
export const q=(n:number,u:string)=>({value:n,unit:u});
export const row=(kind:string,id:string,values:Record<string,Value>={}):Row=>({
  id,kind,fields:Object.fromEntries(Object.entries(values).map(([k,v])=>[k,{entered:fields(v)}])),
});
export const node=(id:string,number=id)=>row("node",id,{number});
export const properties=[row("material","M"),row("section","S"),row("section","S2")];
export const pipe=(id:string,from:string,to:string)=>row("pipe",id,{from_node:from,to_node:to,material:"M",section:"S"});
export function model(rows:Row[]=[],revision=1): Sheet {
  return {
    revision,state:"state"+revision,document:{project:row("project","study"),records:rows},
    geometry:{revision,connections:[],points:rows.filter(r=>r.kind==="node").map(({id},i)=>({id,metres:[i,0,0]}))},
  };
}

export const proposed={startId:"root",startx:"0",starty:"0",startz:"0",startunit:"m",
  dx:"2",dy:"0",dz:"0",dunit:"m",kind:"pipe",nodeId:"tip",pipeId:"segment",number:"10",orientation:"0 1 0",material:"M",section:"S"};

const descriptions=[
  ["place","node"],["connect","pipe"],["restrain","support"],["loading","operating_values"],
  ["component",["bend","tee","branch","valve","flange","reducer","rigid","expansion_joint"]],
  ["factor","intensification"],
] as const;
type Call = {name:string; source:string; revision:number};
export function trial(current=model(properties)) {
  const calls:Call[]=[];
  const offered=new Map<string,{operation?:object}>();
  for(const [command,record] of descriptions){
    offered.set(command,{operation:{action:command==="loading"?"assign":"create",record}});
  }
  offered.set("read_model",{});
  offered.set("remove",{operation:{action:"delete",record:"pipe"}});
  const services=new Map<string,(data:any)=>unknown>();
  services.set("read_model",()=>current);
  services.set("apply_changes",()=>({model:current.revision+1}));
  services.set("convert_quantities",({items})=>({items:items.map((item:{id:string;value:number;from_unit:string})=>({
    id:item.id,unit:"m",status:"converted",value:item.value * (new Map([["m",1],["mm",0.001],["ft",0.3048],["in",0.0254]]).get(item.from_unit)??NaN)
  }))}));
  const host:RunSheetHost={
    offered, async send(name,source,expected){
      calls.push({name,source,revision:expected.model});
      return services.get(name)!(JSON.parse(source));
    }
  };
  const selected:Key[]=[];
  return {host,calls,services,offered,selected,
    props:{host,revision:current.revision,onSelect:(key:Key)=>{selected.push(key);}}};
}

if (import.meta.main) test("the trial offers only the supplied edit descriptions",()=>{
  const {host}=trial();
  assert.equal(host.offered.size,8);
});

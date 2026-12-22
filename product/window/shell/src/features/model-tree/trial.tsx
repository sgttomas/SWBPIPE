import "../../test/dom.js";
import {afterEach, test} from "node:test";
import assert from "node:assert/strict";
import {act, cleanup, fireEvent, render, screen, waitFor} from "@testing-library/react";
import {useState, useSyncExternalStore} from "react";
import type {SelectionKey} from "@swbpipe/app";
import type {TableRow} from "@swbpipe/tables";
import {openSession} from "../../session.js";
import {service} from "../../test/session.js";
import {ModelTree} from "./ModelTree.js";

afterEach(cleanup);
export {assert, test, act, fireEvent, screen, waitFor};
export const click = (name:string) => fireEvent.click(screen.getByRole("button",{name}));
export const input = (name:string) => screen.getByLabelText(name) as HTMLInputElement;
export const type = (name:string,value:string) => fireEvent.change(input(name),{target:{value}});
export const source = {author:"person",origin:{kind:"entered"},pending:false};
export const entered = (value:NonNullable<TableRow["fields"][string]["entered"]>["value"], from:TableRow["source"]=source):TableRow["fields"][string] =>
  ({entered:{value,source:from}});
export const quantity = (value:number,unit:string):TableRow["fields"][string] => entered({value,unit});
export const row = (kind:string,id:string,fields:TableRow["fields"]={}):TableRow => ({kind,id,source,fields});

const commands = {
  revise:{action:"modify",records:{bend:["radius","angle","notes"],node:["x","name"],tee:["modifier_source"],
    valve:["name","component_weight"],material:["elastic_modulus","poisson_ratio","constitutive_basis"],
    section:["outside_diameter","wall_thickness","corrosion_allowance","mill_tolerance"]}},
  label_line:{action:"enter",record:"line",fields:["name","tags"]},
  load:{action:"modify",default_record:"point_load",records:{point_load:["force_y","moment_z"]}},
  support:{action:"modify",records:{support:["family","gap","restraints","notes"]}},
  check_value:{action:"confirm"},
  annotate:{action:"note"},
  erase_annotation:{action:"remove_note"},
  choose_value:{action:"offer"},
  label_node:{action:"enter",record:"node",fields:["number","name","tags"]},
  label_support:{action:"enter",record:"support",fields:["number","name","tags"]},
  add_section:{action:"create",record:"section"},
  add_material:{action:"create",record:"material"},
  remove_support:{action:"delete",record:"support"},
  remove_node:{action:"delete",record:"node"},
  remove_pipe:{action:"delete",record:"pipe"},
  remove_component:{action:"delete",record:["bend","valve"]},
  units:{action:"display_unit"},
  setting:{action:"setting"},
};

export function view(records:readonly TableRow[],revision:number) {
  const nodes = records.filter(row=>row.kind==="node");
  const connections = records.filter(row=>row.fields.node || row.fields.from_node)
    .map(({kind,id,fields})=>({kind,id,nodes:Object.fromEntries(Object.entries(fields)
      .filter(([key])=>["node","from_node","to_node"].includes(key))
      .map(([key,entry])=>[key,String(entry.entered?.value)]))}));
  return {revision, state:"state"+revision, document:{project:row("project","study"),records},
    geometry:{revision,points:nodes.map(({id})=>({id,metres:[0,0,0]})),ends:[],connections}};
}

export async function trial(records:readonly TableRow[],first?:SelectionKey) {
  let current = view(records,4);
  let notify:(event:{payload:unknown})=>void;
  const offers = Object.fromEntries(Object.entries(commands).map(([name,operation]) =>
    [name,{...service(name),operation}]));
  const edits:{name:string;expected:{model:number;pack?:number};args:unknown;source:string}[]=[];
  const selections:SelectionKey[]=[];
  const actions = {apply:():unknown=>({}),read:():unknown=>current};
  const session = await openSession(async(name,bytes)=>{
    if (name==="read_capabilities") return {...offers,read_model:service("Current model"),read_pack:service("Pack"),
      undo:service("Undo"),redo:service("Redo")};
    if (name==="read_model") return actions.read();
    if (name==="read_pack") return {revision:7};
    const source = new TextDecoder().decode(bytes);
    const envelope = JSON.parse(source);
    edits.push({name,expected:envelope.expected,args:envelope.arguments,source});
    return actions.apply();
  },async(_,receive)=>{notify=receive;return ()=>{};});
  let select:(key:SelectionKey)=>void;
  function Host() {
    const snapshot = useSyncExternalStore(session.subscribe,session.snapshot);
    const [selected,setSelected] = useState(first);
    select = setSelected;
    return <ModelTree snapshot={snapshot} session={session} selected={selected}
      onSelect={item=>{selections.push(item);setSelected(item);}} close={()=>{}}/>;
  }
  render(<Host/>);
  await screen.findByLabelText("Kind");
  return {edits,selections,actions,session,select:(item:SelectionKey)=>act(()=>select(item)),
    publish:async(rows:readonly TableRow[])=>{
      current = view(rows,current.revision+1);
      await act(async()=>notify({payload:{event:"view",view:current}}));
    }};
}

export async function edit(field:string,value:string,unit?:string) {
  click("Edit "+field);
  type(field,value);
  if (unit) type(field+" unit",unit);
  await act(async()=>{click("Apply");});
}

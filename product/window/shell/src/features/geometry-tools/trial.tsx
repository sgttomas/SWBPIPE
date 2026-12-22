import "../../test/dom.js";
import {afterEach,describe,it} from "node:test";
import assert from "node:assert/strict";
import {act, cleanup, fireEvent, render, screen, waitFor, within} from "@testing-library/react";
import type {TableRow} from "@swbpipe/tables";
import type {Session} from "../../session.js";
import type {Change, Entry, EntryProps} from "../entry/types.js";
import {CommitContext} from "../entry/controls.js";
import {encode} from "../entry/encoding.js";
import {GeometryToolsPanel} from "./GeometryToolsPanel.js";
import type {Convert} from "./directionArithmetic.js";

afterEach(cleanup);
export {assert, it, describe, screen, waitFor, within, fireEvent};
export const enter = (label:string,value:string) => fireEvent.change(screen.getByLabelText(label),{target:{value}});
export const click = async (label:string) => act(async () => {fireEvent.click(screen.getByRole("button",{name:label}));});
export const input = (label:string) => screen.getByLabelText(label) as HTMLInputElement;
export const wire = (input:unknown) => JSON.parse(encode(input));
const source = {author:"person",origin:{kind:"entered"},pending:false};
type Value = NonNullable<TableRow["fields"][string]["entered"]>["value"];
export function row(kind:string,id:string,values:Record<string,Value>={}):TableRow {
  const fields = Object.fromEntries(Object.entries(values).map(([key,value]) => [key,{entered:{value,source}}]));
  return Object.freeze({kind,id,fields,source});
}
export const node = (id:string,x:number,y:number,z:number,unit="ft") => row("node",id,{x:{value:x,unit},y:{value:y,unit},z:{value:z,unit}});
export const pipe = (id:string,from_node:string,to_node:string) => row("pipe",id,{from_node,to_node,section:"S",material:"M"});

export function splitPartsModel() {
  return [
    node("node:A",0.1,1.25,12.345),node("node:B",7.3,-3.7,0.017),node("node:C",7.3,-3.7,9),
    node("node:D",20,-3.7,9),node("node:E",32.5,-3.7,9),
    pipe("pipe:S","node:A","node:B"),pipe("pipe:V","node:B","node:C"),
    pipe("pipe:W","node:C","node:D"),pipe("pipe:H","node:D","node:E"),
    row("support","support:E",{family:"guide",node:"node:E",restraints:["UY","UZ"]}),
    row("section","S"),row("material","M"),row("section","other"),row("material","alloy"),
  ];
}
export function reconnectModel() {
  return [
    node("node:A",0,0,0),node("node:B",5,0,0),node("node:C",5,5,0),node("node:D",10,0,0),
    pipe("pipe:P","node:A","node:B"),pipe("pipe:Q","node:B","node:D"),
    row("support","anchor",{node:"node:A",family:"anchor"}),
  ];
}

// Exact identities and hand conversions used by these invented UI cases.
export const convert:Convert = async (value,from,to) => {
  if (from === to) return value;
  if (from === "in" && to === "ft") return value / 12;
  if (from === "m" && to === "ft") return value / 0.3048;
  if (from === "deg" && to === "rad") return value * Math.PI / 180;
  throw Error("Unexpected conversion");
};

const operations:Record<string,object> = {
  set_field:{action:"modify",records:{node:["tags"],pipe:["tags"],bend:["tags"]}},
  rename_support:{action:"enter",record:"support",fields:["tags"]},
  transform_pipe_run:{},create_node:{},delete_node:{},reconnect_pipe_run:{},insert_bend_at_corner:{},
  update_support:{},assign_section:{},delete_support:{},assign_condition_set:{},split_pipe_run:{},
  create_intensification:{},set_source_note:{},
};
export function props(records: readonly TableRow[] = splitPartsModel()):EntryProps {
  return {revision:4,project:row("project","project"),records,
    offered:new Map(Object.entries(operations).map(([name,operation]) =>
      [name,{operation,description:name,layers:["window"]}])),
    read:async(name,args) => {
      assert.equal(name,"convert_quantities");
      const [{id,from_unit,to_unit,value,dimension_id}] = args.items as
        {id:string;from_unit:string;to_unit:string;value:number;dimension_id:"length"|"angle"}[];
      return {items:[{id,unit:to_unit,status:"converted",value:await convert(value,from_unit,to_unit,dimension_id)}]};
    }};
}
export function trial(Component: Entry["content"] = GeometryToolsPanel, data:EntryProps = props()) {
  const calls:{name:string;args:string;changes:Change[]}[] = [];
  const state = {revision:data.revision,refusal:""};
  const session = {
    snapshot:() => ({view:{revision:state.revision}}),
    offered:data.offered,
    send:async(name:string,args:string,expected:{model:number}) => {
      assert.equal(expected.model,data.revision);
      const {changes} = JSON.parse(args) as {changes:Change[]};
      calls.push({name,args,changes});
      if (state.refusal) throw Error(state.refusal);
      return {model:state.revision,changes:changes.map(change => ({
        operation:change.operation,target:change.arguments.target,
        records:[{after:{record:row("pipe",String(change.arguments.target))}}],
      }))};
    },
  } as unknown as Session;
  const view = render(<CommitContext.Provider value={{session,revision:data.revision}}>
    <Component {...data}/>
  </CommitContext.Provider>);
  return {calls,state,view};
}

import "../../test/dom.js";
import {afterEach, test} from "node:test";
import assert from "node:assert/strict";
import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import type {TableRow,Source} from "@swbpipe/tables";
import type {Session} from "../../session.js";
import {CommitContext} from "../entry/controls.js";
import type {EntryProps,Change} from "../entry/types.js";
import {LoadCaseManagerPanel} from "./LoadCaseManagerPanel.js";

afterEach(cleanup);
export {assert,test,act,fireEvent,screen,waitFor};
export const field=(label:string)=>screen.getByLabelText(label) as HTMLInputElement;
export const enter=(label:string,value:string)=>fireEvent.change(field(label),{target:{value}});
export const click=(label:string)=>fireEvent.click(screen.getByRole("button",{name:label}));
export const submit=async(label:string)=>{await act(async()=>{click(label);});};
export const source:Source={author:"person",origin:{kind:"entered"},pending:false};
export const cell=(value:NonNullable<TableRow["fields"][string]["entered"]>["value"],from:Source=source):TableRow["fields"][string]=>({entered:{value,source:from}});
export const row=(kind:string,id:string,fields:TableRow["fields"]={}):TableRow=>({kind,id,source,fields});
export const cases=(...ids:string[])=>ids.map(id=>row("case",id,{loads:cell([])}));
export const combo=(id:string,method="algebraic")=>row("combination",id,{method:cell(method)});
export const term=(id:string,owner:string,operand:string,factor:number)=>row("term",id,{
  combination:cell(owner),operand:cell(operand),factor:cell({value:factor,unit:"1"})
});

export function trial(records:readonly TableRow[],options:Partial<EntryProps>={}) {
  const offered = new Map(["create_load_case","create_primitive_load","delete_primitive_load","delete_load_case",
    "create_combination","create_combination_term","delete_combination","delete_combination_term",
    "set_load_case_test_condition","clear_load_case_test_condition","assign_test_values","preview_conditions",
    "create_support_choice","delete_support_choice","create_envelope","delete_envelope","set_field","update_load"]
    .map(name=>[name,{description:name,layers:["window"],operation:name==="update_load" ?
      {action:"modify",records:{point_load:["force_y","moment_z"],distributed_load:["y"]}} :
      name==="set_field" ? {action:"modify",records:{case:["name","category","friction_active","resisted_loads"],
        combination:["method","category"],term:["factor","operand"],envelope:["operands"]}} : {action:"create"}}]));
  let revision=options.revision ?? 4;
  const sent:{name:string;source:string;changes:Change[];expected:{model:number}}[]=[];
  const request={effect:async()=>({})};
  const session = {
    offered,
    snapshot:()=>({view:{revision}}),
    send:async(name:string,source:string,expected:{model:number})=>{
      sent.push({name,source,changes:JSON.parse(source).changes,expected});
      return request.effect();
    }
  } as unknown as Session;
  function page(rows:readonly TableRow[]) {
    return <CommitContext.Provider value={{session,revision}}>
      <LoadCaseManagerPanel project={row("project","study",{pressure_treatment:cell("exact_pressure_v3")})}
        offered={offered} read={async()=>({})} {...options} records={rows} revision={revision}/>
    </CommitContext.Provider>;
  }
  const {rerender}=render(page(records));
  return {sent,request,publish:(rows=records)=>{revision++;rerender(page(rows));}};
}

export function loadModel() {
  return [row("node","n"),row("pipe","span"),row("support","end"),...cases("A")];
}

export function loadDraft() {
  enter("Load ID","pull");
  enter("Load case","A");
  enter("Load kind","concentrated_force");
  enter("Axes","model");
  enter("Direction","global_y");
  enter("Magnitude unit","N");
}

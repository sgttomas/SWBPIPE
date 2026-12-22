import "../../test/dom.js";
import {afterEach,it} from "node:test";
import assert from "node:assert/strict";
import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import type {TableRow} from "@swbpipe/tables";
import {service,view} from "../../test/session.js";
import {openSession} from "../../session.js";
import {EntryHost} from "../entry/EntryHost.js";
import entry from "./ProjectUnitsSection.js";
import type {ProjectUnitMap} from "./projectUnitSelection.js";

afterEach(cleanup);
export {it,assert,act,fireEvent,screen,waitFor};

const source = {author:"person",pending:false,origin:{kind:"entered"}};
export function project(units:Partial<ProjectUnitMap>):TableRow {
  return Object.freeze({id:"study", kind:"project", source, fields:Object.freeze(Object.fromEntries(
    Object.entries(units).map(([key,value]) => ["display_"+key,{entered:{value,source}}])))});
}

export const input = (name:string) => screen.getByLabelText(name) as HTMLSelectElement;
export const choose = (name:string,value:string) => fireEvent.change(input(name),{target:{value}});
export async function press(name:string) {
  await act(async () => {fireEvent.click(screen.getByRole("button",{name}));});
}

export async function open(initial:TableRow, apply:()=>unknown=()=>({})) {
  function document(row:TableRow, revision:number) {
    return {...view(revision),document:{project:row,records:[{
      kind:"node",id:"n1",fields:{x:{entered:{value:{value:12,unit:"in"},source}}},source,
    }]}};
  }
  let current=document(initial,1);
  const calls:string[]=[];
  let emit!:(event:{payload:unknown})=>void;
  const session=await openSession(async(name,bytes)=>{
    if (name === "read_capabilities") return {
      set_project_unit:{...service("Set unit"),operation:{action:"display_unit"}},
      apply_changes:service("Apply"),read_model:service("Read model"),
    };
    if (name==="read_model") return current;
    assert.equal(name,"apply_changes");
    calls.push(new TextDecoder().decode(bytes));
    return apply();
  },async(_,receive)=>{ emit=receive; return ()=>{}; });
  const form=()=> <EntryHost session={session} snapshot={session.snapshot()} entry={entry}/>;
  const host=render(form());
  await screen.findByLabelText("Unit preset");
  function advance(revision:number,row=current.document.project) {
    current=document(row,revision);
    emit({payload:{event:"view",view:current}});
  }
  return {
    sent:()=>calls.map(request=>JSON.parse(request)),
    publish:async(row:TableRow,revision:number)=>{
      advance(revision,row);
      host.rerender(form());
      await screen.findByLabelText("Unit preset");
    },
    advance,
  };
}

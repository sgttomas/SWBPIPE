import "../../test/dom.js";
import {afterEach, test} from "node:test";
import assert from "node:assert/strict";
import {act, cleanup, fireEvent, render, screen} from "@testing-library/react";
import {useSyncExternalStore} from "react";
import type {TableRow} from "@swbpipe/tables";
import {EntryHost} from "../entry/EntryHost.js";
import {openSession} from "../../session.js";
import {service,view} from "../../test/session.js";
import entry from "./ModelSettingsSection.js";

afterEach(cleanup);
export {test,assert,screen};
export const choose = (label:string,value:string) => fireEvent.change(screen.getByLabelText(label),{target:{value}});
export const click = (name:string) => act(async () => { fireEvent.click(screen.getByRole("button",{name})); });
export const source = {author:"person",origin:{kind:"entered"},pending:false};
export const row = (kind:string,id:string,fields:TableRow["fields"] = {}):TableRow => ({kind,id,fields,source});
export const cell = (value:NonNullable<TableRow["fields"][string]["entered"]>["value"]):TableRow["fields"][string] => ({entered:{value,source}});
export async function trial(project:TableRow, records:TableRow[]=[]) {
  let native = {...view(1),document:{project,records}};
  let emit!:(event:{payload:unknown})=>void;
  const calls:string[]=[];
  const actions = {error:""};
  const commands = ["read_model","apply_changes","set_model_setting","clear_model_setting","choose_bare_weight","use_offered_value"];
  const session = await openSession(async (name,bytes) => {
    if (name === "read_capabilities") return Object.fromEntries(commands.map(key=>[key,service(key)]));
    if (name === "read_model") return native;
    assert.equal(name,"apply_changes");
    calls.push(new TextDecoder().decode(bytes));
    if (actions.error) throw Error(actions.error);
    return {};
  },async(_,receive)=>{emit=receive;return ()=>{};});
  function Host() {
    const snapshot = useSyncExternalStore(session.subscribe,session.snapshot);
    return <EntryHost session={session} snapshot={snapshot} entry={entry}/>;
  }
  render(<Host/>);
  await screen.findByLabelText("Signed up axis");
  return {actions,calls,session,latest:()=>JSON.parse(calls.at(-1)!).arguments.changes,
    publish:async (project:TableRow) => {
      native = {...view(native.revision+1),document:{project,records}};
      await act(async()=>{ emit({payload:{event:"view",view:native}}); });
    }};
}

import "../../test/dom.js";
import {afterEach,test} from "node:test";
import assert from "node:assert/strict";
import {cleanup, fireEvent, render, screen, waitFor, within} from "@testing-library/react";
import type {TableRow} from "@swbpipe/tables";
import {service, trial} from "../../test/session.js";
import {CommitContext} from "../entry/controls.js";
import {encode} from "../entry/encoding.js";
import type {Change,Entry} from "../entry/types.js";

afterEach(cleanup);
export {assert, test, fireEvent, screen, waitFor, within, encode};
export const input = (label:string) => screen.getByLabelText(label) as HTMLInputElement;
export const enter = (label:string,value:string) => fireEvent.change(input(label),{target:{value}});
export const click = (label:string) => fireEvent.click(screen.getByText(label,{selector:"button"}));
export const tick = (label:string) => fireEvent.click(input(label));
const source = {author:"person",origin:{kind:"entered"},pending:false};
type Value = NonNullable<TableRow["fields"][string]["entered"]>["value"];
export function row(kind:string,id:string,fields:Record<string,Value>={},pending=""):TableRow {
  return {kind,id,source,fields:Object.fromEntries(Object.entries(fields).map(([name,value]) => [
    name,{entered:{value, source:name === pending ? {author:"assistant",origin:{kind:"entered_by_assistant"},pending:true} : source}},
  ]))};
}
export const node = row("node","node:a",{x:{value:2,unit:"m"},y:{value:5,unit:"mm"}});
export const support = row("support","support:a",{family:"line_stop",node:node.id,restraints:["UY"],
  direction_x:{value:0,unit:"1"},direction_y:{value:1,unit:"1"},direction_z:{value:-0,unit:"1"}},"direction_y");

export async function formTrial(entry:Entry,operations:string[],records:TableRow[]=[node,support],
  project=row("project","project"),perform:(name:string) => unknown = () => ({})) {
  const names = [...operations,"apply_changes","derive_shear_modulus"];
  const {session,calls} = await trial(Object.fromEntries(names.map(name => [name,service(name)])),perform);
  const read = (name:string,args:Record<string,unknown>) => session.send(name,encode(args),{model:1});
  render(<CommitContext.Provider value={{session,revision:1}}>
    <entry.content project={project} records={records} revision={1} offered={session.offered} read={read}/>
  </CommitContext.Provider>);
  const edits = () => calls.filter(call => call.name === "apply_changes");
  async function apply(label:string):Promise<Change[]> {
    click(label);
    await waitFor(() => assert.equal(edits().length,1,document.querySelector("[role=alert]")?.textContent ?? undefined));
    const packet = JSON.parse(edits()[0].source);
    assert.deepEqual(packet.expected,{model:1});
    return packet.arguments.changes;
  }
  return {apply,edits,calls};
}

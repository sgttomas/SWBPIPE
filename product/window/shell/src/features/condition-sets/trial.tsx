import "../../test/dom.js";
import assert from "node:assert/strict";
import {afterEach, test} from "node:test";
import {act, cleanup, fireEvent, render, screen} from "@testing-library/react";
import type {TableRow} from "@swbpipe/tables";
import type {Entry, EntryProps, Change} from "../entry/types.js";
import type {Session} from "../../session.js";
import {CommitContext} from "../entry/controls.js";

afterEach(cleanup);
export {assert, test, act, screen, cleanup};
export const click = async (name: string) => {
  await act(async () => {fireEvent.click(screen.getByRole("button", {name}));});
};
export const enter = (name: string, value: string) => {
  fireEvent.change(screen.getByLabelText(name), {target:{value}});
};
export const tick = (name: string) => fireEvent.click(screen.getByRole("checkbox", {name}));
export const source = {author:"person", origin:{kind:"entered"}, pending:false};
export const row = (kind: string, id: string, fields: TableRow["fields"] = {}): TableRow => ({kind,id,fields,source});
export const entered = (value: NonNullable<TableRow["fields"][string]["entered"]>["value"], pending = false): TableRow["fields"][string] => ({
  entered:{value,source: pending ? {author:"assistant",origin:{kind:"entered_by_assistant"}, pending} : source}
});

export function offers(...operations: string[]) {
  return new Map(operations.map(name => [name,{description:name,layers:["window"]}]));
}

export function trial(entry: Entry, records: readonly TableRow[], options: Partial<EntryProps> = {}) {
  const {content: Form} = entry;
  let revision = options.revision ?? 4;
  const calls: {name:string; text:string; changes: Change[]; expected:unknown}[] = [];
  const props: EntryProps = {
    project:row("project", "study", {up:entered("+Z")}), revision, records, offered:offers(),
    read:async () => {throw Error("Unexpected read");}, ...options
  };
  const reply = {send: async (): Promise<unknown> => ({})};
  const session = {
    offered:props.offered,
    snapshot: () => ({view:{revision}}),
    send: (name: string, text: string, expected: unknown) => {
      calls.push({name,text,expected,changes:JSON.parse(text).changes});
      return reply.send();
    }
  } as unknown as Session;
  const show = () => <CommitContext.Provider value={{session, revision}}>
    <Form key={revision} {...props}/>
  </CommitContext.Provider>;
  const root = render(show());
  return {
    calls, reply,
    publish: (records: readonly TableRow[]) => {
      props.records = records;
      props.revision = ++revision;
      root.rerender(show());
    }
  };
}

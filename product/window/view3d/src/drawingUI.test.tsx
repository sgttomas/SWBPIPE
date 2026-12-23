import assert from "node:assert/strict";
import { withCleanup } from "./dom.test.js";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { Viewport } from "./View.js";
import { testHost } from "./fixture.test.js";
import type { SelectionKey } from "@swbpipe/app";
import type { ViewHost } from "./arraySource.js";

export const test=withCleanup(cleanup);

export async function open(host:ViewHost=testHost().host,completed=true) {
  function Trial({revision,hasResults}:{revision:number;hasResults:boolean}) {
    const [selected,onSelect]=useState<SelectionKey>();
    return <Viewport revision={revision} host={host} selected={selected} onSelect={onSelect}
      previews={hasResults?[{solve:"preview-1",revision:4}]:[]}/>;
  }
  const ui=render(<Trial revision={4} hasResults={completed}/>);
  await screen.findByRole("button",{name:"Draw"});
  return (revision:number,hasResults:boolean)=>ui.rerender(<Trial revision={revision} hasResults={hasResults}/>);
}

export function press(name:string) {
  fireEvent.click(screen.getByRole("button",{name}));
}
export function enter(name:string,value:string) {
  fireEvent.change(screen.getByLabelText(name),{target:{value}});
}
export async function show(status="Current revision") {
  press("Show results on model");
  await waitFor(()=>{
    if (screen.queryByLabelText("Drawing results")?.textContent!==status) throw Error("Awaiting solved view");
  });
}

if (import.meta.main) test("cancelling a drawing discards the draft and sends no mutation",async()=>{
  const {host,calls}=testHost();
  await open(host,false);
  press("Draw");
  enter("Draw Element ID","unused");
  press("Cancel drawing");
  press("Draw");
  assert.equal((screen.getByLabelText("Draw Element ID") as HTMLInputElement).value,"");
  assert.deepEqual(calls.map(c=>c.name),["read_model"]);
});

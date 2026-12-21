import "./render.js";
import {test} from "node:test";
import assert from "node:assert/strict";
import {cleanup,fireEvent,screen} from "@testing-library/react";
export {act,render,screen,fireEvent,waitFor} from "@testing-library/react";
export {default as assert} from "node:assert/strict";
export * from "./trial.js";

export function example(name:string,run:()=>Promise<void>) {
  test(name,async()=>{try{await run();}finally{cleanup();}});
}

export const button=(name:string)=>screen.getByRole("button",{name}) as HTMLButtonElement;
export const press=(name:string)=>fireEvent.click(button(name));
export const cell=(label:string)=>screen.getByLabelText(label) as HTMLSelectElement|HTMLInputElement;
export const fill=(label:string,value:string)=>fireEvent.change(cell(label),{target:{value}});
export const read=(label:string)=>screen.getByLabelText(label).textContent;
export async function ready(){await screen.findByRole("button",{name:"Add row"});}
export function straight() {
  for (const [key,value] of Object.entries({
    "Start node ID":"a","Start unit":"m","Start X":"0","Start Y":"0","Start Z":"0",
    "Offset unit":"mm","Offset X":"2000","Offset Y":"0","Offset Z":"0","Element kind":"pipe",
    "Local Y":"0, 1, 0","Element ID":"span","End node ID":"b",Material:"M",Section:"S"
  })) fill(key,value);
}
if(import.meta.main) example("the entry test starts with no sheet",async()=>{
  assert.ok(!screen.queryByRole("table"));
});

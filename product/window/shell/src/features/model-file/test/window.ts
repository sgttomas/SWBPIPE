import "../../../test/dom.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { cleanup, fireEvent, screen } from "@testing-library/react";
export {render,screen,act,waitFor} from "@testing-library/react";
export { default as assert } from "node:assert/strict";
export * from "./model.js";

export function example(name:string,run:()=>Promise<void>){
  test(name,async()=>{try{await run();}finally{cleanup();}});
}
export const read=async(label:string)=>(await screen.findByLabelText(label)).textContent;
export const press=(name:string)=>fireEvent.click(screen.getByRole("button",{name}));

if (import.meta.main) example("a new window has no file message or inherited model details",async()=>{
  assert.ok(screen.queryByLabelText("File name")===null);
  assert.ok(screen.queryByLabelText("Model records")===null);
});

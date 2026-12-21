import {test,open,press} from "./drawingUI.test.js";
import assert from "node:assert/strict";
import {screen} from "@testing-library/react";
import {cantilever,record,testHost} from "./fixture.test.js";
import {outsideRadii} from "./diameters.js";

test("a missing diameter or unit is visible and cannot be treated as a zero radius",async()=>{
  const {host,calls}=testHost();
  await open(host);
  press("More view controls");
  press("Outside diameter");
  assert.ok(await screen.findByText(/Missing outside diameter or unit on ab/));
  assert.equal(calls.length,1);
  for (const value of [{value:2},{value:0,unit:"m"},{unit:"mm"}]) {
    const view=cantilever([record("section","size",{outside_diameter:value}),record("pipe","ab",{section:"size"})]);
    await assert.rejects(outsideRadii(host,view,view.revision),/Missing/);
  }
  assert.equal(calls.length,1);
});

test("each drawn point needs an explicit coordinate unit even when every component is zero",async()=>{
  const {host,calls}=testHost();
  await open(host);
  press("Draw");
  assert.equal((screen.getByLabelText("Draw Start unit") as HTMLSelectElement).value,"");
  assert.equal((screen.getByLabelText("Draw End unit") as HTMLSelectElement).value,"");
  press("Cancel drawing");
  assert.deepEqual(calls.map(c=>c.name),["read_model"]);
});

test("the two endpoint selectors offer exactly the native length symbols",async()=>{
  await open();
  press("Draw");
  for (const end of ["Start","End"]) {
    const choices=screen.getByLabelText("Draw "+end+" unit") as HTMLSelectElement;
    assert.deepEqual(Array.from(choices.options,option=>option.value),["","m","mm","in","ft"]);
  }
});

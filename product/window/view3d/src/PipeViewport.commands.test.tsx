import {test, open,press } from "./drawingUI.test.js";
import assert from "node:assert/strict";
import { screen } from "@testing-library/react";
import { fitSelectionPlan } from "./viewportSelection.js";
import { geometry,selectionKeys } from "./geometry.js";
import { cantilever,testHost } from "./fixture.test.js";

test("Fit selection frames precisely the requested item and leaves the camera alone if it is hidden",()=>{
  const index=geometry(cantilever());
  const a=selectionKeys(index,{kind:"node",id:"a"}), b=selectionKeys(index,{kind:"node",id:"b"});
  const fitTarget=(keys:string[],hidden=new Set<string>())=>fitSelectionPlan(index,keys,hidden,new Map());
  assert.deepEqual(fitTarget(b)?.keys,b);
  assert.ok(fitTarget(b)!.bounds.min.x>fitTarget(a)!.bounds.max.x);
  assert.equal(fitTarget(b,new Set(b)),null);
  assert.equal(fitTarget([]),null);
});

test("camera and visibility commands have no document write path",async()=>{
  const {host,calls}=testHost();
  await open(host);
  for (const label of ["Front","Side","Top","Iso","Fit","Grid","Labels"]) press(label);
  press("More view controls");
  for(const name of ["Fit selection","Hide","Isolate"]) {
    assert.ok(screen.getByRole("button",{name}).matches(":disabled"));
  }
  press("Show all");
  assert.deepEqual(calls.map(c=>c.name),["read_model"]);
});

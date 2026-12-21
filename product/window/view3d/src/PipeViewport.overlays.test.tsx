import {test,open,press,show} from "./drawingUI.test.js";
import assert from "node:assert/strict";
import { screen,waitFor } from "@testing-library/react";
import {testHost} from "./fixture.test.js";

test("display data is opt-in, signed and tied to the exact preview, and discarded results disappear",async()=>{
  const {host,calls}=testHost();
  const renderAgain=await open(host);
  assert.deepEqual(calls.map(c=>c.name),["read_model"]);
  assert.ok(screen.queryByLabelText("Drawing results")===null);
  await show();
  assert.equal(screen.getByLabelText("3D UY").textContent,"0.4 mm");
  assert.equal(screen.getByLabelText("3D UZ").textContent,"-0.1 mm");
  assert.equal(screen.getByLabelText("3D Fy").textContent,"-1000 N");
  assert.equal(screen.getByLabelText("3D Mz").textContent,"-2000 N*m");
  assert.equal(screen.getByLabelText("Reaction node").textContent,"a");
  assert.equal(calls.filter(c=>c.name==="read_view_array").length,4);
  assert.ok(calls.every(c=>c.revision===4));
  press("Return to model");
  assert.ok(screen.queryByLabelText("3D Fy")===null);
  await show();
  renderAgain(4,false);
  await waitFor(()=>assert.ok(!screen.queryByLabelText("Drawing results")));
});

test("no solve gives no overlay command",async()=>{
  await open(undefined,false);
  assert.ok(screen.queryByRole("button",{name:"Show results on model"})===null);
});

test("fitting arrows without a graphics context leaves the signed readings and model alone",async()=>{
  const {host,calls}=testHost();
  await open(host);
  await show();
  assert.equal(screen.getByLabelText("Drawing revision").textContent,"Waiting");
  assert.equal(screen.queryAllByLabelText("Pipe geometry").length,0);
  const before=calls.length;
  press("Fit load arrows");
  assert.equal(calls.length,before);
  assert.equal(screen.getByLabelText("3D Fy").textContent,"-1000 N");
  assert.equal(screen.getByLabelText("3D Mz").textContent,"-2000 N*m");
  assert.equal((screen.getByLabelText("Drawing support") as HTMLSelectElement).value,"fixed");
  assert.equal((screen.getByLabelText("Drawing case") as HTMLSelectElement).value,"load_case:tip-load");
});

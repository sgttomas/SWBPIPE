import {test,enter,open,press} from "./drawingUI.test.js";
import assert from "node:assert/strict";
import {screen,waitFor} from "@testing-library/react";
import {testHost} from "./fixture.test.js";

test("a refusal preserves the entered support with no queued operation or second write",async()=>{
  const {host}=testHost();
  const sent:unknown[]=[];
  await open({...host,async send(name,args,revision){
    if (name!=="apply_changes") return host.send(name,args,revision);
    sent.push(JSON.parse(args));
    throw Error("Support direction refused");
  }});
  press("Draw");
  enter("Draw kind","guide");
  enter("Draw Support ID","guide 1");
  enter("Draw Start node","b");
  enter("Draw Restraints","UX UZ");
  press("Place support");
  assert.ok(await screen.findByText("Support direction refused"));
  assert.equal(screen.getByRole("alert").textContent,"Support direction refused");
  assert.equal((screen.getByLabelText("Draw Support ID") as HTMLInputElement).value,"guide 1");
  assert.deepEqual(sent,[{changes:[{id:"guide 1",operation:"restraint",arguments:{target:"guide 1",position:5,
    values:{family:"guide",node:"b",restraints:["UX","UZ"]}}}]}]);
  press("Cancel drawing");
  await waitFor(()=>assert.ok(!screen.queryByRole("form")));
  assert.equal(sent.length,1);
});

test("an unexpected revision cannot be mistaken for acceptance",async()=>{
  const {host}=testHost();
  await open({...host,async send(name,args,revision){
    if (name==="apply_changes") return {model:4};
    return host.send(name,args,revision);
  }});
  press("Draw");
  enter("Draw kind","anchor");
  enter("Draw Support ID","another");
  enter("Draw Start node","a");
  enter("Draw Restraints","UX UY UZ RX RY RZ");
  press("Place support");
  assert.ok(await screen.findByText(/next native revision/));
  assert.ok(screen.getByRole("form"));
});

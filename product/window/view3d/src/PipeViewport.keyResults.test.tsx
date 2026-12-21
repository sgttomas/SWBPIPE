import {test,enter,open,show} from "./drawingUI.test.js";
import assert from "node:assert/strict";
import {screen,waitFor} from "@testing-library/react";
import {cantilever,readings,testHost} from "./fixture.test.js";

test("read the selected place in the selected solve, with original geometry and a visible age",async()=>{
  const source=readings(),base=testHost(source);
  const newer={...cantilever(),revision:5,geometry:{...source.view.geometry,revision:5,points:[],connections:[]}};
  const renderAgain=await open({...base.host,async send(name,args,expected) {
    if(expected.model===4) return base.host.send(name,args,expected);
    if(name==="read_model") return newer;
    const original=await base.host.send(name,args,{model:4}) as object;
    return {...original,current:false};
  }});
  await show();
  enter("Drawing node","a");
  assert.equal(screen.getByLabelText("3D UY").textContent,"0 mm");
  renderAgain(5,true);
  await waitFor(()=>assert.ok(!screen.queryByLabelText("3D UY")));
  const button=await screen.findByRole("button",{name:"Show results on model"});
  const {fireEvent}=await import("@testing-library/react");
  fireEvent.click(button);
  await screen.findByText("Earlier solve · revision 4 · read only");
  assert.equal(screen.getByLabelText("Drawing results").textContent,"Earlier revision");
  assert.equal(screen.getByLabelText("3D UY").textContent,"0.4 mm");
  assert.equal(screen.getByLabelText("Reaction node").textContent,"a");
});

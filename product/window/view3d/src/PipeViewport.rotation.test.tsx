import {test,open,show} from "./drawingUI.test.js";
import assert from "node:assert/strict";
import { fireEvent,screen } from "@testing-library/react";
import {array,reading,readings,testHost} from "./fixture.test.js";
import {rotationKinds} from "./arraySource.js";

test("request the three rotation components only when chosen, reading global right-hand angles in radians",async()=>{
  const source=readings(), arrays=new Map(source.arrays);
  rotationKinds.forEach((kind,i)=>{
    const axis="xyz"[i];
    const metadata={component:"nodal_rotation_"+axis,coordinate_system:"global",location:"node",
      basis:"solved_from_global_linear_system",sign_convention:"positive value follows the right-hand-rule rotation about the global cartesian "+axis.toUpperCase()+" axis"};
    arrays.set(kind,array("node",[reading(axis,kind,"b",[0,-.1,.2][i],"rad",metadata)],"Rotation "+axis));
  });
  const {host,calls}=testHost({...source,arrays});
  await open(host);
  await show();
  assert.ok(screen.queryByLabelText("3D RX")===null);
  fireEvent.click(screen.getByLabelText("Nodal rotations"));
  assert.equal((await screen.findByLabelText("3D RY")).textContent,"-0.1 rad");
  assert.equal(screen.getByLabelText("3D RZ").textContent,"0.2 rad");
  assert.equal(calls.filter(call=>rotationKinds.includes(String(call.args.kind))).length,3);
});

test("rotation alone can select a different node and its quantity is requested only once",async()=>{
  const base=readings(), arrays=new Map(base.arrays);
  for(const [i,kind] of rotationKinds.entries()) {
    const axis="xyz"[i];
    const metadata={component:"nodal_rotation_"+axis,coordinate_system:"global",location:"node",
      basis:"solved_from_global_linear_system",sign_convention:"positive value follows the right-hand-rule rotation about the global cartesian "+axis.toUpperCase()+" axis"};
    arrays.set(kind,array("node",["a","b"].map((node,j)=>reading(node+axis,kind,node,
      j===1?(i+1)*.25:0,"rad",metadata))));
  }
  const {host,calls}=testHost({...base,arrays});
  await open(host);
  await show();
  fireEvent.click(screen.getByLabelText("Displaced shape"));
  fireEvent.click(screen.getByLabelText("Nodal rotations"));
  const control=await screen.findByLabelText("Drawing node");
  assert.equal(screen.getByLabelText("3D RZ").textContent,"0.75 rad");
  fireEvent.change(control,{target:{value:"a"}});
  assert.equal(screen.getByLabelText("3D RZ").textContent,"0 rad");
  const previous=calls.length;
  fireEvent.change(screen.getByLabelText("Colour by"),{target:{value:rotationKinds[0]}});
  assert.equal(calls.length,previous);
  assert.equal(screen.getByLabelText("Colour peak at").textContent,"b");
});

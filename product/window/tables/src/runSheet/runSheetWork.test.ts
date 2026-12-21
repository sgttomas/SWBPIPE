import {test} from "node:test";
import assert from "node:assert/strict";
import {trial,model,proposed} from "./test/trial.js";
import {commitRow} from "./runSheetBatch.js";

test("every required field must be set before submission and no partial edit is sent",async()=>{
  const t=trial();
  for(const key of ["kind","startId","startx","starty","startz","startunit","dx","dy","dz","dunit","orientation",
    "pipeId","nodeId","number"]) {
    await assert.rejects(commitRow(t.host,model(),{...proposed,[key]:""},false),/Enter/);
  }
  await assert.rejects(commitRow(t.host,model(),{...proposed,kind:"unknown"},false),/Unknown element/);
  await assert.rejects(commitRow(t.host,model(),{...proposed,orientation:"0 1"},false),/three direction/);
  t.offered.set("also",t.offered.get("place")!);
  await assert.rejects(commitRow(t.host,model(),proposed,false),{message:"Cannot identify a creation command for node."});
  t.offered.delete("also");
  t.offered.delete("connect");
  await assert.rejects(commitRow(t.host,model(),proposed,false),/creation command for pipe/);
  assert.equal(t.calls.filter(call=>call.name==="apply_changes").length,0);
});

test("a refusal names the blank field or the coordinate that is not a number",async()=>{
  const {host,calls}=trial();
  const submit=(entry:Record<string,string>,placing=false)=>commitRow(host,model(),entry,placing);
  for (const [key,label] of Object.entries({kind:"the element kind",startId:"the start node ID",
    startunit:"Start unit",dunit:"Offset unit",orientation:"the local Y direction",pipeId:"the element ID",
    nodeId:"the end node ID",number:"the node number"})) {
    await assert.rejects(submit({...proposed,[key]:" "}),{message:"Enter "+label+"."});
  }
  for(const axis of ["X","Y","Z"]) {
    for (const [prefix,title] of [["d","Offset"],["start","Start"]]) {
      await assert.rejects(submit({...proposed,[prefix+axis.toLowerCase()]:"?"}),
        {message:"Enter a finite number for "+title+" "+axis+"."});
    }
  }
  await assert.rejects(submit({...proposed,orientation:"1 v 3"}),{message:"Enter a finite number for local Y."});
  await assert.rejects(submit({...proposed,kind:"expansion_joint"}),{message:"Enter the replaced pipe ID."});
  const resting={family:"rest",node:"A",id:"shoe",restraints:"UZ"};
  for(const [key,label] of Object.entries({family:"the support kind",node:"a node for the support",
    id:"the support ID",restraints:"the restraints"})) {
    await assert.rejects(submit({...resting,[key]:""},true),{message:"Enter "+label+"."});
  }
  assert.equal(calls.some(call=>call.name==="apply_changes"),false);
});

test("the pressure tangent, pipe section and wind exposure have explicit true and false states",async()=>{
  const {host, calls}=trial();
  for(const choice of ["true","false"]){
    await commitRow(host,model(),{...proposed,kind:"expansion_joint",span:"span",exposed_to_wind:choice,
      includes_pressure_dependent_tangent:choice},false);
    const [,,span,joint]=JSON.parse(calls.at(-1)!.source).changes;
    assert.equal(span.arguments.values.material,"M");
    assert.equal(span.arguments.values.section,"S");
    assert.equal(span.arguments.values.exposed_to_wind,undefined);
    assert.equal(joint.arguments.values.includes_pressure_dependent_tangent,choice==="true");
    assert.equal(joint.arguments.values.exposed_to_wind,choice==="true");
  }
});

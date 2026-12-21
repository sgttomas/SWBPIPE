import {test} from "node:test";
import assert from "node:assert/strict";
import {commitRow,buildRunSheetBatch} from "./runSheetBatch.js";
import {node,pipe,model,trial,properties,proposed,fields,q} from "./test/trial.js";

test("a carried section, material and layers are selected by column without retyping a proposed number",async()=>{
  const previous=pipe("old","a","b");
  for(const key of ["coating_density","insulation_density","lining_density"])previous.fields[key]={entered:fields(q(800,"kg/m^3"))};
  previous.fields.exposed_to_wind={entered:fields(true)};
  const sheet=model([...properties,node("a"),node("b"),previous]);
  const t=trial(sheet);
  const next:Record<string,string>={...proposed,from:"b",coating_density:"-0 kg/m^3",lining_density:""};
  delete next.section;delete next.material;
  await commitRow(t.host,sheet,next,false);
  const source=t.calls.at(-1)!.source;
  assert.ok(source.includes('"value":-0.0'));
  const {changes}=JSON.parse(source);
  assert.deepEqual(changes[1].arguments.carried,["material","section","exposed_to_wind","insulation_density"]);
  assert.deepEqual(changes[1].arguments.values.coating_density,q(-0,"kg/m^3"));
  assert.equal(changes[1].arguments.values.lining_density,undefined);
  const override=await buildRunSheetBatch(t.host,sheet,{...next,exposed_to_wind:"false",section:"S2"});
  assert.equal(override.changes[1].arguments.values.exposed_to_wind,false);
  assert.equal(override.changes[1].arguments.values.section,"S2");
});

test("a joint uses the pipe section and material admitted from the preceding span on both records",async()=>{
  const up=pipe("before","root","a");
  up.fields.exposed_to_wind={entered:fields(true)};
  const data=model([...properties,node("root"),node("a"),up]);
  const {material,section,...plain}=proposed;
  const {changes}=await buildRunSheetBatch(trial().host,data,{...plain,from:"a",kind:"expansion_joint",span:"hidden"});
  assert.deepEqual(changes[1].arguments,{target:"hidden",position:data.document.records.length+1,values:{
    from_node:"a",to_node:"tip",local_y_x:q(0,"1"),local_y_y:q(1,"1"),local_y_z:q(0,"1")},
    carried:["material","section"]});
  assert.deepEqual(changes[2].arguments.carried,["material","section","exposed_to_wind"]);
  assert.equal(changes[2].arguments.values.replaces_span,"hidden");
  for (const kind of ["valve","flange"]) {
    const action=await buildRunSheetBatch(trial().host,data,{...plain,orientation:"",from:"a",kind,use_pipe_section:"Use section"});
    assert.deepEqual(action.changes[1].arguments.carried,["material","section","exposed_to_wind"]);
    assert.deepEqual(action.changes[1].arguments.values,{from_node:"a",to_node:"tip",use_pipe_section:true});
  }
});

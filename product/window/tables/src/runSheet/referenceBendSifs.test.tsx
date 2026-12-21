import {test} from "node:test";
import assert from "node:assert/strict";
import {commitRow} from "./runSheetBatch.js";
import {model,proposed,trial} from "./test/trial.js";

test("omitting the pair writes neither factor and incomplete pairs cannot reach a native edit",async()=>{
  const {host,calls}=trial();
  const sheet=model();
  const bend={...proposed,kind:"bend",radius:"1 m",angle:"180 deg",geometry_source:"Test",
    flexibility_in_plane:"1.2 1",flexibility_out_of_plane:"1.3 1",modifier_source:"Test"};
  await commitRow(host,sheet,bend,false);
  const changes=JSON.parse(calls.at(-1)!.source).changes;
  assert.equal(changes.length,3);
  assert.deepEqual(changes[2].arguments.values.radius,{value:1,unit:"m"});
  for(const missing of ["place","inPlane","outOfPlane"]) {
    const data={...bend,inPlane:"2 1",outOfPlane:"3 1",place:"start",[missing]:""};
    await assert.rejects(commitRow(host,sheet,data,false),/Enter/);
  }
  assert.equal(calls.filter(row=>row.name==="apply_changes").length,1);
});

test("a single factor, or just its end, requires the rest of the pair at that end",async()=>{
  const {host}=trial();
  const submit=(inputs:Record<string,string>)=>commitRow(host,model(),{...proposed,kind:"bend",...inputs},false);
  for (const field of ["inPlane","outOfPlane"]) {
    await assert.rejects(submit({[field]:"2 1"}),{message:"Enter the factor location."});
  }
  await assert.rejects(submit({place:"start"}),{message:"Enter the in-plane factor."});
  await assert.rejects(submit({place:"end",inPlane:"2 1"}),{message:"Enter the out-of-plane factor."});
  for(const [field,label] of [["inPlane","in-plane"],["outOfPlane","out-of-plane"]]) {
    await assert.rejects(submit({place:"start",inPlane:"2 1",outOfPlane:"3 1",[field]:"3"}),
      {message:"Enter a value and unit for "+label+" factor."});
  }
});

import {assert,edit,quantity,row,test,trial} from "./trial.js";

test("changing the section wall leaves diameter and allowance out of the operation",async()=>{
  const section = row("section","S",{wall_thickness:quantity(6,"mm"),outside_diameter:quantity(0.2,"m"),
    corrosion_allowance:quantity(1,"mm")});
  const t = await trial([section],section);
  await edit("Wall thickness",".25","in");
  assert.deepEqual(t.edits[0].args,{target:"S",record:"section",values:{wall_thickness:{value:0.25,unit:"in"}}});
});

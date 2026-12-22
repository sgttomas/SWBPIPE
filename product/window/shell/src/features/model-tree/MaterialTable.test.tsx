import {assert,edit,quantity,row,test,trial} from "./trial.js";

test("a material edit sends only the entered modulus with the selected unit",async()=>{
  const material = row("material","M",{elastic_modulus:quantity(200,"GPa"),poisson_ratio:quantity(0.3,"1")});
  const t = await trial([material],material);
  await edit("Elastic modulus","210000","MPa");
  assert.equal(t.edits.length,1);
  assert.equal(t.edits[0].name,"revise");
  assert.deepEqual(t.edits[0].args,{target:"M",record:"material",values:{elastic_modulus:{value:210000,unit:"MPa"}}});
});

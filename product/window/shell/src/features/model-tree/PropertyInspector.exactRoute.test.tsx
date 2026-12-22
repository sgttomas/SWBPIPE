import {assert,edit,quantity,row,test,trial} from "./trial.js";

test("a dimensionless material entry preserves its decimal token and dimension",async()=>{
  const material = row("material","steel",{poisson_ratio:quantity(0.3,"1")});
  const t = await trial([material],material);
  await edit("Poisson ratio","+.29000000000000000000001");
  assert.match(t.edits[0].source,/"poisson_ratio":\{"value":0.29000000000000000000001,"unit":"1"\}/);
});

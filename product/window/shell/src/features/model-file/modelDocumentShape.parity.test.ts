import {test} from "node:test";
import assert from "node:assert/strict";
import {client,hash,model} from "./test/model.js";
import {overview} from "./modelDocumentShape.js";

test("only the current native revision and state supply the displayed properties",async()=>{
  const good=await client(()=>model());
  assert.deepEqual(await overview(good.session,good.view),{state:hash,groups:[
    {title:"Model",readings:[["Model records","2"],["Up axis","+Z"],["Pressure treatment","Exact pressure v3"],["Shear model","Euler–Bernoulli"]]},
    {title:"Material · M9",readings:[["Constitutive basis","Isotropic, E and ν"],["Elastic modulus","200 GPa"],["Poisson ratio","0.3"]]},
    {title:"Section · S1",readings:[["Outside diameter","200 mm"],["Wall thickness","10 mm"],["Corrosion allowance","0 mm"]]},
  ]});
  for(const actual of [model(2),model(1,"older")]){
    const {session,view}=await client(()=>actual);
    await assert.rejects(overview(session,view),/open model changed/);
  }
});

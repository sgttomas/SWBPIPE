import {test} from "node:test";
import assert from "node:assert/strict";
import {clearShearModelIntent,setShearModelIntent} from "./modelSettingsIntents.js";

const project={id:"study",kind:"project",fields:{},source:{author:"person",origin:{kind:"entered"},pending:false}};
for (const name of ["euler_bernoulli","timoshenko_annulus_energy_v1"]) {
  test("sets "+name+" and clears it back to the absent form",()=>{
    assert.deepEqual(setShearModelIntent(project,name),{operation:"set_model_setting",arguments:{target:"study",values:{shear_model:name}}});
    assert.deepEqual(clearShearModelIntent(project),{operation:"clear_model_setting",arguments:{target:"study",field:"shear_model"}});
  });
}
test("refuses an unknown name",()=>{
  assert.throws(()=>setShearModelIntent(project,"unknown"),/Choose a shear model/);
});

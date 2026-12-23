import {assert,test,formTrial,row,screen,enter,input} from "../support-configuration/formTrial.js";
import pressure, {pressureOpenItems,pressureProfileLine} from "./PressureAuthoringPanel.js";
import {PRESSURE_V3, shearChangeAndActivationBatch, documentShearModel, isExactPressureContract} from "./pressureContract.js";

const selected = "euler_bernoulli";
const other = "timoshenko_annulus_energy_v1";
test("activation requires an explicit pressure and shear profile, preserving an already selected theory", () => {
  const prior = row("project","P",{shear_model:selected});
  assert.equal(documentShearModel(prior),selected);
  assert.equal(isExactPressureContract(prior),false);
  assert.equal(pressureProfileLine(prior),null);
  for (const pair of [["",selected],[PRESSURE_V3,""],["legacy_pressure_v1",other]]) {
    assert.throws(() => shearChangeAndActivationBatch(prior,pair[0],pair[1]));
  }
  assert.deepEqual(shearChangeAndActivationBatch(prior,PRESSURE_V3,selected),[
    {operation:"set_model_setting",arguments:{target:"P",values:{pressure_treatment:PRESSURE_V3}}},
  ]);
});

test("never supplies an absent allowance or a missing pressure region while activating", () => {
  const exact = row("project","P",{pressure_treatment:PRESSURE_V3,shear_model:selected});
  const records = [row("section","s"),row("case","c"),row("case","none",{pressure_regions:[]})];
  assert.ok(isExactPressureContract(exact));
  assert.deepEqual(pressureOpenItems(exact,records).map(item => item.id),["s","c"]);
  assert.throws(() => shearChangeAndActivationBatch(exact,PRESSURE_V3,selected),/already in use/);
  assert.equal(records[0].fields.corrosion_allowance,undefined);
});

test("a pick that differs from the stated model sends the setting then the activation together",async () => {
  const prior = row("project","P",{shear_model:selected});
  const {apply} = await formTrial(pressure,["set_model_setting"],[],prior);
  screen.getByText("Pressure treatment not selected.");
  assert.equal(input("Pressure treatment").value,"");
  assert.equal(input("Shear deformation in straight members").value,"");
  enter("Pressure treatment",PRESSURE_V3);
  enter("Shear deformation in straight members",other);
  const changes = await apply("Apply pressure profile");
  assert.deepEqual(changes.map(edit => edit.arguments.values),[{shear_model:other},{pressure_treatment:PRESSURE_V3}]);
});

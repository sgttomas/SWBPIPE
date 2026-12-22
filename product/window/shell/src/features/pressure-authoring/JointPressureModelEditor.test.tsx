import {assert,test,enter,row,formTrial} from "../support-configuration/formTrial.js";
import pressure from "./PressureAuthoringPanel.js";
import {PRESSURE_V3} from "./pressureContract.js";

const project = row("project","p",{pressure_treatment:PRESSURE_V3});

test("edits an explicit area model through a single IF-08 edit",async () => {
  const {apply} = await formTrial(pressure,["set_field"],[row("expansion_joint","joint",{pressure_model:"unpressurized"})],project);
  enter("Expansion joint","joint");
  enter("Joint pressure model kind","constant_effective_area_reference_v1");
  enter("Joint effective area","0.2");enter("Joint effective area unit","m^2");
  enter("Joint pressure basis","internal_differential_zero_external_v1");
  enter("Joint area source reference","Invented area");
  const [change] = await apply("Apply joint pressure model");
  assert.deepEqual(change.arguments,{target:"joint",record:"expansion_joint",values:{
    pressure_model:"constant_effective_area_reference_v1",effective_area:{value:0.2,unit:"m^2"},
    thrust_basis:"internal_differential_zero_external_v1",pressure_thrust_reference:"Invented area",
  }});
});

test("switching to unpressurized removes only pressure-thrust fields",async () => {
  const joint = row("expansion_joint","j",{pressure_model:"constant_effective_area_reference_v1",
    effective_area:{value:90,unit:"in^2"},thrust_basis:"internal_differential_zero_external_v1",
    pressure_thrust_reference:"Invented area",geometry_source:"Retained"});
  const {apply} = await formTrial(pressure,["set_field"],[joint],project);
  enter("Expansion joint","j");enter("Joint pressure model kind","unpressurized");
  const [edit] = await apply("Apply joint pressure model");
  assert.deepEqual(edit.arguments,{target:"j",record:"expansion_joint",values:{pressure_model:"unpressurized"},
    remove:["effective_area","thrust_basis","pressure_thrust_reference"]});
});

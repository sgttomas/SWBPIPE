import {assert,test,formTrial,enter,screen,row,click} from "../support-configuration/formTrial.js";
import pressure from "./PressureAuthoringPanel.js";
import temperature from "../material-temperature/MaterialTemperatureForm.js";
import {EXACT_MATERIAL_BASIS} from "./exactMaterialEntry.js";

const id = "material:RS-M1";
const name = "RS-M1 invented carbon-steel-like material";
const derive = () => ({value:76923076923.07692,unit:"Pa"});
const properties = {constitutive_basis:EXACT_MATERIAL_BASIS,elastic_modulus:{value:200,unit:"GPa"},
  poisson_ratio:{value:0.3,unit:"1"},name,notes:"Invented"};
const alpha = {value:1.2e-5,unit:"1/K"};

function enterMaterial() {
  enter("Exact material ID",id);enter("Exact material label",name);
  enter("Constitutive basis",EXACT_MATERIAL_BASIS);
  enter("Elastic modulus E","200");enter("Elastic modulus E unit","GPa");
  enter("Poisson ratio nu","0.3");enter("Poisson ratio nu unit","1");
  enter("Constitutive provenance","Invented");
}

for (const coefficient of [true,false]) {
  test("creates RS-M1 with a thermal expansion coefficient only when entered ("+coefficient+")",async () => {
    const {apply} = await formTrial(pressure,["create_material"],[],undefined,derive);
    enterMaterial();
    if (coefficient) {
      enter("Thermal expansion coefficient","1.2e-5");enter("Thermal expansion coefficient unit","1/K");
    }
    const [change] = await apply("Create exact material");
    assert.equal(change.operation,"create_material");
    assert.deepEqual(change.arguments,{target:id,position:0,values:{...properties,...(coefficient ? {expansion_coefficient:alpha} : {})}});
  });
}

test("adds RS-M1's coefficient afterwards without reattributing any existing moduli",async () => {
  const {apply} = await formTrial(temperature,["set_field"],[row("material",id,properties,"elastic_modulus")],undefined,derive);
  enter("Material",id);
  await screen.findByText("200 GPa");
  screen.getByText(/Pending/);
  enter("Thermal expansion coefficient","1.2e-5");enter("Thermal expansion coefficient unit","1/K");
  const [change] = await apply("Apply constitutive properties");
  assert.deepEqual(change.arguments,{target:id,record:"material",values:{expansion_coefficient:alpha}});
});

test("rejects a half-written coefficient before calling the operation",async () => {
  const {edits} = await formTrial(pressure,["create_material"],[],undefined,derive);
  enterMaterial();
  enter("Thermal expansion coefficient","1.2e-5");
  click("Create exact material");
  assert.match((await screen.findByRole("alert")).textContent!,/unit/i);
  assert.equal(edits().length,0);
});

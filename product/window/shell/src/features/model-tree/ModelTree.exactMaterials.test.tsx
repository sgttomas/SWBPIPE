import {assert,click,entered,quantity,row,screen,test,trial} from "./trial.js";

test("inspecting material properties never derives or enters a shear modulus",async()=>{
  const material = row("material","alloy",{constitutive_basis:entered("homogeneous_isotropic_E_nu_v1"),
    elastic_modulus:quantity(200,"GPa"),poisson_ratio:quantity(0.31,"1")});
  const t = await trial([material]);
  click("Select material alloy");
  screen.getByText("200 GPa");
  screen.getByText("0.31 1");
  assert.equal(screen.queryByText("Shear modulus"),null);
  assert.deepEqual(t.edits,[]);
});

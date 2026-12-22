import {assert,cell,choose,click,row,screen,test,trial} from "./trial.js";

test("an unstated choice stays absent and a pressure profile owns its beam theory",async()=>{
  const {calls,latest,publish}=await trial(row("project","study"));
  assert.equal(screen.getByLabelText("study · Shear model").textContent,"Not entered");
  const label = "Shear deformation in straight members";
  const selector = screen.getByRole("combobox",{name:label}) as HTMLSelectElement;
  assert.equal(selector.value,"");
  await click("Set shear model");
  assert.equal(calls.length,0);
  for (const [name,choice] of [["Included (Timoshenko)","timoshenko_annulus_energy_v1"],
    ["Not included (Euler–Bernoulli)","euler_bernoulli"]]) {
    assert.notEqual(selector.value,choice);
    choose(label,choice);
    assert.equal(selector.selectedOptions[0].label,name);
    await click("Set shear model");
    assert.deepEqual(latest()[0].arguments.values,{shear_model:choice});
  }
  await publish(row("project","study",{pressure_treatment:cell("exact_pressure_v3"),shear_model:cell("euler_bernoulli")}));
  assert.equal(screen.queryByRole("combobox",{name:label}),null);
  assert.equal(screen.getByLabelText("study · Shear model").textContent,"euler_bernoulli");
});

import {assert, test, row, formTrial, enter, tick, click, screen, input} from "./formTrial.js";
import supports, {normalSourceDofs} from "./SupportConfigurationForm.js";

test("friction normal sources must rigidly restrain a translation or act as a bearing rest", () => {
  for (const family of ["anchor","guide","line_stop","rest"]) {
    assert.deepEqual(normalSourceDofs(row("support","s",{family,restraints:["UY","RX","UZ"]})),["UY","UZ"]);
    assert.deepEqual(normalSourceDofs(row("support","s",{family,restraints:["RX"]})),[]);
  }
  for (const family of ["gap","friction","linear_spring","variable_spring_hanger","spring_hanger","constant_effort_support","snubber"]) {
    assert.deepEqual(normalSourceDofs(row("support","s",{family,restraints:["UX"]})),[]);
  }
  const normal = row("support","n",{family:"rest",restraints:[],direction_x:{value:1,unit:"1"},
    direction_y:{value:1,unit:"1"},direction_z:{value:0,unit:"1"}});
  assert.deepEqual(normalSourceDofs(normal),["direction"]);
});

test("offers a bearing support and excludes a gap, then replaces the entered normal in one change", async () => {
  const gap = row("support","gap",{family:"gap",restraints:["UZ"]});
  const bearing = row("support","rest",{family:"rest",restraints:["UZ"]});
  const friction = row("support","f",{family:"friction",restraints:["UX"],reference_load:{value:30,unit:"N"}});
  const {apply} = await formTrial(supports,["update_support"],[gap,bearing,friction]);
  enter("Support to edit","f");
  tick("Include nonlinear behavior");
  assert.deepEqual([...input("Reaction source support").querySelectorAll("option")].map(item => item.value),["","rest"]);
  enter("Reaction source support","rest");
  const [edit] = await apply("Apply support configuration");
  assert.deepEqual(edit.arguments,{record:"support",target:"f",values:{normal_support:"rest"},remove:["reference_load"]});
});

test("refuses competing normal reactions",async () => {
  const source = row("support","s",{family:"anchor",restraints:["UX"]});
  const {edits} = await formTrial(supports,["update_support"],[source,row("support","f")]);
  enter("Support to edit","f");
  tick("Include nonlinear behavior");
  enter("Reaction source support","s");
  enter("Normal reaction","1");
  enter("Normal reaction unit","N");
  click("Apply support configuration");
  assert.match((await screen.findByRole("alert")).textContent!,/either an entered normal/);
  assert.equal(edits().length,0);
});

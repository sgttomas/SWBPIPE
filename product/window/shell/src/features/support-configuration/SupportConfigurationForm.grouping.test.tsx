import { assert, test, screen, within, formTrial, tick, enter, input } from "./formTrial.js";
import supports from "./SupportConfigurationForm.js";

/** The named controls inside a group, in document (and so Tab) order. */
const controlNames = (container: HTMLElement) =>
  Array.from(container.querySelectorAll<HTMLElement>('input[aria-label], select[aria-label], button[aria-label]')).map(control => control.getAttribute("aria-label"));
const quantity = (name: string) => [name, name+" unit"];

test("groups the hanger's fields under titled runs, keeping their order and names", async () => {
  await formTrial(supports,["create_support"]);
  tick("Include hanger data");
  const hanger = screen.getByRole("group",{name:"Hanger"});
  assert.deepEqual(controlNames(within(hanger).getByRole("group",{name:"Loads"})),[
    ...quantity("Hanger installed load"), ...quantity("Hanger cold load"), ...quantity("Hanger hot load"), ...quantity("Hanger constant load"),
  ]);
  assert.deepEqual(controlNames(within(hanger).getByRole("group",{name:"Travel"})),[
    ...quantity("Hanger travel"), ...quantity("Hanger movement limit"),
  ]);
  assert.deepEqual(controlNames(within(hanger).getByRole("group",{name:"Sources and references"})),[
    "Hanger hardware","Hanger source reference","Hanger load side review reference",
  ]);
  assert.equal(input("Hanger type").value,"");
  assert.equal(input("Hanger travel unit").value,"");
});

test("groups nonlinear behavior's selections apart from its quantities", async () => {
  await formTrial(supports,["create_support"]);
  tick("Include nonlinear behavior");
  const nonlinear = screen.getByRole("group",{name:"Nonlinear behavior"});
  assert.deepEqual(controlNames(within(nonlinear).getByRole("group",{name:"Behavior and state"})),["Sense"]);
  assert.deepEqual(controlNames(within(nonlinear).getByRole("group",{name:"Gap, friction and normal reaction"})),[
    ...quantity("Gap"),...quantity("Friction coefficient"),...quantity("Normal reaction"),"Reaction source support",
  ]);
});

test("keeps the six restraints in one fieldset and sends only explicitly edited fields", async () => {
  const {apply} = await formTrial(supports,["update_support"]);
  enter("Support to edit","support:a");
  assert.deepEqual(controlNames(screen.getByRole("group",{name:"Restrained degrees of freedom"})),
    ["UX","UY","UZ","RX","RY","RZ"].map(dof => "Restrain "+dof));
  tick("Include hanger data");
  enter("Hanger cold load","12.5");
  enter("Hanger cold load unit","kN");
  enter("Hanger movement limit","25");
  enter("Hanger movement limit unit","mm");
  enter("Hanger source reference","invented catalogue");
  const [change] = await apply("Apply support configuration");
  assert.equal(change.operation,"update_support");
  assert.deepEqual(change.arguments.values,{
    cold_load:{value:12.5,unit:"kN"},movement_limit:{value:25,unit:"mm"},source_reference:"invented catalogue",
  });
});

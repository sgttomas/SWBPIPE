import {assert, test, formTrial, input, enter, tick, screen, node, support} from "./formTrial.js";
import supports from "./SupportConfigurationForm.js";

for (const family of ["line_stop","linear_spring"]) {
  test("sends a skewed "+family+" to IF-08 with exactly the entered components",async () => {
    const {apply,edits} = await formTrial(supports,["create_support"]);
    enter("Support ID","support:skew-new");enter("Support node","node:a");enter("Support family",family);tick("Restrain UX");
    if (family === "linear_spring") {
      tick("Include support stiffness");
      enter("Linear stiffness","250");enter("Linear stiffness unit","N/mm");
    }
    enter("Direction x","0.10000000000000001");enter("Direction y","9");enter("Direction z","-0");
    const [create] = await apply("Create support");
    assert.equal(create.operation,"create_support");
    assert.deepEqual(create.arguments.values,{
      node:"node:a",family,restraints:["UX"],direction_x:{value:0.1,unit:"1"},
      direction_y:{value:9,unit:"1"},direction_z:{value:-0,unit:"1"},
      ...(family === "linear_spring" ? {spring_stiffness:{value:250,unit:"N/mm"}} : {}),
    });
    assert.match(edits()[0].source,/0\.10000000000000001/);
  });
}

for (const action of ["notes","restraints","family"]) {
  test("shows the stored direction and keeps it out of edits to "+action,async () => {
    const {apply} = await formTrial(supports,["update_support"]);
    enter("Support to edit",support.id);
    screen.getByText("(0, 1, -0)");screen.getByText(/Pending/);
    if (action === "notes") enter("Support provenance","revised");
    if (action === "restraints") tick("Restrain UX");
    if (action === "family") enter("Support family","guide");
    const [edit] = await apply("Apply support configuration");
    assert.deepEqual(Object.keys(edit.arguments.values as object),[action]);
    assert.equal(input("Direction y").value,"");
  });
}

test("shows a native refusal without altering the stored direction",async () => {
  const {apply} = await formTrial(supports,["update_support"],[node,support],undefined,() => {
    throw Error("Invalid support configuration");
  });
  enter("Support to edit",support.id);enter("Support family","guide");
  await apply("Apply support configuration");
  assert.match((await screen.findByRole("alert")).textContent!,/Invalid support configuration/);
  screen.getByText("(0, 1, -0)");
  assert.equal(support.fields.family?.entered?.value,"line_stop");
});

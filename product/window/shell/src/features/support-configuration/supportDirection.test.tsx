import {assert, test, formTrial, input, enter, tick, click, screen, support, encode} from "./formTrial.js";
import supports from "./SupportConfigurationForm.js";
import {DIRECTION_AXES, EMPTY_DIRECTION_TEXT, parseDirectionEntry, storedDirectionText} from "./supportDirection.js";

test("an absent vector stays absent and entered numbers keep their sign and digits", () => {
  assert.equal(parseDirectionEntry(EMPTY_DIRECTION_TEXT),null);
  const vector = parseDirectionEntry({x:"-0",y:"9007199254740993",z:"0.125"});
  assert.equal(encode(vector),'{"direction_x":{"value":-0,"unit":"1"},"direction_y":{"value":9007199254740993,"unit":"1"},"direction_z":{"value":0.125,"unit":"1"}}');
  assert.equal(storedDirectionText(support),"(0, 1, -0)");
});

test("refuses a partial vector and a non-number by name", () => {
  assert.throws(() => parseDirectionEntry({x:"1",y:"",z:"2"}),/Enter y/);
  for (const bad of ["NaN","Infinity","0x11","0.1g","1e999","1e-999"]) {
    assert.throws(() => parseDirectionEntry({x:bad,y:"1",z:"2"}),/Direction x/);
  }
});

test("keeps the direction inputs in keyboard order with no prefill and omits an untouched direction", async () => {
  const {apply} = await formTrial(supports,["create_support"]);
  const fields = screen.getByTestId("support-direction-fields");
  assert.deepEqual([...fields.querySelectorAll("input")].map(input => input.getAttribute("aria-label")),
    DIRECTION_AXES.map(axis => "Direction "+axis));
  for (const name of ["Support node","Support family",...DIRECTION_AXES.map(axis => "Direction "+axis)]) assert.equal(input(name).value,"");
  enter("Support ID","new");enter("Support node","node:a");enter("Support family","anchor");tick("Restrain UY");
  const [edit] = await apply("Create support");
  assert.deepEqual(edit.arguments,{target:"new",position:2,values:{node:"node:a",family:"anchor",restraints:["UY"]}});
});

test("refuses a partial direction before application and never fills a blank with zero", async () => {
  const {edits} = await formTrial(supports,["create_support"]);
  enter("Support ID","new");enter("Support node","node:a");enter("Support family","line_stop");tick("Restrain UX");
  enter("Direction x","3");
  click("Create support");
  assert.match((await screen.findByRole("alert")).textContent!,/Enter y, z/);
  assert.equal(edits().length,0);
  assert.equal(input("Direction x").value,"3");
});

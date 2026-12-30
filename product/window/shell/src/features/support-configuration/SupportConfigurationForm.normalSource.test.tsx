import {assert, test, row, formTrial, enter, tick, click, screen, input, fireEvent} from "./formTrial.js";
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
  choose("Support to edit","f");
  tick("Include nonlinear behavior");
  assert.deepEqual([...input("Reaction source support").querySelectorAll("option")].map(item => item.value),["","rest"]);
  choose("Reaction source support","rest");
  const [edit] = await apply("Apply support configuration");
  assert.deepEqual(edit.arguments,{record:"support",target:"f",values:{normal_support:"rest"},remove:["reference_load"]});
});

test("refuses competing normal reactions",async () => {
  const source = row("support","s",{family:"anchor",restraints:["UX"]});
  const {edits} = await formTrial(supports,["update_support"],[source,row("support","f")]);
  choose("Support to edit","f");
  tick("Include nonlinear behavior");
  choose("Reaction source support","s");
  enter("Normal reaction","1");
  choose("Normal reaction unit","N");
  click("Apply support configuration");
  assert.match((await screen.findByRole("alert")).textContent!,/either an entered normal/);
  assert.equal(edits().length,0);
});

function choose(label:string, text:string) {
  const field = screen.getByRole("combobox",{name:label}) as HTMLSelectElement;
  const matches = [...field.options].filter(option => option.label === text);
  assert.equal(matches.length,1,label+" "+text);
  field.selectedIndex = matches[0].index;
  fireEvent.change(field);
}

const invisible = '"\\ufeff"';
const spaced = '"s\\u0020\\u00201"';
const bearings = ["s 1","s  1","Choose…","\ufeff","s\r1",spaced,invisible].map(id =>
  row("support",id,{family:"guide",restraints:["UY"]}));

for (const mixed of [false,true]) {
  test("an invisible reaction source replaces the normal load "+(mixed ? "with provenance" : "on its own"),async () => {
    const support = row("support","f",{family:"friction",reference_load:{value:30,unit:"N"},notes:"prior"});
    const {apply} = await formTrial(supports,["update_support"],[...bearings,support]);
    choose("Support to edit","f");
    tick("Include nonlinear behavior");
    const source = screen.getByLabelText("Reaction source support") as HTMLSelectElement;
    assert.deepEqual([...source.options].map(o=>o.label),
      ["Choose…","s 1",spaced,'"Choose…"',invisible,'"s\\r1"',JSON.stringify(spaced),JSON.stringify(invisible)]);
    assert.deepEqual([...source.options].map(o=>o.value),["",...bearings.map(r=>r.id)]);
    choose("Reaction source support",invisible);
    if (mixed) enter("Support provenance","checked");
    const [edit] = await apply("Apply support configuration");
    assert.deepEqual(edit.arguments,{record:"support",target:"f",remove:["reference_load"],
      values:{normal_support:"\ufeff",...(mixed ? {notes:"checked"} : {})}});
  });
}

test("the stored reaction source is identifiable and an entered normal removes it",async () => {
  const support = row("support","f",{family:"friction",normal_support:"s  1",notes:"prior"});
  const {apply} = await formTrial(supports,["update_support"],[...bearings,support]);
  choose("Support to edit","f");
  assert.equal(screen.getByLabelText("f · Normal support").textContent,spaced);
  tick("Include nonlinear behavior");
  enter("Normal reaction","45");
  choose("Normal reaction unit","N");
  const [edit] = await apply("Apply support configuration");
  assert.deepEqual(edit.arguments,{record:"support",target:"f",values:{reference_load:{value:45,unit:"N"}},remove:["normal_support"]});
});

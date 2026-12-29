import {assert, click, enter, entered, offers, row, screen, test, trial} from "./trial.js";
import {fireEvent} from "@testing-library/react";
import conditions from "./ConditionSetsSection.js";

const invisible = '"\\ufeff"';
const spaced = '"c\\u0020\\u00201"';
const carriage = '"p\\r1"';
const keys = ["c 1","c  1","\ufeff","Choose…",invisible,spaced,'"Choose…"'];
const pipes = ["p 1","p  1","p\r1",carriage];
const cases = ["run 1","run  1","Choose a case…",'"Choose a case…"'];
const records = [
  ...keys.map(id => row("condition",id)),
  ...pipes.map(id => row("pipe",id)),
  ...cases.map(id => row("case",id))
];

// Why: The window selects by the browser's displayed label, which can collapse distinct IDs.
function choose(name: string, label: string, id: string) {
  const field = screen.getByRole<HTMLSelectElement>("combobox",{name});
  const options = [...field.options].filter(option => option.label === label);
  assert.equal(options.length,1,name+" · "+label);
  field.selectedIndex = options[0].index;
  fireEvent.change(field);
  assert.equal(field.value,id);
}

test("pipe assignment distinguishes condition labels, the prompt and literal escapes",async () => {
  const {calls,publish} = trial(conditions,records,{offered:offers("assign_condition_set")});
  enter("Assignment id","pair");
  enter("Contents name","Water");
  choose("Condition set","c 1","c 1");
  choose("Condition set",spaced,"c  1");
  choose("Condition set",JSON.stringify(spaced),spaced);
  choose("Condition set",'"Choose…"',"Choose…");
  choose("Condition set",JSON.stringify('"Choose…"'),'"Choose…"');
  choose("Condition set",invisible,"\ufeff");
  await click("Assign condition set");
  assert.equal(calls.length,0);
  choose("Assigned pipe","p 1","p 1");
  choose("Assigned pipe",'"p\\u0020\\u00201"',"p  1");
  choose("Assigned pipe",JSON.stringify(carriage),carriage);
  choose("Assigned pipe",carriage,"p\r1");
  await click("Assign condition set");
  assert.deepEqual(calls[0].expected,{model:4});
  assert.equal(calls[0].changes[0].operation,"assign_condition_set");
  assert.deepEqual(calls[0].changes[0].arguments,{
    target:"pair",position:records.length,values:{condition:"\ufeff",element:"p\r1",contents_name:"Water"}
  });
  publish([...records,row("operating_values","pair",{condition:entered("\ufeff"),element:entered("p\r1")})]);
  assert.equal(screen.getByLabelText("pair · Condition").textContent,invisible);
  assert.equal(screen.getByLabelText("pair · Element").textContent,carriage);
});

test("assigned pipe selects the intended whitespace sibling by its visible label",async () => {
  const {calls} = trial(conditions,records,{offered:offers("assign_condition_set")});
  enter("Assignment id","pair");
  choose("Assigned pipe","p 1","p 1");
  choose("Assigned pipe",'"p\\u0020\\u00201"',"p  1");
  choose("Condition set",'"Choose…"',"Choose…");
  await click("Assign condition set");
  assert.equal(calls.length,0);
  assert.match(screen.getByRole("alert").textContent!,/Enter operating values/);
  enter("Contents name","Water");
  await click("Assign condition set");
  assert.deepEqual(calls[0].changes[0].arguments.values,{condition:"Choose…",element:"p  1",contents_name:"Water"});
});

for (const [label,key] of [
  ["Temperature","temperature_condition"],["Pressure","pressure_condition"],["Contents","contents_condition"]
]) {
  test(label+" selects a real condition even when only U+FEFF distinguishes it from blank",async () => {
    const {calls} = trial(conditions,records,{offered:offers("set_load_case_condition_use")});
    choose("Condition case",'"Choose a case…"',"Choose a case…");
    const field = label+" condition key";
    choose(field,"c 1","c 1");
    choose(field,spaced,"c  1");
    choose(field,'"Choose…"',"Choose…");
    choose(field,JSON.stringify(invisible),invisible);
    choose(field,"Choose…","");
    await click("Apply condition use");
    assert.equal(calls.length,0);
    choose(field,invisible,"\ufeff");
    await click("Apply condition use");
    assert.equal(calls.length,1);
    assert.equal(calls[0].changes[0].operation,"set_load_case_condition_use");
    assert.deepEqual(calls[0].changes[0].arguments,{target:"Choose a case…",values:{[key]:"\ufeff"}});
  });
}

test("a mixed case edit shows the stored references and keeps the neighboring case separate",async () => {
  const {calls,publish} = trial(conditions,records,{offered:offers("set_load_case_condition_use")});
  const name = '"run\\u0020\\u00201"';
  choose("Condition case",name,"run  1");
  choose("Temperature condition key",invisible,"\ufeff");
  choose("Pressure condition key",spaced,"c  1");
  choose("Contents condition key",JSON.stringify(invisible),invisible);
  choose("Added weight from condition sets","No","No");
  await click("Apply condition use");
  assert.deepEqual(calls[0].expected,{model:4});
  assert.deepEqual(calls[0].changes[0].arguments,{target:"run  1",values:{
    temperature_condition:"\ufeff",pressure_condition:"c  1",contents_condition:invisible,use_added_weight:false
  }});
  publish(records.map(r=>r.id==="run  1" ? row("case",r.id,{
    temperature_condition:entered("\ufeff"),pressure_condition:entered("c  1"),
    contents_condition:entered(invisible),use_added_weight:entered(false)
  }) : r));
  choose("Condition case",name,"run  1");
  for (const [label,value] of [["Temperature",invisible],["Pressure",spaced],["Contents",JSON.stringify(invisible)]]) {
    assert.equal(screen.getByLabelText(name+" · "+label+" condition").textContent,value);
  }
  choose("Condition case","run 1","run 1");
  assert.equal(screen.getByLabelText("run 1 · Temperature condition").textContent,"Not entered");
});

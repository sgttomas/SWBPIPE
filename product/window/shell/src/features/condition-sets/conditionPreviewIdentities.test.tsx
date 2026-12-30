import {assert, offers, row, screen, test, trial} from "./trial.js";
import {fireEvent, within} from "@testing-library/react";
import conditions from "./ConditionSetsSection.js";

const prompt = "Choose a case…";
const caption = 'Generated loads for "Choose a case…"';

async function preview(wind: string[] | null, targets: (string | {pipe:string})[] = []) {
  const loads = targets.map((target,i) => ({
    id:"generated-"+i, target, category:"weight", magnitude:{value:-0.5-i,unit:"N/m"},
    direction:"global_y", dimension:"force_per_length"
  }));
  const resolution = {resolved:true, diagnostics:[], cases:[
    {case_id:"other",generated_primitive_loads:[],wind_exposed_pipe_refs:["other"]},
    {case_id:prompt,generated_primitive_loads:loads,wind_exposed_pipe_refs:wind}
  ]};
  const original = structuredClone(resolution);
  const reads: unknown[] = [];
  const {calls} = trial(conditions,[row("case","other"),row("case",prompt)],{
    offered:offers("preview_conditions"),
    read:async (name,args) => {
      reads.push([name,args]);
      return {revision:4,resolution};
    }
  });
  const field = screen.getByRole<HTMLSelectElement>("combobox",{name:"Condition case"});
  assert.equal(field.selectedOptions[0].label,prompt);
  const choices = [...field.options].filter(option => option.label === '"Choose a case…"');
  assert.equal(choices.length,1);
  field.selectedIndex = choices[0].index;
  fireEvent.change(field);
  const table = await screen.findByRole("table",{name:caption});
  assert.equal(field.value,prompt);
  assert.deepEqual(reads,[["preview_conditions",{}]]);
  assert.deepEqual(calls,[]);
  assert.deepEqual(resolution,original);
  return table;
}

for (const [name,wind,expected] of [
  ["ordinary pair",["a","b"],"a, b"],
  ["one comma-bearing pipe",["a, b"],'"a, b"'],
  ["literal quoted twin",['"a, b"'],'"\\"a,\\u0020b\\""'],
  ["empty list",[],"none"],
  ["a pipe named none",["none"],'"none"'],
  ["quoted none",['"none"'],'"\\"none\\""']
] as const) test("condition wind preview distinguishes "+name,async()=>{
  const table = await preview([...wind]);
  assert.equal(within(table).getByRole("cell").textContent,"No generated loads.");
  assert.equal(screen.getByTestId("condition-resolution-preview-wind").textContent,
    "Wind-exposed pipes from the sets: "+expected+".");
});

for (const encoding of ["string","element"]) test("generated "+encoding+" targets keep their identities and quantities",async()=>{
  const ids = ["pipe","p 1","p  1","p\r1","p\n1","\ufeff",'"\\ufeff"','"p\\r1"',"Choose…"];
  const labels = ["pipe","p 1",'"p\\u0020\\u00201"','"p\\r1"','"p\\n1"','"\\ufeff"',
    JSON.stringify(ids[6]),JSON.stringify(ids[7]),'"Choose…"'];
  const table = await preview(null,ids.map(id=>encoding==="string"?id:{type:"element",pipe:id}));
  const cells = within(table).getAllByRole("row").slice(1).map(tr =>
    within(tr).getAllByRole("cell").map(cell=>cell.textContent));
  assert.deepEqual(cells,labels.map((label,i)=>[label,"weight",(-0.5-i)+" N/m","global_y","force_per_length"]));
  assert.equal(screen.getByTestId("condition-resolution-preview-wind").textContent,
    "Wind exposure is not taken from the sets in this case.");
});

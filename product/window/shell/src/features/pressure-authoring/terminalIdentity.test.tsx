import {fireEvent} from "@testing-library/react";
import {assert, click, enter, entered, row, screen, test, tick, trial} from "../condition-sets/trial.js";
import {catalogue} from "../entry/catalogue.js";
import pressure from "./PressureAuthoringPanel.js";

function choose(label:string, text:string) {
  const field = screen.getByRole("combobox",{name:label}) as HTMLSelectElement;
  const choices = [...field.options].filter(option => option.label === text);
  assert.equal(choices.length,1,label+" · "+text);
  field.selectedIndex = choices[0].index;
  fireEvent.change(field);
}

const invisible = '"\\ufeff"';
const spaces = '"p\\u0020\\u00201"';

test("both new terminals distinguish node and element labels and submit the original IDs",async () => {
  const {calls} = trial(pressure,[
    row("case","run"),row("node","n 1"),row("node","n  1"),row("node","\ufeff"),row("node",invisible),
    row("pipe","p 1"),row("pipe","p  1"),row("pipe",spaces),
  ],{offered:catalogue});
  choose("Pressure case","run");
  enter("Region ID","zone");
  enter("Region members","p  1");
  choose("Region pressure basis","gauge");
  enter("Region pressure","2");
  choose("Region pressure unit","bar");
  for (const index of [1,2]) {
    await click("Create terminal "+index);
    const label = "Terminal "+index;
    enter(label+" ID","end-"+index);
    choose(label+" node","n 1");
    choose(label+" node",JSON.stringify(invisible));
    choose(label+" node",index === 1 ? invisible : '"n\\u0020\\u00201"');
    choose(label+" element","p 1");
    choose(label+" element",JSON.stringify(spaces));
    choose(label+" element",spaces);
    choose(label+" kind","closed");
  }
  await click("Add pressure region");
  assert.equal(calls.length,1);
  assert.deepEqual(calls[0].expected,{model:4});
  assert.deepEqual(calls[0].changes.map(c => c.arguments.values),[
    {node:"\ufeff",element:"p  1",kind:"closed"},
    {node:"n  1",element:"p  1",kind:"closed"},
    {members:["p  1"],pressure_basis:"gauge",pressure:{value:2,unit:"bar"},terminals:["end-1","end-2"]},
    {pressure_regions:["zone"]},
  ]);
});

test("replacing one end preserves the other and accepts a FEFF-only element without rewriting members",async () => {
  const {calls} = trial(pressure,[
    row("case","run",{pressure_regions:entered(["zone"])}),row("pressure_region","zone"),
    row("end","original"),row("node","n\r1"),row("node",'"n\\r1"'),row("node","n 1"),
    row("pipe","\ufeff"),row("pipe",invisible),row("pipe","Choose…"),row("pipe",'"Choose…"'),
  ],{offered:catalogue});
  choose("Pressure case","run");
  choose("Pressure region to edit","zone");
  tick("Replace terminals");
  choose("Terminal 1","original");
  await click("Create terminal 2");
  enter("Terminal 2 ID","new");
  choose("Terminal 2 node",'"n\\r1"');
  choose("Terminal 2 element","Choose…");
  choose("Terminal 2 element",'"Choose…"');
  choose("Terminal 2 element",invisible);
  choose("Terminal 2 kind","open");
  await click("Apply pressure region");
  assert.equal(calls.length,1);
  assert.deepEqual(calls[0].changes.map(c => c.arguments),[
    {target:"new",position:10,values:{node:"n\r1",element:"\ufeff",kind:"open"}},
    {target:"zone",record:"pressure_region",values:{terminals:["original","new"]}},
  ]);
});

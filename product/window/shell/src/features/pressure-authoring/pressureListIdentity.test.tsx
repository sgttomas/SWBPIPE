import {assert, click, enter, entered, row, screen, test, trial} from "../condition-sets/trial.js";
import {fireEvent} from "@testing-library/react";
import {catalogue} from "../entry/catalogue.js";
import pressure from "./PressureAuthoringPanel.js";

function choose(name:string, label:string) {
  const field = screen.getByRole("combobox",{name}) as HTMLSelectElement;
  const options = [...field.options].filter(option => option.label === label);
  assert.equal(options.length,1,name+" · "+label);
  field.selectedIndex = options[0].index;
  fireEvent.change(field);
}

const bom = "\ufeff";
const spaces = '"t\\u0020\\u00201"';
const ids = ["press",bom+"press","press"+bom,bom,"left","right","left\nright","x","y","x\ry","x\r\ny",
  "Choose…",'"Choose…"',"t 1","t  1",spaces,'"x\\ry"',"before","after"];
for (const members of [true,false]) {
  const field = members ? "members" : "pressure_regions";
  const label = members ? "Region members" : "Pressure region IDs";
  const submit = members ? "Apply pressure region" : "Use existing pressure regions";
  const exact = members ? "Choose region members" : "Choose pressure regions";
  const select = members ? "Region member" : "Case region";
  const noun = members ? "region member" : "case region";
  function open() {
    const result = trial(pressure,[
      row("case","run",{pressure_regions:entered(["zone"],true)}),
      row("pressure_region","zone",{members:entered(["span"],true)}),
      row("pipe","span"),row("node","ineligible"),...ids.map(id=>row(members?"pipe":"pressure_region",id)),
    ],{offered:catalogue});
    choose("Pressure case","run");
    if (members) choose("Pressure region to edit","zone");
    return result.calls;
  }

  test(field+" keeps FEFF at either edge and alone in an ordered manual list",async () => {
    const calls = open();
    enter(label,"  t 1 \n"+bom+"press\npress"+bom+"\n"+bom+"\nt  1");
    await click(submit);
    assert.equal(calls.length,1);
    assert.deepEqual(calls[0].changes[0].arguments.values,{[field]:["t 1",bom+"press","press"+bom,bom,"t  1"]});
  });

  test(field+" refuses ambiguous inner blocks and literal display twins before submission",async () => {
    const calls = open();
    for (const input of ["before\nleft\nright\nafter","before\nx\ny\nafter",spaces]) {
      enter(label,input);
      await click(submit);
      assert.equal(calls.length,0);
      assert.match(screen.getByRole("alert").textContent!,new RegExp(exact));
    }
  });

  test(field+" commits original ordered choices by visible label and keeps both drafts",async () => {
    const calls = open();
    enter(label,"t 1");
    await click(exact);
    const box = screen.getByRole("combobox",{name:select}) as HTMLSelectElement;
    assert.equal(box.selectedIndex,0);
    assert.ok(![...box.options].some(option=>option.label==="ineligible"));
    const labels = ['"Choose…"',JSON.stringify('"Choose…"'),spaces,JSON.stringify(spaces),'"x\\ry"',
      JSON.stringify('"x\\ry"'),'"x\\r\\ny"','"left\\nright"','"\\ufeff"'];
    for (const [i,text] of labels.entries()) {
      if (i) await click("Add "+noun);
      choose(i ? select+" "+(i+1) : select,text);
    }
    await click("Remove "+noun+" 2");
    await click("Type "+(members?"region members":"pressure regions"));
    assert.equal((screen.getByLabelText(label) as HTMLTextAreaElement).value,"t 1");
    await click(exact);
    await click(submit);
    assert.equal(calls.length,1);
    assert.deepEqual(calls[0].expected,{model:4});
    assert.deepEqual(calls[0].changes.map(change=>change.arguments),[{
      target:members?"zone":"run",record:members?"pressure_region":"case",
      values:{[field]:["Choose…","t  1",spaces,"x\ry",'"x\\ry"',"x\r\ny","left\nright",bom]},
    }]);
  });
}

test("member choices include a valve, keep pending source marks and leave blank edits untouched",async () => {
  const {calls} = trial(pressure,[
    row("case","run",{pressure_regions:entered(["zone"],true)}),
    row("pressure_region","zone",{members:entered(["t  1"],true)}),
    row("valve","t  1"),row("pipe","span"),
  ],{offered:catalogue});
  choose("Pressure case","run");
  choose("Pressure region to edit","zone");
  assert.equal(screen.getAllByText(/Pending ·/).length,2);
  screen.getByText(spaces,{selector:"output"});
  await click("Choose region members");
  choose("Region member",spaces);
  await click("Remove region member 1");
  enter("Region provenance","Original ends");
  await click("Apply pressure region");
  assert.deepEqual(calls.map(call=>call.changes[0].arguments.values),[{notes:"Original ends"}]);
});

test("only the explicit case actions set an empty list or remove the recorded choice",async () => {
  const {calls} = trial(pressure,[row("case","run",{pressure_regions:entered(["zone"])}),
    row("pressure_region","zone")],{offered:catalogue});
  choose("Pressure case","run");
  await click("Choose pressure regions");
  choose("Case region","zone");
  await click("Set no pressure regions");
  await click("Remove pressure region choice");
  assert.deepEqual(calls.map(call=>call.changes[0].arguments),[
    {record:"case",target:"run",values:{pressure_regions:[]}},
    {record:"case",target:"run",values:{},remove:["pressure_regions"]},
  ]);
});

test("recorded lists distinguish one comma-bearing ID, separate IDs and empty displays",() => {
  trial(pressure,[
    row("case","none",{pressure_regions:entered(["zone, one"],true),pressure_condition:entered("Choose…",true)}),
    row("pressure_region","zone, one",{members:entered(["a, b"],true),terminals:entered(["end, one","end two"])}),
    row("pressure_region","pair",{members:entered(["a","b"])}),
    row("pipe","a, b"),row("pipe","none"),row("pipe","a"),row("bend","b"),
    row("end","end, one",{node:entered("n  1",true),element:entered(bom,true)}),row("end","end two"),
  ],{offered:catalogue});
  choose("Pressure case","none");
  choose("Pressure region to edit","zone, one");
  const reading = (label:string) => screen.getByLabelText(label).textContent;
  assert.equal(reading("none · Pressure regions"),'"zone, one"');
  assert.equal(reading("none · Pressure condition"),'"Choose…"');
  assert.equal(reading("zone, one · Members"),'"a, b"');
  assert.equal(reading("zone, one · Terminals"),'"end, one", end two');
  assert.equal(reading("end, one · Node"),'"n\\u0020\\u00201"');
  assert.equal(reading("end, one · Element"),'"\\ufeff"');
  assert.equal(screen.getAllByText(/Pending ·/).length,5);
  screen.getByText(/using this region · "none"$/);
  screen.getByText(/expansion joints · "a, b", "none", a, b$/);
  choose("Pressure region to edit","pair");
  assert.equal(reading("pair · Members"),"a, b");
  screen.getByText(/using this region · none$/);
});

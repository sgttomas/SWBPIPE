import {assert, click, enter, entered, offers, row, screen, test, tick, trial} from "./trial.js";
import {fireEvent} from "@testing-library/react";
import type {EntryProps} from "../entry/types.js";
import {PipeConditionSetField} from "./PipeConditionSetField.js";

const spaced = '"a\\u0020\\u00201"';
const hidden = '"\\ufeff"';
const ids = ["a 1","a  1",spaced,"\ufeff",hidden,"a\r1",'"a\\r1"',"Choose…",'"Choose…"'];
const labels = ["a 1",spaced,JSON.stringify(spaced),hidden,JSON.stringify(hidden),'"a\\r1"',JSON.stringify('"a\\r1"'),'"Choose…"',JSON.stringify('"Choose…"')];
const records = [
  row("condition","hot"),
  ...ids.map((_,i)=>row("pipe","p"+i)),
  ...ids.map((id,i)=>row("operating_values",id,{
    condition:entered("hot"),element:entered("p"+i),
    temperature:entered({value:30+i,unit:"degC"},i===1),
    pressure:entered({value:2,unit:"bar"}),contents_name:entered("Water")
  }))
];
const form = {title:"Assignments",content:PipeConditionSetField};

function open(label:string) {
  const summary = screen.getByText("Change values for "+label,{selector:"summary"});
  fireEvent.click(summary);
  assert.ok(summary.closest("details")?.open);
}

test("an assignment heading, readings and source identify the same pipe as the edit controls",() => {
  trial(form,records);
  for (const [i,label] of labels.entries()) {
    assert.ok(screen.getByText(label,{selector:"strong"}));
    assert.equal(screen.getByLabelText(label+" · Element").textContent,"p"+i);
    assert.equal(screen.getByLabelText(label+" · Temperature").textContent,(30+i)+" degC");
    open(label);
    assert.ok(screen.getByRole("button",{name:"Update assignment "+label}));
    assert.ok(screen.getByRole("checkbox",{name:"Remove Gauge pressure from "+label}));
    assert.ok(screen.getByRole("textbox",{name:label+" Contents name"}));
  }
  assert.match(screen.getByLabelText(spaced+" · Temperature source").textContent!,/Pending/);
});

test("a mixed update targets one assignment, omits blanks and refuses contradictory removal",async () => {
  const {calls} = trial(form,records,{offered:offers("update_condition_set")});
  open("a 1");
  open(spaced);
  const submit = "Update assignment "+spaced;
  await click(submit);
  assert.equal(calls.length,0);
  assert.match(screen.getByRole("alert").textContent!,/Change at least one/);
  enter(spaced+" Gauge pressure","7");
  const unit = screen.getByRole<HTMLSelectElement>("combobox",{name:spaced+" Gauge pressure unit"});
  const choices = [...unit.options].filter(o=>o.label==="psi");
  assert.equal(choices.length,1);
  unit.selectedIndex = choices[0].index;
  fireEvent.change(unit);
  const remove = "Remove Gauge pressure from "+spaced;
  tick(remove);
  await click(submit);
  assert.equal(calls.length,0);
  assert.match(screen.getByRole("alert").textContent!,/Enter or remove/);
  tick(remove);
  tick("Remove Contents name from "+spaced);
  await click(submit);
  assert.equal(calls.length,1);
  assert.deepEqual(calls[0].expected,{model:4});
  assert.equal(calls[0].changes[0].operation,"update_condition_set");
  assert.deepEqual(calls[0].changes[0].arguments,{
    target:"a  1",record:"operating_values",values:{pressure:{value:7,unit:"psi"}},remove:["contents_name"]
  });
});

test("clear distinguishes whitespace, prompt and literal lookalikes without changing the target",async () => {
  const {calls} = trial(form,records,{offered:offers("assign_condition_set")});
  for (const [i,label] of labels.entries()) {
    await click("Clear assignment "+label);
    assert.equal(calls[i].changes[0].operation,"assign_condition_set");
    assert.deepEqual(calls[i].changes[0].arguments,{target:ids[i]});
  }
});

test("the selected pipe offers only its assignment and loses the actions when that record disappears",() => {
  const selected = (props:EntryProps) => <PipeConditionSetField {...props} scope="selected"/>;
  const {calls,publish} = trial({...form,content:selected},records,{selected:{kind:"pipe",id:"p3"}});
  assert.ok(screen.getByRole("button",{name:"Clear assignment "+hidden}));
  assert.equal(screen.queryByRole("button",{name:"Clear assignment "+JSON.stringify(hidden)}),null);
  open(hidden);
  publish(records.filter(r=>r.id!=="\ufeff"));
  assert.equal(screen.queryByRole("button",{name:/^(Update|Clear) assignment/}),null);
  assert.equal(calls.length,0);
});

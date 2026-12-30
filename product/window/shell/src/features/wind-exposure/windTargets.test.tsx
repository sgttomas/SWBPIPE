import {test, assert, click, enter, row, entered, screen, offers, tick, trial} from "../condition-sets/trial.js";
import {fireEvent} from "@testing-library/react";
import wind, {exposureChanges} from "./WindExposureForm.js";

const span = (id:string, element:string, start:number, end:number) => row("wind_span",id,{
  element:entered(element),start_fraction:entered({value:start,unit:"1"}),end_fraction:entered({value:end,unit:"1"})
});
const members = [row("pipe","a"),row("pipe","b"),row("pipe","a, b"),row("bend","c"),row("support","fixed")];
const spans = [span("s","c",0,.2),span("t","c",.8,1),span("s, t","c",.3,.6)];
const gust = row("wind_load","gust",{elements:entered(["a, b"],true),spans:entered(["s, t"])});
const whole = "Whole exposed pipes";
const partial = "Existing span identities";
const apply = "Apply wind exposure";

test("wind distinguishes one ID from a pair in either order and drops drafts on load changes", async () => {
  const other = row("wind_load","other",{elements:entered(["a","b"]),spans:entered(["s","t"])});
  const {calls} = trial(wind,[...members,...spans,gust,other],{offered:offers("update_load")});
  enter("Wind load","gust");
  assert.equal(screen.getByLabelText("gust · Elements").textContent,"a, b");
  assert.match(screen.getByLabelText("gust · Elements source").textContent!,/Pending/);
  assert.equal(screen.getByLabelText("gust · Span count").textContent,"1");
  assert.equal(screen.queryByRole("option",{name:"fixed"}),null);
  enter(whole,"b");
  await click("Add whole member");
  enter(whole+" 2","a");
  enter(partial,"t");
  await click("Add existing span");
  enter(partial+" 2","s");
  await click(apply);
  assert.deepEqual(calls[0].changes[0].arguments.values,{elements:["b","a"],spans:["t","s"]});
  enter("Wind load","other");
  assert.equal(screen.getByLabelText("other · Element count").textContent,"2");
  assert.equal(screen.getByLabelText("other · Span 2").textContent,"t");
  assert.equal(screen.getByLabelText("Selected whole members").textContent,"0");
  assert.equal(screen.getByLabelText("Selected existing spans").textContent,"0");
  await click("Enter member ID");
  enter(whole,"a, b");
  enter(partial,"s, t");
  await click(apply);
  assert.deepEqual(calls[1].changes[0].arguments,{target:"other",record:"wind_load",values:{elements:["a, b"],spans:["s, t"]}});
});

test("a blank list retains its members and explicit clearing is exclusive of replacement", async () => {
  const {calls} = trial(wind,[...members,...spans,gust],{offered:offers("update_load")});
  enter("Wind load","gust");
  await click(apply);
  assert.match(screen.getByRole("alert").textContent!,/Choose an exposure change/);
  enter(whole,"c");
  await click(apply);
  assert.match(screen.getByRole("alert").textContent!,/whole-pipe or partial/);
  tick("Remove existing spans from this load");
  enter(partial,"s");
  await click(apply);
  assert.match(screen.getByRole("alert").textContent!,/replacement or clear/);
  assert.equal(calls.length,0);
  await click("Remove existing span 1");
  await click(apply);
  assert.deepEqual(calls[0].changes[0].arguments.values,{elements:["c"],spans:[]});
  tick("Remove existing spans from this load");
  await click("Remove whole member 1");
  tick("Clear whole pipes");
  await click(apply);
  assert.deepEqual(calls[1].changes[0].arguments.values,{elements:[]});
});

test("load, member and span choices preserve invisible separators and literal quotes", async () => {
  const id = "a\u2028b";
  const other = '"a\\u2028b"';
  const records = [row("wind_load","a  b"),row("wind_load","a b"),row("pipe",id),row("pipe",other),
    span("s\u00a0t",id,0,1),span("s t",other,0,1)];
  const {calls} = trial(wind,records,{offered:offers("update_load")});
  enter("Wind load","a  b");
  assert.equal(screen.getByLabelText('"s\\u00a0t" · Element').textContent,other);
  assert.equal(screen.getByLabelText("s t · Element").textContent,JSON.stringify(other));
  enter(whole,other);
  enter(partial,"s\u00a0t");
  await click(apply);
  assert.deepEqual(calls[0].changes[0].arguments,{target:"a  b",record:"wind_load",values:{elements:[other],spans:["s\u00a0t"]}});
});

test("missing, duplicate, unknown, out-of-range or overlapping spans cannot become a replacement", () => {
  const records = [...spans,span("bad","c",0,1.01),span("overlap","c",.4,.8)];
  for (const ids of [["","t"],["s","s"],["a"],["bad"],["s, t","overlap"]]) {
    const data = new window.FormData();
    ids.forEach(id => data.append("spans",id));
    assert.throws(() => exposureChanges(gust,records,data,[]),/Choose|Unknown|Fractions|overlap/);
  }
});

test("load and span placeholders, U+FEFF and quoted twins have distinct labels and literal values", async () => {
  const loads = ["Choose a wind load…",'"Choose a wind load…"',"w\rb","w\nb","w\tb","w b"];
  const ids = ["Choose…",'"Choose…"',"Not entered","Empty list","\ufeff"];
  const {calls} = trial(wind,[...loads.map(id => row("wind_load",id)),...members,...ids.map(id => span(id,"c",0,1))],
    {offered:offers("update_load")});
  enter("Wind load",loads[0]);
  for (const [label,values] of [["Wind load",loads],[partial,ids]] as const) {
    const options = [...screen.getByLabelText<HTMLSelectElement>(label).options];
    assert.deepEqual(options.map(option => option.value),["",...values]);
    assert.equal(new Set(options.map(option => option.label)).size,options.length);
  }
  enter(partial,"\ufeff");
  await click(apply);
  assert.deepEqual(calls[0].changes[0].arguments,{target:loads[0],record:"wind_load",values:{spans:["\ufeff"]}});
});

const breaks = ["p\r1","p\n1","p\r\n1"];
const twins = [...breaks,"p 1","p  1","p\t1","p\u00a01","\ufeff","Choose…",'"p\\r1"','"\\ufeff"'];
const labels = ['"p\\r1"','"p\\n1"','"p\\r\\n1"',"p 1",'"p\\u0020\\u00201"','"p\\t1"','"p\\u00a01"',
  '"\\ufeff"','"Choose…"','"\\"p\\\\r1\\""','"\\"\\\\ufeff\\""'];

function choose(label:string, visible:string) {
  const control = screen.getByLabelText<HTMLSelectElement>(label);
  const matches = [...control.options].filter(option => option.label === visible);
  assert.equal(matches.length,1,visible);
  control.selectedIndex = matches[0].index;
  fireEvent.change(control);
}

function openWind() {
  const result = trial(wind,[...twins.map(id => row("pipe",id)),row("wind_load","wind")],{offered:offers("update_load")});
  choose("Wind load","wind");
  return result;
}

for (const raw of breaks) test("manual wind exposure refuses a line break in any row "+JSON.stringify(raw),async()=>{
  const {calls} = openWind();
  await click("Enter member ID");
  const field = screen.getByLabelText<HTMLTextAreaElement>(whole);
  fireEvent.input(field,{target:{value:raw}});
  assert.equal(field.value,"p\n1");
  await click(apply);
  assert.equal(calls.length,0);
  assert.match(screen.getByRole("alert").textContent!,/line breaks.*Choose from members/);
  enter(whole,"p 1");
  await click("Add whole member");
  fireEvent.input(screen.getByLabelText(whole+" 2"),{target:{value:raw}});
  await click(apply);
  assert.equal(calls.length,0);
  assert.match(screen.getByRole("alert").textContent!,/line breaks.*Choose from members/);
  enter(whole+" 2","p  1");
  await click(apply);
  assert.deepEqual(calls[0].changes[0].arguments.values,{elements:["p 1","p  1"]});
});

test("choosing a member never transfers its line breaks into the manual editor",async()=>{
  const {calls} = openWind();
  for (const visible of [labels[0],labels[2]]) {
    choose(whole,visible);
    assert.equal(screen.queryByRole("button",{name:"Enter member ID"}),null);
    await click("Remove whole member 1");
    await click("Enter member ID");
    assert.equal(screen.getByLabelText<HTMLTextAreaElement>(whole).value,"");
    await click("Choose from members");
  }
  for (const [index,visible] of labels.entries()) {
    if (index) await click("Add whole member");
    choose(index ? whole+" "+(index+1) : whole,visible);
  }
  await click(apply);
  assert.deepEqual(calls[0].changes[0].arguments.values,{elements:twins});
});

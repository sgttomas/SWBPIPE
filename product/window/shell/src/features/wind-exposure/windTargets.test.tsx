import {test, assert, click, enter, row, entered, screen, offers, tick, trial} from "../condition-sets/trial.js";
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

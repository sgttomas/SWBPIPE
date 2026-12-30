import {assert, click, enter, fireEvent, it, node, pipe, props, row, screen, trial} from "../geometry-tools/trial.js";
import {BendAuthoringForms} from "./BendAuthoringForms.js";

function choose(label:string, text:string) {
  const field = screen.getByRole("combobox",{name:label}) as HTMLSelectElement;
  const matches = [...field.options].filter(option => option.label === text);
  assert.equal(matches.length,1,label+" · "+text);
  field.selectedIndex = matches[0].index;
  fireEvent.change(field);
}

const spaced = '"leg\\u0020\\u00201"';
const invisible = '"\\ufeff"';
const turn = "turn\r1";
const corner = '"turn\\r1"';
const markers = ["bend 1","bend  1","Choose…",'"Choose…"',"\ufeff",invisible];
function model() {
  return [node("start",0,0,0),node(turn,5,0,0),node("turn 1",0,2,0),node("finish",5,5,0),
    pipe("leg  1","start",turn),pipe("leg 1",turn,"finish"),
    ...markers.map(id => row("bend",id,{from_node:turn,name:"Marker "+id.length})),
    row("bend","elsewhere",{from_node:"start"}),row("bend","span",{from_node:turn,to_node:"finish"})];
}

function details() {
  enter("Bend radius R","500");
  choose("Bend radius R unit","mm");
  enter("Corner bend flexibility in plane","1.3");
  enter("Corner bend flexibility out of plane","1.1");
  enter("Corner bend source of k","Invented factors");
  enter("Bend start node ID","tangent-in");
  enter("Bend end node ID","tangent-out");
  enter("Geometry source reference","Invented radius");
}

it("separates the selected corner and its directed legs from whitespace siblings",() => {
  const {calls} = trial(BendAuthoringForms,props(model()));
  choose("Corner node","turn 1");
  assert.equal(screen.queryByRole("button",{name:"Insert bend at corner"}),null);
  choose("Corner node",corner);
  assert.equal(screen.getByLabelText(corner+" · X").textContent,"5 ft");
  for (const [label,from,to] of [[spaced,"start",corner],["leg 1",corner,"finish"]]) {
    const summary = screen.getByText(label+" · "+from+" → "+to,{selector:"summary"});
    fireEvent.click(summary);
    assert.equal(screen.getByLabelText(label+" · From node").textContent,from);
    assert.equal(screen.getByLabelText(label+" · To node").textContent,to);
  }
  assert.equal(calls.length,0);
});

it("reads the exact existing marker and its factor location beside a literal escaped ID",() => {
  const {calls} = trial(BendAuthoringForms,props([...model(),
    row("intensification","pair  1",{element:"\ufeff",place:"start"})]));
  choose("Existing bend",JSON.stringify(invisible));
  assert.equal(screen.getByLabelText(JSON.stringify(invisible)+" · From node").textContent,corner);
  choose("Existing bend",invisible);
  assert.equal(screen.getByLabelText(invisible+" · From node").textContent,corner);
  assert.equal(screen.getByLabelText('"pair\\u0020\\u00201" · Element').textContent,invisible);
  assert.equal(calls.length,0);
});

it("converts only a marker at this corner after previewing the exact leg order",async () => {
  const {calls,state} = trial(BendAuthoringForms,props(model()));
  choose("Corner node",corner);
  details();
  choose("Incoming pipe",spaced);
  choose("Outgoing pipe",spaced);
  fireEvent.click(screen.getByRole("checkbox",{name:"Convert an existing bend marker in place"}));
  const picker = screen.getByRole("combobox",{name:"Bend component ID"}) as HTMLSelectElement;
  assert.deepEqual([...picker.options].map(o=>o.label),
    ["Choose…","bend 1",'"bend\\u0020\\u00201"','"Choose…"',JSON.stringify('"Choose…"'),invisible,JSON.stringify(invisible)]);
  choose("Bend component ID",invisible);
  await click("Insert bend at corner");
  assert.match(screen.getByRole("alert").textContent!,/different straight legs/);
  assert.equal(calls.length,0);
  choose("Outgoing pipe","leg 1");
  await click("Insert bend at corner");
  assert.deepEqual(calls.map(c=>c.name),["check_changes"]);
  assert.equal(screen.getByLabelText("Preview revision").textContent,"4");
  assert.deepEqual(calls[0].changes[0].arguments,{target:"\ufeff",corner:{
    node:turn,incoming:"leg  1",outgoing:"leg 1",mode:"convert",tangent_in:"tangent-in",tangent_out:"tangent-out",
    radius:{value:500,unit:"mm"},flexibility_in_plane:{value:1.3,unit:"1"},flexibility_out_of_plane:{value:1.1,unit:"1"},
    modifier_source:"Invented factors",geometry_source:"Invented radius",
  }});
  choose("Bend component ID",JSON.stringify(invisible));
  assert.equal(screen.queryByRole("button",{name:"Commit Insert bend at corner"}),null);
  await click("Insert bend at corner");
  assert.equal(calls[1].changes[0].arguments.target,invisible);
  await click("Commit Insert bend at corner");
  assert.equal(calls[2].args,calls[1].args);
  assert.deepEqual(calls.map(c=>c.name),["check_changes","check_changes","apply_changes"]);
  assert.equal(state.revision,4);
});

it("accepts a FEFF-only leg in either role and never carries preview across a revision",async () => {
  const {calls,state} = trial(BendAuthoringForms,props([
    node("a",0,0,0),node("c",5,0,0),node("b",5,5,0),pipe("\ufeff","a","c"),pipe("Choose…","c","b"),
  ]));
  choose("Corner node","c");
  details();
  enter("Bend component ID","new bend");
  choose("Incoming pipe",invisible);
  choose("Outgoing pipe",'"Choose…"');
  await click("Insert bend at corner");
  choose("Incoming pipe",'"Choose…"');
  choose("Outgoing pipe",invisible);
  assert.equal(screen.queryByRole("button",{name:"Commit Insert bend at corner"}),null);
  await click("Insert bend at corner");
  assert.deepEqual(calls.map(c=>c.changes[0].arguments.corner).map(c=>{
    const {incoming,outgoing,mode} = c as Record<string,string>;
    return [incoming,outgoing,mode];
  }),[["\ufeff","Choose…","new"],["Choose…","\ufeff","new"]]);
  assert.deepEqual(calls.map(c=>c.name),["check_changes","check_changes"]);
  state.revision++;
  await click("Commit Insert bend at corner");
  assert.deepEqual(calls.map(c=>c.name),["check_changes","check_changes"]);
});

it("disambiguates both leg selectors and their directed summaries at an ordinary corner",() => {
  const {calls} = trial(BendAuthoringForms,props([
    node("c",0,0,0),node("a",5,0,0),node("b",0,5,0),pipe("leg 1","a","c"),pipe("leg  1","c","b"),
  ]));
  choose("Corner node","c");
  choose("Incoming pipe","leg 1");
  choose("Outgoing pipe",spaced);
  assert.ok(screen.getByText(spaced+" · c → b",{selector:"summary"}));
  assert.equal(calls.length,0);
});

it("keeps a prompt-named conversion target separate from the empty choice",async () => {
  const {calls} = trial(BendAuthoringForms,props([
    node("c",0,0,0),node("a",5,0,0),node("b",0,5,0),pipe("first","a","c"),pipe("last","c","b"),
    row("bend","Choose…",{from_node:"c"}),row("bend",'"Choose…"',{from_node:"c"}),
  ]));
  choose("Corner node","c");
  choose("Incoming pipe","first");
  choose("Outgoing pipe","last");
  details();
  fireEvent.click(screen.getByRole("checkbox",{name:"Convert an existing bend marker in place"}));
  choose("Bend component ID","Choose…");
  await click("Insert bend at corner");
  assert.equal(calls.length,0);
  choose("Bend component ID",'"Choose…"');
  await click("Insert bend at corner");
  assert.equal(calls[0].name,"check_changes");
  assert.equal(calls[0].changes[0].arguments.target,"Choose…");
});

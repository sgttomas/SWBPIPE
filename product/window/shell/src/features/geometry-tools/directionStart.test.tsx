import {assert,click,enter,fireEvent,it,node,pipe,props,screen,trial,within} from "./trial.js";

function choose(name:string, label:string) {
  const field=screen.getByRole("combobox",{name}) as HTMLSelectElement;
  const options=[...field.options].filter(option=>option.label===label);
  assert.equal(options.length,1,name+" · "+label);
  field.selectedIndex=options[0].index;
  fireEvent.change(field);
}

const aid="Entry aid only. The direction, angle or slope is not saved: the model stores the node coordinates computed below";
const blank='"\\ufeff"';
for (const [from,fromLabel,to,toLabel] of [
  ["left","left","right","right"],
  ["n  1",'"n\\u0020\\u00201"',"n 1","n 1"],
  ["n\r1",'"n\\r1"',"n 1","n 1"],
  ["Choose…",'"Choose…"','"Choose…"',JSON.stringify('"Choose…"')],
  ["\ufeff",blank,blank,JSON.stringify(blank)],
  ["n\ufff91",'"n\\ufff91"',"n\u{13430}1",'"n\\ud80d\\udc301"'],
]) it("names the fixed reconnect end and uses its coordinates after switching ends · "+fromLabel,async () => {
  const {calls}=trial(undefined,props([node(from,1,2,0),node(to,7,5,0),pipe("P",from,to)]));
  choose("Geometry tool","reconnect");
  choose("Source pipe run","P");
  await click("To a new point");
  choose("New point unit","ft");
  const group=within(screen.getByRole("group",{name:"Reconnect point: end point from a length and direction"}));
  group.getByText(aid+".");
  const use="Use these coordinates for the reconnect point";
  assert.ok((group.getByRole("button",{name:use}) as HTMLButtonElement).disabled);
  choose("Reconnect end","from");
  choose("Reconnect point: Entry method","Length along a direction vector");
  enter("Reconnect point: Length along the element","24");
  enter("Reconnect point: Length unit","in");
  for (const [axis,value] of [["X","0"],["Y","4"],["Z","0"]]) enter("Reconnect point: Direction "+axis,value);
  await group.findByText("Computed end point (ft): X 7, Y 7, Z 0");
  group.getByText(aid+", from "+toLabel+".");
  choose("Reconnect end","to");
  await group.findByText("Computed end point (ft): X 1, Y 4, Z 0");
  group.getByText(aid+", from "+fromLabel+".");
  await click(use);
  assert.equal(calls.length,0);
  enter("New node ID","joined");
  await click("Reconnect pipe");
  assert.deepEqual(calls.map(c=>c.name),["check_changes"]);
  assert.deepEqual(calls[0].changes.map(c=>c.arguments),[
    {target:"joined",position:3,values:{x:{value:1,unit:"ft"},y:{value:4,unit:"ft"},z:{value:0,unit:"ft"}}},
    {target:"P",connection:{end:"to",previous:to,node:"joined"}},
  ]);
  await click("Commit Reconnect pipe");
  assert.deepEqual(calls.map(c=>c.name),["check_changes","apply_changes"]);
  assert.equal(calls[0].args,calls[1].args);
});

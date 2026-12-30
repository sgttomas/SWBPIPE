import {assert, click, enter, screen, test, tick, trial} from "../condition-sets/trial.js";
import {fireEvent, node, pipe, row, within} from "../geometry-tools/trial.js";
import geometry from "../geometry-tools/GeometryToolsPanel.js";
import bends from "../bend-authoring/BendAuthoringForms.js";
import {catalogue} from "./catalogue.js";

function choose(label:string, text:string) {
  const field = screen.getByRole("combobox",{name:label}) as HTMLSelectElement;
  const options = [...field.options].filter(option => option.label === text);
  assert.equal(options.length,1,label+" · "+text);
  field.selectedIndex = options[0].index;
  fireEvent.change(field);
}

const preview = () => within(screen.getByRole("region",{name:"Geometry preview"}));

test("reconnect shows both exact endpoints and commits the unchanged checked request",async () => {
  const old = pipe("run","start","old\rpoint");
  const next = pipe("run","start",'"old\\rpoint"');
  const {calls,reply} = trial(geometry,[old,node("start",0,0,0),node("old\rpoint",1,0,0),
    node('"old\\rpoint"',2,0,0)],{offered:catalogue});
  reply.send = async () => ({model:4,changes:[{
    operation:calls[0].changes[0].operation,target:"run",records:[{before:{record:old},after:{record:next}}],
  }]});
  choose("Geometry tool","reconnect");
  choose("Source pipe run","run");
  choose("Reconnect end","to");
  choose("Target node",JSON.stringify('"old\\rpoint"'));
  await click("Reconnect pipe");
  assert.deepEqual(calls.map(c=>c.name),["check_changes"]);
  assert.deepEqual(calls[0].changes[0].arguments.connection,{end:"to",previous:"old\rpoint",node:'"old\\rpoint"'});
  const view = preview();
  view.getByText("Reconnect pipe run · run",{selector:"strong"});
  view.getByText("Change · run",{selector:"b"});
  view.getByText('To node · "old\\rpoint" → "\\"old\\\\rpoint\\""');
  await click("Commit Reconnect pipe");
  assert.deepEqual(calls.map(c=>c.name),["check_changes","apply_changes"]);
  assert.equal(calls[1].text,calls[0].text);
});

const leg = '"leg\\u0020\\u00201"';
const invisible = '"\\ufeff"';
async function corner() {
  const old = node("point\r1",5,0,0);
  const legPipe = (id:string,from_node:string,to_node:string) =>
    row("pipe",id,{from_node,to_node,material:"M  1",section:"—"});
  const first = legPipe("leg  1","start",old.id), last = legPipe("leg 1",old.id,"end");
  const marker = row("bend","\ufeff",{from_node:old.id});
  const line = (elements:string[]) => row("line","L  1",{elements});
  const members = line([first.id,last.id,"end, span"]);
  const {calls,reply} = trial(bends,[old,first,last,marker,members,
    node("start",0,0,0),node("end",5,5,0),legPipe("end, span","end","far"),node("far",5,9,0),
    row("material","M  1"),row("section","—")],{offered:catalogue});
  const bend = row("bend",marker.id,{from_node:"Choose…",to_node:"exit",line:members.id,
    material:"M  1",section:"—",geometry_source:"Choose…",radius:{value:500,unit:"mm"}});
  reply.send = async () => ({model:4,changes:[{operation:calls[0].changes[0].operation,target:marker.id,records:[
    {before:{record:marker},after:{record:bend}},
    {before:{record:members},after:{record:line([first.id,marker.id,last.id,"end, span"])}},
    {before:{record:first},after:{record:legPipe(first.id,"start","Choose…")}},
    {before:{record:last},after:{record:legPipe(last.id,"exit","end")}},
    {before:{record:old}},{after:{record:node("Choose…",4,0,-0)}},{after:{record:node("exit",5,1,0)}},
  ]}]});
  choose("Corner node",'"point\\r1"');
  choose("Incoming pipe",leg);
  choose("Outgoing pipe","leg 1");
  tick("Convert an existing bend marker in place");
  choose("Bend component ID",invisible);
  enter("Bend radius R","500");
  choose("Bend radius R unit","mm");
  enter("Corner bend flexibility in plane","1.3");
  enter("Corner bend flexibility out of plane","1.1");
  enter("Corner bend source of k","Invented factors");
  enter("Bend start node ID","Choose…");
  enter("Bend end node ID","exit");
  enter("Geometry source reference","Choose…");
  await click("Insert bend at corner");
  assert.deepEqual(calls.map(c=>c.name),["check_changes"]);
  assert.equal(calls[0].changes[0].arguments.target,marker.id);
  return preview();
}

test("bend preview identifies its target and every changed, removed and created record",async () => {
  const view = await corner();
  view.getByText("Insert bend at corner · "+invisible,{selector:"strong"});
  for (const heading of ["Change · "+invisible,'Change · "L\\u0020\\u00201"',"Change · "+leg,"Change · leg 1",
    'Remove · "point\\r1"','Create · "Choose…"',"Create · exit"]) view.getByText(heading,{selector:"b"});
});

test("bend preview keeps each line member distinct and leaves ordinary values and source text alone",async () => {
  const view = await corner();
  view.getByText('Geometry source · — → Choose…');
  view.getByText("Radius · — → 500 mm");
  view.getByText("Z · — → -0 ft");
  view.getByText('Section · — → "—"');
  view.getByText('Material · — → "M\\u0020\\u00201"');
  view.getByText('From node · "point\\r1" → "Choose…"');
  view.getByText('To node · "point\\r1" → "Choose…"');
  view.getByText('Line · — → "L\\u0020\\u00201"');
  view.getByText('Elements · '+leg+', leg 1, "end, span" → '+leg+', '+invisible+', leg 1, "end, span"');
});

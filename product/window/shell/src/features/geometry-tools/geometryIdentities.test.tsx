import {assert,click,enter,fireEvent,it,node,pipe,props,row,screen,trial} from "./trial.js";
import {emptyGeometryDraft,geometryPayload,type GeometryDraft} from "./geometryDraft.js";

const field = (name:string) => screen.getByRole("combobox",{name}) as HTMLSelectElement;
const labels = (name:string) => [...field(name).options].map(o => o.label);
function choose(name:string, label:string) {
  const select = field(name);
  const matches = [...select.options].filter(o => o.label === label);
  assert.equal(matches.length,1,name+" · "+label);
  select.selectedIndex = matches[0].index;
  fireEvent.change(select);
}

const blank = '"\\ufeff"', spaced = '"run\\u0020\\u00201"', carriage = '"end\\r1"';
const add = "Add source pipe or component";
function model() {
  return [node("start",0,0,0),node("end\r1",5,0,0),node("end 1",8,0,0),node("\ufeff",6,0,0),
    node(blank,7,0,0),node("Choose…",9,0,0),node("end  1",10,0,0),
    pipe("run 1","start","end 1"),pipe("run  1","start","end\r1"),pipe(spaced,"start","end  1"),
    row("bend","turn  1",{from_node:"end 1",to_node:"end\r1"})];
}

it("shows distinct split sources and endpoint readings without changing the requested ID",async () => {
  const {calls} = trial(undefined,props(model()));
  choose("Geometry tool","split");
  assert.equal(field("Source pipe run").selectedIndex,0);
  assert.deepEqual(labels("Source pipe run"),["Choose…","run 1",spaced,JSON.stringify(spaced)]);
  choose("Source pipe run",JSON.stringify(spaced));
  assert.equal(screen.getByLabelText(JSON.stringify(spaced)+" · To node").textContent,'"end\\u0020\\u00201"');
  choose("Source pipe run",spaced);
  assert.equal(screen.getByLabelText(spaced+" · To node").textContent,carriage);
  enter("Split fraction","0.5");
  enter("New node ID","join");
  enter("New pipe ID","tail");
  await click("Split pipe");
  assert.deepEqual(calls.map(c=>c.name),["apply_changes"]);
  assert.deepEqual(calls[0].changes[0].arguments,{target:"run  1",split:{fraction:0.5,new_node:"join",new_pipe:"tail"}});
});

it("allows a FEFF-only existing node through the selected-node path and keeps new ID validation",async () => {
  const {calls} = trial(undefined,{...props(model().filter(r=>r.id!=="run  1")),selected:{kind:"node",id:"\ufeff"}});
  choose("Geometry tool","reconnect");
  choose("Source pipe run","run 1");
  choose("Reconnect end","to");
  await click("Use selected node");
  await click("Reconnect pipe");
  assert.deepEqual(calls.map(c=>c.name),["check_changes"]);
  assert.deepEqual(calls[0].changes[0].arguments.connection,{end:"to",previous:"end 1",node:"\ufeff"});
  await click("To a new point");
  assert.equal(screen.queryByRole("button",{name:"Commit Reconnect pipe"}),null);
  enter("New node ID","\ufeff");
  await click("Reconnect pipe");
  assert.match(screen.getByRole("alert").textContent!,/New node ID is required/);
  assert.equal(calls.length,1);
});

it("keeps a reconnect target, orphan and fresh preview tied to their exact records",async () => {
  const {calls} = trial(undefined,props(model().filter(r=>r.kind!=="bend")));
  choose("Geometry tool","reconnect");
  choose("Source pipe run",spaced);
  choose("Reconnect end","to");
  screen.getByText("Current ends of "+spaced+": from start, to "+carriage+".");
  await click("Also delete node "+carriage);
  screen.getByText("Node "+carriage+" will be removed in this change.");
  assert.equal(field("Target node").selectedIndex,0);
  assert.deepEqual(labels("Target node"),["Choose…","start",carriage,"end 1",blank,JSON.stringify(blank),'"Choose…"','"end\\u0020\\u00201"']);
  choose("Target node",JSON.stringify(blank));
  assert.equal(screen.getByLabelText(JSON.stringify(blank)+" · X").textContent,"7 ft");
  choose("Target node",'"Choose…"');
  await click("Reconnect pipe");
  assert.deepEqual(calls[0].changes[0].arguments.connection,{end:"to",previous:"end\r1",node:"Choose…"});
  choose("Target node",blank);
  assert.equal(screen.queryByRole("button",{name:"Commit Reconnect pipe"}),null);
  assert.equal(screen.getByLabelText(blank+" · X").textContent,"6 ft");
  await click("Reconnect pipe");
  assert.deepEqual(calls[1].changes.map(c=>c.arguments),[
    {target:"run  1",connection:{end:"to",previous:"end\r1",node:"\ufeff"}},{target:"end\r1"}]);
  await click("Commit Reconnect pipe");
  assert.deepEqual(calls.map(c=>c.name),["check_changes","check_changes","apply_changes"]);
  assert.equal(calls[1].args,calls[2].args);
});

it("removes just one of two similar transform members and names the remaining copy inputs",async () => {
  const {calls} = trial(undefined,props(model()));
  choose("Geometry tool","translate");
  choose(add,"run 1");
  choose(add,spaced);
  assert.deepEqual(labels(add),["Choose…",JSON.stringify(spaced),'"turn\\u0020\\u00201"']);
  await click("Remove run 1 from run");
  screen.getByRole("button",{name:"Remove "+spaced+" from run"});
  choose("Transform mode","copy");
  screen.getByLabelText("Copied pipe "+spaced+" ID");
  screen.getByLabelText("Copied node "+carriage+" ID");
  assert.deepEqual(labels(add),["Choose…","run 1",JSON.stringify(spaced),'"turn\\u0020\\u00201"']);
  choose("Geometry coordinate system","global");
  for (const [key,value] of [["X","0"],["Y","1"],["Z","0"],["length unit","m"]]) enter("Geometry "+key,value);
  await click("Transform run");
  assert.equal(screen.getByRole("alert").textContent,"Error: Copied node "+carriage+" ID is required.");
  assert.equal(calls.length,0);
  choose("Transform mode","in_place");
  await click("Transform run");
  assert.deepEqual(calls.map(c=>c.name),["apply_changes"]);
  assert.deepEqual(calls[0].changes[0].arguments,{target:"run  1",run:{mode:"in_place",pipes:["run  1"],
    transform:{kind:"translate",translation:{x:0,y:1,z:0,unit:"m"}}}});
});

it("copies the named bend but never offers it as a straight split or reconnect source",async () => {
  const bend = '"turn\\u0020\\u00201"';
  const {calls} = trial(undefined,{...props(model()),selected:{kind:"bend",id:"turn  1"}});
  for (const action of ["split","reconnect"]) {
    choose("Geometry tool",action);
    assert.equal(labels("Source pipe run").includes(bend),false);
    assert.equal((screen.getByRole("button",{name:"Use selected pipe"}) as HTMLButtonElement).disabled,true);
  }
  choose("Geometry tool","translate");
  await click("Use selected pipe or component");
  choose("Transform mode","copy");
  await click("Remove "+bend+" from run");
  assert.equal(calls.length,0);
  choose(add,bend);
  choose("Geometry coordinate system","global");
  for (const [key,value] of [["X","0"],["Y","1"],["Z","0"],["length unit","ft"]]) enter("Geometry "+key,value);
  enter("Copied node end 1 ID","inlet");
  enter("Copied node "+carriage+" ID","outlet");
  await click("Transform run");
  assert.equal(screen.getByRole("alert").textContent,"Error: Copied bend "+bend+" ID is required.");
  assert.equal(calls.length,0);
  enter("Copied bend "+bend+" ID","new elbow");
  await click("Transform run");
  assert.deepEqual(calls.map(c=>c.name),["apply_changes"]);
  assert.deepEqual(calls[0].changes.map(c=>c.arguments),[{target:"turn  1",run:{
    mode:"copy",pipes:["turn  1"],identities:{"turn  1":"new elbow","end 1":"inlet","end\r1":"outlet"},
    transform:{kind:"translate",translation:{x:0,y:1,z:0,unit:"ft"}}}}]);
});

const joinEnd = "Join copied end (optional)", joinTo = "Join to existing node";
function copyDraft() {
  choose("Geometry tool","translate");
  choose(add,"span");
  choose("Transform mode","copy");
  choose("Geometry coordinate system","global");
  for (const [key,value] of [["X","0"],["Y","1"],["Z","0"],["length unit","ft"]]) enter("Geometry "+key,value);
}
it("shows both join endpoints distinctly and reuses only the requested node",async () => {
  const {calls}=trial(undefined,props([node("a  1",0,0,0),node("a 1",4,0,0),pipe("span","a  1","a 1"),
    node("Choose…",0,1,0),node('"Choose…"',0,1,0)]));
  copyDraft();
  const selected = '"a\\u0020\\u00201"';
  assert.deepEqual(labels(joinEnd),["Choose…",selected,"a 1"]);
  assert.equal(field(joinEnd).selectedIndex,0);
  assert.equal(screen.queryByLabelText(joinTo),null);
  enter("Copied node "+selected+" label","New only");
  choose(joinEnd,selected);
  assert.deepEqual(labels(joinTo),["Choose…",selected,"a 1",'"Choose…"',JSON.stringify('"Choose…"')]);
  choose(joinTo,JSON.stringify('"Choose…"'));
  choose(joinEnd,"a 1");
  assert.equal(field(joinTo).selectedIndex,0);
  choose(joinEnd,selected);
  assert.equal(screen.queryByLabelText("Copied node "+selected+" ID"),null);
  enter("Copied node a 1 ID","next");
  enter("Copied pipe span ID","copy");
  await click("Transform run");
  assert.match(screen.getByRole("alert").textContent!,/Choose the existing node to join/);
  assert.equal(calls.length,0);
  choose(joinTo,'"Choose…"');
  await click("Transform run");
  assert.deepEqual(calls.map(c=>c.name),["apply_changes"]);
  assert.deepEqual(calls[0].changes.map(c=>c.arguments),[{target:"span",run:{mode:"copy",pipes:["span"],
    identities:{"a  1":"Choose…","a 1":"next",span:"copy"},join:{source:"a  1",target:"Choose…"},
    transform:{kind:"translate",translation:{x:0,y:1,z:0,unit:"ft"}}}}]);
});

it("requires distinct copy IDs for a join and preserves visually similar new IDs",async () => {
  const {calls}=trial(undefined,props([node("start",0,0,0),node("finish",4,0,0),
    pipe("span","start","finish"),node("join",0,1,0)]));
  copyDraft();
  choose(joinEnd,"start");
  choose(joinTo,"join");
  enter("Copied node finish ID","join");
  enter("Copied pipe span ID","copy");
  await click("Transform run");
  assert.match(screen.getByRole("alert").textContent!,/Copied node finish ID .*differ from the join destination/);
  assert.equal(calls.length,0);
  enter("Copied node finish ID","join\ufeff");
  enter("Copied pipe span ID","join");
  await click("Transform run");
  assert.match(screen.getByRole("alert").textContent!,/Copied pipe span ID .*differ from the join destination/);
  assert.equal(calls.length,0);
  enter("Copied pipe span ID","\ufeff");
  await click("Transform run");
  assert.deepEqual(calls.map(c=>c.name),["apply_changes"]);
  assert.deepEqual(calls[0].changes.map(c=>c.arguments),[{target:"span",run:{mode:"copy",pipes:["span"],
    identities:{start:"join",finish:"join\ufeff",span:"\ufeff"},join:{source:"start",target:"join"},
    transform:{kind:"translate",translation:{x:0,y:1,z:0,unit:"ft"}}}}]);
});

it("uses an existing FEFF-only destination without relaxing new ID requirements",async () => {
  const {calls}=trial(undefined,props([node("start",0,0,0),node("finish",4,0,0),pipe("span","start","finish"),
    node("\ufeff",0,1,0),node(blank,0,1,0)]));
  copyDraft();
  choose(joinEnd,"start");
  assert.deepEqual(labels(joinTo),["Choose…","start","finish",blank,JSON.stringify(blank)]);
  choose(joinTo,blank);
  enter("Copied node finish ID","\ufeff");
  enter("Copied pipe span ID","copy");
  await click("Transform run");
  assert.match(screen.getByRole("alert").textContent!,/Copied node finish ID is required/);
  assert.match(screen.getByRole("alert").textContent!,/differ from the join destination/);
  assert.equal(calls.length,0);
  enter("Copied node finish ID","next");
  await click("Transform run");
  assert.deepEqual(calls.map(c=>c.name),["apply_changes"]);
  assert.deepEqual(calls[0].changes.map(c=>c.arguments),[{target:"span",run:{mode:"copy",pipes:["span"],
    identities:{start:"\ufeff",finish:"next",span:"copy"},join:{source:"start",target:"\ufeff"},
    transform:{kind:"translate",translation:{x:0,y:1,z:0,unit:"ft"}}}}]);
});

it("refuses a missing or ambiguous join destination and a source that became interior",()=>{
  const source = [node("a",0,0,0),node("b",4,0,0),pipe("span","a","b")];
  const target = node("destination",0,1,0);
  const copy = (source_ref:string) => ({source_ref,id:source_ref+"2",label:"",provenance:"",joinable:true});
  const draft:GeometryDraft = {...emptyGeometryDraft(),action:"translate",mode:"copy",coordinateSystem:"global",vector:{x:"0",y:"1",z:"0",unit:"ft"},
    pipeRefs:["span"],copyPipes:[copy("span")],copyNodes:[copy("a"),copy("b")],joinSource:"a",joinTarget:target.id};
  assert.deepEqual(geometryPayload([...source,target],draft).join,{source:"a",target:target.id});
  for (const records of [source,[...source,target,target]]) {
    assert.throws(()=>geometryPayload(records,draft),/Choose the existing node to join/);
  }
  draft.pipeRefs.push("another");
  draft.copyPipes.push(copy("another"));
  draft.copyNodes.push(copy("c"));
  assert.throws(()=>geometryPayload([...source,target,node("c",1,0,0),pipe("another","c","a")],draft),
    /Choose the existing node to join/);
});

for (const kind of ["node","pipe"]) it("preserves a new FEFF-only "+kind+" ID and refuses Unicode padding",async () => {
  const {calls}=trial(undefined,props([node("start",0,0,0),node("finish",4,0,0),pipe("span","start","finish")]));
  copyDraft();
  const last="Copied node finish ID", part="Copied pipe span ID";
  const target=kind==="node"?last:part;
  enter("Copied node start ID","A  B");
  enter(kind==="node"?part:last,"new\u0085part");
  for (const value of ["\u0085new","new\u0085"]) {
    enter(target,value);
    await click("Transform run");
    assert.equal(calls.length,0);
    assert.match(screen.getByRole("alert").textContent!,/leading or trailing whitespace/);
  }
  enter(target,"\ufeff");
  await click("Transform run");
  assert.deepEqual(calls.map(c=>c.name),["apply_changes"]);
  const identities={start:"A  B",finish:kind==="node"?"\ufeff":"new\u0085part",span:kind==="pipe"?"\ufeff":"new\u0085part"};
  assert.deepEqual(calls[0].changes.map(c=>c.arguments),[{target:"span",run:{mode:"copy",pipes:["span"],identities,
    transform:{kind:"translate",translation:{x:0,y:1,z:0,unit:"ft"}}}}]);
});

import {assert,it,trial,screen,enter,click,input,fireEvent,props,reconnectModel,row} from "./trial.js";
import {emptyGeometryDraft,buildGeometryBatch,type GeometryDraft} from "./geometryDraft.js";

function fillSplit() {
  enter("Geometry tool","split");
  enter("Source pipe run","pipe:H");
  enter("Split fraction","0.4");
  enter("New node ID","join");
  enter("New pipe ID","tail");
}
it("makes edited clear observable without applying",async () => {
  const {calls} = trial();
  fillSplit();
  await click("Clear geometry draft");
  assert.equal(input("Geometry tool").value,"");
  assert.equal(calls.length,0);
});
it("applies one split directly and enters no unasked label or note",async () => {
  const {calls} = trial();
  fillSplit();
  await click("Split pipe");
  assert.equal(calls.length,1);
  assert.equal(calls[0].name,"apply_changes");
  assert.deepEqual(calls[0].changes.map(change => change.arguments),[
    {target:"pipe:H",split:{fraction:0.4,new_node:"join",new_pipe:"tail"}},
  ]);
});
it("requires every explicit copy identity in the human transform form",async () => {
  const {calls} = trial(undefined,{...props(),selected:{kind:"pipe",id:"pipe:H"}});
  enter("Geometry tool","translate");
  await click("Use selected pipe or bend");
  enter("Transform mode","copy");
  enter("Geometry coordinate system","global");
  for (const [field,value] of [["X","2"],["Y","1"],["Z","0"],["length unit","m"]]) enter("Geometry "+field,value);
  await click("Transform run");
  assert.match(screen.getByRole("alert").textContent!,/required/);
  assert.equal(calls.length,0);
  enter("Copied node node:D ID","start");
  enter("Copied node node:E ID","end");
  enter("Copied pipe pipe:H ID","span");
  await click("Transform run");
  assert.equal(calls[0].name,"apply_changes");
  assert.deepEqual(calls[0].changes[0].arguments,{target:"pipe:H",run:{mode:"copy",pipes:["pipe:H"],
    transform:{kind:"translate",translation:{x:2,y:1,z:0,unit:"m"}},
    identities:{"node:D":"start","node:E":"end","pipe:H":"span"}}});
});
for (const action of ["rotate","mirror"] as const) it(action+" requires an explicit nonzero direction",() => {
  const draft:GeometryDraft = {...emptyGeometryDraft(),action,pipeRefs:["pipe:P"],mode:"in_place",coordinateSystem:"global",
    vector:{x:"0",y:"0",z:"0",unit:"ft"},direction:{x:"0",y:"0",z:"0"},angle:{value:"90",unit:"deg"}};
  assert.throws(() => buildGeometryBatch(reconnectModel(),draft),/nonzero/);
  draft.direction.x = "1";
  assert.equal(buildGeometryBatch(reconnectModel(),draft)[0].operation,"transform_pipe_run");
});
it("reconnect previews a selected node and optional orphan removal together, then commits the identical change",async () => {
  const data = props(reconnectModel().filter(row => row.kind !== "support"));
  const {calls} = trial(undefined,{...data,selected:{kind:"node",id:"node:C"}});
  enter("Geometry tool","reconnect");
  enter("Source pipe run","pipe:P");
  enter("Reconnect end","from");
  await click("Use selected node");
  assert.equal(input("Target node").value,"node:C");
  fireEvent.click(screen.getByRole("button",{name:"Also delete node node:A"}));
  await click("Reconnect pipe");
  assert.deepEqual(calls.map(call => call.name),["check_changes"]);
  assert.deepEqual(calls[0].changes.map(item => item.operation),["reconnect_pipe_run","delete_node"]);
  await click("Commit Reconnect pipe");
  assert.deepEqual(calls.map(call => call.name),["check_changes","apply_changes"]);
  assert.equal(calls[1].args,calls[0].args);
});
it("changing the draft invalidates a clean preview and a newer revision cannot commit it",async () => {
  const {calls,state} = trial(undefined,props(reconnectModel()));
  enter("Geometry tool","reconnect");
  enter("Source pipe run","pipe:P");
  enter("Reconnect end","to");
  enter("Target node","node:C");
  await click("Reconnect pipe");
  enter("Target node","node:D");
  assert.equal(screen.queryByRole("button",{name:"Commit Reconnect pipe"}),null);
  await click("Reconnect pipe");
  state.revision++;
  await click("Commit Reconnect pipe");
  assert.deepEqual(calls.map(call => call.name),["check_changes","check_changes"]);
});
const bent = () => [...reconnectModel(),row("bend","elbow",{from_node:"node:B",to_node:"node:C"}),row("valve","valve",{from_node:"node:C",to_node:"node:D"})];
const offered = (label:string) => [...(screen.getByLabelText(label) as HTMLSelectElement).options].map(option => option.value).filter(Boolean);
it("turns a line together with its bend in one change",async () => {
  const {calls} = trial(undefined,{...props(bent()),selected:{kind:"bend",id:"elbow"}});
  enter("Geometry tool","rotate");
  assert.deepEqual(offered("Add source pipe or bend"),["pipe:P","pipe:Q","elbow"]);
  await click("Use selected pipe or bend");
  enter("Add source pipe or bend","pipe:P");
  enter("Transform mode","in_place");
  enter("Geometry coordinate system","global");
  for (const [field,value] of [["X","0"],["Y","0"],["Z","0"],["length unit","m"]]) enter("Geometry "+field,value);
  for (const [axis,value] of [["X","0"],["Y","0"],["Z","1"]]) enter("Direction "+axis,value);
  enter("Rotation angle","90");
  enter("Rotation angle unit","deg");
  await click("Transform run");
  assert.equal(calls[0].changes.length,1);
  assert.equal(calls[0].changes[0].operation,"transform_pipe_run");
  assert.deepEqual(calls[0].changes[0].arguments,{target:"elbow",
    run:{mode:"in_place",pipes:["elbow","pipe:P"],transform:{kind:"rotate",origin:{x:0,y:0,z:0,unit:"m"},
      axis:{x:0,y:0,z:1},angle:{value:90,unit:"deg"}}}});
});
it("says that a copy cannot include a bend and offers no bend to split or reconnect",async () => {
  const {calls} = trial(undefined,{...props(bent()),selected:{kind:"bend",id:"elbow"}});
  enter("Geometry tool","translate");
  await click("Use selected pipe or bend");
  enter("Transform mode","copy");
  assert.match(document.querySelector("#geometry-draft-reason")!.textContent!,/A copy cannot include a bend yet. Remove elbow from the run./);
  assert.deepEqual(offered("Add source pipe"),["pipe:P","pipe:Q"]);
  assert.equal(screen.queryByLabelText("Copied entity identities"),null);
  await click("Transform run");
  assert.equal(calls.length,0);
  await click("Remove elbow from run");
  enter("Add source pipe","pipe:P");
  assert.ok(screen.getByLabelText("Copied pipe pipe:P ID"));
  for (const action of ["split","reconnect"]) {
    enter("Geometry tool",action);
    assert.deepEqual(offered("Source pipe run"),["pipe:P","pipe:Q"]);
    assert.equal((screen.getByRole("button",{name:"Use selected pipe"}) as HTMLButtonElement).disabled,true);
  }
});

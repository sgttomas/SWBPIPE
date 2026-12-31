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
  await click("Use selected pipe or component");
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
  assert.deepEqual(offered("Add source pipe or component"),["pipe:P","pipe:Q","elbow","valve"]);
  await click("Use selected pipe or component");
  enter("Add source pipe or component","pipe:P");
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
it("copies a bend and valve together but only offers pipes to split or reconnect",async () => {
  const {calls} = trial(undefined,{...props(bent()),selected:{kind:"bend",id:"elbow"}});
  enter("Geometry tool","translate");
  await click("Use selected pipe or component");
  enter("Transform mode","copy");
  assert.deepEqual(offered("Add source pipe or component"),["pipe:P","pipe:Q","valve"]);
  enter("Add source pipe or component","valve");
  enter("Geometry coordinate system","global");
  for (const [field,value] of [["X","2"],["Y","1"],["Z","0"],["length unit","m"]]) enter("Geometry "+field,value);
  await click("Transform run");
  assert.equal(calls.length,0);
  enter("Copied bend elbow ID","new bend");
  enter("Copied valve valve ID","new valve");
  enter("Copied valve valve label","Isolation");
  for (const id of ["B","C","D"]) enter("Copied node node:"+id+" ID",id+"2");
  await click("Transform run");
  assert.deepEqual(calls[0].changes,[
    {id:"entry-0",operation:"transform_pipe_run",arguments:{target:"elbow",run:{mode:"copy",pipes:["elbow","valve"],
      transform:{kind:"translate",translation:{x:2,y:1,z:0,unit:"m"}},
      identities:{"node:B":"B2","node:C":"C2","node:D":"D2",elbow:"new bend",valve:"new valve"}}}},
    {id:"entry-1",operation:"set_field",arguments:{target:"new valve",record:"valve",values:{name:"Isolation"}}}
  ]);
  for (const action of ["split","reconnect"]) {
    enter("Geometry tool",action);
    assert.deepEqual(offered("Source pipe run"),["pipe:P","pipe:Q"]);
    assert.equal((screen.getByRole("button",{name:"Use selected pipe"}) as HTMLButtonElement).disabled,true);
  }
});

it("joins only the named copy end and leaves the existing node label alone",async () => {
  const {calls}=trial(undefined,{...props(bent()),selected:{kind:"valve",id:"valve"}});
  enter("Geometry tool","translate");
  await click("Use selected pipe or component");
  enter("Transform mode","copy");
  enter("Geometry coordinate system","global");
  for (const [field,value] of [["X","5"],["Y","-5"],["Z","0"],["length unit","ft"]]) enter("Geometry "+field,value);
  enter("Copied node node:C label","For a new node only");
  enter("Join copied end (optional)","node:C");
  enter("Join to existing node","node:D");
  assert.equal(screen.queryByLabelText("Copied node node:C ID"),null);
  enter("Copied node node:D ID","D2");
  enter("Copied valve valve ID","V2");
  await click("Transform run");
  assert.equal(calls[0].changes.length,1);
  assert.deepEqual(calls[0].changes[0].arguments.run,{
    mode:"copy",pipes:["valve"],transform:{kind:"translate",translation:{x:5,y:-5,z:0,unit:"ft"}},
    identities:{valve:"V2","node:C":"node:D","node:D":"D2"},join:{source:"node:C",target:"node:D"}
  });
});

it("takes branch, bend, replacement and end-only connections once in a copy",async () => {
  const records=[...reconnectModel(),row("branch","T",{from_node:"node:A",to_node:"node:B",run_node:"node:C",branch_node:"node:D"}),
    row("cap","cap",{closed_end:"port"}),row("end","port",{node:"node:C"}),
    row("expansion_joint","joint",{replaces_span:"pipe:P"}),
    row("bend","bend",{from_node:"node:A",to_node:"node:B",centre:"node:C",tangent:"node:D"})];
  trial(undefined,props(records));
  enter("Geometry tool","mirror");
  enter("Transform mode","copy");
  for (const [member,nodes] of [["cap",["C"]],["joint",["A","B"]],["T",["A","B","C","D"]],["bend",["A","B","C","D"]]] as const) {
    enter("Add source pipe or component",member);
    const inputs=screen.getAllByLabelText(/^Copied node .* ID$/);
    assert.deepEqual(inputs.map(i=>i.getAttribute("aria-label")),nodes.map(id=>"Copied node node:"+id+" ID"));
    await click("Remove "+member+" from run");
  }
});

it("offers a named extra pipe or bend connection but no interior node or bend marker for a join",async () => {
  const records=[...reconnectModel(),row("end","extra",{element:"pipe:P",node:"node:D"}),
    row("bend","sweep",{from_node:"node:B",to_node:"node:C",centre:"centre",tangent:"tangent",ends:["port"]}),
    row("node","centre"),row("node","tangent"),row("node","other"),row("end","port",{node:"other"})];
  trial(undefined,props(records));
  enter("Geometry tool","mirror");
  enter("Transform mode","copy");
  for (const id of ["pipe:P","sweep"]) enter("Add source pipe or component",id);
  assert.deepEqual(offered("Join copied end (optional)"),["node:A","node:C","node:D","other"]);
  for(const id of ["node:B","centre","tangent"]) assert.ok(input("Copied node "+id+" ID"));
});

it("takes region connections only for unplaced components and counts each outer node once",async () => {
  const records=[...reconnectModel(),row("valve","body",{from_node:"node:B",to_node:"node:C"}),
    row("end","inlet",{node:"node:A"}),row("end","outlet",{node:"node:C"}),row("end","external",{node:"node:D"}),
    row("pressure_region","zone",{members:["pipe:P","body"],terminals:["inlet","outlet","external"]}),
    row("unclassified","part"),row("pressure_region","other",{members:["part"],terminals:["external"]})];
  trial(undefined,props(records));
  enter("Geometry tool","rotate");
  enter("Transform mode","copy");
  for (const id of ["pipe:P","body"]) enter("Add source pipe or component",id);
  assert.deepEqual(offered("Join copied end (optional)"),["node:A","node:C"]);
  assert.equal(screen.queryByLabelText("Copied node node:D ID"),null);
  enter("Add source pipe or component","part");
  assert.deepEqual(offered("Join copied end (optional)"),["node:A","node:C","node:D"]);
});

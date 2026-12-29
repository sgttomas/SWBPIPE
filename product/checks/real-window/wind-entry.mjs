import assert from "node:assert/strict";
import { createHash } from "node:crypto";

const person = {author:"person", origin:{kind:"entered"}, pending:false};
const entered = value => ({entered:{value, source:person}});
const q = (value, unit="1") => ({value, unit});
const record = (document, id) => document.records.find(row => row.id === id);

function authored(kind, id, values) {
  const fields = Object.fromEntries(Object.entries(values).map(([key,value]) => [key,entered(value)]));
  return {kind,id,fields,source:person};
}

function wind(id, pressure, shape, [x,y,z], exposure) {
  return authored("wind_load",id,{...pressure,shape_factor:q(shape),axes:"model",
    direction_x:q(x),direction_y:q(y),direction_z:q(z),...exposure});
}

// Why: The fixture uses only nonnumeric ASCII keys. IF-02 hashes the canonical document.
function stateOf(document) {
  const text = JSON.stringify(document, (_, value) =>
    value && typeof value === "object" && !Array.isArray(value)
      ? Object.fromEntries(Object.keys(value).sort().map(key => [key, value[key]]))
      : value);
  return createHash("sha256").update(text).digest("hex");
}

function check(reads, profile) {
  let index = 0, revision = 2;
  let document = reads[0].model.document;
  const steps = [...reads[0].history.steps];
  assert.equal(steps.length, profile ? 0 : 1);
  function expect(id) {
    const reading = reads[index++];
    assert.equal(reading?.id,id);
    const {model, history} = reading;
    assert.equal(model.revision,revision,id+" revision");
    assert.deepEqual(model.document,document,id+" document");
    assert.equal(model.state,stateOf(document),id+" state");
    assert.equal(history.model,revision,id+" history revision");
    assert.deepEqual(history.steps,steps,id+" history");
  }
  function edit(id, owner, additions) {
    const prior = document;
    const next = structuredClone(prior);
    record(next,owner).fields.loads.entered.value.push(additions.at(-1).id);
    next.records.push(...additions);
    const changes = additions.map((row,i)=>({id:"entry-"+i,target:row.id,
      operation:row.kind==="wind_span" ? "create_wind_span" : "create_primitive_load"}));
    const edit = {step:steps.length+1,applied:true,author:"person",request:"window",scope:null,
      documents:{model:true,pack:false},changes};
    steps.push(edit);
    for (const suffix of ["","-undo","-redo"]) {
      edit.applied = suffix!=="-undo";
      document = edit.applied ? next : prior;
      revision++;
      expect(id+suffix);
    }
  }
  expect("before");
  if (profile) {
    assert.deepEqual(record(document,"hot").fields.loads,entered(["dead","wind"]));
    assert.deepEqual(record(document,"altitude").fields.datum_elevation,entered(q(5,"ft")));
    for (const [id,height,pressure] of [["base-wind",5,100],["top-wind",40,150]]) {
      const level = record(document,id);
      assert.equal(level.kind,"wind_level");
      assert.deepEqual(level.fields.profile,entered("altitude"));
      assert.deepEqual(level.fields.elevation,entered(q(height,"ft")));
      assert.deepEqual(level.fields.pressure,entered(q(pressure,"Pa")));
    }
    edit("profile","hot",[wind("from-levels",{profile:"altitude"},1.15,[0,1,0],{elements:["leg"]})]);
    edit("flat","hot",[wind("flat",{uniform_pressure:q(0.18,"psi")},1.27,[-1,0,0],{elements:["leg"]})]);
  } else {
    assert.deepEqual(record(document,"standby").fields.loads,entered(["base"]));
    assert.deepEqual(record(document,"spare").fields.loads,entered(["tip"]));
    expect("refused");
    edit("gust","spare",[
      authored("wind_span","portion",{element:"outlet",start_fraction:q(0.2),end_fraction:q(0.75)}),
      wind("gust",{uniform_pressure:q(0.95,"kPa")},1.3,[0,-1,0],{elements:["inlet"],spans:["portion"]})
    ]);
  }
  assert.equal(index,reads.length);
}

function scenario(results, name, profile) {
  const file = "steps/DEL-10-05/"+name+".json";
  const launches = results.launches.filter(launch => launch.file === file);
  assert.equal(launches.length, 1);
  const [{actions, failures}] = launches;
  assert.deepEqual(failures, []);
  const steps = results.steps.filter(step => step.file === file);
  assert.deepEqual(steps.map(step => step.id), actions.map(action => action.id));
  assert.ok(steps.every(step => step.status === "passed" && step.falsified === "failed"));
  const reads = [];
  for (const [i, action] of actions.entries()) {
    if (action.tool?.name !== "read_model") continue;
    const id = action.id.replace(/-model$/, "");
    const history = actions[i+1];
    assert.equal(action.id,id+"-model");
    assert.equal(history?.id,id+"-history");
    assert.equal(history.tool?.name,"read_history");
    reads.push({id,model:action.tool.result,history:history.tool.result});
  }
  assert.equal(reads.length,profile ? 7 : 5);
  check(reads,profile);

  function reject(id,field,alter) {
    const trial = structuredClone(reads.find(read=>read.id===id));
    alter(trial.model.document,trial);
    assert.throws(()=>check(reads.map(read=>read.id===id ? trial : read),profile),
      error=>error instanceof assert.AssertionError && error.message.includes(id+" "+field),id);
  }
  if (profile) {
    reject("profile","document",doc=>{record(doc,"from-levels").fields.uniform_pressure=entered(q(8.8,"psi"));});
    reject("profile","document",doc=>{record(doc,"top-wind").fields.pressure=entered(q(100,"Pa"));});
    reject("profile","document",doc=>{record(doc,"wind").fields.profile.entered.source.pending=true;});
    reject("profile-undo","state",(_,read)=>{read.model.state=reads[1].model.state;});
    reject("profile-redo","document",doc=>{record(doc,"from-levels").fields.profile=entered("base-wind");});
    reject("flat","document",doc=>{record(doc,"flat").fields.profile=entered("altitude");});
    reject("flat-undo","document",doc=>{record(doc,"hot").fields.loads.entered.value.reverse();});
    reject("flat-redo","document",doc=>{record(doc,"flat").fields.uniform_pressure.entered.value.unit="kPa";});
  } else {
    reject("refused","document",doc=>{doc.records.push(record(reads[2].model.document,"portion"));});
    reject("refused","history",(_,read)=>{read.history.steps.push({});});
    reject("gust","document",doc=>{record(doc,"portion").fields.start_fraction=entered(q(0));});
    reject("gust","document",doc=>{record(doc,"gust").fields.direction_y=entered(q(1));});
    reject("gust","document",doc=>{record(doc,"standby").fields.loads.entered.value.push("gust");});
    reject("gust","history",(_,read)=>{read.history.steps.at(-1).changes.shift();});
    reject("gust-undo","document",doc=>{record(doc,"spare").fields.notes=entered("leftover");});
    reject("gust-redo","state",(_,read)=>{read.model.state=reads[0].model.state;});
  }
  return reads.length;
}

export function verifyWindWindow(results) {
  assert.equal(results.window,"product");
  return scenario(results,"wind-entry",false) + scenario(results,"wind-profile-reference",true);
}

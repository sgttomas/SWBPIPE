import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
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

const profile = "wind-profile-reference";
const uniform = "wind-entry";
const members = "wind-members";
const read = name => JSON.parse(readFileSync(new URL(name,import.meta.url)));
const plans = new Map([uniform,profile,members].map(name=>[name,read("./steps/DEL-10-05/"+name+".json")]));

// Why: The fixture supplies the project and every starting field independently of the native observations.
function opening(name) {
  if (name===profile) {
    const file=plans.get(name).steps.find(step=>step.id==="open-choices").choose.fixture;
    assert.equal(file,"entry-choices.json");
    return {document:read("../../app/tests/fixtures/"+file),steps:[]};
  }
  const document={schema_version:"1.0.0",project:authored("project","project",{}),records:[]};
  const kinds={create_material:"material",create_section:"section",create_node:"node",connect_pipe_run:"pipe",
    create_support:"support",create_load_case:"case",create_primitive_load:"point_load",create_wind_span:"wind_span"};
  const changes=plans.get(name).setup.map(({id,operation,arguments:args})=>{
    const {target,position,values}=args;
    if (operation==="set_model_setting") {
      assert.equal(target,document.project.id);
      Object.assign(document.project.fields,authored("project",target,values).fields);
    } else {
      const kind=operation==="insert_component_symbol" ? args.record : kinds[operation];
      assert.ok(kind,operation);
      assert.equal(position,document.records.length);
      document.records.push(authored(kind,target,structuredClone(values)));
      if (args.case) record(document,args.case).fields.loads.entered.value.push(target);
    }
    return {id,operation,target};
  });
  return {document,steps:[{step:1,applied:true,author:"person",request:"fixture",scope:null,
    documents:{model:true,pack:false},changes}]};
}

export function checkWindOpening(name,reading,solve) {
  const {document,steps}=opening(name);
  assert.deepEqual(document.project.fields.up,name===profile ? undefined : entered(name===members ? "-Y" : "+Z"));
  assert.deepEqual(reading.model.document,document,name+" opening document");
  assert.equal(reading.model.state,stateOf(document),name+" opening state");
  assert.equal(reading.model.revision,2);
  assert.deepEqual(reading.history,{model:2,pack:1,steps},name+" opening history");
  if (name===uniform) {
    assert.ok(solve?.job, "initial wind-free solve");
    const {native,job}=solve;
    assert.equal(solve.outcome,"Completed");
    assert.equal(native.modelState,reading.model.state);
    assert.equal(native.id,job);
    assert.equal(native.revision,2);
    assert.equal(native.solved,2);
    assert.equal(native.available,true);
    assert.equal(native.current,true);
    assert.equal(native.phase,"completed");
    assert.deepEqual(native.status,{current:true,id:job,phase:"completed",revision:2});
  } else assert.equal(solve,undefined);
  return {document,steps};
}

function check(reads, name, solve, mark) {
  let index = 0, revision = 2;
  let {document,steps}=checkWindOpening(name,reads[0],solve);
  function expect(id) {
    const reading = reads[index++];
    assert.equal(reading?.id,id);
    const {model, history} = reading;
    assert.equal(model.revision,revision,id+" revision");
    assert.deepEqual(model.document,document,id+" document");
    assert.equal(model.state,stateOf(document),id+" state");
    assert.deepEqual(history,{model:revision,pack:1,steps},id+" history");
  }
  function cycle(id,next,changes) {
    const prior = document;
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
  function edit(id, owner, additions) {
    const next = structuredClone(document);
    record(next,owner).fields.loads.entered.value.push(additions.at(-1).id);
    next.records.push(...additions);
    cycle(id,next,additions.map((row,i)=>({id:"entry-"+i,target:row.id,
      operation:row.kind==="wind_span" ? "create_wind_span" : "create_primitive_load"})));
  }
  function switchSource(id,remove,field,value) {
    const next = structuredClone(document);
    const fields = record(next,"flat").fields;
    delete fields[remove];
    fields[field]=entered(value);
    cycle(id,next,[{id:"entry-0",target:"flat",operation:"update_load"}]);
  }
  expect("before");
  if (name===profile) {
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
    // Why: Only the replaced pressure loses its mark. The shape factor stays pending throughout.
    const source={author:"assistant",origin:{kind:"entered_by_assistant"},pending:true};
    const fields=record(document,"flat").fields;
    fields.uniform_pressure={entered:{value:q(0.24,"psi"),source}};
    fields.shape_factor={entered:{value:q(1.33),source}};
    assert.equal(mark?.name,"update_load");
    steps.push({step:3,applied:true,author:"assistant",request:"wind-mark-flat",
      scope:{session:"window",sequence:mark.key.sequence},documents:{model:true,pack:false},
      changes:[{id:"mark-flat",operation:"update_load",target:"flat"}]});
    revision++;
    expect("marked");
    expect("stale");
    expect("cancelled");
    switchSource("link","uniform_pressure","profile","altitude");
    expect("invalid");
    switchSource("replace","profile","uniform_pressure",q(-0.375,"kPa"));
  } else if (name===members) {
    edit("crosswind","spare",[
      authored("wind_span","arc",{element:"elbow1",start_fraction:q(0.2),end_fraction:q(0.75)}),
      wind("crosswind",{uniform_pressure:q(0.95,"kPa")},1.3,[0,-1,0],{elements:["elbow0"],spans:["arc"]})
    ]);
  } else {
    assert.deepEqual(record(document,"standby").fields.loads,entered(["base"]));
    assert.deepEqual(record(document,"spare").fields.loads,entered(["tip"]));
    expect("refused");
    edit("gust","spare",[
      authored("wind_span","portion",{element:"outlet",start_fraction:q(0.2),end_fraction:q(0.75)}),
      wind("gust",{uniform_pressure:q(0.95,"kPa")},1.3,[0,-1,0],{elements:["inlet"],spans:["portion"]})
    ]);
    expect("blocked");
  }
  assert.equal(index,reads.length);
}

export function checkWindSteps(name,steps) {
  const plan=plans.get(name);
  assert.deepEqual(steps.map(s=>s.id),plan.steps.map(s=>s.id),name+" steps");
  for (const [i,expected] of plan.steps.entries()) {
    const {observed,status,falsified,requirements,items}=steps[i];
    assert.equal(status,"passed",expected.id);
    assert.equal(falsified,"failed",expected.id);
    assert.deepEqual(requirements,expected.requirements,expected.id);
    assert.deepEqual(items,expected.items,expected.id);
    assert.deepEqual(observed,[{label:expected.read,value:expected.expect,expected:expected.expect,
      falsified:"failed"}],expected.id+" reading");
  }
}

function scenario(results, name) {
  const file = "steps/DEL-10-05/"+name+".json";
  const launches = results.launches.filter(launch => launch.file === file);
  assert.equal(launches.length, 1, name+" launch");
  const [{actions, failures}] = launches;
  assert.deepEqual(failures, []);
  const steps = results.steps.filter(step => step.file === file);
  assert.deepEqual(steps.map(step => step.id), actions.map(action => action.id));
  checkWindSteps(name,steps);
  const jobs=actions.filter(a=>a.solve);
  assert.deepEqual(jobs.map(a=>a.id),name===uniform ? ["initial-solve"] : [],name+" solve");
  const solve=jobs[0]?.solve;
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
  const mark=actions.find(action=>action.id==="mark-flat")?.tool;
  assert.equal(reads.length,name===profile ? 17 : name===members ? 4 : 6);
  check(reads,name,solve,mark);

  function reject(id,field,alter) {
    const trial = structuredClone(reads.find(read=>read.id===id));
    alter(trial.model.document,trial);
    assert.throws(()=>check(reads.map(read=>read.id===id ? trial : read),name,solve,mark),
      error=>error instanceof assert.AssertionError && error.message.includes(id+" "+field),id);
  }
  if (name===profile) {
    reject("profile","document",doc=>{record(doc,"from-levels").fields.uniform_pressure=entered(q(8.8,"psi"));});
    reject("profile","document",doc=>{record(doc,"top-wind").fields.pressure=entered(q(100,"Pa"));});
    reject("profile","document",doc=>{record(doc,"wind").fields.profile.entered.source.pending=true;});
    reject("profile-undo","state",(_,read)=>{read.model.state=reads[1].model.state;});
    reject("profile-redo","document",doc=>{record(doc,"from-levels").fields.profile=entered("base-wind");});
    reject("flat","document",doc=>{record(doc,"flat").fields.profile=entered("altitude");});
    reject("flat-undo","document",doc=>{record(doc,"hot").fields.loads.entered.value.reverse();});
    reject("flat-redo","document",doc=>{record(doc,"flat").fields.uniform_pressure.entered.value.unit="kPa";});
    reject("stale","history",(_,r)=>{r.history.steps.push({});});
    reject("cancelled","document",doc=>{delete record(doc,"flat").fields.uniform_pressure;});
    reject("link","document",doc=>{record(doc,"flat").fields.uniform_pressure=entered(q(0.24,"psi"));});
    reject("link","document",doc=>{record(doc,"wind").fields.profile.entered.source.pending=true;});
    reject("link-undo","document",doc=>{record(doc,"flat").fields.uniform_pressure.entered.source.pending=false;});
    reject("link-redo","history",(_,r)=>{r.history.steps.at(-1).changes[0].target="wind";});
    reject("invalid","document",doc=>{record(doc,"flat").fields.elements=entered([]);});
    reject("replace","document",doc=>{record(doc,"flat").fields.uniform_pressure.entered.value.value=0.375;});
    reject("replace-undo","document",doc=>{record(doc,"top-wind").fields.pressure=entered(q(151,"Pa"));});
    reject("replace-redo","document",doc=>{record(doc,"flat").fields.shape_factor.entered.source.pending=false;});
  } else if (name===members) {
    reject("crosswind","document",doc=>{record(doc,"arc").fields.element=entered("inlet");});
    reject("crosswind","document",doc=>{record(doc,"crosswind").fields.elements=entered(["inlet"]);});
    reject("crosswind-undo","document",doc=>{doc.project.fields.up=entered("+Y");});
    reject("crosswind-redo","history",(_,r)=>{r.history.steps.at(-1).changes.shift();});
  } else {
    reject("blocked","history",(_,r)=>{r.history.steps.push({});});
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
  return scenario(results,uniform) + scenario(results,profile) + scenario(results,members);
}

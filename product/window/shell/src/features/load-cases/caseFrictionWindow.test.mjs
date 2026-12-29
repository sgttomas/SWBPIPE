import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";

const person={author:"person",origin:{kind:"entered"},pending:false};
const assistant={author:"assistant",origin:{kind:"entered_by_assistant"},pending:true};
const entered=(value,source=person)=>({entered:{value,source}});
const record=(document,id)=>document.records.find(row=>row.id===id);

function newCase(id,value,source=person) {
  return {id,kind:"case",source,fields:{loads:entered([],source),pressure_regions:entered([],source),
    friction_active:entered(value,source)}};
}

function choice(id,support,value) {
  return {kind:"support_choice",id:id+"-"+support,source:person,fields:{
    case:entered(id),support:entered(support),behaviour:value ? entered(value) : {offered:"as_designed"}
  }};
}

function check(models) {
  const queue=[...models];
  function next(id) {
    const action=queue.shift();
    assert.equal(action?.id,id);
    return action.tool.result;
  }
  let prior=next("before");
  assert.equal(prior.revision,2);
  assert.deepEqual(prior.document.records.filter(row=>row.kind==="case").map(row=>row.id),["waiting"]);
  assert.equal(record(prior.document,"waiting").fields.friction_active,undefined);
  const supports=prior.document.records.filter(row=>row.fields.family?.entered?.value==="friction");
  assert.deepEqual(supports.map(row=>row.id),["slide1","slide2"]);
  function expect(id,revision,document,state) {
    const model=next(id);
    assert.equal(model.revision,revision,id);
    assert.deepEqual(model.document,document,id);
    assert.match(model.state,/^[a-f0-9]{64}$/,id);
    if (state!==undefined) assert.equal(model.state,state,id);
    return model;
  }
  function unchanged(id) {
    expect(id,prior.revision,prior.document,prior.state);
  }
  function edit(tag,change) {
    const after=structuredClone(prior.document);
    change(after);
    const committed=expect(tag+"-commit-model",prior.revision+1,after);
    assert.notEqual(committed.state,prior.state,tag);
    expect(tag+"-undo-model",prior.revision+2,prior.document,prior.state);
    prior=expect(tag+"-redo-model",prior.revision+3,after,committed.state);
  }
  const pending=structuredClone(prior.document);
  pending.records.push(newCase("pending",false,assistant));
  prior=expect("assistant",3,pending);
  unchanged("test-preview");
  edit("test",doc=>doc.records.push(newCase("test",true)));
  unchanged("after-stale");
  unchanged("run-preview");
  edit("run",doc=>doc.records.push(newCase("run",false)));
  edit("mark",doc=>{record(doc,"test").fields.hydrostatic=entered(true);});
  edit("test-hanger",doc=>doc.records.push(choice("test","hanger")));
  edit("run-spring1",doc=>doc.records.push(choice("run","spring1")));
  unchanged("test-group-preview");
  edit("test-group",doc=>doc.records.push(choice("test","spring1","locked"),choice("test","spring2","as_designed"),
    choice("test","variable","left_out")));
  unchanged("run-group-preview");
  edit("run-group",doc=>doc.records.push(choice("run","spring2","as_designed"),choice("run","variable","locked"),
    choice("run","hanger","left_out")));
  unchanged("override-preview");
  edit("override",doc=>doc.records.push({kind:"support_choice",id:"exception",source:person,fields:{
    case:entered("test"),support:entered("slide2"),friction_override:entered(false)
  }}));
  unchanged("accept-preview");
  const proposal=prior.state+":test-hanger.behaviour";
  edit("accept",doc=>{
    record(doc,"test-hanger").fields.behaviour.entered=entered("as_designed",{...person,origin:{kind:"proposed",proposal}}).entered;
  });
  unchanged("end");
  edit("metadata",doc=>{
    const fields=record(doc,"exception").fields;
    fields.notes=entered("Retain this note",assistant);
    fields.behaviour=entered("locked",assistant);
  });
  unchanged("draft-preview");
  edit("pending-edit",doc=>{record(doc,"exception").fields.friction_override=entered(true,assistant);});
  unchanged("late-model");
  unchanged("retain-preview");
  edit("retain",doc=>{record(doc,"test").fields.friction_active=entered(false);});
  unchanged("mixed-preview");
  edit("mixed",doc=>{
    record(doc,"test").fields.friction_active=entered(true);
    delete record(doc,"exception").fields.friction_override;
  });
  unchanged("reuse-preview");
  edit("reuse",doc=>{record(doc,"exception").fields.friction_override=entered(false);});
  unchanged("final-model");
  assert.equal(queue.length,0);
}

export function verifyCaseFrictionWindow(result) {
  const file="steps/DEL-10-05/case-friction.json";
  assert.equal(result.window,"product");
  const launches=result.launches.filter(launch=>launch.file===file);
  assert.equal(launches.length,1);
  const [{actions,failures}]=launches;
  assert.deepEqual(failures,[]);
  const steps=result.steps.filter(step=>step.file===file);
  assert.deepEqual(steps.map(row=>row.id),actions.map(row=>row.id));
  assert.ok(steps.every(row=>row.status==="passed" && row.falsified==="failed"));
  const models=actions.filter(action=>action.tool?.name==="read_model");
  check(models);
  function reject(id,change) {
    const trial=models.map(row=>row.id===id ? structuredClone(row) : row);
    const model=trial.find(row=>row.id===id).tool.result;
    change(model.document,model);
    assert.throws(()=>check(trial),error=>error instanceof assert.AssertionError && error.message.includes(id),id);
  }
  reject("assistant",doc=>{record(doc,"pending").fields.friction_active.entered.source.pending=false;});
  reject("test-preview",doc=>{record(doc,"waiting").fields.friction_active=entered(true);});
  reject("after-stale",doc=>{doc.records.push(newCase("stale",false));});
  reject("run-commit-model",doc=>{delete record(doc,"run").fields.friction_active;});
  reject("mark-redo-model",doc=>{record(doc,"test").fields.friction_active=entered(false);});
  reject("test-group-preview",doc=>{record(doc,"test-hanger").fields.behaviour.entered=null;});
  reject("test-group-commit-model",doc=>{record(doc,"test-spring2").fields.behaviour.offered="as_designed";});
  reject("test-group-undo-model",doc=>{doc.records.push(choice("test","spring1","locked"));});
  reject("run-group-redo-model",doc=>{record(doc,"test-variable").fields.behaviour=entered("locked");});
  reject("accept-commit-model",doc=>{record(doc,"run-spring1").fields.behaviour=entered("as_designed");});
  reject("end",doc=>{record(doc,"test-hanger").fields.behaviour.entered.source.origin={kind:"entered"};});
  reject("override-commit-model",doc=>{record(doc,"exception").fields.support=entered("slide1");});
  reject("late-model",doc=>{record(doc,"test").fields.friction_active=entered(false);});
  reject("retain-redo-model",doc=>{record(doc,"exception").fields.friction_override.entered.source.pending=false;});
  reject("mixed-commit-model",doc=>{record(doc,"exception").fields.friction_override=entered(true);});
  reject("mixed-commit-model",doc=>{delete record(doc,"exception").fields.notes;});
  reject("mixed-undo-model",doc=>{record(doc,"exception").fields.behaviour=entered("locked");});
  reject("reuse-commit-model",doc=>{record(doc,"run").fields.friction_active=entered(true);});
  return models.length;
}

if (import.meta.main && process.argv[2]==="--verified") {
  assert.equal(verifyCaseFrictionWindow(JSON.parse(readFileSync(0,"utf8"))),58);
  console.log("58 complete case and support model readings verified");
} else if (import.meta.main) {
  test("an unanswered hanger, a direct answer and an assistant case have distinct sources",()=>{
    assert.deepEqual(choice("test","hanger").fields.behaviour,{offered:"as_designed"});
    assert.deepEqual(choice("run","spring2","as_designed").fields.behaviour,{entered:{value:"as_designed",source:person}});
    assert.deepEqual(newCase("pending",false,assistant).fields.friction_active,{entered:{value:false,source:assistant}});
    assert.throws(()=>verifyCaseFrictionWindow({window:"product",launches:[]}),assert.AssertionError);
  });
}

import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";

const person={author:"person",origin:{kind:"entered"},pending:false};
const entry=value=>({entered:{value,source:person}});
const q=(value,unit)=>({value,unit});
const record=(document,id)=>document.records.find(row=>row.id===id);
const own={pressure:q(1.75,"MPa"),contents_name:"Glycol",contents_density:q(0.038,"lb/in^3"),temperature:q(77,"degF")};
const other={pressure:q(180.5,"psi"),contents_name:"Blend",contents_density:q(1087,"kg/m^3"),temperature:q(19,"degC")};
const operating=[
  ["hot-outlet","hot","outlet",q(257,"degF"),q(150,"psi"),"Oil",q(0.031,"lb/in^3")],
  ["cold-inlet","cold","inlet",q(17,"degC"),q(611,"kPa"),"Salt",q(1120,"kg/m^3")],
  ["cold-outlet","cold","outlet",q(14,"degC"),q(620,"kPa"),"Brine",q(1045,"kg/m^3")]
];

function baseline(document,reuse) {
  const ids=kind=>document.records.filter(row=>row.kind===kind).map(row=>row.id);
  assert.deepEqual(ids("case"),["standby","spare"]);
  assert.equal(record(document,"spare").fields.hydrostatic,undefined);
  assert.deepEqual(ids("condition"),reuse ? ["hot","cold"] : []);
  assert.deepEqual(ids("operating_values"),reuse ? operating.map(row=>row[0]) : []);
  assert.deepEqual(ids("test_values"),reuse ? ["sibling"] : []);
  for (const id of ids("support_choice")) {
    const fields=record(document,id).fields;
    if (fields.case.entered.value==="spare") assert.equal(fields.behaviour.entered,undefined);
  }
  if (!reuse) return;
  for (const [id,condition,element,temperature,pressure,contents_name,contents_density] of operating) {
    const fields=record(document,id).fields;
    for (const [key,value] of Object.entries({condition,element,temperature,pressure,contents_name,contents_density})) {
      assert.deepEqual(fields[key],entry(value),id+" "+key);
    }
  }
  assert.deepEqual(record(document,"sibling").fields.case,entry("standby"));
  assert.deepEqual(record(document,"sibling").fields.pressure,entry(q(91,"psi")));
}

function compare(models,reuse) {
  const queue=[...models];
  function take(id) {
    const action=queue.shift();
    assert.equal(action?.id,id);
    return action.tool.result;
  }
  let previous=take("before");
  baseline(previous.document,reuse);
  assert.equal(previous.revision,2);
  function check(id,revision,document,state) {
    const model=take(id);
    assert.equal(model.revision,revision,id);
    assert.deepEqual(model.document,document,id);
    assert.match(model.state,/^[a-f0-9]{64}$/,id);
    if (state!==undefined) assert.equal(model.state,state,id);
    return model;
  }
  function unchanged(id) {
    check(id,previous.revision,previous.document,previous.state);
  }
  function edit(tag,update) {
    const next=structuredClone(previous.document);
    update(next);
    const committed=check(tag+"-commit-model",previous.revision+1,next);
    assert.notEqual(committed.state,previous.state,tag);
    check(tag+"-undo-model",previous.revision+2,previous.document,previous.state);
    previous=check(tag+"-redo-model",previous.revision+3,next,committed.state);
  }
  function create(document,values) {
    const fields={case:entry("spare"),element:entry("outlet")};
    for (const [key,value] of Object.entries(values)) fields[key]=entry(value);
    document.records.push({id:"proof",kind:"test_values",source:person,fields});
  }
  edit("test",document=>{record(document,"spare").fields.hydrostatic=entry(true);});
  if (reuse) {
    edit("separate",document=>create(document,other));
    unchanged("unchosen");
    for (const key of ["pressure","contents","temperature"]) {
      edit("reuse-"+key,document=>{
        const fields=record(document,"proof").fields;
        for (const field of key==="contents" ? ["contents_name","contents_density"] : [key]) delete fields[field];
        fields["reuse_"+key]=entry("cold-outlet");
      });
    }
    edit("restore",document=>{
      const fields=record(document,"proof").fields;
      delete fields.reuse_contents;
      fields.contents_name=entry("Mixture");
      fields.contents_density=entry(q(995,"kg/m^3"));
    });
  } else {
    unchanged("incomplete");
    edit("pressure",document=>create(document,{pressure:own.pressure}));
    edit("contents",document=>{
      const fields=record(document,"proof").fields;
      fields.contents_name=entry(own.contents_name);
      fields.contents_density=entry(own.contents_density);
    });
    edit("temperature",document=>{record(document,"proof").fields.temperature=entry(own.temperature);});
    edit("remove",document=>{assert.equal(document.records.pop().id,"proof");});
  }
  assert.equal(queue.length,0);
}

export function verifyHydrostaticWindow(results) {
  assert.equal(results.window,"product");
  let total=0;
  for (const reuse of [false,true]) {
    const file="steps/DEL-10-05/hydrostatic-"+(reuse ? "reuse" : "inputs")+".json";
    const launches=results.launches.filter(launch=>launch.file===file);
    assert.equal(launches.length,1,file);
    const [{actions,failures}]=launches;
    assert.deepEqual(failures,[]);
    const steps=results.steps.filter(step=>step.file===file);
    assert.deepEqual(steps.map(step=>step.id),actions.map(step=>step.id));
    assert.ok(steps.every(step=>step.status==="passed" && step.falsified==="failed"));
    const models=actions.filter(action=>action.tool?.name==="read_model");
    compare(models,reuse);
    total+=models.length;

    function reject(id,corrupt) {
      const trial=models.map(action=>action.id===id ? structuredClone(action) : action);
      const result=trial.find(action=>action.id===id).tool.result;
      corrupt(result.document,result);
      assert.throws(()=>compare(trial,reuse),error=>error instanceof assert.AssertionError && error.message.includes(id),id);
    }
    reject("test-commit-model",doc=>{record(doc,"spare").fields.pressure_condition=entry("hot");});
    reject("test-redo-model",doc=>{doc.records.push({kind:"support_choice",fields:{behaviour:entry("locked")}});});
    if (reuse) {
      reject("unchosen",doc=>{record(doc,"proof").fields.reuse_pressure=entry("hot-outlet");});
      reject("reuse-pressure-commit-model",doc=>{record(doc,"proof").fields.reuse_pressure=entry("hot-outlet");});
      reject("reuse-contents-commit-model",doc=>{record(doc,"proof").fields.contents_name=entry("Blend");});
      reject("reuse-contents-commit-model",doc=>{record(doc,"proof").fields.contents_density={entered:null};});
      reject("reuse-temperature-redo-model",doc=>{record(doc,"proof").fields.reuse_temperature=entry("cold-inlet");});
      reject("restore-commit-model",doc=>{record(doc,"sibling").fields.pressure=entry(q(92,"psi"));});
    } else {
      reject("incomplete",(_,result)=>{result.revision++;});
      reject("pressure-commit-model",doc=>{record(doc,"proof").fields.contents_name=entry("Water");});
      reject("pressure-redo-model",doc=>{record(doc,"proof").fields.temperature=entry(q(20,"degC"));});
      reject("contents-commit-model",doc=>{record(doc,"proof").fields.contents_density=entry(q(0.038,"kg/m^3"));});
      reject("temperature-undo-model",doc=>{delete record(doc,"proof").fields.pressure;});
      reject("remove-redo-model",doc=>{delete record(doc,"spare").fields.hydrostatic;});
    }
  }
  return total;
}

if (import.meta.main && process.argv[2]==="--verified") {
  assert.equal(verifyHydrostaticWindow(JSON.parse(readFileSync(0,"utf8"))),37);
  console.log("Compared 37 complete hydrostatic model readings");
} else if (import.meta.main) {
  test("a hydrostatic comparison requires both verified window launches",()=>{
    assert.throws(()=>verifyHydrostaticWindow({window:"product",launches:[]}),assert.AssertionError);
  });
}

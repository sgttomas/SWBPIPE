import assert from "node:assert/strict";
import { createHash } from "node:crypto";

const file = "steps/DEL-10-05/thermal-interval.json";
const person = {author:"person", origin:{kind:"entered"}, pending:false};
const entered = value => ({entered:{value, source:person}});
const quantity = (value,unit) => entered({value,unit});
const fields = (document,id) => document.records.find(row=>row.id===id).fields;

// Why: IF-02 hashes the canonical document. This fixture has only nonnumeric ASCII keys.
function stateOf(document) {
  const text = JSON.stringify(document, (_,value) =>
    value && typeof value==="object" && !Array.isArray(value)
      ? Object.fromEntries(Object.keys(value).sort().map(key=>[key,value[key]]))
      : value);
  return createHash("sha256").update(text).digest("hex");
}

function check(reads,solves,arrays) {
  let revision=2, index=0;
  const before=reads[0].model.document;
  const steps=[...reads[0].history.steps];
  assert.equal(steps.length,1);
  const f=id=>fields(before,id);
  assert.deepEqual(f("spare").loads,entered(["tip"]));
  assert.deepEqual(f("standby").loads,entered(["base"]));
  assert.deepEqual(f("base").force_x,quantity(1200,"N"));
  assert.deepEqual(f("tip").force_z,quantity(-90,"N"));
  assert.deepEqual(f("material").elastic_modulus,quantity(200,"GPa"));
  assert.deepEqual(f("material").expansion_coefficient,quantity(12e-6,"1/K"));
  assert.deepEqual(f("section").outside_diameter,quantity(200,"mm"));
  assert.deepEqual(f("section").wall_thickness,quantity(10,"mm"));
  for (const [node,x] of [["a",0],["b",2],["c",5]]) {
    assert.deepEqual(f(node).x,quantity(x,"m"));
    for (const axis of ["y","z"]) assert.deepEqual(f(node)[axis],quantity(0,"m"));
  }
  function expect(id,document) {
    const reading=reads[index++];
    assert.equal(reading.id,id);
    const {model,history}=reading;
    assert.equal(model.revision,revision,id+" revision");
    assert.deepEqual(model.document,document,id+" document");
    assert.equal(model.state,stateOf(document),id+" state");
    assert.equal(history.model,revision,id+" history revision");
    assert.deepEqual(history.steps,steps,id+" history");
  }
  function edit(id,operation,prior,next) {
    const step={step:steps.length+1,applied:true,author:"person",request:"window",scope:null,
      documents:{model:true,pack:false},changes:[{id:"entry-0",target:"shift",operation}]};
    steps.push(step);
    for (const suffix of ["","-undo","-redo"]) {
      revision++;
      step.applied=suffix!=="-undo";
      expect(id+suffix,step.applied ? next : prior);
    }
  }
  for (const id of ["before","untargeted","unmeasured","partial","refused"]) expect(id,before);
  const cold=structuredClone(before);
  fields(cold,"spare").loads.entered.value.push("shift");
  cold.records.push({kind:"temperature_load",id:"shift",source:person,
    fields:{elements:entered(["outlet","inlet"]),interval:quantity(-36,"degF")}});
  edit("cool","create_primitive_load",before,cold);
  const hot=structuredClone(cold);
  fields(hot,"shift").interval=quantity(30,"K");
  edit("heat-shift","update_load",cold,hot);
  assert.equal(index,reads.length);
  assert.equal(solves.length,2);
  assert.notEqual(solves[0].job,solves[1].job);
  assert.equal(arrays.length,4);
  // Why: A change in degrees Fahrenheit has no absolute-temperature offset.
  solution(solves[0],arrays.slice(0,2),5,stateOf(cold),-36*5/9);
  solution(solves[1],arrays.slice(2),8,stateOf(hot),30);
}

function solution(solve,arrays,revision,state,kelvin) {
  assert.equal(solve.native.revision,revision);
  assert.equal(solve.native.modelState,state);
  const area=Math.PI*(0.2**2-0.18**2)/4;
  for (const [i,loadCase] of ["spare","standby"].entries()) {
    const {tableJob,result}=arrays[i];
    assert.equal(tableJob,solve.job);
    assert.equal(result.identity.solve,solve.job);
    assert.equal(result.identity.state,state);
    assert.equal(result.identity.revision,revision);
    assert.equal(result.current,true);
    assert.equal(result.entries.length,3);
    // Why: The transverse tip force contributes no axial displacement on this straight run.
    const strain=loadCase==="spare" ? 12e-6*kelvin : 1200/(200e9*area);
    for (const [j,node,x] of [[0,"a",0],[1,"b",2],[2,"c",5]]) {
      const {row,shown,si_value,si_unit}=result.entries[j];
      const label=loadCase+" "+node+" revision "+revision;
      assert.equal(row.entity_ref,node,label);
      assert.deepEqual(row.basis_ref,{ref_type:"load_case",ref_id:loadCase},label);
      assert.equal(row.kind,"global_nodal_displacement_x",label);
      assert.equal(row.metadata.coordinate_system,"global",label);
      assert.equal(row.unit,"mm",label);
      assert.equal(si_unit,"m",label);
      // Compare both native numbers and the displayed value at the table's six significant digits.
      const mm=(strain*x*1000).toPrecision(6);
      assert.equal(row.value.toPrecision(6),mm,label);
      assert.equal(si_value.toPrecision(6),(strain*x).toPrecision(6),label);
      assert.equal(shown,mm+" mm",label);
    }
  }
}

export function verifyThermalWindow(results) {
  assert.equal(results.window,"product");
  const launches=results.launches.filter(launch=>launch.file===file);
  assert.equal(launches.length,1);
  const [{actions,failures}]=launches;
  assert.deepEqual(failures,[]);
  const steps=results.steps.filter(step=>step.file===file);
  assert.deepEqual(steps.map(s=>s.id),actions.map(a=>a.id));
  assert.ok(steps.every(step=>step.status==="passed" && step.falsified==="failed"));
  const reads=[],solves=[],arrays=[];
  for (const [i,action] of actions.entries()) {
    if (action.solve) solves.push(action.solve);
    if (action.tool?.name==="read_view_array") arrays.push(action.tool);
    if (action.tool?.name!=="read_model") continue;
    const id=action.id.replace(/-model$/,"");
    const history=actions[i+1];
    assert.equal(action.id,id+"-model");
    assert.equal(history?.id,id+"-history");
    assert.equal(history.tool?.name,"read_history");
    reads.push({id,model:action.tool.result,history:history.tool.result});
  }
  assert.equal(reads.length,11);
  check(reads,solves,arrays);
  function reject(i,alter) {
    const original=reads[i];
    const copy=structuredClone(original);
    alter(copy.model.document,copy);
    assert.throws(()=>check(reads.with(i,copy),solves,arrays),assert.AssertionError);
  }
  reject(4,d=>fields(d,"standby").loads.entered.value.push("shift"));
  reject(4,(_,r)=>r.history.steps.push({}));
  reject(5,d=>fields(d,"shift").elements.entered.value.reverse());
  reject(5,d=>{fields(d,"shift").temperature=quantity(-36,"degF");});
  reject(6,d=>d.records.push(reads[5].model.document.records.at(-1)));
  reject(7,(_,r)=>{r.model.state=reads[0].model.state;});
  reject(8,d=>{fields(d,"shift").interval.entered.source.pending=true;});
  reject(9,d=>{fields(d,"shift").interval=quantity(-36,"K");});
  reject(10,(_,r)=>{r.history.steps.at(-1).applied=false;});
  for (const [i,original] of arrays.entries()) {
    const copy=structuredClone(original);
    copy.result.entries[1].row.value*=-1;
    assert.throws(()=>check(reads,solves,arrays.with(i,copy)),assert.AssertionError);
  }
  return reads.length;
}

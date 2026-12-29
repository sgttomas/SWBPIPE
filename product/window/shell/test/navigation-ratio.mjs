import assert from "node:assert/strict";
import {test} from "node:test";

function addEndForces(pack) {
  const force={dimension:"force",unit_ref:"N"};
  const ends=["end_i","end_j"];
  const refs=ends.map(ref_id=>({ref_id,ref_type:"required_input"}));
  for (const location of ends) pack.required_inputs.push({
    input_id:location,source_kind:"solver_result",quantity_intent:force,
    solver_result_ref:{result_kind:"element_local_axial_force",component:"axial_force",entity_ref:"span",location},
  });
  pack.formula_declarations.push({formula_id:"both",input_refs:refs,declaration_payload:{expression_ast:{
    node:"binary",operator:"add",left:{node:"variable_ref",variable_id:"end_i"},right:{node:"variable_ref",variable_id:"end_j"},
  }}});
  pack.value_slots.push({slot_id:"force",quantity_intent:force,supplied_value:{value:1000,unit_ref:"N"}});
  pack.check_definitions.push({...pack.check_definitions[0],check_id:"both",name:"Both ends",required_input_refs:refs,
    formula_ref:{ref_type:"formula",ref_id:"both"},value_slot_refs:[{ref_type:"value_slot",ref_id:"force"}]});
}

// Why: Mirror the real cantilever. The two tips move by the same amount on different members.
export function ratioScenario(original) {
  const {setup,steps:source}=structuredClone(original);
  const steps=source.slice(0,source.findIndex(step=>step.id==="every-row"));
  function mirror(id,target,position) {
    const i=setup.findIndex(row=>row.id===id);
    const row=structuredClone(setup[i]);
    row.id=target;
    Object.assign(row.arguments,{target,position});
    setup.splice(i+1,0,row);
    return row.arguments.values;
  }
  mirror("b","c",2).x.value=-2;
  mirror("element","left",1).to_node="c";
  mirror("load","left-pull",1).node="c";

  const entry=steps.find(step=>step.id==="write-pack").enter;
  const args=JSON.parse(entry.text);
  const pack=JSON.parse(args.values.text);
  const [input]=pack.required_inputs;
  // Why: The tight limit separates both free ends from the fixed end.
  input.solver_result_ref={result_kind:"displacement_magnitude",record_kind:"node"};
  pack.check_definitions=pack.check_definitions.filter(check=>check.check_id==="tight");
  addEndForces(pack);
  args.values.text=JSON.stringify(pack);
  entry.text=JSON.stringify(args);
  steps.push({id:"ratio-filter",select:{label:"Outcomes to show",text:"Exceeding"},read:"Rows shown",expect:"1–2 of 2"},
    {id:"ratio-start",read:"Solve status",expect:"Current revision"});
  const targets={};
  for (const [action,i] of [["click",0],["click",1],["enter",0],["space",1]]) {
    const tag=action+"-"+i;
    const id=i?"c":"b";
    steps.push({id:"ratio-pick-"+tag,read:"Rows shown",expect:"1–2 of 2"},
      {id:"ratio-place-"+tag,scroll:"Place",read:"Place",expect:id},
      {id:"ratio-selected-"+tag,read:"Selected",expect:"node · "+id});
    targets["ratio-selected-"+tag]={kind:"node",id,line:i?"left":"span",point:[i?-2:2,0,0],
      controls:[[-2,0,0],[0,0,0],[2,0,0]]};
  }
  steps.push({id:"ratio-away",click:"Select node b in drawing",read:"Selected",expect:"node · b"},
    {id:"ratio-back",click:"Show c in model",read:"Selected",expect:"node · c"},
    {id:"ratio-within",select:{label:"Outcomes to show",text:"Within"},read:"Rows shown",expect:"1–2 of 2"},
    {id:"ratio-pick-click-1-ends",read:"Selected",expect:"node · c"},
    {id:"ratio-rule",scroll:"Rule",read:"Rule",expect:"Both ends"},
    {id:"ratio-stations",scroll:"Place",read:"Place",expect:"span at end_i; span at end_j"},
    {id:"ratio-i",scroll:"Input end_i",read:"Input end_i",expect:"0 N, solved as result:force:span:axial"},
    {id:"ratio-j",scroll:"Input end_j",read:"Input end_j",expect:"0 N, solved as result:force:span:axial:end-j"},
    {id:"ratio-member",read:"Selected",expect:"pipe · span"},
    {id:"ratio-away-again",click:"Select node b in drawing",read:"Selected",expect:"node · b"},
    {id:"ratio-end",click:"Show span in model",read:"Selected",expect:"pipe · span"});
  targets["ratio-member"]={kind:"pipe",id:"span",line:"span",point:[1,0,0],controls:[[-2,0,0],[0,0,-.26]]};
  return {steps,setup,targets};
}

export function checkRatio(rows) {
  const {job,native}=rows["solve-reference"].solve;
  const start=rows["ratio-start"].navigation;
  assert.equal(start.input,null,"no selection on evaluation or filtering");
  assert.equal(start.solve,job);
  assert.equal(start.native.view.revision,native.revision);
  assert.equal(start.native.view.state,native.modelState);
  assert.deepEqual(rows["ratio-end"].navigation.native,start.native,"opening a place changed the model or history");
  for (const [id,{navigation}] of Object.entries(rows)) {
    if (!id.startsWith("ratio-pick-")) continue;
    const ratio=id.endsWith("-ends")?"0.00000":"2.09321";
    assert.deepEqual(navigation.ratios,[ratio,ratio]);
    assert.equal(navigation.solve,job);
  }
  assert.deepEqual(rows["ratio-member"].navigation.buttons,["Show span in model"]);
}

if (import.meta.main) test("a second button or a different solve fails the two-station check",()=>{
  const native={view:{revision:2,state:"model"},history:[]};
  const two={solve:"job",ratios:["0.00000","0.00000"]};
  const buttons=["Show span in model"];
  const rows={
    "solve-reference":{solve:{job:"job",native:{revision:2,modelState:"model"}}},
    "ratio-start":{navigation:{input:null,solve:"job",native}},
    "ratio-end":{navigation:{native}},
    "ratio-pick-click-1-ends":{id:"ratio-pick-click-1-ends",navigation:two},
    "ratio-member":{navigation:{buttons}},
  };
  checkRatio(rows);
  buttons.push(buttons[0]);
  assert.throws(()=>checkRatio(rows),assert.AssertionError);
  buttons.pop();
  two.solve="other";
  assert.throws(()=>checkRatio(rows),assert.AssertionError);
});

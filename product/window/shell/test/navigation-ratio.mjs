import assert from "node:assert/strict";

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
  // Ask the same rule at every node. Both free ends exceed the tight limit, the fixed end does not.
  input.solver_result_ref={result_kind:"displacement_magnitude",record_kind:"node"};
  pack.check_definitions=pack.check_definitions.filter(check=>check.check_id==="tight");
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
  steps.push({id:"ratio-end",click:"Show c in model",read:"Selected",expect:"node · c"});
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
  for (const {id,navigation} of Object.values(rows)) {
    if (!id.startsWith("ratio-pick-")) continue;
    assert.deepEqual(navigation.ratios,["2.09321","2.09321"]);
    assert.equal(navigation.solve,job);
  }
}
